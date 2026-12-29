//! Reads the game's exe from memory: its headers, strings, the code that
//! points at them, the callers of a function, RTTI names and the gflags
//! table.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Write};
use std::ops;

use acevo_core::game_build::{HeaderError, Version, stamp_from_header};

/// The COFF header's machine for x64.
const MACHINE_X64: u16 = 0x8664;

/// The optional header's magic for PE32+.
const MAGIC_PE32_PLUS: u16 = 0x20B;

/// Where the DOS header keeps the offset of the PE header.
const PE_OFFSET_AT: usize = 0x3C;

/// Where the optional header starts, counted from the `PE\0\0` signature.
const OPTIONAL_HEADER_AT: usize = 24;

/// Where a PE32+ optional header keeps the exception directory, the fourth
/// of its data directories.
const EXCEPTION_DIRECTORY_AT: usize = 0x88;

/// The length of one section header.
const SECTION_HEADER_LEN: usize = 40;

/// The length of one entry of the exception directory.
const RUNTIME_FUNCTION_LEN: usize = 12;

/// Where a type descriptor keeps its name, past its two pointers.
const TYPE_NAME_AT: u32 = 16;

/// How far a type descriptor's name is searched for its NUL.
const TYPE_NAME_LIMIT: usize = 600;

/// The bytes an instruction may hold after its displacement: none, an 8 bit
/// immediate or a 32 bit immediate.
const RIP_TAILS: [u32; 3] = [0, 1, 4];

/// How many registrations must call a function before it counts as a flag
/// registerer.
const MIN_REGISTRATIONS: usize = 3;

/// Where a registerer's call is looked for, counted from the `lea r9` of the
/// source file's name.
const CALL_SEARCH: ops::Range<usize> = 7..97;

/// How far before its call a registration's arguments are looked for.
const ARGUMENTS_REACH: usize = 400;

/// How far a source file's name, a flag's name and its help are searched for
/// their NUL.
const FILE_LIMIT: usize = 300;
const NAME_LIMIT: usize = 200;
const HELP_LIMIT: usize = 4000;

/// The flags whose names give the type their registerer takes.
const KNOWN_KINDS: [(&str, FlagKind); 7] = [
    ("texture_tier0", FlagKind::Bool),
    ("gibake_probes_per_frame", FlagKind::Int32),
    ("ai_push_gamma", FlagKind::Double),
    ("profile_id", FlagKind::Text),
    ("no_gi", FlagKind::Bool),
    ("ai_curb_consistency_factor", FlagKind::Double),
    ("tile_pool_mb", FlagKind::Int32),
];

/// Why an exe could not be read or a command could not answer.
#[derive(Debug, thiserror::Error)]
pub enum PeError {
    #[error(transparent)]
    Header(#[from] HeaderError),
    #[error("the file ends inside its headers")]
    Truncated,
    #[error("the machine is {0:#x}, not x64")]
    NotX64(u16),
    #[error("the optional header's magic is {0:#x}, not PE32+")]
    NotPe32Plus(u16),
    #[error("there is no .text section")]
    NoText,
    #[error("the exception directory at {rva:#x}, {size} bytes long, is not in the file")]
    ExceptionDirectory { rva: u32, size: u32 },
    #[error("the image holds no {len} bytes at {rva:#x}")]
    Unmapped { rva: u32, len: usize },
    #[error("could not write the output, {0}")]
    Write(#[from] io::Error),
}

/// A section of the image, as its header gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub rva: u32,
    pub virtual_size: u32,
    pub raw_pointer: u32,
    pub raw_size: u32,
}

impl Section {
    /// Reads a 40 byte section header.
    fn parse(header: &[u8; SECTION_HEADER_LEN]) -> Result<Self, PeError> {
        let name = header.get(..8).unwrap_or_default();
        let name = match name.iter().rposition(|&byte| byte != 0) {
            Some(last) => name.get(..=last).unwrap_or_default(),
            None => &[],
        };
        Ok(Self {
            name: String::from_utf8_lossy(name).into_owned(),
            virtual_size: u32::from_le_bytes(field(header, 8, 0)?),
            rva: u32::from_le_bytes(field(header, 12, 0)?),
            raw_size: u32::from_le_bytes(field(header, 16, 0)?),
            raw_pointer: u32::from_le_bytes(field(header, 20, 0)?),
        })
    }

    /// Whether the RVA lies in the section, its raw data or past it.
    fn holds(&self, rva: u32) -> bool {
        let extent = u64::from(self.virtual_size.max(self.raw_size));
        self.rva <= rva && u64::from(rva) < u64::from(self.rva) + extent
    }
}

/// A function's code from `start` up to `end`, from the exception directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    pub start: u32,
    pub end: u32,
}

/// A NUL ended string that holds the text searched for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundString {
    pub rva: u32,
    pub text: String,
}

/// A RIP relative `lea` in `.text` that loads the start of a found string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringRef {
    pub string_rva: u32,
    pub text: String,
    pub site_rva: u32,
    pub function: Option<u32>,
}

/// A 32 bit displacement in `.text` that reaches the target, with the bytes
/// of its instruction after it and the three bytes before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RipRef {
    pub site_rva: u32,
    pub tail: u32,
    pub before: [u8; 3],
}

/// The jump thunks to a function and the calls that reach it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callers {
    pub thunks: Vec<u32>,
    pub calls: Vec<Call>,
}

/// One `call` that reaches the function, straight or through a thunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub site: u32,
    pub via_thunk: bool,
    pub function: Option<u32>,
}

/// The complete object locator a vtable points back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locator {
    pub rva: u32,
    pub offset: u32,
    pub type_descriptor: u32,
}

/// The type of a flag, which its registerer gives. A registerer that no
/// known flag calls keeps its RVA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagKind {
    Bool,
    Int32,
    Double,
    Text,
    Unknown(u32),
}

impl fmt::Display for FlagKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool => f.write_str("bool"),
            Self::Int32 => f.write_str("int32"),
            Self::Double => f.write_str("double"),
            Self::Text => f.write_str("string"),
            Self::Unknown(registerer) => write!(f, "ctor_{registerer:X}"),
        }
    }
}

/// One flag of the gflags table. `file` is the source file as the exe names
/// it. `default` is the value the image holds at the value's address, or the
/// default's where the value's is not found, written the way
/// `flags_scan.py` writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flag {
    pub file: String,
    pub name: Option<String>,
    pub kind: FlagKind,
    pub default: String,
    pub help: String,
    pub value_rva: Option<u32>,
    pub default_rva: Option<u32>,
}

/// A registration found in the code, before its registerer has a type.
struct Registered {
    file: String,
    registerer: u32,
    name: Option<String>,
    help: String,
    value: Option<u32>,
    default: Option<u32>,
}

/// What a registration loads before its call.
#[derive(Default)]
struct Arguments {
    name: Option<String>,
    help: String,
    value: Option<u32>,
    default: Option<u32>,
}

/// An x64 exe read into memory.
pub struct Exe {
    data: Vec<u8>,
    stamp: u32,
    image_base: u64,
    sections: Vec<Section>,
    functions: Vec<Range>,
    text_rva: u32,
    text_virtual_size: u32,
    text: ops::Range<usize>,
}

impl Exe {
    /// Reads the headers, the section table and the exception directory.
    pub fn parse(data: Vec<u8>) -> Result<Self, PeError> {
        let stamp = stamp_from_header(&data)?;
        let pe = u32::from_le_bytes(field(&data, PE_OFFSET_AT, 0)?) as usize;
        let machine = u16::from_le_bytes(field(&data, pe, 4)?);
        if machine != MACHINE_X64 {
            return Err(PeError::NotX64(machine));
        }
        let count = usize::from(u16::from_le_bytes(field(&data, pe, 6)?));
        let optional_size = usize::from(u16::from_le_bytes(field(&data, pe, 20)?));
        let optional = pe
            .checked_add(OPTIONAL_HEADER_AT)
            .ok_or(PeError::Truncated)?;
        let magic = u16::from_le_bytes(field(&data, optional, 0)?);
        if magic != MAGIC_PE32_PLUS {
            return Err(PeError::NotPe32Plus(magic));
        }
        let image_base = u64::from_le_bytes(field(&data, optional, 24)?);
        let exception_rva = u32::from_le_bytes(field(&data, optional, EXCEPTION_DIRECTORY_AT)?);
        let exception_size =
            u32::from_le_bytes(field(&data, optional, EXCEPTION_DIRECTORY_AT + 4)?);

        let table_at = optional
            .checked_add(optional_size)
            .ok_or(PeError::Truncated)?;
        let table_len = count
            .checked_mul(SECTION_HEADER_LEN)
            .ok_or(PeError::Truncated)?;
        let table = data
            .get(table_at..)
            .and_then(|rest| rest.get(..table_len))
            .ok_or(PeError::Truncated)?;
        let sections = table
            .as_chunks::<SECTION_HEADER_LEN>()
            .0
            .iter()
            .map(Section::parse)
            .collect::<Result<Vec<_>, _>>()?;

        let text = sections
            .iter()
            .find(|section| section.name == ".text")
            .ok_or(PeError::NoText)?;
        let text_start = text.raw_pointer as usize;
        let text_end = text_start
            .checked_add(text.raw_size as usize)
            .ok_or(PeError::Truncated)?;
        if data.get(text_start..text_end).is_none() {
            return Err(PeError::Truncated);
        }
        let text_rva = text.rva;
        let text_virtual_size = text.virtual_size;

        let mut exe = Self {
            data,
            stamp,
            image_base,
            sections,
            functions: Vec::new(),
            text_rva,
            text_virtual_size,
            text: text_start..text_end,
        };
        if exception_size != 0 {
            let table = exe.bytes(exception_rva, exception_size as usize).ok_or(
                PeError::ExceptionDirectory {
                    rva: exception_rva,
                    size: exception_size,
                },
            )?;
            let mut functions: Vec<Range> = table
                .as_chunks::<RUNTIME_FUNCTION_LEN>()
                .0
                .iter()
                .map(|&[s0, s1, s2, s3, e0, e1, e2, e3, ..]| Range {
                    start: u32::from_le_bytes([s0, s1, s2, s3]),
                    end: u32::from_le_bytes([e0, e1, e2, e3]),
                })
                .collect();
            functions.sort_unstable();
            exe.functions = functions;
        }
        Ok(exe)
    }

    /// The link time stamp in the COFF header.
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// The address the image prefers to load at.
    pub fn image_base(&self) -> u64 {
        self.image_base
    }

    /// The section table in the order of the file.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The functions of the exception directory, sorted by their start.
    pub fn functions(&self) -> &[Range] {
        &self.functions
    }

    /// Where the byte at the RVA sits in the file. The first section whose
    /// virtual or raw extent holds the RVA decides, and an RVA past its raw
    /// data has no byte in the file.
    pub fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        let section = self.section_of(rva)?;
        let into = rva.checked_sub(section.rva)?;
        if into < section.raw_size {
            (section.raw_pointer as usize).checked_add(into as usize)
        } else {
            None
        }
    }

    /// The `len` bytes at the RVA, where its section's raw data holds them
    /// all.
    pub fn bytes(&self, rva: u32, len: usize) -> Option<&[u8]> {
        self.raw_from(rva)?.get(..len)
    }

    /// The function of the exception directory that holds the RVA.
    pub fn function_of(&self, rva: u32) -> Option<Range> {
        let after = self
            .functions
            .partition_point(|function| function.start <= rva);
        let function = *self.functions.get(after.checked_sub(1)?)?;
        (rva < function.end).then_some(function)
    }

    /// Every NUL ended string of the sections that holds the needle, by its
    /// start, read as Latin-1.
    pub fn strings(&self, needle: &str) -> Vec<FoundString> {
        let needle = needle.as_bytes();
        let mut found = BTreeMap::new();
        let hits = self
            .data
            .windows(needle.len().max(1))
            .enumerate()
            .filter(|(_, window)| window.first() == needle.first() && *window == needle);
        for (at, _) in hits {
            let start = self
                .data
                .get(..at)
                .unwrap_or_default()
                .iter()
                .rposition(|&byte| byte == 0)
                .map_or(0, |nul| nul.saturating_add(1));
            let Some(rva) = self.offset_to_rva(start) else {
                continue;
            };
            let Some(text) = self.data.get(start..).and_then(nul_ended) else {
                continue;
            };
            found.insert(rva, latin1(text));
        }
        found
            .into_iter()
            .map(|(rva, text)| FoundString { rva, text })
            .collect()
    }

    /// Every RIP relative `lea` with a REX.W prefix, 0x48 or 0x4C, that loads
    /// the start of a string holding the needle.
    pub fn string_refs(&self, needle: &str) -> Vec<StringRef> {
        self.refs_to_strings(&self.strings(needle))
    }

    /// Every 32 bit displacement in `.text` that reaches the target from the
    /// end of an instruction with no immediate, an 8 bit one or a 32 bit one
    /// after it.
    pub fn rip_refs(&self, target_rva: u32) -> Vec<RipRef> {
        let text = self.text();
        let mut refs = Vec::new();
        for (at, window) in text.windows(4).enumerate() {
            let (Some(site), Some(&disp)) = (self.site(at), window.first_chunk::<4>()) else {
                continue;
            };
            for tail in RIP_TAILS {
                if rip_target(site, 4 + tail, disp) == Some(target_rva) {
                    refs.push(RipRef {
                        site_rva: site,
                        tail,
                        before: before(text, at),
                    });
                }
            }
        }
        refs
    }

    /// The jump thunks to the function that lie outside every function, and
    /// every call to the function or to one of those thunks.
    pub fn callers(&self, function_rva: u32) -> Callers {
        let thunks: Vec<u32> = self
            .rel32_sites(0xE9)
            .filter(|&(site, target)| target == function_rva && self.function_of(site).is_none())
            .map(|(site, _)| site)
            .collect();
        let calls = self
            .rel32_sites(0xE8)
            .filter_map(|(site, target)| {
                let via_thunk = target != function_rva;
                if via_thunk && thunks.binary_search(&target).is_err() {
                    return None;
                }
                Some(Call {
                    site,
                    via_thunk,
                    function: self.function_start(site),
                })
            })
            .collect();
        Callers { thunks, calls }
    }

    /// The complete object locator whose address the qword before the
    /// vtable holds.
    pub fn locator(&self, vtable_rva: u32) -> Option<Locator> {
        let pointer = self
            .bytes(vtable_rva.checked_sub(8)?, 8)?
            .first_chunk::<8>()?;
        let address = u64::from_le_bytes(*pointer).checked_sub(self.image_base)?;
        let Ok(rva) = u32::try_from(address) else {
            return None;
        };
        let locator = self.bytes(rva, 16)?;
        Some(Locator {
            rva,
            offset: read_u32(locator, 4)?,
            type_descriptor: read_u32(locator, 12)?,
        })
    }

    /// The class name of the vtable, from its locator's type descriptor.
    pub fn rtti_from_vtable(&self, vtable_rva: u32) -> Option<String> {
        self.type_descriptor_name(self.locator(vtable_rva)?.type_descriptor)
    }

    /// The decorated name a type descriptor holds 16 bytes in.
    pub fn type_descriptor_name(&self, td_rva: u32) -> Option<String> {
        self.c_string(td_rva.checked_add(TYPE_NAME_AT)?, TYPE_NAME_LIMIT)
            .map(latin1)
    }

    /// The gflags table, the way `flags_scan.py` finds it. A `lea r9` of a
    /// `.cpp` or `.cc` name followed within 90 bytes by a call to a function
    /// called that way at least three times is a registration. Its name,
    /// help and the addresses of its value and default are what it loads
    /// into rdx, r8, `[rsp+20h]` and `[rsp+28h]` between the previous
    /// registration's call, or 400 bytes back, and its own.
    pub fn gflags(&self) -> Vec<Flag> {
        let registrations = self.registrations();
        let mut kinds = BTreeMap::new();
        for registration in &registrations {
            if let Some(kind) = registration.name.as_deref().and_then(known_kind) {
                kinds.entry(registration.registerer).or_insert(kind);
            }
        }
        registrations
            .into_iter()
            .map(|registration| {
                let kind = kinds
                    .get(&registration.registerer)
                    .copied()
                    .unwrap_or(FlagKind::Unknown(registration.registerer));
                Flag {
                    default: self.default_text(kind, registration.value.or(registration.default)),
                    file: registration.file,
                    name: registration.name,
                    kind,
                    help: registration.help,
                    value_rva: registration.value,
                    default_rva: registration.default,
                }
            })
            .collect()
    }

    /// The first section whose extent holds the RVA.
    fn section_of(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|section| section.holds(rva))
    }

    /// The raw data of the RVA's section from the RVA to its end.
    fn raw_from(&self, rva: u32) -> Option<&[u8]> {
        let section = self.section_of(rva)?;
        let into = rva.checked_sub(section.rva)? as usize;
        let start = section.raw_pointer as usize;
        let raw = self
            .data
            .get(start..start.checked_add(section.raw_size as usize)?)?;
        raw.get(into..)
    }

    /// The RVA of a file offset, from the first section whose raw data holds
    /// it.
    fn offset_to_rva(&self, offset: usize) -> Option<u32> {
        let Ok(offset) = u32::try_from(offset) else {
            return None;
        };
        self.sections.iter().find_map(|section| {
            let into = offset.checked_sub(section.raw_pointer)?;
            if into < section.raw_size {
                section.rva.checked_add(into)
            } else {
                None
            }
        })
    }

    /// The bytes of a string at the RVA, without its NUL, where the NUL comes
    /// within `limit` bytes.
    fn c_string(&self, rva: u32, limit: usize) -> Option<&[u8]> {
        let raw = self.raw_from(rva)?;
        nul_ended(raw.get(..limit).unwrap_or(raw))
    }

    /// A string at the RVA that is valid UTF-8.
    fn utf8_string(&self, rva: u32, limit: usize) -> Option<String> {
        let Ok(text) = std::str::from_utf8(self.c_string(rva, limit)?) else {
            return None;
        };
        Some(text.to_owned())
    }

    /// The raw bytes of `.text`.
    fn text(&self) -> &[u8] {
        self.data.get(self.text.clone()).unwrap_or_default()
    }

    /// The RVA of the byte `at` bytes into `.text`.
    fn site(&self, at: usize) -> Option<u32> {
        let Ok(at) = u32::try_from(at) else {
            return None;
        };
        self.text_rva.checked_add(at)
    }

    /// The start of the function that holds the RVA.
    fn function_start(&self, rva: u32) -> Option<u32> {
        self.function_of(rva).map(|function| function.start)
    }

    /// Every RIP relative `lea` with a REX.W prefix in `.text` that loads one
    /// of the strings.
    fn refs_to_strings(&self, strings: &[FoundString]) -> Vec<StringRef> {
        let texts: BTreeMap<u32, &str> = strings
            .iter()
            .map(|string| (string.rva, string.text.as_str()))
            .collect();
        self.text()
            .windows(7)
            .enumerate()
            .filter_map(|(at, window)| {
                let &[0x48 | 0x4C, 0x8D, _, d0, d1, d2, d3] = window else {
                    return None;
                };
                let site = self.site(at)?;
                let target = rip_target(site, 7, [d0, d1, d2, d3])?;
                let text = texts.get(&target)?;
                Some(StringRef {
                    string_rva: target,
                    text: (*text).to_owned(),
                    site_rva: site,
                    function: self.function_start(site),
                })
            })
            .collect()
    }

    /// Every one byte opcode with a 32 bit relative operand in `.text`, a
    /// `call` or a `jmp`, with its site and where it leads.
    fn rel32_sites(&self, opcode: u8) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.text()
            .windows(5)
            .enumerate()
            .filter_map(move |(at, window)| {
                let &[op, d0, d1, d2, d3] = window else {
                    return None;
                };
                if op != opcode {
                    return None;
                }
                let site = self.site(at)?;
                Some((site, rip_target(site, 5, [d0, d1, d2, d3])?))
            })
    }

    /// Where the `call` `at` bytes into `.text` leads, where it leads into
    /// the virtual extent of `.text`.
    fn call_into_text(&self, text: &[u8], at: usize) -> Option<u32> {
        let &[0xE8, d0, d1, d2, d3] = text.get(at..)?.first_chunk::<5>()? else {
            return None;
        };
        let target = rip_target(self.site(at)?, 5, [d0, d1, d2, d3])?;
        let start = u64::from(self.text_rva);
        let end = start + u64::from(self.text_virtual_size);
        (start..end).contains(&u64::from(target)).then_some(target)
    }

    /// The registrations of `.text` in the order of the code.
    fn registrations(&self) -> Vec<Registered> {
        let text = self.text();
        let mut candidates = Vec::new();
        let mut hits: BTreeMap<u32, usize> = BTreeMap::new();
        for (at, window) in text.windows(7).enumerate() {
            let &[0x4C, 0x8D, 0x0D, d0, d1, d2, d3] = window else {
                continue;
            };
            let Some(file) = self
                .site(at)
                .and_then(|site| rip_target(site, 7, [d0, d1, d2, d3]))
                .and_then(|rva| self.utf8_string(rva, FILE_LIMIT))
            else {
                continue;
            };
            if !is_source_file(&file) {
                continue;
            }
            let calls: Vec<(usize, u32)> = CALL_SEARCH
                .filter_map(|offset| {
                    let call = at.checked_add(offset)?;
                    Some((call, self.call_into_text(text, call)?))
                })
                .collect();
            let targets: BTreeSet<u32> = calls.iter().map(|&(_, target)| target).collect();
            for target in targets {
                *hits.entry(target).or_default() += 1;
            }
            candidates.push((file, calls));
        }

        let mut registrations = Vec::new();
        let mut previous_end = 0;
        for (file, calls) in candidates {
            let Some(&(call, registerer)) = calls.iter().find(|(_, target)| {
                hits.get(target)
                    .is_some_and(|&count| count >= MIN_REGISTRATIONS)
            }) else {
                continue;
            };
            let start = previous_end.max(call.saturating_sub(ARGUMENTS_REACH));
            let arguments = self.arguments(text, start..call);
            previous_end = call.saturating_add(5);
            registrations.push(Registered {
                file,
                registerer,
                name: arguments.name,
                help: arguments.help,
                value: arguments.value,
                default: arguments.default,
            });
        }
        registrations
    }

    /// What the code in the span of `.text` loads into rdx, r8, `[rsp+20h]`
    /// and `[rsp+28h]`, the last load of each winning. The stack slots take
    /// the address the last `lea rax` loaded.
    fn arguments(&self, text: &[u8], span: ops::Range<usize>) -> Arguments {
        let mut arguments = Arguments::default();
        let mut rax = None;
        for at in span {
            let target = |disp: [u8; 4]| rip_target(self.site(at)?, 7, disp);
            match text.get(at..).unwrap_or_default() {
                [0x48, 0x8D, 0x15, d0, d1, d2, d3, ..] => {
                    if let Some(name) = target([*d0, *d1, *d2, *d3])
                        .and_then(|rva| self.utf8_string(rva, NAME_LIMIT))
                        .filter(|name| is_flag_name(name))
                    {
                        arguments.name = Some(name);
                    }
                }
                [0x4C, 0x8D, 0x05, d0, d1, d2, d3, ..] => {
                    if let Some(help) = target([*d0, *d1, *d2, *d3])
                        .and_then(|rva| self.utf8_string(rva, HELP_LIMIT))
                    {
                        arguments.help = help;
                    }
                }
                [0x48, 0x8D, 0x05, d0, d1, d2, d3, ..] => rax = target([*d0, *d1, *d2, *d3]),
                [0x48, 0x89, 0x44, 0x24, 0x20, ..] => arguments.value = rax,
                [0x48, 0x89, 0x44, 0x24, 0x28, ..] => arguments.default = rax,
                _ => {}
            }
        }
        arguments
    }

    /// A flag's default as `flags_scan.py` writes it: empty where the
    /// registration loads no address, the zero of the kind with `(bss)`
    /// where the address has no byte in the file.
    fn default_text(&self, kind: FlagKind, at: Option<u32>) -> String {
        let Some(at) = at else {
            return String::new();
        };
        if self.rva_to_offset(at).is_none() {
            return match kind {
                FlagKind::Bool => "false(bss)",
                FlagKind::Int32 | FlagKind::Double => "0(bss)",
                FlagKind::Text | FlagKind::Unknown(_) => "bss",
            }
            .to_owned();
        }
        self.default_in_image(kind, at).unwrap_or_default()
    }

    /// The value of the kind that the image holds at the RVA.
    fn default_in_image(&self, kind: FlagKind, at: u32) -> Option<String> {
        match kind {
            FlagKind::Bool => {
                let byte = *self.bytes(at, 1)?.first()?;
                Some(if byte == 0 { "False" } else { "True" }.to_owned())
            }
            FlagKind::Int32 => {
                let bytes = self.bytes(at, 4)?.first_chunk::<4>()?;
                Some(i32::from_le_bytes(*bytes).to_string())
            }
            FlagKind::Double => {
                let bytes = self.bytes(at, 8)?.first_chunk::<8>()?;
                Some(python_float(f64::from_le_bytes(*bytes)))
            }
            FlagKind::Text | FlagKind::Unknown(_) => None,
        }
    }
}

/// The `N` bytes at `offset` past `base`, where the data holds them.
fn field<const N: usize>(data: &[u8], base: usize, offset: usize) -> Result<[u8; N], PeError> {
    base.checked_add(offset)
        .and_then(|at| data.get(at..))
        .and_then(|rest| rest.first_chunk::<N>())
        .copied()
        .ok_or(PeError::Truncated)
}

/// The little endian `u32` at `at`.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..)?
        .first_chunk::<4>()
        .map(|word| u32::from_le_bytes(*word))
}

/// Where a displacement leads, counted from the end of its instruction
/// `len` bytes past the site.
fn rip_target(site: u32, len: u32, disp: [u8; 4]) -> Option<u32> {
    site.checked_add(len)?
        .checked_add_signed(i32::from_le_bytes(disp))
}

/// The three bytes before `at`, zero before the start of `.text`.
fn before(text: &[u8], at: usize) -> [u8; 3] {
    [3, 2, 1].map(|back| {
        at.checked_sub(back)
            .and_then(|index| text.get(index))
            .copied()
            .unwrap_or(0)
    })
}

/// The bytes up to the first NUL, where there is one.
fn nul_ended(bytes: &[u8]) -> Option<&[u8]> {
    let len = bytes.iter().position(|&byte| byte == 0)?;
    bytes.get(..len)
}

/// The bytes read as Latin-1, one character each.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// Whether a string a `lea r9` loads names a source file, a `.cpp` or `.cc`
/// shorter than 260 characters.
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "flags_scan.py matches the extension by case, and the port keeps its table"
)]
fn is_source_file(text: &str) -> bool {
    (text.ends_with(".cpp") || text.ends_with(".cc")) && text.chars().count() < 260
}

/// Whether a string a `lea rdx` loads can be a flag's name, ASCII and 2 to
/// 119 characters long.
fn is_flag_name(text: &str) -> bool {
    text.is_ascii() && (2..120).contains(&text.len())
}

/// The type a known flag's name gives its registerer.
fn known_kind(name: &str) -> Option<FlagKind> {
    KNOWN_KINDS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|&(_, kind)| kind)
}

/// A double the way Python's `repr` writes it, with a sign and at least
/// two digits in an exponent.
fn python_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    let text = format!("{value:?}");
    let Some((mantissa, exponent)) = text.split_once('e') else {
        return text;
    };
    let (sign, digits) = match exponent.strip_prefix('-') {
        Some(digits) => ('-', digits),
        None => ('+', exponent),
    };
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// Where a site lies, for the commands' lines.
fn place(function: Option<u32>) -> String {
    function.map_or_else(
        || "outside any function".to_owned(),
        |start| format!("in function {start:#x}"),
    )
}

/// The last part of a path, after its last `\` or `/`.
fn base_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Prints the stamp and the build the mod knows it as.
pub fn run_stamp(exe: &Exe, out: &mut dyn Write) -> Result<(), PeError> {
    let build = Version::of(exe.stamp()).map_or("unknown", Version::name);
    writeln!(out, "stamp {:#x} build {build}", exe.stamp())?;
    Ok(())
}

/// Prints the strings holding the needle, then the code that loads them.
pub fn run_strings(exe: &Exe, needle: &str, out: &mut dyn Write) -> Result<(), PeError> {
    let strings = exe.strings(needle);
    for string in &strings {
        writeln!(out, "string {:#x}: {:?}", string.rva, string.text)?;
    }
    for reference in exe.refs_to_strings(&strings) {
        writeln!(
            out,
            "  ref at {:#x} {} -> {:#x}",
            reference.site_rva,
            place(reference.function),
            reference.string_rva
        )?;
    }
    Ok(())
}

/// Prints the displacements that reach the RVA.
pub fn run_refs(exe: &Exe, rva: u32, out: &mut dyn Write) -> Result<(), PeError> {
    writeln!(out, "refs to {rva:#x}")?;
    for reference in exe.rip_refs(rva) {
        let [b0, b1, b2] = reference.before;
        writeln!(
            out,
            "  {:#x} tail {} before {b0:02x}{b1:02x}{b2:02x}",
            reference.site_rva, reference.tail
        )?;
    }
    Ok(())
}

/// Prints the thunks to the function and the calls that reach it.
pub fn run_callers(exe: &Exe, rva: u32, out: &mut dyn Write) -> Result<(), PeError> {
    let callers = exe.callers(rva);
    for thunk in &callers.thunks {
        writeln!(out, "thunk {thunk:#x} -> {rva:#x}")?;
    }
    for call in &callers.calls {
        let how = if call.via_thunk {
            "via a thunk"
        } else {
            "direct"
        };
        writeln!(
            out,
            "call at {:#x} {} {how}",
            call.site,
            place(call.function)
        )?;
    }
    Ok(())
}

/// Prints the locator and class name of the vtable.
pub fn run_rtti(exe: &Exe, vtable_rva: u32, out: &mut dyn Write) -> Result<(), PeError> {
    let Some(locator) = exe.locator(vtable_rva) else {
        writeln!(out, "vtable {vtable_rva:#x} has no rtti")?;
        return Ok(());
    };
    let name = exe
        .type_descriptor_name(locator.type_descriptor)
        .unwrap_or_else(|| "has no name".to_owned());
    writeln!(
        out,
        "vtable {vtable_rva:#x} offset {:#x} td {:#x} {name}",
        locator.offset, locator.type_descriptor
    )?;
    Ok(())
}

/// Prints the gflags table as `flags_scan.py`'s TSV, only the flags whose
/// name holds the filter where there is one.
pub fn run_flags(exe: &Exe, filter: Option<&str>, out: &mut dyn Write) -> Result<(), PeError> {
    writeln!(out, "file\tname\ttype\tdefault_in_image\thelp")?;
    for flag in exe.gflags() {
        if let Some(filter) = filter
            && !flag
                .name
                .as_deref()
                .is_some_and(|name| name.contains(filter))
        {
            continue;
        }
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}",
            base_name(&flag.file),
            flag.name.as_deref().unwrap_or("None"),
            flag.kind,
            flag.default,
            flag.help.replace(['\t', '\n'], " ")
        )?;
    }
    Ok(())
}

/// Prints where a flag keeps its value and its default, then the code that
/// points at each, as `flag_refs.py` did.
pub fn run_flag(exe: &Exe, name: &str, out: &mut dyn Write) -> Result<(), PeError> {
    let flags: Vec<Flag> = exe
        .gflags()
        .into_iter()
        .filter(|flag| flag.name.as_deref() == Some(name))
        .collect();
    if flags.is_empty() {
        writeln!(out, "no flag named {name}")?;
    }
    for flag in flags {
        writeln!(
            out,
            "flag {name} {} default {} value at {} default at {}",
            flag.kind,
            flag.default,
            rva_text(flag.value_rva),
            rva_text(flag.default_rva)
        )?;
        for rva in [flag.value_rva, flag.default_rva].into_iter().flatten() {
            run_refs(exe, rva, out)?;
        }
    }
    Ok(())
}

fn rva_text(rva: Option<u32>) -> String {
    rva.map_or_else(|| "none".to_owned(), |rva| format!("{rva:#x}"))
}

/// Prints the bytes at the RVA as hex, 16 to a line after the line's RVA.
pub fn run_bytes(exe: &Exe, rva: u32, len: usize, out: &mut dyn Write) -> Result<(), PeError> {
    let bytes = exe.bytes(rva, len).ok_or(PeError::Unmapped { rva, len })?;
    let mut line_rva = rva;
    for line in bytes.chunks(16) {
        let hex: Vec<String> = line.iter().map(|byte| format!("{byte:02x}")).collect();
        writeln!(out, "{line_rva:#x}: {}", hex.join(" "))?;
        line_rva = line_rva.saturating_add(16);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE_BASE: u64 = 0x1_4000_0000;
    const STAMP: u32 = 0x6B1B_DFE2;

    const LEA_RAX: &[u8] = &[0x48, 0x8D, 0x05];
    const LEA_RCX: &[u8] = &[0x48, 0x8D, 0x0D];
    const LEA_RDX: &[u8] = &[0x48, 0x8D, 0x15];
    const LEA_R8: &[u8] = &[0x4C, 0x8D, 0x05];
    const LEA_R9: &[u8] = &[0x4C, 0x8D, 0x0D];
    const MOV_RSP_20_RAX: &[u8] = &[0x48, 0x89, 0x44, 0x24, 0x20];
    const MOV_RSP_28_RAX: &[u8] = &[0x48, 0x89, 0x44, 0x24, 0x28];
    const CALL: &[u8] = &[0xE8];
    const JMP: &[u8] = &[0xE9];

    const INT_REGISTERER: u32 = 0x17C0;
    const BOOL_REGISTERER: u32 = 0x17C8;
    const HELPER: u32 = 0x17D0;
    const LONELY_REGISTERER: u32 = 0x17D8;
    /// The end of `.text`'s virtual size, inside its raw data.
    const PAST_TEXT: u32 = 0x17F0;

    const SOURCE_POOL: u32 = 0x2100;
    const SOURCE_THREADS: u32 = 0x2130;
    const SOURCE_DX12: u32 = 0x2150;

    /// A section of the test image, its raw bytes laid out from its RVA.
    struct Part {
        name: &'static str,
        rva: u32,
        virtual_size: u32,
        raw_pointer: u32,
        raw: Vec<u8>,
    }

    impl Part {
        fn new(
            name: &'static str,
            rva: u32,
            virtual_size: u32,
            raw_pointer: u32,
            raw_size: usize,
            fill: u8,
        ) -> Self {
            Self {
                name,
                rva,
                virtual_size,
                raw_pointer,
                raw: vec![fill; raw_size],
            }
        }

        /// Puts the bytes at the RVA and returns the RVA after them.
        fn put(&mut self, rva: u32, bytes: &[u8]) -> u32 {
            let at = (rva - self.rva) as usize;
            self.raw[at..at + bytes.len()].copy_from_slice(bytes);
            rva + u32::try_from(bytes.len()).unwrap()
        }

        /// An instruction made of the opcode bytes, a displacement and the
        /// tail bytes, whose displacement reaches the target from the end of
        /// the instruction. Returns the RVA after it.
        fn rip(&mut self, rva: u32, opcode: &[u8], target: u32, tail: &[u8]) -> u32 {
            let end = rva + u32::try_from(opcode.len() + 4 + tail.len()).unwrap();
            let disp = i32::try_from(i64::from(target) - i64::from(end)).unwrap();
            let mut bytes = opcode.to_vec();
            bytes.extend_from_slice(&disp.to_le_bytes());
            bytes.extend_from_slice(tail);
            self.put(rva, &bytes)
        }
    }

    /// A PE32+ file: the DOS header, the COFF header, the optional header
    /// with the exception directory, the section table and each section's
    /// raw bytes.
    fn pe(machine: u16, magic: u16, exception: (u32, u32), parts: &[Part]) -> Vec<u8> {
        let mut file = vec![0_u8; 0x400];
        file[0..2].copy_from_slice(b"MZ");
        file[0x3C..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
        file[0x80..0x84].copy_from_slice(b"PE\0\0");
        file[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        let count = u16::try_from(parts.len()).unwrap();
        file[0x86..0x88].copy_from_slice(&count.to_le_bytes());
        file[0x88..0x8C].copy_from_slice(&STAMP.to_le_bytes());
        file[0x94..0x96].copy_from_slice(&0xF0_u16.to_le_bytes());
        let optional = 0x98;
        file[optional..optional + 2].copy_from_slice(&magic.to_le_bytes());
        file[optional + 24..optional + 32].copy_from_slice(&IMAGE_BASE.to_le_bytes());
        file[optional + 108..optional + 112].copy_from_slice(&16_u32.to_le_bytes());
        file[optional + 136..optional + 140].copy_from_slice(&exception.0.to_le_bytes());
        file[optional + 140..optional + 144].copy_from_slice(&exception.1.to_le_bytes());
        for (i, part) in parts.iter().enumerate() {
            let at = optional + 0xF0 + i * 40;
            file[at..at + part.name.len()].copy_from_slice(part.name.as_bytes());
            let raw_size = u32::try_from(part.raw.len()).unwrap();
            for (field, value) in [part.virtual_size, part.rva, raw_size, part.raw_pointer]
                .into_iter()
                .enumerate()
            {
                let field = at + 8 + field * 4;
                file[field..field + 4].copy_from_slice(&value.to_le_bytes());
            }
            let raw = part.raw_pointer as usize;
            if file.len() < raw + part.raw.len() {
                file.resize(raw + part.raw.len(), 0);
            }
            file[raw..raw + part.raw.len()].copy_from_slice(&part.raw);
        }
        file
    }

    /// One flag's registration the way the game's dynamic initialisers lay
    /// it out, with the default's address in `[rsp+28h]`, the value's in
    /// `[rsp+20h]` and the source file, help and name in r9, r8 and rdx.
    struct Registration {
        default: Option<u32>,
        value: Option<u32>,
        file: u32,
        help: Option<u32>,
        name: Option<u32>,
        helper: Option<u32>,
        registerer: u32,
    }

    fn register(text: &mut Part, rva: u32, flag: &Registration) {
        let mut at = rva;
        if let Some(default) = flag.default {
            at = text.rip(at, LEA_RAX, default, &[]);
            at = text.put(at, MOV_RSP_28_RAX);
        }
        at = text.rip(at, LEA_R9, flag.file, &[]);
        if let Some(value) = flag.value {
            at = text.rip(at, LEA_RAX, value, &[]);
        }
        if let Some(help) = flag.help {
            at = text.rip(at, LEA_R8, help, &[]);
        }
        if flag.value.is_some() {
            at = text.put(at, MOV_RSP_20_RAX);
        }
        if let Some(name) = flag.name {
            at = text.rip(at, LEA_RDX, name, &[]);
        }
        at = text.rip(at, LEA_RCX, 0x3F00, &[]);
        if let Some(helper) = flag.helper {
            at = text.rip(at, CALL, helper, &[]);
        }
        text.rip(at, CALL, flag.registerer, &[]);
    }

    fn text() -> Part {
        let mut text = Part::new(".text", 0x1000, 0x7F0, 0x400, 0x800, 0xCC);
        // the linker pads the raw data past the virtual size with zeros
        text.put(0x17F0, &[0; 16]);

        // incremental link thunks, outside any function
        text.rip(0x1000, JMP, 0x1100, &[]);
        text.rip(0x1005, JMP, 0x1120, &[]);

        // a function from 0x1040 to 0x1080
        text.rip(0x1040, LEA_RDX, 0x2010, &[]);
        text.rip(0x1047, LEA_R8, 0x2010, &[]);
        text.rip(0x104E, &[0x48, 0x8B, 0x15], 0x2010, &[]); // mov rdx,[rip+x]
        text.rip(0x1055, LEA_RDX, 0x2011, &[]); // into the string, not its start
        text.rip(0x105C, CALL, 0x1000, &[]); // through the thunk
        text.rip(0x1061, CALL, 0x1100, &[]); // straight to the function
        text.rip(0x1066, CALL, 0x1005, &[]); // through the other thunk
        text.rip(0x106B, JMP, 0x1100, &[]); // a tail jump inside a function
        text.put(0x1070, &[0xC3]);

        // a flag name loaded more than 400 bytes before the first registration
        text.rip(0x1088, LEA_RDX, 0x21F0, &[]);

        text.put(0x1100, &[0xC3]); // the function from 0x1100 to 0x1110
        text.put(0x1120, &[0xC3]);
        text.rip(0x1130, CALL, 0x1100, &[]); // a call outside any function

        text.rip(0x1140, &[0x8B, 0x05], 0x3080, &[]); // mov eax,[rip+x]
        text.rip(0x1148, &[0x80, 0x3D], 0x3080, &[0x01]); // cmp byte [rip+x],1
        text.rip(0x1150, &[0xC7, 0x05], 0x3080, &[1, 0, 0, 0]); // mov dword [rip+x],1
        text.rip(0x1160, LEA_R9, 0x2030, &[]);

        for (flag, rva) in registrations().iter().zip((0x1200..).step_by(0x80)) {
            register(&mut text, rva, flag);
        }
        for registerer in [INT_REGISTERER, BOOL_REGISTERER, HELPER, LONELY_REGISTERER] {
            text.put(registerer, &[0xC3]);
        }
        text
    }

    /// The registrations laid out 0x80 bytes apart from RVA 0x1200.
    fn registrations() -> Vec<Registration> {
        let flags = [
            Registration {
                default: Some(0x300C),
                value: Some(0x3008),
                file: SOURCE_POOL,
                help: Some(0x2238),
                name: None,
                helper: None,
                registerer: INT_REGISTERER,
            },
            Registration {
                default: Some(0x3004),
                value: Some(0x3000),
                file: SOURCE_POOL,
                help: Some(0x2210),
                name: Some(0x2180),
                helper: None,
                registerer: INT_REGISTERER,
            },
            Registration {
                default: Some(0x3804),
                value: Some(0x3800),
                file: SOURCE_THREADS,
                help: Some(0x2230),
                name: Some(0x2190),
                helper: None,
                registerer: INT_REGISTERER,
            },
            Registration {
                default: Some(0x3021),
                value: Some(0x3020),
                file: SOURCE_DX12,
                help: Some(0x2240),
                name: Some(0x21B0),
                helper: None,
                registerer: BOOL_REGISTERER,
            },
            Registration {
                default: Some(0x3811),
                value: Some(0x3810),
                file: SOURCE_DX12,
                help: Some(0x2260),
                name: Some(0x21D0),
                helper: Some(HELPER),
                registerer: BOOL_REGISTERER,
            },
            Registration {
                default: Some(0x3022),
                value: None,
                file: SOURCE_DX12,
                help: None,
                name: Some(0x21E0),
                helper: None,
                registerer: BOOL_REGISTERER,
            },
            // a call after a lea r9 of a file that is not a source file
            Registration {
                default: Some(0x3004),
                value: Some(0x3000),
                file: 0x2160,
                help: None,
                name: Some(0x21F0),
                helper: None,
                registerer: INT_REGISTERER,
            },
            // a registerer called only once
            Registration {
                default: Some(0x3004),
                value: Some(0x3000),
                file: 0x2170,
                help: None,
                name: Some(0x2200),
                helper: None,
                registerer: LONELY_REGISTERER,
            },
        ];
        // three calls past the virtual end of .text, which no registerer is
        let past_text = || Registration {
            default: Some(0x3004),
            value: Some(0x3000),
            file: SOURCE_POOL,
            help: None,
            name: Some(0x21F0),
            helper: None,
            registerer: PAST_TEXT,
        };
        flags
            .into_iter()
            .chain([past_text(), past_text(), past_text()])
            .collect()
    }

    fn rdata() -> Part {
        let mut rdata = Part::new(".rdata", 0x2000, 0x400, 0xC00, 0x400, 0);
        for (rva, text) in [
            (0x2000, &b"first string"[..]),
            (0x2010, b"[Tile Pool] sized to %u MB"),
            (0x2030, b"\xABold\xBB [Tile Pool] sized to"),
            (SOURCE_POOL, b"C:\\src\\streaming\\tile_pool.cpp"),
            (SOURCE_THREADS, b"D:/src/streaming/threads.cc"),
            (SOURCE_DX12, b"render/dx12.cpp"),
            (0x2160, b"readme.txt"),
            (0x2170, b"lonely.cpp"),
            (0x2180, b"tile_pool_mb"),
            (0x2190, b"streaming_threads"),
            (0x21B0, b"dx12_deferred_descriptor_commit"),
            (0x21D0, b"no_gi"),
            (0x21E0, b"texture_tier0"),
            (0x21F0, b"decoy_flag"),
            (0x2200, b"lonely_flag"),
            (0x2210, b"Tile pool size\tin MB\nnow"),
            (0x2238, b"Unnamed"),
            (0x2240, b"Commit descriptors late"),
            (0x2260, b"Turns off GI"),
        ] {
            rdata.put(rva, text);
        }
        // a complete object locator: signature, offset, constructor
        // displacement offset, type descriptor, class descriptor and itself
        for (i, value) in [1_u32, 8, 0, 0x3100, 0x23C0, 0x2300]
            .into_iter()
            .enumerate()
        {
            rdata.put(0x2300 + 4 * u32::try_from(i).unwrap(), &value.to_le_bytes());
        }
        rdata.put(0x2320, &(IMAGE_BASE + 0x2300).to_le_bytes());
        rdata.put(0x2328, &(IMAGE_BASE + 0x1120).to_le_bytes());
        // a locator whose type descriptor lies in uninitialised data
        for (i, value) in [1_u32, 0, 0, 0x3800, 0x23C0, 0x2340]
            .into_iter()
            .enumerate()
        {
            rdata.put(0x2340 + 4 * u32::try_from(i).unwrap(), &value.to_le_bytes());
        }
        rdata.put(0x2360, &(IMAGE_BASE + 0x2340).to_le_bytes());
        rdata.put(0x2368, &(IMAGE_BASE + 0x1120).to_le_bytes());
        rdata
    }

    fn data() -> Part {
        let mut data = Part::new(".data", 0x3000, 0x1000, 0x1000, 0x200, 0);
        data.put(0x3000, &512_i32.to_le_bytes());
        data.put(0x3004, &512_i32.to_le_bytes());
        data.put(0x3008, &(-7_i32).to_le_bytes());
        data.put(0x300C, &(-7_i32).to_le_bytes());
        data.put(0x3020, &[1, 1, 0]);
        data.put(0x3030, &0.25_f64.to_le_bytes());
        // a type descriptor: the type_info vtable, a spare pointer, the name
        data.put(0x3100, &(IMAGE_BASE + 0x2400).to_le_bytes());
        data.put(0x3110, b".?AVTexture@@");
        data
    }

    fn pdata() -> Part {
        let mut pdata = Part::new(".pdata", 0x4000, 0x18, 0x1200, 0x200, 0);
        for (i, value) in [0x1100_u32, 0x1110, 0x4100, 0x1040, 0x1080, 0x4100]
            .into_iter()
            .enumerate()
        {
            pdata.put(0x4000 + 4 * u32::try_from(i).unwrap(), &value.to_le_bytes());
        }
        pdata
    }

    fn parts() -> Vec<Part> {
        vec![text(), rdata(), data(), pdata()]
    }

    fn image() -> Vec<u8> {
        pe(0x8664, 0x20B, (0x4000, 24), &parts())
    }

    fn exe() -> Exe {
        Exe::parse(image()).unwrap()
    }

    fn output(run: impl FnOnce(&Exe, &mut dyn Write) -> Result<(), PeError>) -> String {
        let mut out = Vec::new();
        run(&exe(), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn found(rva: u32, text: &str) -> FoundString {
        FoundString {
            rva,
            text: text.to_owned(),
        }
    }

    #[test]
    fn reads_the_headers() {
        let exe = exe();
        assert_eq!(exe.stamp(), STAMP);
        assert_eq!(exe.image_base(), IMAGE_BASE);
        let section = |name: &str, rva, virtual_size, raw_pointer, raw_size| Section {
            name: name.to_owned(),
            rva,
            virtual_size,
            raw_pointer,
            raw_size,
        };
        assert_eq!(
            exe.sections(),
            [
                section(".text", 0x1000, 0x7F0, 0x400, 0x800),
                section(".rdata", 0x2000, 0x400, 0xC00, 0x400),
                section(".data", 0x3000, 0x1000, 0x1000, 0x200),
                section(".pdata", 0x4000, 0x18, 0x1200, 0x200),
            ]
        );
    }

    #[test]
    fn maps_rvas_to_file_offsets() {
        let exe = exe();
        assert_eq!(exe.rva_to_offset(0x0FFF), None);
        assert_eq!(exe.rva_to_offset(0x1000), Some(0x400));
        assert_eq!(exe.rva_to_offset(0x17FF), Some(0xBFF));
        assert_eq!(exe.rva_to_offset(0x2000), Some(0xC00));
        assert_eq!(exe.rva_to_offset(0x31FF), Some(0x11FF));
        // uninitialised data past the raw size
        assert_eq!(exe.rva_to_offset(0x3200), None);
        assert_eq!(exe.rva_to_offset(0x3FFF), None);
        assert_eq!(exe.rva_to_offset(0x4000), Some(0x1200));
        assert_eq!(exe.rva_to_offset(0x5000), None);
    }

    #[test]
    fn reads_bytes_inside_a_section_raw_data() {
        let exe = exe();
        assert_eq!(exe.bytes(0x2010, 4), Some(&b"[Til"[..]));
        assert_eq!(exe.bytes(0x31FE, 2), Some(&[0_u8, 0][..]));
        assert_eq!(exe.bytes(0x31FF, 2), None);
        assert_eq!(exe.bytes(0x3800, 1), None);
        assert_eq!(exe.bytes(0x5000, 1), None);
    }

    #[test]
    fn sorts_the_exception_directory() {
        let exe = exe();
        assert_eq!(
            exe.functions(),
            [
                Range {
                    start: 0x1040,
                    end: 0x1080
                },
                Range {
                    start: 0x1100,
                    end: 0x1110
                },
            ]
        );
    }

    #[test]
    fn finds_the_function_holding_an_rva() {
        let exe = exe();
        let first = Some(Range {
            start: 0x1040,
            end: 0x1080,
        });
        let second = Some(Range {
            start: 0x1100,
            end: 0x1110,
        });
        assert_eq!(exe.function_of(0x1000), None);
        assert_eq!(exe.function_of(0x1040), first);
        assert_eq!(exe.function_of(0x107F), first);
        assert_eq!(exe.function_of(0x1080), None);
        assert_eq!(exe.function_of(0x10FF), None);
        assert_eq!(exe.function_of(0x1100), second);
        assert_eq!(exe.function_of(0x110F), second);
        assert_eq!(exe.function_of(0x1110), None);
    }

    #[test]
    fn refuses_a_file_without_mz() {
        let mut image = image();
        image[0] = b'X';
        assert!(matches!(
            Exe::parse(image),
            Err(PeError::Header(HeaderError::NotMz))
        ));
    }

    #[test]
    fn refuses_a_32_bit_machine() {
        let image = pe(0x14C, 0x20B, (0x4000, 24), &parts());
        assert!(matches!(Exe::parse(image), Err(PeError::NotX64(0x14C))));
    }

    #[test]
    fn refuses_a_pe32_optional_header() {
        let image = pe(0x8664, 0x10B, (0x4000, 24), &parts());
        assert!(matches!(
            Exe::parse(image),
            Err(PeError::NotPe32Plus(0x10B))
        ));
    }

    #[test]
    fn refuses_an_exe_without_text() {
        let mut parts = parts();
        parts[0].name = ".code";
        let image = pe(0x8664, 0x20B, (0x4000, 24), &parts);
        assert!(matches!(Exe::parse(image), Err(PeError::NoText)));
    }

    #[test]
    fn refuses_headers_cut_short() {
        // inside the optional header, the exception directory's entry, the
        // section table and .text's raw data
        for len in [0x96, 0x120, 0x200, 0x800] {
            let mut image = image();
            image.truncate(len);
            assert!(
                matches!(Exe::parse(image), Err(PeError::Truncated)),
                "cut at {len:#x}"
            );
        }
    }

    #[test]
    fn refuses_an_exception_directory_outside_the_file() {
        let image = pe(0x8664, 0x20B, (0x5000, 24), &parts());
        assert!(matches!(
            Exe::parse(image),
            Err(PeError::ExceptionDirectory {
                rva: 0x5000,
                size: 24
            })
        ));
    }

    #[test]
    fn reads_an_exe_without_an_exception_directory() {
        let exe = Exe::parse(pe(0x8664, 0x20B, (0, 0), &parts())).unwrap();
        assert_eq!(exe.functions(), []);
        assert_eq!(exe.function_of(0x1040), None);
    }

    #[test]
    fn finds_every_string_holding_the_needle() {
        let exe = exe();
        assert_eq!(
            exe.strings("[Tile Pool] sized to"),
            [
                found(0x2010, "[Tile Pool] sized to %u MB"),
                found(0x2030, "\u{AB}old\u{BB} [Tile Pool] sized to"),
            ]
        );
    }

    #[test]
    fn finds_a_string_at_the_start_of_a_section() {
        assert_eq!(exe().strings("first"), [found(0x2000, "first string")]);
    }

    #[test]
    fn finds_no_string_in_the_headers_or_for_no_needle() {
        let exe = exe();
        assert_eq!(exe.strings("MZ"), []);
        assert_eq!(exe.strings(""), []);
    }

    #[test]
    fn finds_the_leas_of_a_string_start() {
        let reference = |string_rva, text: &str, site_rva, function| StringRef {
            string_rva,
            text: text.to_owned(),
            site_rva,
            function,
        };
        assert_eq!(
            exe().string_refs("[Tile Pool] sized to"),
            [
                reference(0x2010, "[Tile Pool] sized to %u MB", 0x1040, Some(0x1040)),
                reference(0x2010, "[Tile Pool] sized to %u MB", 0x1047, Some(0x1040)),
                reference(0x2030, "\u{AB}old\u{BB} [Tile Pool] sized to", 0x1160, None),
            ]
        );
    }

    #[test]
    fn finds_displacements_with_each_tail() {
        let reference = |site_rva, tail, before| RipRef {
            site_rva,
            tail,
            before,
        };
        assert_eq!(
            exe().rip_refs(0x3080),
            [
                reference(0x1142, 0, [0xCC, 0x8B, 0x05]),
                reference(0x114A, 1, [0xCC, 0x80, 0x3D]),
                reference(0x1152, 4, [0xCC, 0xC7, 0x05]),
            ]
        );
    }

    #[test]
    fn pads_the_bytes_before_the_start_of_text_with_zeros() {
        let reference = |site_rva, before| RipRef {
            site_rva,
            tail: 0,
            before,
        };
        assert_eq!(
            exe().rip_refs(0x1100),
            [
                reference(0x1001, [0, 0, 0xE9]),
                reference(0x1062, [0xFF, 0xFF, 0xE8]),
                reference(0x106C, [0xFF, 0xFF, 0xE9]),
                reference(0x1131, [0xCC, 0xCC, 0xE8]),
            ]
        );
    }

    #[test]
    fn finds_the_calls_through_thunks_and_straight() {
        assert_eq!(
            exe().callers(0x1100),
            Callers {
                thunks: vec![0x1000],
                calls: vec![
                    Call {
                        site: 0x105C,
                        via_thunk: true,
                        function: Some(0x1040)
                    },
                    Call {
                        site: 0x1061,
                        via_thunk: false,
                        function: Some(0x1040)
                    },
                    Call {
                        site: 0x1130,
                        via_thunk: false,
                        function: None
                    },
                ],
            }
        );
        assert_eq!(
            exe().callers(0x1120),
            Callers {
                thunks: vec![0x1005],
                calls: vec![Call {
                    site: 0x1066,
                    via_thunk: true,
                    function: Some(0x1040)
                }],
            }
        );
    }

    #[test]
    fn names_a_vtable_class_from_its_locator() {
        let exe = exe();
        assert_eq!(
            exe.locator(0x2328),
            Some(Locator {
                rva: 0x2300,
                offset: 8,
                type_descriptor: 0x3100
            })
        );
        assert_eq!(
            exe.rtti_from_vtable(0x2328).as_deref(),
            Some(".?AVTexture@@")
        );
        assert_eq!(
            exe.type_descriptor_name(0x3100).as_deref(),
            Some(".?AVTexture@@")
        );
    }

    #[test]
    fn gives_no_name_where_there_is_no_rtti() {
        let exe = exe();
        assert_eq!(
            exe.locator(0x2368),
            Some(Locator {
                rva: 0x2340,
                offset: 0,
                type_descriptor: 0x3800
            })
        );
        assert_eq!(exe.rtti_from_vtable(0x2368), None);
        // the qword before holds a number below the image base
        assert_eq!(exe.locator(0x2050), None);
        // the qword before holds text, far past the image
        assert_eq!(exe.locator(0x2018), None);
        assert_eq!(exe.locator(0x4), None);
        assert_eq!(exe.type_descriptor_name(u32::MAX), None);
    }

    fn flag(
        file: &str,
        name: Option<&str>,
        kind: FlagKind,
        default: &str,
        help: &str,
        value_rva: Option<u32>,
        default_rva: Option<u32>,
    ) -> Flag {
        Flag {
            file: file.to_owned(),
            name: name.map(str::to_owned),
            kind,
            default: default.to_owned(),
            help: help.to_owned(),
            value_rva,
            default_rva,
        }
    }

    #[test]
    fn reads_the_gflags_table() {
        let pool = r"C:\src\streaming\tile_pool.cpp";
        let dx12 = "render/dx12.cpp";
        assert_eq!(
            exe().gflags(),
            [
                flag(
                    pool,
                    None,
                    FlagKind::Int32,
                    "-7",
                    "Unnamed",
                    Some(0x3008),
                    Some(0x300C)
                ),
                flag(
                    pool,
                    Some("tile_pool_mb"),
                    FlagKind::Int32,
                    "512",
                    "Tile pool size\tin MB\nnow",
                    Some(0x3000),
                    Some(0x3004)
                ),
                flag(
                    "D:/src/streaming/threads.cc",
                    Some("streaming_threads"),
                    FlagKind::Int32,
                    "0(bss)",
                    "",
                    Some(0x3800),
                    Some(0x3804)
                ),
                flag(
                    dx12,
                    Some("dx12_deferred_descriptor_commit"),
                    FlagKind::Bool,
                    "True",
                    "Commit descriptors late",
                    Some(0x3020),
                    Some(0x3021)
                ),
                flag(
                    dx12,
                    Some("no_gi"),
                    FlagKind::Bool,
                    "false(bss)",
                    "Turns off GI",
                    Some(0x3810),
                    Some(0x3811)
                ),
                flag(
                    dx12,
                    Some("texture_tier0"),
                    FlagKind::Bool,
                    "False",
                    "",
                    None,
                    Some(0x3022)
                ),
            ]
        );
    }

    #[test]
    fn prints_a_default_by_its_kind() {
        let exe = exe();
        assert_eq!(exe.default_text(FlagKind::Double, Some(0x3030)), "0.25");
        assert_eq!(exe.default_text(FlagKind::Double, Some(0x3800)), "0(bss)");
        assert_eq!(exe.default_text(FlagKind::Int32, Some(0x3008)), "-7");
        assert_eq!(exe.default_text(FlagKind::Text, Some(0x3000)), "");
        assert_eq!(exe.default_text(FlagKind::Text, Some(0x3800)), "bss");
        assert_eq!(
            exe.default_text(FlagKind::Unknown(0x17C0), Some(0x3000)),
            ""
        );
        assert_eq!(
            exe.default_text(FlagKind::Unknown(0x17C0), Some(0x3800)),
            "bss"
        );
        assert_eq!(exe.default_text(FlagKind::Bool, None), "");
    }

    #[test]
    fn names_each_flag_kind() {
        assert_eq!(FlagKind::Bool.to_string(), "bool");
        assert_eq!(FlagKind::Int32.to_string(), "int32");
        assert_eq!(FlagKind::Double.to_string(), "double");
        assert_eq!(FlagKind::Text.to_string(), "string");
        assert_eq!(FlagKind::Unknown(0x1E_8AB0).to_string(), "ctor_1E8AB0");
    }

    #[test]
    fn takes_cpp_and_cc_files_shorter_than_260_characters() {
        assert!(is_source_file("a.cpp"));
        assert!(is_source_file("a.cc"));
        assert!(!is_source_file("a.c"));
        assert!(!is_source_file("a.cpp.txt"));
        assert!(is_source_file(&format!("{}.cpp", "x".repeat(255))));
        assert!(!is_source_file(&format!("{}.cpp", "x".repeat(256))));
        // the limit counts characters, not bytes
        assert!(is_source_file(&format!("{}.cpp", "\u{E9}".repeat(255))));
        assert!(!is_source_file(&format!("{}.cpp", "\u{E9}".repeat(256))));
    }

    #[test]
    fn takes_ascii_names_of_2_to_119_characters() {
        assert!(!is_flag_name(""));
        assert!(!is_flag_name("a"));
        assert!(is_flag_name("ab"));
        assert!(is_flag_name(&"a".repeat(119)));
        assert!(!is_flag_name(&"a".repeat(120)));
        assert!(!is_flag_name("caf\u{E9}"));
    }

    #[test]
    fn prints_doubles_the_way_python_does() {
        assert_eq!(python_float(0.25), "0.25");
        assert_eq!(python_float(25.0), "25.0");
        assert_eq!(python_float(-0.0), "-0.0");
        assert_eq!(python_float(0.0001), "0.0001");
        assert_eq!(python_float(1e-5), "1e-05");
        assert_eq!(python_float(-2.5e-7), "-2.5e-07");
        assert_eq!(python_float(1.5e20), "1.5e+20");
        assert_eq!(python_float(1e16), "1e+16");
        assert_eq!(python_float(1e300), "1e+300");
        assert_eq!(python_float(1e-300), "1e-300");
        assert_eq!(python_float(f64::NAN), "nan");
        assert_eq!(python_float(f64::INFINITY), "inf");
        assert_eq!(python_float(f64::NEG_INFINITY), "-inf");
    }

    #[test]
    fn prints_the_stamp_and_its_build() {
        assert_eq!(
            output(run_stamp),
            "stamp 0x6b1bdfe2 build 0.10.1+release.112\n"
        );
        let mut image = image();
        image[0x88..0x8C].copy_from_slice(&0x1234_5678_u32.to_le_bytes());
        let mut out = Vec::new();
        run_stamp(&Exe::parse(image).unwrap(), &mut out).unwrap();
        assert_eq!(out, b"stamp 0x12345678 build unknown\n");
    }

    #[test]
    fn prints_strings_and_their_refs() {
        assert_eq!(
            output(|exe, out| run_strings(exe, "[Tile Pool] sized to", out)),
            "string 0x2010: \"[Tile Pool] sized to %u MB\"\n\
             string 0x2030: \"\u{AB}old\u{BB} [Tile Pool] sized to\"\n  \
             ref at 0x1040 in function 0x1040 -> 0x2010\n  \
             ref at 0x1047 in function 0x1040 -> 0x2010\n  \
             ref at 0x1160 outside any function -> 0x2030\n"
        );
    }

    #[test]
    fn prints_the_displacements() {
        assert_eq!(
            output(|exe, out| run_refs(exe, 0x3080, out)),
            "refs to 0x3080\n  \
             0x1142 tail 0 before cc8b05\n  \
             0x114a tail 1 before cc803d\n  \
             0x1152 tail 4 before ccc705\n"
        );
    }

    #[test]
    fn prints_the_callers() {
        assert_eq!(
            output(|exe, out| run_callers(exe, 0x1100, out)),
            "thunk 0x1000 -> 0x1100\n\
             call at 0x105c in function 0x1040 via a thunk\n\
             call at 0x1061 in function 0x1040 direct\n\
             call at 0x1130 outside any function direct\n"
        );
    }

    #[test]
    fn prints_the_rtti_of_a_vtable() {
        assert_eq!(
            output(|exe, out| run_rtti(exe, 0x2328, out)),
            "vtable 0x2328 offset 0x8 td 0x3100 .?AVTexture@@\n"
        );
        assert_eq!(
            output(|exe, out| run_rtti(exe, 0x2368, out)),
            "vtable 0x2368 offset 0x0 td 0x3800 has no name\n"
        );
        assert_eq!(
            output(|exe, out| run_rtti(exe, 0x2050, out)),
            "vtable 0x2050 has no rtti\n"
        );
    }

    const FLAGS_HEADER: &str = "file\tname\ttype\tdefault_in_image\thelp\n";

    #[test]
    fn prints_the_flags_as_a_tsv() {
        assert_eq!(
            output(|exe, out| run_flags(exe, None, out)),
            format!(
                "{FLAGS_HEADER}\
                 tile_pool.cpp\tNone\tint32\t-7\tUnnamed\n\
                 tile_pool.cpp\ttile_pool_mb\tint32\t512\tTile pool size in MB now\n\
                 threads.cc\tstreaming_threads\tint32\t0(bss)\t\n\
                 dx12.cpp\tdx12_deferred_descriptor_commit\tbool\tTrue\tCommit descriptors late\n\
                 dx12.cpp\tno_gi\tbool\tfalse(bss)\tTurns off GI\n\
                 dx12.cpp\ttexture_tier0\tbool\tFalse\t\n"
            )
        );
    }

    #[test]
    fn prints_only_the_flags_whose_name_holds_the_filter() {
        assert_eq!(
            output(|exe, out| run_flags(exe, Some("tile"), out)),
            format!(
                "{FLAGS_HEADER}tile_pool.cpp\ttile_pool_mb\tint32\t512\tTile pool size in MB now\n"
            )
        );
        assert_eq!(
            output(|exe, out| run_flags(exe, Some("zzz"), out)),
            FLAGS_HEADER
        );
    }

    #[test]
    fn a_flag_prints_where_it_keeps_its_value_and_default_then_their_refs() {
        let refs = output(|exe, out| {
            run_refs(exe, 0x3000, out)?;
            run_refs(exe, 0x3004, out)
        });
        assert_eq!(
            output(|exe, out| run_flag(exe, "tile_pool_mb", out)),
            format!(
                "flag tile_pool_mb int32 default 512 value at 0x3000 default at 0x3004\n{refs}"
            )
        );
        assert_eq!(
            output(|exe, out| run_flag(exe, "nope", out)),
            "no flag named nope\n"
        );
    }

    #[test]
    fn prints_bytes_as_hex_16_to_a_line() {
        assert_eq!(
            output(|exe, out| run_bytes(exe, 0x1040, 20, out)),
            "0x1040: 48 8d 15 c9 0f 00 00 4c 8d 05 c2 0f 00 00 48 8b\n\
             0x1050: 15 bb 0f 00\n"
        );
    }

    #[test]
    fn refuses_bytes_the_file_does_not_hold() {
        let mut out = Vec::new();
        assert!(matches!(
            run_bytes(&exe(), 0x3800, 4, &mut out),
            Err(PeError::Unmapped {
                rva: 0x3800,
                len: 4
            })
        ));
    }

    /// Checks the answers known for the 0.10.1 exe. Reads it from the
    /// `ACEVO_GAME_DIR` folder, so it runs only when asked for.
    #[test]
    #[ignore = "reads the game's exe from ACEVO_GAME_DIR, best run with --release"]
    fn answers_what_is_known_of_the_0_10_1_exe() {
        let dir = std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
        let path = std::path::Path::new(&dir).join("AssettoCorsaEVO.exe");
        let exe = Exe::parse(std::fs::read(path).unwrap()).unwrap();
        assert_eq!(exe.stamp(), 0x6B1B_DFE2);
        assert!(
            exe.string_refs("[Tile Pool] sized to")
                .iter()
                .any(|r| r.function == Some(0x1E9_2A30))
        );
        let callers = exe.callers(0x1E8_44B0);
        assert_eq!(callers.thunks, [0x13_3478]);
        assert!(
            callers
                .calls
                .iter()
                .any(|c| c.site == 0x1ED_5E86 && c.function == Some(0x1ED_5E50))
        );
        assert_eq!(
            exe.rtti_from_vtable(0x34B_EE78).as_deref(),
            Some(".?AV?$_Associated_state@H@std@@")
        );
        let flags = exe.gflags();
        let named = |name: &str| {
            flags
                .iter()
                .find(|f| f.name.as_deref() == Some(name))
                .unwrap()
        };
        let commit = named("dx12_deferred_descriptor_commit");
        assert_eq!(commit.value_rva, Some(0x672_CE34));
        assert_eq!(commit.default_rva, Some(0x672_CE35));
        assert_eq!(named("tile_pool_mb").kind, FlagKind::Int32);
    }
}

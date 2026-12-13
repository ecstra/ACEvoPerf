//! How a recorded exception becomes a log line: the C++ type read from the
//! throw information MSVC passes, and the frames as module and RVA.

/// The code MSVC raises a C++ `throw` with.
pub const CPP_EXCEPTION: u32 = 0xE06D_7363;

/// The longest decorated type name read, in bytes.
const LONGEST_NAME: usize = 512;

/// Where a type descriptor's decorated name starts, past its vtable and
/// spare pointers.
const NAME_OFFSET: usize = 16;

/// The type of a thrown C++ object, read from the throw information MSVC
/// passes at `throw_info`, whose offsets count from the module at `base`.
/// `read` copies the game's memory and answers false where it cannot.
pub fn cpp_type_name<R>(throw_info: usize, base: usize, read: &R) -> Option<String>
where
    R: Fn(usize, &mut [u8]) -> bool,
{
    let types = offset(base, read_i32(throw_info.checked_add(12)?, read)?)?;
    if read_i32(types, read)? < 1 {
        return None;
    }
    let first = offset(base, read_i32(types.checked_add(4)?, read)?)?;
    let descriptor = offset(base, read_i32(first.checked_add(4)?, read)?)?;
    let decorated = read_name(descriptor.checked_add(NAME_OFFSET)?, read)?;
    Some(demangle(&decorated))
}

fn read_i32<R>(address: usize, read: &R) -> Option<i32>
where
    R: Fn(usize, &mut [u8]) -> bool,
{
    let mut bytes = [0; 4];
    read(address, &mut bytes).then(|| i32::from_le_bytes(bytes))
}

fn offset(base: usize, rva: i32) -> Option<usize> {
    base.checked_add(usize::try_from(rva).ok()?)
}

/// A NUL ended name, read a byte at a time so a name that ends close to
/// the end of readable memory still reads.
fn read_name<R>(address: usize, read: &R) -> Option<String>
where
    R: Fn(usize, &mut [u8]) -> bool,
{
    let mut name = Vec::new();
    while name.len() < LONGEST_NAME {
        let mut byte = [0];
        if !read(address.checked_add(name.len())?, &mut byte) {
            return None;
        }
        match byte {
            [0] => return String::from_utf8(name).ok(),
            [value] => name.push(value),
        }
    }
    None
}

/// A decorated class or struct name as it reads in code, such as
/// `.?AVbad_alloc@std@@` as `std::bad_alloc`. A template or any other name
/// this reader cannot undecorate is kept as it is.
pub fn demangle(decorated: &str) -> String {
    let Some(parts) = decorated
        .strip_prefix(".?AV")
        .or_else(|| decorated.strip_prefix(".?AU"))
        .and_then(|rest| rest.strip_suffix("@@"))
    else {
        return decorated.to_owned();
    };
    if parts.is_empty() || parts.contains(['?', '$']) {
        return decorated.to_owned();
    }
    parts.rsplit('@').collect::<Vec<_>>().join("::")
}

/// One frame as its module and RVA, or as its address outside any module.
pub fn frame_text(module: Option<(&str, usize)>, address: usize) -> String {
    match module {
        Some((name, base)) => format!("{name}+{:#X}", address.wrapping_sub(base)),
        None => format!("{address:#X}"),
    }
}

/// The log line for one exception.
pub fn exception_line(
    code: u32,
    cpp_type: Option<&str>,
    thread: &str,
    frames: &[String],
) -> String {
    let mut line = match (code == CPP_EXCEPTION, cpp_type) {
        (true, Some(name)) => format!("exception {name} ({code:#010X}) on {thread}"),
        (true, None) => format!("exception of an unknown C++ type ({code:#010X}) on {thread}"),
        (false, _) => format!("exception {code:#010X} on {thread}"),
    };
    if !frames.is_empty() {
        line.push_str(", from ");
        line.push_str(&frames.join(" <- "));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: usize = 0x1_0000;

    /// Memory as a list of (address, bytes) pieces, read the way the game's
    /// own memory is read, failing where no piece covers the range.
    fn reader(pieces: Vec<(usize, Vec<u8>)>) -> impl Fn(usize, &mut [u8]) -> bool {
        move |address, buffer| {
            pieces.iter().any(|(start, bytes)| {
                let Some(offset) = address.checked_sub(*start) else {
                    return false;
                };
                match bytes.get(offset..offset + buffer.len()) {
                    Some(found) => {
                        buffer.copy_from_slice(found);
                        true
                    }
                    None => false,
                }
            })
        }
    }

    fn le(values: &[i32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    /// Throw information at BASE + 0x100 whose one catchable type names
    /// `decorated`.
    fn thrown(decorated: &str) -> Vec<(usize, Vec<u8>)> {
        let mut name = vec![0_u8; 16];
        name.extend_from_slice(decorated.as_bytes());
        name.push(0);
        vec![
            (BASE + 0x100, le(&[0, 0, 0, 0x200])),
            (BASE + 0x200, le(&[1, 0x300])),
            (BASE + 0x300, le(&[0, 0x400, 0, -1, 0, 8, 0])),
            (BASE + 0x400, name),
        ]
    }

    #[test]
    fn the_type_of_a_thrown_object_is_read_from_its_throw_information() {
        let read = reader(thrown(".?AVbad_alloc@std@@"));
        assert_eq!(
            cpp_type_name(BASE + 0x100, BASE, &read).as_deref(),
            Some("std::bad_alloc")
        );
    }

    #[test]
    fn unreadable_throw_information_gives_no_type() {
        let read = reader(Vec::new());
        assert_eq!(cpp_type_name(BASE + 0x100, BASE, &read), None);
    }

    #[test]
    fn throw_information_without_a_catchable_type_gives_no_type() {
        let mut memory = thrown(".?AVbad_alloc@std@@");
        if let Some(array) = memory.get_mut(1) {
            array.1 = le(&[0, 0x300]);
        }
        let read = reader(memory);
        assert_eq!(cpp_type_name(BASE + 0x100, BASE, &read), None);
    }

    #[test]
    fn a_name_with_no_end_in_its_first_512_bytes_gives_no_type() {
        let mut memory = thrown("");
        if let Some(name) = memory.get_mut(3) {
            name.1 = vec![0_u8; 16];
            name.1.extend(std::iter::repeat_n(b'A', 512));
            name.1.push(0);
        }
        let read = reader(memory);
        assert_eq!(cpp_type_name(BASE + 0x100, BASE, &read), None);
    }

    #[test]
    fn decorated_class_names_read_as_written_in_code() {
        assert_eq!(demangle(".?AVbad_alloc@std@@"), "std::bad_alloc");
        assert_eq!(demangle(".?AVlength_error@std@@"), "std::length_error");
        assert_eq!(demangle(".?AUFrame@@"), "Frame");
        assert_eq!(
            demangle(".?AVjob_error@tasks@engine@@"),
            "engine::tasks::job_error"
        );
    }

    #[test]
    fn a_name_this_reader_cannot_undecorate_stays_as_it_is() {
        let template = ".?AV?$basic_string@DU?$char_traits@D@std@@@std@@";
        assert_eq!(demangle(template), template);
    }

    #[test]
    fn a_frame_in_a_module_reads_as_the_module_and_rva() {
        assert_eq!(
            frame_text(
                Some(("AssettoCorsaEVO.exe", 0x7FF7_DD78_0000)),
                0x7FF7_E01F_6F7A
            ),
            "AssettoCorsaEVO.exe+0x2A76F7A"
        );
    }

    #[test]
    fn a_frame_outside_any_module_reads_as_its_address() {
        assert_eq!(frame_text(None, 0x1234), "0x1234");
    }

    #[test]
    fn a_cpp_exception_line_names_its_type_thread_and_frames() {
        let frames = [
            "VCRUNTIME140.dll+0x1A2B".to_owned(),
            "AssettoCorsaEVO.exe+0x2A76A21".to_owned(),
        ];
        assert_eq!(
            exception_line(
                0xE06D_7363,
                Some("std::bad_alloc"),
                "Resource Manager Worker 1",
                &frames
            ),
            "exception std::bad_alloc (0xE06D7363) on Resource Manager Worker 1, from VCRUNTIME140.dll+0x1A2B <- AssettoCorsaEVO.exe+0x2A76A21"
        );
    }

    #[test]
    fn a_cpp_exception_of_unknown_type_says_so() {
        assert_eq!(
            exception_line(0xE06D_7363, None, "GameThread", &[]),
            "exception of an unknown C++ type (0xE06D7363) on GameThread"
        );
    }

    #[test]
    fn another_exception_line_names_its_code() {
        let frames = ["AssettoCorsaEVO.exe+0x123".to_owned()];
        assert_eq!(
            exception_line(0xC000_0005, None, "GameThread", &frames),
            "exception 0xC0000005 on GameThread, from AssettoCorsaEVO.exe+0x123"
        );
    }
}

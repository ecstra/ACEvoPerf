//! Finds where a loaded 64 bit image keeps the address of a function it
//! imports by name, its import address table slot, from the image's own
//! tables, so a hook on that import needs no offset. The image is read
//! through a function, so a wrong guess fails a read instead of faulting.

/// The most import descriptors and imported names one image is read for,
/// far more than any exe has, so a broken table ends the walk.
const MOST_ENTRIES: u32 = 65_536;

/// The longest DLL or function name read.
const LONGEST_NAME: usize = 256;

/// Reads `len` bytes at `rva` of the image, none where they cannot be read.
pub type Read<'a> = &'a dyn Fn(u32, usize) -> Option<Vec<u8>>;

/// The RVA of the slot that holds the address of `function` from `dll`,
/// where the image imports it by name. The DLL's name matches in any case.
pub fn import_slot(read: Read<'_>, dll: &str, function: &str) -> Option<u32> {
    if read(0, 2)? != b"MZ" {
        return None;
    }
    let nt = u32_at(read, 0x3C)?;
    if read(nt, 4)? != b"PE\0\0" {
        return None;
    }
    let optional = nt.checked_add(24)?;
    if u16_at(read, optional)? != PE32_PLUS {
        return None;
    }
    let imports = u32_at(read, optional.checked_add(IMPORT_DIRECTORY)?)?;
    for index in 0..MOST_ENTRIES {
        let descriptor = imports.checked_add(index.checked_mul(DESCRIPTOR)?)?;
        let name = u32_at(read, descriptor.checked_add(12)?)?;
        // The list ends with a descriptor of zeros, and every real one names its DLL.
        if name == 0 {
            return None;
        }
        if text_at(read, name)?.eq_ignore_ascii_case(dll) {
            let names = u32_at(read, descriptor)?;
            let slots = u32_at(read, descriptor.checked_add(16)?)?;
            return find_function(read, names, slots, function);
        }
    }
    None
}

/// The optional header's magic for a 64 bit image.
const PE32_PLUS: u16 = 0x20B;

/// Where the import directory sits in a PE32+ optional header, past its
/// 112 bytes of fields and the export directory's 8.
const IMPORT_DIRECTORY: u32 = 112 + 8;

/// The size of one import descriptor.
const DESCRIPTOR: u32 = 20;

/// The size of one name table entry and one slot.
const ENTRY: u32 = 8;

/// The bit that marks an import by ordinal, which has no name to match.
const BY_ORDINAL: u64 = 1 << 63;

/// The slot of `function` in a DLL's name table at `names` and its slots at
/// `slots`, which run side by side.
fn find_function(read: Read<'_>, names: u32, slots: u32, function: &str) -> Option<u32> {
    for index in 0..MOST_ENTRIES {
        let offset = index.checked_mul(ENTRY)?;
        let entry = u64_at(read, names.checked_add(offset)?)?;
        if entry == 0 {
            return None;
        }
        if entry & BY_ORDINAL != 0 {
            continue;
        }
        // A name entry points at a two byte hint, then the name.
        let by_name = u32::try_from(entry).ok()?;
        if text_at(read, by_name.checked_add(2)?)? == function {
            return slots.checked_add(offset);
        }
    }
    None
}

/// The NUL ended text at `rva`, read a little at a time so a name near the
/// end of the image reads without asking for bytes past it.
fn text_at(read: Read<'_>, rva: u32) -> Option<String> {
    const CHUNK: usize = 16;
    let mut text = Vec::new();
    for chunk in 0..LONGEST_NAME / CHUNK {
        let at = rva.checked_add(u32::try_from(chunk * CHUNK).ok()?)?;
        let bytes = read(at, CHUNK)?;
        match bytes.iter().position(|&byte| byte == 0) {
            Some(end) => {
                text.extend_from_slice(bytes.get(..end)?);
                return String::from_utf8(text).ok();
            }
            None => text.extend_from_slice(&bytes),
        }
    }
    None
}

fn u16_at(read: Read<'_>, rva: u32) -> Option<u16> {
    Some(u16::from_le_bytes(read(rva, 2)?.try_into().ok()?))
}

fn u32_at(read: Read<'_>, rva: u32) -> Option<u32> {
    Some(u32::from_le_bytes(read(rva, 4)?.try_into().ok()?))
}

fn u64_at(read: Read<'_>, rva: u32) -> Option<u64> {
    Some(u64::from_le_bytes(read(rva, 8)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small PE32+ image laid out as a linker lays one out: the DOS header,
    /// the NT headers with the import directory, two descriptors, their
    /// name tables, their slots and their names.
    struct Builder {
        bytes: Vec<u8>,
    }

    impl Builder {
        fn put(&mut self, at: usize, value: &[u8]) {
            if self.bytes.len() < at + value.len() {
                self.bytes.resize(at + value.len(), 0);
            }
            self.bytes[at..at + value.len()].copy_from_slice(value);
        }

        fn u16(&mut self, at: usize, value: u16) {
            self.put(at, &value.to_le_bytes());
        }

        fn u32(&mut self, at: usize, value: u32) {
            self.put(at, &value.to_le_bytes());
        }

        fn u64(&mut self, at: usize, value: u64) {
            self.put(at, &value.to_le_bytes());
        }

        fn text(&mut self, at: usize, value: &str) {
            self.put(at, value.as_bytes());
            self.put(at + value.len(), &[0]);
        }
    }

    const NT: usize = 0x80;
    const IMPORTS: u32 = 0x1000;

    /// An image importing `TerminateProcess` and `Sleep` from `KERNEL32.dll`
    /// and `exit` and an ordinal from the CRT.
    fn image() -> Vec<u8> {
        let mut image = Builder { bytes: Vec::new() };
        image.put(0, b"MZ");
        image.u32(0x3C, u32::try_from(NT).unwrap());
        image.put(NT, b"PE\0\0");
        image.u16(NT + 24, 0x20B);
        // the import directory, the second data directory
        image.u32(NT + 24 + 112 + 8, IMPORTS);
        image.u32(NT + 24 + 112 + 12, 3 * 20);

        // KERNEL32.dll: names at 0x2000, slots at 0x3000
        let kernel = IMPORTS as usize;
        image.u32(kernel, 0x2000);
        image.u32(kernel + 12, 0x4000);
        image.u32(kernel + 16, 0x3000);
        image.u64(0x2000, 0x5000);
        image.u64(0x2008, 0x5020);
        image.u64(0x2010, 0);
        image.text(0x4000, "KERNEL32.dll");
        image.text(0x5002, "Sleep");
        image.text(0x5022, "TerminateProcess");

        // the CRT: names at 0x2100, slots at 0x3100
        let crt = kernel + 20;
        image.u32(crt, 0x2100);
        image.u32(crt + 12, 0x4100);
        image.u32(crt + 16, 0x3100);
        image.u64(0x2100, 0x8000_0000_0000_0007);
        image.u64(0x2108, 0x5040);
        image.u64(0x2110, 0);
        image.text(0x4100, "api-ms-win-crt-runtime-l1-1-0.dll");
        image.text(0x5042, "exit");

        // the zero descriptor that ends the list, already zero
        image.put(0x6000, &[0]);
        image.bytes
    }

    fn slot(image: &[u8], dll: &str, function: &str) -> Option<u32> {
        let read = |rva: u32, len: usize| {
            let at = rva as usize;
            image.get(at..at + len).map(<[u8]>::to_vec)
        };
        import_slot(&read, dll, function)
    }

    #[test]
    fn an_import_by_name_is_found_at_its_slot() {
        let image = image();
        assert_eq!(slot(&image, "KERNEL32.dll", "Sleep"), Some(0x3000));
        assert_eq!(
            slot(&image, "KERNEL32.dll", "TerminateProcess"),
            Some(0x3008)
        );
        assert_eq!(
            slot(&image, "api-ms-win-crt-runtime-l1-1-0.dll", "exit"),
            Some(0x3108)
        );
    }

    #[test]
    fn the_dll_matches_in_any_case_and_the_function_only_exactly() {
        let image = image();
        assert_eq!(slot(&image, "kernel32.DLL", "Sleep"), Some(0x3000));
        assert_eq!(slot(&image, "KERNEL32.dll", "sleep"), None);
        assert_eq!(slot(&image, "KERNEL32.dll", "Slee"), None);
    }

    #[test]
    fn an_import_the_image_lacks_is_not_found() {
        let image = image();
        assert_eq!(slot(&image, "KERNEL32.dll", "ExitProcess"), None);
        assert_eq!(slot(&image, "user32.dll", "Sleep"), None);
        assert_eq!(
            slot(&image, "api-ms-win-crt-runtime-l1-1-0.dll", "Sleep"),
            None
        );
    }

    #[test]
    fn an_image_that_is_not_a_64_bit_pe_has_no_slots() {
        let mut not_mz = image();
        not_mz[0] = b'X';
        assert_eq!(slot(&not_mz, "KERNEL32.dll", "Sleep"), None);
        let mut not_pe = image();
        not_pe[NT] = b'X';
        assert_eq!(slot(&not_pe, "KERNEL32.dll", "Sleep"), None);
        let mut pe32 = image();
        pe32[NT + 24] = 0x0B;
        pe32[NT + 25] = 0x01;
        assert_eq!(slot(&pe32, "KERNEL32.dll", "Sleep"), None);
    }

    #[test]
    fn a_name_longer_than_any_real_one_is_not_read() {
        let long = format!("{}.dll", "k".repeat(300));
        let mut image = Builder { bytes: image() };
        image.text(0x7000, &long);
        // room past the name, so only the length limit stops the read
        image.put(0x7400, &[0]);
        image.u32(IMPORTS as usize + 12, 0x7000);
        assert_eq!(slot(&image.bytes, &long, "Sleep"), None);
    }

    #[test]
    fn a_table_cut_short_ends_the_walk_without_a_slot() {
        let image = image();
        let cut = &image[..0x5030];
        assert_eq!(slot(cut, "KERNEL32.dll", "Sleep"), Some(0x3000));
        assert_eq!(slot(cut, "KERNEL32.dll", "TerminateProcess"), None);
        assert_eq!(slot(&image[..0x2000], "KERNEL32.dll", "Sleep"), None);
    }
}

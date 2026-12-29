//! The game's function that frees a buffer of the card.

/// Every texture and buffer the card is done with goes through it, three
/// frames after the game let go of it. One part of the mod changes the calls
/// that lead here and another the function's start, so both know it by the
/// same bytes.
pub struct BufferFreeing {
    /// The function as it starts, with the object into `rcx`.
    pub function: usize,
    pub bytes: [u8; 28],
    /// How long its first instruction is.
    pub first: usize,
    /// Further in, how many bytes of the card's the object took,
    /// `mov rdi,[rbx+..]`.
    pub size: usize,
    pub size_bytes: [u8; 4],
}

/// Of the 0.10.2 exe.
pub(super) const BUILD_0_10_2: BufferFreeing = BufferFreeing {
    function: 0x206_D000,
    bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
        0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
        0x57, // push rdi
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0x48, 0x8B, 0xD9, // mov rbx,rcx
        0x33, 0xF6, // xor esi,esi
        0x48, 0x39, 0x71, 0x10, // cmp [rcx+10h],rsi
        0x74, 0x7B, // je
        0x48, 0x8B, // the start of the next
    ],
    first: 5,
    size: 0x206_D025,
    size_bytes: [0x48, 0x8B, 0x7B, 0x28],
};

#[cfg(test)]
mod tests {
    use crate::game::{BUILDS, layout};

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        let known: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.buffer_freeing.as_ref())
            .collect();
        assert_eq!(known.len(), 1);
        for freeing in known {
            assert_eq!(usize::from(freeing.bytes[23]), layout::BUFFER_RESOURCE);
            assert_eq!(usize::from(freeing.size_bytes[3]), layout::CARD_MEMORY_SIZE);
            // a jump takes the place of the first instruction whole
            assert_eq!(freeing.first, 5);
            assert!(freeing.size >= freeing.function + freeing.bytes.len());
        }
    }

    #[test]
    fn both_who_change_the_way_there_find_it() {
        for build in BUILDS {
            let both = build.old_memory.is_some() || build.model_pieces.is_some();
            assert_eq!(build.buffer_freeing.is_some(), both, "{}", build.name);
        }
    }
}

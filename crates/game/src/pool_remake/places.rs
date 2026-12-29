//! How the game makes its texture pool anew, at a sizing that comes to
//! another size. Every texture has let go of its tiles by then and the card
//! is done with them all, and right after it each is loaded again.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The call that makes the new pool, with the streaming object in `rcx`
    /// and the size in MB in `rdx`. It makes the new memory first and frees
    /// the old after, so for that moment the card holds both.
    pub make: CallSpot,
    /// Where it takes the old memory's object from `STREAMING_TILES_HEAP` to
    /// free it, with the new one's put there.
    pub old: usize,
    pub old_bytes: [u8; 14],
    /// Where the memory in that object is let go of, at `HEAP_MEMORY`.
    pub memory: usize,
    pub memory_bytes: [u8; 10],
}

/// In the streaming object, the pointer to the object that holds the texture
/// pool's memory, and in that the pointer to the memory, an `ID3D12Heap`.
/// Read on 0.10.2.
pub const STREAMING_TILES_HEAP: usize = 0xD3B8;
pub const HEAP_MEMORY: usize = 0x08;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    make: CallSpot {
        run: 0x1EB_0879,
        bytes: &[
            0x48, 0x8B, 0x55, 0x50, // mov rdx,[rbp+50h], the size
            0x49, 0x8B, 0xCC, // mov rcx,r12, the streaming object
            0xE8, 0xA6, 0x3E, 0x17, 0xFE, // call
        ],
        call_at: 7,
        thunk: 0x2_472B,
    },
    old: 0x1EB_0389,
    old_bytes: [
        0x48, 0x8B, 0x9F, 0xB8, 0xD3, 0x00, 0x00, // mov rbx,[rdi+0D3B8h], the old one
        0x48, 0x89, 0x87, 0xB8, 0xD3, 0x00, 0x00, // mov [rdi+0D3B8h],rax, the new one
    ],
    memory: 0x206_D187,
    memory_bytes: [
        0x48, 0x8B, 0x4B, 0x08, // mov rcx,[rbx+8]
        0x48, 0x8B, 0x01, // mov rax,[rcx]
        0xFF, 0x50, 0x10, // call [rax+10h], its Release
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_name_what_the_mod_uses() {
        for remake in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(remake.make.goes_to(), Some(remake.make.thunk));
            let old = &remake.old_bytes;
            assert_eq!(displacement(old, 3), Some(STREAMING_TILES_HEAP));
            assert_eq!(displacement(old, 10), Some(STREAMING_TILES_HEAP));
            let memory = &remake.memory_bytes;
            assert_eq!(usize::from(memory[3]), HEAP_MEMORY);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

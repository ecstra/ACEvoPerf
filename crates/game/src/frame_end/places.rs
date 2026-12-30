//! Where the game ends a frame. Every list of the frame is on its way to the
//! card by then, the picture is finished, and Windows gets it next.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The last call before the picture is handed on, with the renderer into
    /// `rcx`, then `vmovaps xmm2,xmm6`, `mov edx,ebx` and
    /// `mov rcx,[rsi+..]`, the swap chain's holder out of the renderer.
    pub done: CallSpot,
    /// Taking the queue's holder out of the renderer, `mov rcx,[rsi+..]`.
    pub queue: usize,
    pub queue_bytes: [u8; 7],
    /// Taking the queue out of its holder, the second of its two pointers and
    /// the first where that is null, `mov rcx,[rcx+..]`, `test rcx,rcx`,
    /// `jne`, `mov rcx,[rbx]`.
    pub queue_of: usize,
    pub queue_of_bytes: [u8; 12],
    /// Taking the swap chain out of its holder the same way and asking it for
    /// its current picture's number, `mov rcx,[rcx+..]`, `test rcx,rcx`,
    /// `jne`, `mov rcx,[rax+..]`, `mov rax,[rcx]`, `jmp [rax+..]`.
    pub chain_of: usize,
    pub chain_of_bytes: [u8; 23],
    /// Asking whether DLSS makes frames of its own, with the renderer in
    /// `rcx`, `movzx eax,[rcx+..]`, `ret`.
    pub dlss_makes: usize,
    pub dlss_makes_bytes: [u8; 8],
    /// Asking whether FSR does, `lea rcx,[rsi+..]`, `cmp [rcx+..],al`.
    pub fsr_makes: usize,
    pub fsr_makes_bytes: [u8; 10],
}

/// In the renderer, the holders of the queue it draws on and of the swap
/// chain. A holder has two pointers, and the second is the one to use where
/// it is not null.
pub const RENDERER_QUEUE: usize = 0x150;
pub const RENDERER_CHAIN: usize = 0x1B8;
pub const CHAIN_HOLDER: [usize; 2] = [0x20, 0x28];

/// In the renderer, the pointer to the streaming object, as the start and the
/// end of a frame take it.
pub const FRAMES_STREAMING: usize = 0x160;

/// In the renderer, a byte that is not nought while DLSS makes frames of its
/// own between the game's, and one while FSR does.
pub const MAKES_FRAMES: [usize; 2] = [0x9E, 0xB8 + 0x76];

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
    done: CallSpot {
        run: 0x1F1_CDB8,
        bytes: &[
            0x48, 0x8B, 0xCE, // mov rcx,rsi, the renderer
            0xE8, 0x79, 0x37, 0x17, 0xFE, // call
            0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
            0x8B, 0xD3, // mov edx,ebx
            0x48, 0x8B, 0x8E, 0xB8, 0x01, 0x00, 0x00, // mov rcx,[rsi+1B8h]
        ],
        call_at: 3,
        thunk: 0x9_0539,
    },
    queue: 0x1F1_CDF6,
    queue_bytes: [0x48, 0x8B, 0x8E, 0x50, 0x01, 0x00, 0x00],
    queue_of: 0x208_90AE,
    queue_of_bytes: [
        0x48, 0x8B, 0x49, 0x08, 0x48, 0x85, 0xC9, 0x75, 0x03, 0x48, 0x8B, 0x0B,
    ],
    chain_of: 0x207_F663,
    chain_of_bytes: [
        0x48, 0x8B, 0x49, 0x28, 0x48, 0x85, 0xC9, 0x75, 0x04, 0x48, 0x8B, 0x48, 0x20, 0x48, 0x8B,
        0x01, 0x48, 0xFF, 0xA0, 0x20, 0x01, 0x00, 0x00,
    ],
    dlss_makes: 0x1F0_3530,
    dlss_makes_bytes: [0x0F, 0xB6, 0x81, 0x9E, 0x00, 0x00, 0x00, 0xC3],
    fsr_makes: 0x1F1_CD9B,
    fsr_makes_bytes: [0x48, 0x8D, 0x8E, 0xB8, 0x00, 0x00, 0x00, 0x38, 0x41, 0x76],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;
    use engine::sys::dxgi::CURRENT_PICTURE_SLOT;

    use super::*;
    use crate::layout::QUEUE_HOLDER;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for end in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(end.done.goes_to(), Some(end.done.thunk));
            assert_eq!(displacement(end.done.bytes, 17), Some(RENDERER_CHAIN));
            assert_eq!(displacement(&end.queue_bytes, 3), Some(RENDERER_QUEUE));
            let queue = &end.queue_of_bytes;
            // `mov rcx,[rbx]` names no distance, so the first pointer starts the holder
            assert_eq!(queue[9..], [0x48, 0x8B, 0x0B]);
            assert_eq!(QUEUE_HOLDER, [0, usize::from(queue[3])]);
            let chain = &end.chain_of_bytes;
            let holder = [usize::from(chain[12]), usize::from(chain[3])];
            assert_eq!(CHAIN_HOLDER, holder);
            assert_eq!(displacement(chain, 19), Some(CURRENT_PICTURE_SLOT * 8));
        }
    }

    #[test]
    fn the_bytes_name_the_marks_of_frames_a_card_makes() {
        for end in Version::ALL.into_iter().filter_map(Places::of) {
            let fsr = displacement(&end.fsr_makes_bytes, 3)
                .map(|object| object + usize::from(end.fsr_makes_bytes[9]));
            let dlss = displacement(&end.dlss_makes_bytes, 3);
            assert_eq!([dlss, fsr], MAKES_FRAMES.map(Some));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

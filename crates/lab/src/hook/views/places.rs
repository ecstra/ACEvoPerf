//! The game's own switches for more than one view. The game can draw the
//! views of a headset or of three screens into a normal window. Its command
//! line does not pass the switches on, and the window takes them over before
//! the game first calls the mod. So a test build sets them in the window, as
//! a renderer is about to be made from it.

use base::game_build::Version;

pub struct Places {
    /// Where the window takes the three over, each `movzx eax,byte ptr
    /// [rip+..]` and `mov [rsi+..],al`.
    pub run: usize,
    pub bytes: &'static [u8],
    /// In the building of a renderer, `mov [rcx],rdx` and `mov rax,[rdx]`, the
    /// holder of the renderer and the app, which starts with the pointer to
    /// the window. Then the place of the renderer in its holder,
    /// `lea rdi,[rbx+..]`.
    pub window: usize,
    pub window_bytes: [u8; 6],
    pub holder: usize,
    pub holder_bytes: [u8; 4],
    /// Where the renderer works out its mode, whether the app wants one view
    /// alone, `cmp byte ptr [rax+..],0`, and the mode for the frame and in
    /// itself, `mov [r15+..],ebx` twice.
    pub alone: usize,
    pub alone_bytes: [u8; 7],
    pub mode: usize,
    pub mode_bytes: [u8; 14],
}

/// In the window, whether it draws for a headset, for three screens and for a
/// headset with four views, a byte each.
pub const WINDOW_VIEWS: [usize; 3] = [0x288, 0x289, 0x28A];

/// In the app, whether it wants one view whatever the window says, a byte. In
/// what holds the renderer, the pointer to it, and in there which views it
/// was made for, an `i32`, 0 for one, then 1 to 3 as above.
pub const APP_ONE_VIEW: usize = 0x750;
pub const HOLDER_RENDERER: usize = 0x68;
pub const RENDERER_VIEW_MODE: usize = 0x1D_6100;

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
    run: 0x1F1_52C7,
    bytes: &[
        0x0F, 0xB6, 0x05, 0xF2, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
        0x88, 0x86, 0x88, 0x02, 0x00, 0x00, // mov [rsi+288h],al
        0x0F, 0xB6, 0x05, 0xE7, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
        0x88, 0x86, 0x89, 0x02, 0x00, 0x00, // mov [rsi+289h],al
        0x0F, 0xB6, 0x05, 0xDC, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
        0x88, 0x86, 0x8A, 0x02, 0x00, 0x00, // mov [rsi+28Ah],al
    ],
    window: 0x1F7_E7FE,
    window_bytes: [0x48, 0x89, 0x11, 0x48, 0x8B, 0x02],
    holder: 0x1F7_E84E,
    holder_bytes: [0x48, 0x8D, 0x7B, 0x68],
    alone: 0x1F7_4487,
    alone_bytes: [0x80, 0xB8, 0x50, 0x07, 0x00, 0x00, 0x00],
    mode: 0x1F7_44F6,
    mode_bytes: [
        0x41, 0x89, 0x9F, 0x04, 0x61, 0x1D, 0x00, // mov [r15+1D6104h],ebx
        0x41, 0x89, 0x9F, 0x00, 0x61, 0x1D, 0x00, // mov [r15+1D6100h],ebx
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_at_the_window_name_the_switches_for_more_views() {
        for switches in Version::ALL.into_iter().filter_map(Places::of) {
            for (number, own) in WINDOW_VIEWS.into_iter().enumerate() {
                let taken = &switches.bytes[number * 13..][..13];
                assert_eq!(taken[..3], [0x0F, 0xB6, 0x05]);
                assert_eq!(taken[7..9], [0x88, 0x86]);
                assert_eq!(displacement(taken, 9), Some(own));
            }
            let holder = usize::from(switches.holder_bytes[3]);
            assert_eq!(holder, HOLDER_RENDERER);
            let alone = displacement(&switches.alone_bytes, 2);
            assert_eq!(alone, Some(APP_ONE_VIEW));
            let mode = displacement(&switches.mode_bytes, 10);
            assert_eq!(mode, Some(RENDERER_VIEW_MODE));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

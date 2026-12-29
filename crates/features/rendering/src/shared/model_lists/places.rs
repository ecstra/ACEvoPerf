//! How the game makes the list that names the corners of a model's triangles,
//! for each level of its detail, and lets go of it. The game keeps a holder
//! for each list, and the corners stay in its memory while it is made.

use base::game_build::Version;
use engine::patch::{CallSpot, Thunk};

pub struct Places {
    /// The making of a list with numbers of 16 bits and of one with 32. The
    /// holder goes into `rcx`, the renderer's memory into `rdx`, what loads it
    /// into `r8`, the numbers into `r9`, and behind them their bytes, a zero
    /// for 16 bits or a one, and the name. The level is in `rsi`.
    pub make: [CallSpot; 2],
    /// The function that makes it, and in there the writing of the bytes into
    /// the holder and the making of the view a draw is handed.
    pub made: Thunk,
    pub bytes: usize,
    pub bytes_bytes: [u8; 3],
    pub view: usize,
    pub view_bytes: [u8; 4],
    /// The start of the function that fills the view, with it in `rcx`, the
    /// card's address in `rdx` and the bytes in `r8d`.
    pub fill: usize,
    pub fill_bytes: [u8; 23],
    /// The letting go, with the holder in `rcx`.
    pub gone: Thunk,

    /// The function that answers where a level's corners are, which is
    /// another level or itself.
    pub source: usize,
    pub source_bytes: [u8; 18],
    /// Whether a level has the corners with bones, `cmp byte ptr [rsi+..],0`.
    pub bones: usize,
    pub bones_bytes: [u8; 7],
    /// The end and the start of the corners without bones, the ones with, and
    /// the outlines a shadow is drawn by, `mov rax,[r15+..]` and
    /// `cmp [r15+..],rax` each.
    pub corners: [(usize, [u8; 14]); 3],
    /// How long one of each is, `add rdi,..`, `imul rcx,r13,..` and
    /// `shl rax,..`.
    pub steps: [(usize, [u8; 4]); 3],

    /// Where a level is given the holder of its corners on the card, those
    /// without bones and those with, `mov rdi,[rsi+..]`, `mov [rsi+..],rax`.
    pub on_card: [(usize, [u8; 14]); 2],
    /// Where the view a draw is handed is made in there, `lea rcx,[r14+..]`,
    /// and the function that fills it, with the card's address in `rdx`.
    pub corners_view: usize,
    pub corners_view_bytes: [u8; 4],
    pub corners_fill: usize,
    pub corners_fill_bytes: [u8; 15],
}

/// In a level of a model's detail, the pointer to the one that has its
/// corners, null where it has them itself, and whether they are the ones with
/// bones, a byte. In the one that has them, the start and the end of the
/// corners without bones, of the ones with, and of the outlines a shadow is
/// drawn by, then how many bytes one of each has. Read on 0.10.2, as the one
/// below.
pub const LEVEL_SOURCE: usize = 0x158;
pub const LEVEL_HAS_BONES: usize = 0x120;
pub const LEVEL_CORNERS: usize = 0xF0;
pub const LEVEL_CORNERS_WITH_BONES: usize = 0x108;
pub const LEVEL_OUTLINES: usize = 0x128;
pub const CORNER_BYTES: usize = 44;
pub const CORNER_WITH_BONES_BYTES: usize = 60;
pub const OUTLINE_BYTES: usize = 16;

/// The pointer to the holder of its corners on the card, which each level has
/// of its own, and in there the view a draw is handed, whose first eight bytes
/// are the card's address.
pub const LEVEL_ON_CARD: usize = 0xD0;
pub const CORNERS_VIEW: usize = 0x28;

/// In the holder of a model's list of corners, its bytes, a `u64`, and the
/// view a draw is handed.
pub const LIST_BYTES: usize = 0x00;
pub const LIST_VIEW: usize = 0x20;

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
    make: [
        CallSpot {
            run: 0x20E_3787,
            bytes: &[
                0x48, 0x63, 0x86, 0xBC, 0x00, 0x00, 0x00, // movsxd rax,[rsi+BCh], how many
                0x48, 0x03, 0xC0, // add rax,rax
                0x48, 0x8D, 0x4D, 0xF7, // lea rcx,[rbp-9]
                0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
                0xC7, 0x44, 0x24, 0x28, 0x00, 0x00, 0x00, 0x00, // mov dword ptr [rsp+28h],0
                0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                0x4C, 0x8B, 0xCB, // mov r9,rbx
                0x4D, 0x8B, 0xC4, // mov r8,r12
                0x48, 0x8B, 0x16, // mov rdx,[rsi]
                0x49, 0x8B, 0xCF, // mov rcx,r15
                0xE8, 0x23, 0x11, 0x0B, 0xFE, // call
            ],
            call_at: 44,
            thunk: 0x19_48DB,
        },
        CallSpot {
            run: 0x20E_3938,
            bytes: &[
                0x48, 0x63, 0x86, 0xBC, 0x00, 0x00, 0x00, // movsxd rax,[rsi+BCh], how many
                0x48, 0xC1, 0xE0, 0x02, // shl rax,2
                0x48, 0x8D, 0x4D, 0xF7, // lea rcx,[rbp-9]
                0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
                0xC7, 0x44, 0x24, 0x28, 0x01, 0x00, 0x00, 0x00, // mov dword ptr [rsp+28h],1
                0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                0x4D, 0x8B, 0x8F, 0x40, 0x01, 0x00, 0x00, // mov r9,[r15+140h]
                0x4D, 0x8B, 0xC4, // mov r8,r12
                0x48, 0x8B, 0x16, // mov rdx,[rsi]
                0x48, 0x8B, 0xCB, // mov rcx,rbx
                0xE8, 0x6D, 0x0F, 0x0B, 0xFE, // call
            ],
            call_at: 49,
            thunk: 0x19_48DB,
        },
    ],
    made: Thunk {
        at: 0x19_48DB,
        jump: [0xE9, 0xE0, 0xD9, 0xCF, 0x01],
        function: 0x1E9_22C0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
            0x55, 0x56, 0x57, // push rbp, rsi, rdi
            0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
            0x48, 0x8D, 0xAC, 0x24, 0x10, 0xFF, 0xFF, 0xFF, // lea rbp,[rsp-F0h]
            0x48, 0x81, 0xEC, 0xF0, 0x01, 0x00, 0x00, // sub rsp,1F0h
        ],
    },
    bytes: 0x1E9_230E,
    bytes_bytes: [0x48, 0x89, 0x11], // mov [rcx],rdx
    view: 0x1E9_236D,
    view_bytes: [0x49, 0x8D, 0x4E, 0x20], // lea rcx,[r14+20h]
    fill: 0x206_A120,
    fill_bytes: [
        0x40, 0x53, // push rbx
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0xC7, 0x41, 0x0C, 0x00, 0x00, 0x00, 0x00, // mov dword ptr [rcx+0Ch],0
        0x48, 0x8B, 0xD9, // mov rbx,rcx
        0x48, 0x89, 0x11, // mov [rcx],rdx
        0x44, 0x89, 0x41, 0x08, // mov [rcx+8],r8d
    ],
    gone: Thunk {
        at: 0x11_B396,
        jump: [0xE9, 0x35, 0xBC, 0xD7, 0x01],
        function: 0x1E9_6FD0,
        bytes: &[
            0x40, 0x53, // push rbx
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8D, 0x59, 0x18, // lea rbx,[rcx+18h]
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0x48, 0x8B, 0x49, 0x10, // mov rcx,[rcx+10h]
        ],
    },
    source: 0x20E_0470,
    source_bytes: [
        0x48, 0x8B, 0xC1, // mov rax,rcx
        0x48, 0x8B, 0x89, 0x58, 0x01, 0x00, 0x00, // mov rcx,[rcx+158h]
        0x48, 0x85, 0xC9, // test rcx,rcx
        0x48, 0x0F, 0x45, 0xC1, // cmovne rax,rcx
        0xC3, // ret
    ],
    bones: 0x20E_2954,
    bones_bytes: [0x80, 0xBE, 0x20, 0x01, 0x00, 0x00, 0x00],
    corners: [
        (
            0x20E_2961,
            [
                0x49, 0x8B, 0x87, 0xF8, 0x00, 0x00, 0x00, // mov rax,[r15+F8h]
                0x49, 0x39, 0x87, 0xF0, 0x00, 0x00, 0x00, // cmp [r15+F0h],rax
            ],
        ),
        (
            0x20E_2802,
            [
                0x49, 0x8B, 0x87, 0x10, 0x01, 0x00, 0x00, // mov rax,[r15+110h]
                0x49, 0x39, 0x87, 0x08, 0x01, 0x00, 0x00, // cmp [r15+108h],rax
            ],
        ),
        (
            0x20E_34BC,
            [
                0x49, 0x8B, 0x87, 0x30, 0x01, 0x00, 0x00, // mov rax,[r15+130h]
                0x49, 0x39, 0x87, 0x28, 0x01, 0x00, 0x00, // cmp [r15+128h],rax
            ],
        ),
    ],
    steps: [
        (0x20E_289A, [0x48, 0x83, 0xC7, 0x2C]), // add rdi,2Ch
        (0x20E_28C0, [0x49, 0x6B, 0xCD, 0x3C]), // imul rcx,r13,3Ch
        (0x20E_35F4, [0x48, 0xC1, 0xE0, 0x04]), // shl rax,4
    ],
    on_card: [
        (
            0x20E_2AE9,
            [
                0x48, 0x8B, 0xBE, 0xD0, 0x00, 0x00, 0x00, // mov rdi,[rsi+D0h]
                0x48, 0x89, 0x86, 0xD0, 0x00, 0x00, 0x00, // mov [rsi+D0h],rax
            ],
        ),
        (
            0x20E_2EDC,
            [
                0x48, 0x8B, 0xBE, 0xD0, 0x00, 0x00, 0x00, // mov rdi,[rsi+D0h]
                0x48, 0x89, 0x86, 0xD0, 0x00, 0x00, 0x00, // mov [rsi+D0h],rax
            ],
        ),
    ],
    corners_view: 0x1E9_46D8,
    corners_view_bytes: [0x49, 0x8D, 0x4E, 0x28], // lea rcx,[r14+28h]
    corners_fill: 0x206_BAC0,
    corners_fill_bytes: [
        0x48, 0x89, 0x11, // mov [rcx],rdx
        0x48, 0x8B, 0xC1, // mov rax,rcx
        0x44, 0x89, 0x41, 0x08, // mov [rcx+8],r8d
        0x44, 0x89, 0x49, 0x0C, // mov [rcx+0Ch],r9d
        0xC3, // ret
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_of_a_model_s_list_name_the_places_the_mod_reads() {
        for lists in Version::ALL.into_iter().filter_map(Places::of) {
            for thunk in [&lists.made, &lists.gone] {
                assert_eq!(thunk.goes_to(), Some(thunk.function));
            }
            for make in &lists.make {
                assert_eq!(make.thunk, lists.made.at);
                assert_eq!(make.call_at + 5, make.bytes.len());
                assert_eq!(make.goes_to(), Some(make.thunk));
            }
            for (_, bytes) in &lists.on_card {
                assert_eq!(displacement(bytes, 3), Some(LEVEL_ON_CARD));
                assert_eq!(displacement(bytes, 10), Some(LEVEL_ON_CARD));
            }
            let view = usize::from(lists.corners_view_bytes[3]);
            assert_eq!(view, CORNERS_VIEW);
            // `mov [rcx],rdx` names no distance, so the address starts the view
            assert_eq!(lists.corners_fill_bytes[..3], [0x48, 0x89, 0x11]);

            // `mov [rcx],rdx` names no distance, so the bytes start the holder
            assert_eq!(lists.bytes_bytes, [0x48, 0x89, 0x11]);
            assert_eq!(LIST_BYTES, 0);
            assert_eq!(usize::from(lists.view_bytes[3]), LIST_VIEW);

            let source = displacement(&lists.source_bytes, 6);
            assert_eq!(source, Some(LEVEL_SOURCE));
            let bones = displacement(&lists.bones_bytes, 2);
            assert_eq!(bones, Some(LEVEL_HAS_BONES));
            for ((_, bytes), own) in
                lists
                    .corners
                    .iter()
                    .zip([LEVEL_CORNERS, LEVEL_CORNERS_WITH_BONES, LEVEL_OUTLINES])
            {
                assert_eq!(displacement(bytes, 10), Some(own));
                assert_eq!(displacement(bytes, 3), Some(own + 8));
            }
            let [plain, with_bones, outline] = lists.steps.map(|(_, bytes)| usize::from(bytes[3]));
            assert_eq!(plain, CORNER_BYTES);
            assert_eq!(with_bones, CORNER_WITH_BONES_BYTES);
            assert_eq!(1 << outline, OUTLINE_BYTES);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

//! Where the game looks for a place on a path by the length of the way to it.

use base::game_build::Version;
use engine::patch::Thunk;

pub struct Places {
    /// The place at a part of the whole path, with the path into `rcx`, room
    /// for the place into `rdx` and the part into `xmm2`.
    pub walk: Thunk,
    /// The place at a part of one piece, with the path into `rcx`, room for
    /// the place into `rdx`, the piece into `r8d` and the part into `xmm3`.
    pub point: Thunk,
    /// In the first, the path's points, `mov rax,[rcx+..]`, how many there
    /// are, `cmp dword [rcx+..],0`, the length of the whole path,
    /// `vmovss xmm0,[rbp+..]`, the lengths of its pieces from their start to
    /// their end, `mov rcx,[rbp+..]`, `mov rax,[rbp+..]`, and what says in how
    /// many steps a piece is walked, `mov rcx,[rbp+..]`, `mov r14d,[rax+..]`.
    pub points: (usize, [u8; 4]),
    pub count: (usize, [u8; 4]),
    pub whole: (usize, [u8; 8]),
    pub lengths: (usize, [u8; 4]),
    pub lengths_end: (usize, [u8; 7]),
    pub manner: (usize, [u8; 4]),
    pub steps: (usize, [u8; 4]),
    /// In the second, how the path stands in the world, `lea r8,[r14+..]`.
    pub stands: (usize, [u8; 4]),
}

/// In a path, the pointers to its points and to the manner it is walked in,
/// its matrix of 16 `f32`, the start and the end of the lengths of its
/// pieces, and the length of it all, an `f32`.
pub const PATH_POINTS: usize = 0x10;
pub const PATH_MANNER: usize = 0x20;
pub const PATH_STANDS: usize = 0x38;
pub const PATH_LENGTHS: usize = 0x78;
pub const PATH_LENGTHS_END: usize = 0x80;
pub const PATH_WHOLE: usize = 0x90;
/// The bytes of a path up to there.
pub const PATH_BYTES: usize = PATH_WHOLE + 4;

/// In the points, how many there are, and in the manner, the steps of a
/// piece, an `i32` each.
pub const POINTS_COUNT: usize = 0x18;
pub const MANNER_STEPS: usize = 0x14;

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
    walk: Thunk {
        at: 0x4_9A62,
        jump: [0xE9, 0xA9, 0x01, 0xA1, 0x02],
        function: 0x2A5_9C10,
        bytes: &[
            0xC5, 0xFA, 0x11, 0x54, 0x24, 0x18, // vmovss [rsp+18h],xmm2
            0x53, // push rbx
            0x55, // push rbp
            0x56, // push rsi
            0x48, 0x81, 0xEC, 0xD0, 0x00, 0x00, 0x00, // sub rsp,0D0h
        ],
    },
    point: Thunk {
        at: 0xC_31E6,
        jump: [0xE9, 0x35, 0x69, 0x99, 0x02],
        function: 0x2A5_9B20,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x48, 0x89, 0x6C, 0x24, 0x10, // mov [rsp+10h],rbp
            0x48, 0x89, 0x74, 0x24, 0x18, // mov [rsp+18h],rsi
        ],
    },
    points: (0x2A5_9C20, [0x48, 0x8B, 0x41, 0x10]),
    count: (0x2A5_9C38, [0x83, 0x79, 0x18, 0x00]),
    whole: (0x2A5_9C54, [0xC5, 0xFA, 0x10, 0x85, 0x90, 0x00, 0x00, 0x00]),
    lengths: (0x2A5_9D18, [0x48, 0x8B, 0x4D, 0x78]),
    lengths_end: (0x2A5_9D2A, [0x48, 0x8B, 0x85, 0x80, 0x00, 0x00, 0x00]),
    manner: (0x2A5_9D6C, [0x48, 0x8B, 0x4D, 0x20]),
    steps: (0x2A5_9DB4, [0x44, 0x8B, 0x70, 0x14]),
    stands: (0x2A5_9BA9, [0x4D, 0x8D, 0x46, 0x38]),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for path in Version::ALL.into_iter().filter_map(Places::of) {
            for thunk in [&path.walk, &path.point] {
                assert_eq!(thunk.goes_to(), Some(thunk.function));
            }
            let fourth = |bytes: &[u8; 4]| usize::from(bytes[3]);
            assert_eq!(fourth(&path.points.1), PATH_POINTS);
            assert_eq!(usize::from(path.count.1[2]), POINTS_COUNT);
            assert_eq!(displacement(&path.whole.1, 4), Some(PATH_WHOLE));
            assert_eq!(fourth(&path.lengths.1), PATH_LENGTHS);
            assert_eq!(displacement(&path.lengths_end.1, 3), Some(PATH_LENGTHS_END));
            assert_eq!(fourth(&path.manner.1), PATH_MANNER);
            assert_eq!(fourth(&path.steps.1), MANNER_STEPS);
            assert_eq!(fourth(&path.stands.1), PATH_STANDS);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

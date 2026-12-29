//! How the game records a drive and saves it as a replay. The step the
//! game's platform object takes once a frame, in which it also writes a
//! replay it was asked for, and the asking.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The step, with the platform object in `rcx` and the frame in `rdx`.
    pub step: CallSpot,
    /// The thunk to the asking, which takes the platform object in `rcx` and
    /// a string in `rdx`, empty for a name the game makes up itself, and the
    /// jump that stands there.
    pub save: usize,
    pub save_bytes: [u8; 5],
    /// In the asking, the look at `PLATFORM_SAVE_ASKED` and its setting,
    /// `cmp byte ptr [rcx+..],0`, `jne`, `mov byte ptr [rcx+..],1`.
    pub asking: usize,
    pub asking_bytes: [u8; 20],
    /// Where the game works out how long a recording is, from its
    /// `PLATFORM_WORLD` on, `mov rax,[rdi+..]`, `mov rcx,[rax+..]`,
    /// `vmovsd xmm0,[rcx+..]`, `vsubsd xmm2,xmm0,[rcx+..]`.
    pub length: usize,
    pub length_bytes: [u8; 27],
    /// The entry in the free roam mode's table of functions that says whether
    /// the mode is recorded. It goes to `no`, and that of a mode which says
    /// nothing of its own goes to `yes`.
    pub free_roam_answer: usize,
    pub no: Answer,
    pub yes: Answer,
    /// The thunk to the jump to a moment of a replay, which takes the replay
    /// in `rcx` and the seconds from its start in `xmm1`, and the jump that
    /// stands there.
    pub jump: usize,
    pub jump_bytes: [u8; 5],
    /// Where the game's bar looks for the replay before it jumps, with the
    /// platform object `PLATFORM_IN_CLIENT` into what `r14` holds,
    /// `mov rcx,[r14+..]`, `test rcx,rcx`, `je`, `cmp byte ptr [rcx+..],0`,
    /// `je`.
    pub bar: usize,
    pub bar_bytes: [u8; 21],
    /// Where the jump sets the moment, `vmovsd xmm4,[rdi+..]`, the start,
    /// `vcvtss2sd xmm0,xmm6,xmm6`, `vaddsd xmm0,xmm0,[rdi+..]`, the offset,
    /// `vaddsd xmm1,xmm0,xmm4`, `vmovsd [rdi+..],xmm1`.
    pub moment: usize,
    pub moment_bytes: [u8; 32],
    /// Where the playing sees that it is over, `vcomisd xmm2,[rcx+..]`.
    pub over: usize,
    pub over_bytes: [u8; 8],
    /// The thunk to the setting of a replay's pace, which takes the replay in
    /// `rcx`, the pace in `xmm1`, 1 for its own and 0 to stand still, and in
    /// `r8b` whether to go back to the pace before, and the jump that stands
    /// there.
    pub pace: usize,
    pub pace_bytes: [u8; 5],
    /// Where the setting asks for the last of those and else notes the pace,
    /// from `test r8b,r8b`, `je` to `mov al,1`, `ret`.
    pub pacing: usize,
    pub pacing_bytes: [u8; 55],
    /// Where the playing moves on by the frame's seconds in `xmm2` at its
    /// pace, `vmulss xmm5,xmm2,[rcx+..]`, `vmovsd xmm0,[rcx+..]`.
    pub walk: usize,
    pub walk_bytes: [u8; 16],
    /// Where the step looks for the frame's seconds, `mov rdx,[rdi]` with the
    /// frame in `rdi`, some moves of other things and `mov rdx,[rdx+..]`.
    pub frame: usize,
    pub frame_bytes: [u8; 25],
    /// Where those seconds go to the playing, `vmovss xmm2,[r13]`,
    /// `lea rdx,[rbp-40h]`, `mov rcx,[r12+..]`.
    pub seconds: usize,
    pub seconds_bytes: [u8; 18],
    /// Where the game notes how long the frame took and right behind it the
    /// same by its own measure of time, `vmovss [rsp+..],xmm2`,
    /// `vcvtss2sd xmm0,xmm2,xmm2`, `vmulsd xmm1,xmm0,[r14+..]`,
    /// `vcvtsd2ss xmm3,xmm1,xmm1`, `vmovss [rsp+..],xmm3`.
    pub lengths: usize,
    pub lengths_bytes: [u8; 29],
    /// Where a replay that plays makes a third of the first one and its pace,
    /// `vmulss xmm0,xmm2,[rax+..]`, `vmovss [rsp+..],xmm0`.
    pub replay_length: usize,
    pub replay_length_bytes: [u8; 14],
    /// Where the pointer to the first of the three goes into what every part
    /// of the frame gets, `lea rax,[rsp+..]`, `mov [rbp+..],rax`.
    pub handed_lengths: usize,
    pub handed_lengths_bytes: [u8; 9],
    /// Where the game finds the scene to draw from what holds the platform
    /// object `PLATFORM_IN_CLIENT` into it, `mov rdi,[r14+..]`.
    pub scene: usize,
    pub scene_bytes: [u8; 7],
    /// Where the scene finds its camera's place, `mov rdx,[r14+..]`,
    /// `add rdx,..`.
    pub camera: usize,
    pub camera_bytes: [u8; 11],
}

/// A function of the game's that only answers yes or no.
pub struct Answer {
    /// The thunk to it and the jump that stands there.
    pub thunk: usize,
    pub thunk_bytes: [u8; 5],
    pub code: usize,
    pub code_bytes: [u8; 3],
}

/// In the platform object, whether it was asked to save a replay, a byte, and
/// the pointer to the loaded world. Read on 0.10.2, as the three below.
pub const PLATFORM_SAVE_ASKED: usize = 0x10B8;
pub const PLATFORM_WORLD: usize = 0x11C8;

/// In the world, the pointer to its replay recorder.
pub const WORLD_RECORDER: usize = 0x3C8;

/// In the recorder, the first and the last moment it holds, in seconds as an
/// `f64`.
pub const RECORDER_FIRST: usize = 0x600;
pub const RECORDER_LAST: usize = 0x18;

/// In the platform object, the pointer to the replay it plays, and in that
/// whether it plays, a byte.
pub const PLATFORM_REPLAY: usize = 0x1C8;
pub const REPLAY_PLAYING: usize = 0x19A0;

/// In a replay, the moment it stands at, its start, its end and what is added
/// to a moment the player asks for, all in seconds as an `f64`.
pub const REPLAY_AT: usize = 0x18B0;
pub const REPLAY_OFFSET: usize = 0x18B8;
pub const REPLAY_END: usize = 0x18C0;
pub const REPLAY_START: usize = 0x18C8;

/// In a replay, the pace it plays at, an `f32`, 1 for its own.
pub const REPLAY_PACE: usize = 0x19B0;

/// In the object the frame of a step starts with a pointer to, the pointer to
/// how long the frame took, three `f32` in a row. The first is in seconds,
/// the second by the game's own measure of time and the third at the pace of
/// the replay that plays. Everything the frame does after the step reads
/// them, the camera and the world too.
pub const FRAME_SECONDS: usize = 0x08;
pub const FRAME_LENGTHS: usize = 3;

/// In the platform object's surroundings, counted from the platform object,
/// the pointer to the scene, in that the pointer to its camera, and in the
/// camera its field of view, an `f32`, and its place in the world, a matrix
/// of 16 `f32` whose rows are its right, its up, the way it looks and where
/// it is.
pub const PLATFORM_SCENE: usize = 0x11E0;
pub const SCENE_CAMERA: usize = 0x910;
pub const CAMERA_ANGLE: usize = 0x28;
pub const CAMERA_MATRIX: usize = 0x2C;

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
    step: CallSpot {
        run: 0x79_E4FC,
        bytes: &[
            0x48, 0x8D, 0x95, 0x00, 0x04, 0x00, 0x00, // lea rdx,[rbp+400h]
            0x49, 0x8D, 0x8E, 0xB0, 0x00, 0x00, 0x00, // lea rcx,[r14+0B0h]
            0xE8, 0x18, 0x91, 0x8A, 0xFF, // call
        ],
        call_at: 14,
        thunk: 0x4_7627,
    },
    save: 0x1C_0CE2,
    save_bytes: [0xE9, 0xA9, 0xF4, 0x1E, 0x01],
    asking: 0x13B_01DB,
    asking_bytes: [
        0x80, 0xB9, 0xB8, 0x10, 0x00, 0x00, 0x00, 0x0F, 0x85, 0x98, 0x06, 0x00, 0x00, 0xC6, 0x81,
        0xB8, 0x10, 0x00, 0x00, 0x01,
    ],
    length: 0x13A_0044,
    length_bytes: [
        0x48, 0x8B, 0x87, 0xC8, 0x11, 0x00, 0x00, 0x48, 0x8B, 0x88, 0xC8, 0x03, 0x00, 0x00, 0xC5,
        0xFB, 0x10, 0x41, 0x18, 0xC5, 0xFB, 0x5C, 0x91, 0x00, 0x06, 0x00, 0x00,
    ],
    free_roam_answer: 0x356_FAF8,
    no: Answer {
        thunk: 0x19_3837,
        thunk_bytes: [0xE9, 0xD4, 0x3B, 0x32, 0x01],
        code: 0x14B_7410,
        code_bytes: [0x32, 0xC0, 0xC3], // xor al,al; ret
    },
    yes: Answer {
        thunk: 0x1B_E604,
        thunk_bytes: [0xE9, 0xB7, 0xAF, 0x15, 0x01],
        code: 0x131_95C0,
        code_bytes: [0xB0, 0x01, 0xC3], // mov al,1; ret
    },
    jump: 0xD_DBE0,
    jump_bytes: [0xE9, 0x0B, 0x93, 0x26, 0x01],
    bar: 0x7D_7D79,
    bar_bytes: [
        0x49, 0x8B, 0x8E, 0x78, 0x02, 0x00, 0x00, 0x48, 0x85, 0xC9, 0x74, 0x56, 0x80, 0xB9, 0xA0,
        0x19, 0x00, 0x00, 0x00, 0x74, 0x4D,
    ],
    moment: 0x134_6FF3,
    moment_bytes: [
        0xC5, 0xFB, 0x10, 0xA7, 0xC8, 0x18, 0x00, 0x00, 0xC5, 0xCA, 0x5A, 0xC6, 0xC5, 0xFB, 0x58,
        0x87, 0xB8, 0x18, 0x00, 0x00, 0xC5, 0xFB, 0x58, 0xCC, 0xC5, 0xFB, 0x11, 0x8F, 0xB0, 0x18,
        0x00, 0x00,
    ],
    over: 0x133_8F62,
    over_bytes: [0xC5, 0xF9, 0x2F, 0x91, 0xC0, 0x18, 0x00, 0x00],
    pace: 0x1_CC83,
    pace_bytes: [0xE9, 0x48, 0xA4, 0x32, 0x01],
    pacing: 0x134_70D8,
    pacing_bytes: [
        0x45, 0x84, 0xC0, 0x74, 0x1F, 0xC5, 0xF8, 0x57, 0xC0, 0xC5, 0xF8, 0x2E, 0xC8, 0x7A, 0x02,
        0x74, 0x1B, 0xC5, 0xFA, 0x10, 0x89, 0xB4, 0x19, 0x00, 0x00, 0xC5, 0xFA, 0x11, 0x89, 0xB0,
        0x19, 0x00, 0x00, 0xB0, 0x01, 0xC3, 0xC5, 0xFA, 0x11, 0x89, 0xB4, 0x19, 0x00, 0x00, 0xC5,
        0xFA, 0x11, 0x89, 0xB0, 0x19, 0x00, 0x00, 0xB0, 0x01, 0xC3,
    ],
    walk: 0x133_8EDF,
    walk_bytes: [
        0xC5, 0xEA, 0x59, 0xA9, 0xB0, 0x19, 0x00, 0x00, 0xC5, 0xFB, 0x10, 0x81, 0xB0, 0x18, 0x00,
        0x00,
    ],
    frame: 0x13A_DB18,
    frame_bytes: [
        0x48, 0x8B, 0x17, 0x4C, 0x8D, 0x44, 0x24, 0x50, 0x48, 0x8B, 0xCB, 0xC5, 0xF8, 0x10, 0x00,
        0xC5, 0xF8, 0x11, 0x44, 0x24, 0x50, 0x48, 0x8B, 0x52, 0x08,
    ],
    seconds: 0x13A_E9F8,
    seconds_bytes: [
        0xC4, 0xC1, 0x7A, 0x10, 0x55, 0x00, 0x48, 0x8D, 0x55, 0xC0, 0x49, 0x8B, 0x8C, 0x24, 0xC8,
        0x01, 0x00, 0x00,
    ],
    lengths: 0x79_D933,
    lengths_bytes: [
        0xC5, 0xFA, 0x11, 0x54, 0x24, 0x58, 0xC5, 0xEA, 0x5A, 0xC2, 0xC4, 0xC1, 0x7B, 0x59, 0x8E,
        0x10, 0x14, 0x00, 0x00, 0xC5, 0xF3, 0x5A, 0xD9, 0xC5, 0xFA, 0x11, 0x5C, 0x24, 0x5C,
    ],
    replay_length: 0x79_D989,
    replay_length_bytes: [
        0xC5, 0xEA, 0x59, 0x80, 0xB0, 0x19, 0x00, 0x00, 0xC5, 0xFA, 0x11, 0x44, 0x24, 0x60,
    ],
    handed_lengths: 0x79_D9B9,
    handed_lengths_bytes: [0x48, 0x8D, 0x44, 0x24, 0x58, 0x48, 0x89, 0x45, 0x20],
    scene: 0x79_EF30,
    scene_bytes: [0x49, 0x8B, 0xBE, 0x90, 0x12, 0x00, 0x00],
    camera: 0x9C_F04D,
    camera_bytes: [
        0x49, 0x8B, 0x96, 0x10, 0x09, 0x00, 0x00, 0x48, 0x83, 0xC2, 0x2C,
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};
    use game::layout::PLATFORM_IN_CLIENT;

    use super::*;

    fn places() -> impl Iterator<Item = &'static Places> {
        Version::ALL.into_iter().filter_map(Places::of)
    }

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for replays in places() {
            assert_eq!(replays.step.goes_to(), Some(replays.step.thunk));
            // the thunk jumps to the start of the asking, and the look at the mark follows 0x4B bytes into it
            let asking = jump_target(replays.save, &replays.save_bytes);
            assert_eq!(asking, Some(0x13B_0190));
            assert_eq!(replays.asking - 0x13B_0190, 0x4B);
            let asked = &replays.asking_bytes;
            assert_eq!(displacement(asked, 2), Some(PLATFORM_SAVE_ASKED));
            assert_eq!(displacement(asked, 15), Some(PLATFORM_SAVE_ASKED));
            let length = &replays.length_bytes;
            assert_eq!(displacement(length, 3), Some(PLATFORM_WORLD));
            assert_eq!(displacement(length, 10), Some(WORLD_RECORDER));
            assert_eq!(usize::from(length[18]), RECORDER_LAST);
            assert_eq!(displacement(length, 23), Some(RECORDER_FIRST));
            for answer in [&replays.no, &replays.yes] {
                let code = jump_target(answer.thunk, &answer.thunk_bytes);
                assert_eq!(code, Some(answer.code));
            }
            assert_eq!(replays.no.code_bytes, [0x32, 0xC0, 0xC3]);
            assert_eq!(replays.yes.code_bytes, [0xB0, 0x01, 0xC3]);
        }
    }

    #[test]
    fn the_bytes_of_the_jump_in_a_replay_name_the_places_the_mod_reads() {
        for replays in places() {
            // the thunk jumps to the start of the jump, and the setting of the moment follows 0x103 bytes into it
            let jump = jump_target(replays.jump, &replays.jump_bytes);
            assert_eq!(jump, Some(0x134_6EF0));
            assert_eq!(replays.moment - 0x134_6EF0, 0x103);
            let bar = &replays.bar_bytes;
            assert_eq!(
                displacement(bar, 3),
                Some(PLATFORM_IN_CLIENT + PLATFORM_REPLAY)
            );
            assert_eq!(displacement(bar, 14), Some(REPLAY_PLAYING));
            let moment = &replays.moment_bytes;
            assert_eq!(displacement(moment, 4), Some(REPLAY_START));
            assert_eq!(displacement(moment, 16), Some(REPLAY_OFFSET));
            assert_eq!(displacement(moment, 28), Some(REPLAY_AT));
            assert_eq!(displacement(&replays.over_bytes, 4), Some(REPLAY_END));
        }
    }

    #[test]
    fn the_bytes_of_a_replay_s_pace_name_the_places_the_mod_reads() {
        for replays in places() {
            // the thunk jumps to the start of the setting, and its question follows 8 bytes into it
            let pace = jump_target(replays.pace, &replays.pace_bytes);
            assert_eq!(pace, Some(0x134_70D0));
            assert_eq!(replays.pacing - 0x134_70D0, 8);
            let pacing = &replays.pacing_bytes;
            // with r8b at 0 the jump leads to the noting of the pace at both its places
            assert_eq!(pacing[..4], [0x45, 0x84, 0xC0, 0x74]);
            let noting = 5 + usize::from(pacing[4]);
            assert_eq!(displacement(pacing, noting + 4), Some(REPLAY_PACE + 4));
            assert_eq!(displacement(pacing, noting + 12), Some(REPLAY_PACE));
            assert_eq!(pacing[noting + 16..], [0xB0, 0x01, 0xC3]);
            let walk = &replays.walk_bytes;
            assert_eq!(displacement(walk, 4), Some(REPLAY_PACE));
            assert_eq!(displacement(walk, 12), Some(REPLAY_AT));
            let frame = &replays.frame_bytes;
            assert_eq!(frame[..3], [0x48, 0x8B, 0x17]);
            assert_eq!(usize::from(frame[24]), FRAME_SECONDS);
            assert_eq!(
                displacement(&replays.seconds_bytes, 14),
                Some(PLATFORM_REPLAY)
            );
        }
    }

    #[test]
    fn a_frame_s_three_lengths_lie_in_a_row_behind_the_pointer() {
        for replays in places() {
            let first = replays.handed_lengths_bytes[4];
            // the pointer goes into the object right behind its start
            assert_eq!(replays.handed_lengths_bytes[..4], [0x48, 0x8D, 0x44, 0x24]);
            let lengths = &replays.lengths_bytes;
            let replay = &replays.replay_length_bytes;
            assert_eq!(displacement(replay, 4), Some(REPLAY_PACE));
            let places = [lengths[5], lengths[28], replay[13]];
            assert_eq!(places, [first, first + 4, first + 8]);
            assert_eq!(places.len(), FRAME_LENGTHS);
        }
    }

    #[test]
    fn the_bytes_of_the_scene_name_the_way_to_its_camera() {
        for replays in places() {
            assert_eq!(
                displacement(&replays.scene_bytes, 3),
                Some(PLATFORM_IN_CLIENT + PLATFORM_SCENE)
            );
            let camera = &replays.camera_bytes;
            assert_eq!(displacement(camera, 3), Some(SCENE_CAMERA));
            assert_eq!(usize::from(camera[10]), CAMERA_MATRIX);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

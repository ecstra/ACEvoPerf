//! Where the physics leaves its cars, and where a frame takes them. The
//! physics has a thread of its own and makes steps of 3 ms. Each leaves all
//! cars in its controller, and a frame takes them from there as they are.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The top of a frame, where the loop reads its clock, with the clock
    /// into `rcx`, and how long the last frame took out of it into `xmm2`.
    pub frame: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes,
    /// `push rbx`, `sub rsp,..`, `vmovsd xmm0,[rcx+..]`.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 14],
    /// A frame takes the cars. It locks them first, with the lock in the
    /// controller into `rcx`, and goes on where the answer is none.
    pub ask: CallSpot,
    /// It takes the time of their step as well, `mov rax,[rbx+..]`,
    /// `mov [rsi],rax`.
    pub copy: usize,
    pub copy_bytes: [u8; 10],
    /// The end of a step under the same lock, all cars written, with the
    /// physics into `rcx` and the cars in the controller into `rdx`.
    pub step: CallSpot,
    /// The step's end as the time of the cars, `mov rax,[r13+..]`,
    /// `mov [r13+..],rax`, and the physics' own time of the step,
    /// `vmovsd xmm2,[r13+..]`.
    pub end: usize,
    pub end_bytes: [u8; 14],
    pub time: usize,
    pub time_bytes: [u8; 9],
    /// In the writing of the cars, the bytes of one, `imul rbx,r9,..`.
    pub car: usize,
    pub car_bytes: [u8; 7],
}

/// In the frame loop's clock, the time it was last read at, an `f64` in
/// milliseconds.
pub const FRAME_CLOCK_NOW: usize = 0x08;

/// In the physics' controller, the start and the end of its cars, and the
/// lock over them.
pub const PHYSICS_CARS: usize = 0x108;
pub const PHYSICS_LOCK: usize = 0x2BE8;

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
    frame: CallSpot {
        run: 0x79_D91E,
        bytes: &[
            0x49, 0x8D, 0x8E, 0xC8, 0x13, 0x00, 0x00, // lea rcx,[r14+13C8h]
            0xE8, 0x6A, 0xD5, 0x8F, 0xFF, // call
            0xC4, 0xC1, 0x7A, 0x10, 0x96, 0xD8, 0x13, 0x00, 0x00, // vmovss xmm2,[r14+13D8h]
        ],
        call_at: 7,
        thunk: 0x9_AE94,
    },
    clock_thunk_bytes: [0xE9, 0xB7, 0x18, 0x1D, 0x01],
    clock: 0x126_C750,
    clock_bytes: [
        0x40, 0x53, // push rbx
        0x48, 0x81, 0xEC, 0xA0, 0x00, 0x00, 0x00, // sub rsp,0A0h
        0xC5, 0xFB, 0x10, 0x41, 0x08, // vmovsd xmm0,[rcx+8]
    ],
    ask: CallSpot {
        run: 0x157_EDB8,
        bytes: &[
            0x48, 0x8D, 0x99, 0xE8, 0x2B, 0x00, 0x00, // lea rbx,[rcx+2BE8h]
            0x48, 0x89, 0x5D, 0x18, // mov [rbp+18h],rbx
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xE8, 0xA6, 0x8A, 0xB9, 0x01, // call
            0x85, 0xC0, // test eax,eax
        ],
        call_at: 14,
        thunk: 0x311_7871,
    },
    copy: 0x12B_01B8,
    copy_bytes: [0x48, 0x8B, 0x83, 0x20, 0x01, 0x00, 0x00, 0x48, 0x89, 0x06],
    step: CallSpot {
        run: 0x159_37C5,
        bytes: &[
            0x49, 0x8D, 0x95, 0x08, 0x01, 0x00, 0x00, // lea rdx,[r13+108h]
            0x49, 0x8B, 0x8D, 0x10, 0x2E, 0x00, 0x00, // mov rcx,[r13+2E10h]
            0xE8, 0xD6, 0xB1, 0xAB, 0xFE, // call
        ],
        call_at: 14,
        thunk: 0x4_E9AE,
    },
    end: 0x159_37EB,
    end_bytes: [
        0x49, 0x8B, 0x85, 0x90, 0x01, 0x00, 0x00, 0x49, 0x89, 0x85, 0x20, 0x01, 0x00, 0x00,
    ],
    time: 0x159_36CF,
    time_bytes: [0xC4, 0xC1, 0x7B, 0x10, 0x95, 0x70, 0x01, 0x00, 0x00],
    car: 0x252_9A87,
    car_bytes: [0x49, 0x69, 0xD9, 0x28, 0x0B, 0x00, 0x00],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};
    use physics::interpolation::places::{
        CAR_BYTES, FRAME_CLOCK_TOOK, PHYSICS_CARS_TIME, PHYSICS_TIME,
    };
    use physics::shared::PHYSICS_STEP_END;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for steps in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&steps.frame, &steps.ask, &steps.step] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            let clock = jump_target(steps.frame.thunk, &steps.clock_thunk_bytes);
            assert_eq!(clock, Some(steps.clock));
            assert_eq!(usize::from(steps.clock_bytes[13]), FRAME_CLOCK_NOW);
            let [took, clock] = [17, 3].map(|at| displacement(steps.frame.bytes, at).unwrap());
            assert_eq!(took - clock, FRAME_CLOCK_TOOK);
            assert_eq!(displacement(steps.ask.bytes, 3), Some(PHYSICS_LOCK));
            assert_eq!(displacement(steps.step.bytes, 3), Some(PHYSICS_CARS));
            assert_eq!(displacement(&steps.end_bytes, 3), Some(PHYSICS_STEP_END));
            assert_eq!(displacement(&steps.end_bytes, 10), Some(PHYSICS_CARS_TIME));
            assert_eq!(displacement(&steps.copy_bytes, 3), Some(PHYSICS_CARS_TIME));
            assert_eq!(displacement(&steps.time_bytes, 5), Some(PHYSICS_TIME));
            assert_eq!(displacement(&steps.car_bytes, 3), Some(CAR_BYTES));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

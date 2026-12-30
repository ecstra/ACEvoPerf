//! The moment a frame shows. The loop works out how long the last frame took
//! at its top, then waits for the card, and copies the physics' cars after
//! that, as the last whole step left them.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The start of a frame, which waits, with the time the last one took
    /// into `xmm1` and the renderer into `rcx`, and right after it the
    /// reading of the clock, whose answer goes into `xmm6`.
    pub waited: CallSpot,
    /// The jump that stands at that reading's thunk, and where it goes.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 22],
    /// At the top, how long the last frame took, out of the clock onto the
    /// stack, as it is and in the world's time, and then a replay's own or
    /// the world's again.
    pub took: usize,
    pub took_bytes: [u8; 38],
    pub own: usize,
    pub own_bytes: [u8; 6],
    pub same: usize,
    pub same_bytes: [u8; 6],
    /// In the clock's reading, whether it evens the time out,
    /// `cmp byte ptr [rbx+..],0`.
    pub evened: usize,
    pub evened_bytes: [u8; 4],
    /// The copying of the cars, with the controller into `rcx`, the list
    /// they go to into `rdx`, the place for their time into `r8` and twelve
    /// more places behind.
    pub copy: CallSpot,
    /// Under the same lock a little later, the copying of a server's traffic,
    /// with the frame's list into `rcx`, the first car into `rdx` and how many
    /// there are into `r8`, and the jump that stands at that call's thunk.
    pub traffic: CallSpot,
    pub traffic_thunk_bytes: [u8; 5],
    /// In the physics' loop, how much of its time goes by in as much of the
    /// clock's, `vmovsd xmm1,[rsi+..]`, and how long a step is,
    /// `lea rbx,[rsi+..]`, `vmovss xmm6,[rbx]`.
    pub rate: usize,
    pub rate_bytes: [u8; 8],
    /// Where a step goes by, on the physics' own time and on the clock. Right
    /// before it the game sets the second to now where it is ten steps
    /// behind, unless a server runs the world.
    pub passes: usize,
    pub passes_bytes: [u8; 51],
    pub length: usize,
    pub length_bytes: [u8; 11],
    /// Whether the physics is paused, `cmp byte ptr [rcx+..],0`, whether it
    /// may be at all, and `add rcx,..`, where it says so.
    pub paused: usize,
    pub paused_bytes: [u8; 20],
    pub car: CarWrites,
}

/// The writing of one car, each the first number of what it writes.
pub struct CarWrites {
    /// Its body, `mov [rdi+..],ecx`, and in the same way its speed, its
    /// place once more and its turning.
    pub body: usize,
    pub body_bytes: [u8; 3],
    pub speed: usize,
    pub speed_bytes: [u8; 6],
    pub place: usize,
    pub place_bytes: [u8; 6],
    pub turning: usize,
    pub turning_bytes: [u8; 6],
    /// The place of the wheels, `lea r12,[rdi+..]`, the first of them,
    /// `mov [r12-8],ecx`, what it hangs on, `mov [r12-..],ecx`, and the way
    /// to the next, `add r12,40h`.
    pub wheels: usize,
    pub wheels_bytes: [u8; 7],
    pub wheel: usize,
    pub wheel_bytes: [u8; 5],
    pub hub: usize,
    pub hub_bytes: [u8; 8],
    pub next: usize,
    pub next_bytes: [u8; 4],
    /// Where the tyres touch the ground, `lea rax,[rdi+..]`, and the first of
    /// it, `mov [rdx-4],ecx`.
    pub ground: usize,
    pub ground_bytes: [u8; 7],
    pub ground_x: usize,
    pub ground_x_bytes: [u8; 3],
}

/// In the frame loop, its clock, and in that how long the last frame took, an
/// `f32` in seconds, and whether the game evens out how long frames take, a
/// `u8`.
pub const LOOP_CLOCK: usize = 0x13C8;
pub const FRAME_CLOCK_TOOK: usize = 0x10;
pub const FRAME_CLOCK_EVENED: usize = 0x34;

/// On the frame loop's stack, how long the last frame took, as it is, in
/// the world's time and in a replay's, three `f32` in seconds.
pub const LOOP_TOOK: usize = 0x58;

/// In the physics' controller, the time at which the step its cars are from
/// ends, by the same clock as a frame's, and the physics' own time, an `f64`
/// in milliseconds each.
pub const PHYSICS_CARS_TIME: usize = 0x120;
pub const PHYSICS_TIME: usize = 0x170;

/// In the physics' controller, how much of the physics' time goes by in as
/// much of the clock's, an `f64`, and how long a step is, an `f32` in
/// milliseconds.
pub const PHYSICS_RATE: usize = 0x198;
pub const PHYSICS_STEP_LENGTH: usize = 0xF0;

/// The bytes of one car as the physics hands it on.
pub const CAR_BYTES: usize = 0xB28;

/// In such a car, nine matrices of 16 `f32` whose last rows are where
/// each stands in the world, its body, what its four wheels hang on and
/// the wheels. Then its speed, its body's place once more, its
/// turning, all in the world, in metres and radians a second, and where
/// its four tyres touch the ground, each three `f32`.
pub const CAR_MATRICES: usize = 0x14;
pub const CAR_SPEED: usize = 0x2C8;
pub const CAR_PLACE: usize = 0x2D4;
pub const CAR_TURNING: usize = 0x2F8;
pub const CAR_GROUND: usize = 0x5D0;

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
    waited: CallSpot {
        run: 0x79_E020,
        bytes: &[
            0xC5, 0xFA, 0x10, 0x4C, 0x24, 0x58, // vmovss xmm1,[rsp+58h]
            0x49, 0x8B, 0x8E, 0x88, 0x12, 0x00, 0x00, // mov rcx,[r14+1288h]
            0xE8, 0xCC, 0xEC, 0x93, 0xFF, // call
            0xE8, 0xDF, 0xDC, 0x9F, 0xFF, // call
            0xC5, 0xF8, 0x28, 0xF0, // vmovaps xmm6,xmm0
        ],
        call_at: 18,
        thunk: 0x19_BD16,
    },
    clock_thunk_bytes: [0xE9, 0xC5, 0x9E, 0x96, 0x02],
    clock: 0x2B0_5BE0,
    clock_bytes: [
        0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
        0x80, 0x3D, 0x9B, 0x44, 0xC7, 0x03, 0x00, // cmp byte ptr [..],0
        0x74, 0x09, // je
        0x48, 0x83, 0xC4, 0x28, // add rsp,28h
        0xE9, 0x21, 0x4C, 0x50, 0xFD, // jmp
    ],
    took: 0x79_D92A,
    took_bytes: [
        0xC4, 0xC1, 0x7A, 0x10, 0x96, 0xD8, 0x13, 0x00, 0x00, // vmovss xmm2,[r14+13D8h]
        0xC5, 0xFA, 0x11, 0x54, 0x24, 0x58, // vmovss [rsp+58h],xmm2
        0xC5, 0xEA, 0x5A, 0xC2, // vcvtss2sd xmm0,xmm2,xmm2
        0xC4, 0xC1, 0x7B, 0x59, 0x8E, 0x10, 0x14, 0x00, 0x00, // vmulsd xmm1,xmm0,[..]
        0xC5, 0xF3, 0x5A, 0xD9, // vcvtsd2ss xmm3,xmm1,xmm1
        0xC5, 0xFA, 0x11, 0x5C, 0x24, 0x5C, // vmovss [rsp+5Ch],xmm3
    ],
    own: 0x79_D991,
    own_bytes: [0xC5, 0xFA, 0x11, 0x44, 0x24, 0x60],
    same: 0x79_D9AA,
    same_bytes: [0xC5, 0xFA, 0x11, 0x5C, 0x24, 0x60],
    evened: 0x126_C8E9,
    evened_bytes: [0x80, 0x7B, 0x34, 0x00],
    copy: CallSpot {
        run: 0x157_EE72,
        bytes: &[
            0x4C, 0x8B, 0xCF, // mov r9,rdi
            0x4C, 0x8B, 0xC6, // mov r8,rsi
            0x49, 0x8B, 0xD7, // mov rdx,r15
            0x49, 0x8B, 0xCD, // mov rcx,r13
            0xE8, 0x26, 0x84, 0xC4, 0xFE, // call
        ],
        call_at: 12,
        thunk: 0x1C_72A9,
    },
    traffic: CallSpot {
        run: 0x157_F367,
        bytes: &[
            0x4C, 0x03, 0xC2, // add r8,rdx
            0x49, 0x8B, 0xD2, // mov rdx,r10
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0x1D, 0x3E, 0xAE, 0xFE, // call
        ],
        call_at: 9,
        thunk: 0x6_3192,
    },
    traffic_thunk_bytes: [0xE9, 0x19, 0xB1, 0x8B, 0x00],
    rate: 0x158_F77E,
    rate_bytes: [0xC5, 0xFB, 0x10, 0x8E, 0x98, 0x01, 0x00, 0x00],
    passes: 0x158_F76A,
    passes_bytes: [
        0xC5, 0xCA, 0x5A, 0xC6, // vcvtss2sd xmm0,xmm6,xmm6
        0xC5, 0xFB, 0x58, 0x9E, 0x70, 0x01, 0x00, 0x00, // vaddsd xmm3,xmm0,[rsi+170h]
        0xC5, 0xFB, 0x11, 0x9E, 0x70, 0x01, 0x00, 0x00, // vmovsd [rsi+170h],xmm3
        0xC5, 0xFB, 0x10, 0x8E, 0x98, 0x01, 0x00, 0x00, // vmovsd xmm1,[rsi+198h]
        0xC4, 0xC1, 0x79, 0x2F, 0xCA, // vcomisd xmm1,xmm10
        0x76, 0x13, // jbe
        0xC5, 0xFB, 0x5E, 0xC1, // vdivsd xmm0,xmm0,xmm1
        0xC5, 0xFB, 0x58, 0xCA, // vaddsd xmm1,xmm0,xmm2
        0xC5, 0xFB, 0x11, 0x8E, 0x90, 0x01, 0x00, 0x00, // vmovsd [rsi+190h],xmm1
    ],
    length: 0x158_F709,
    length_bytes: [
        0x48, 0x8D, 0x9E, 0xF0, 0x00, 0x00, 0x00, 0xC5, 0xFA, 0x10, 0x33,
    ],
    paused: 0x158_2CD0,
    paused_bytes: [
        0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
        0x80, 0xB9, 0xF4, 0x00, 0x00, 0x00, 0x00, // cmp byte ptr [rcx+0F4h],0
        0x74, 0x1B, // je
        0x48, 0x81, 0xC1, 0x34, 0x2E, 0x00, 0x00, // add rcx,2E34h
    ],
    car: CarWrites {
        body: 0x249_1A63,
        body_bytes: [0x89, 0x4F, 0x14],
        speed: 0x249_1B1D,
        speed_bytes: [0x89, 0x8F, 0xC8, 0x02, 0x00, 0x00],
        place: 0x249_1BFE,
        place_bytes: [0x89, 0x8F, 0xD4, 0x02, 0x00, 0x00],
        turning: 0x249_1B8B,
        turning_bytes: [0x89, 0x8F, 0xF8, 0x02, 0x00, 0x00],
        wheels: 0x249_1361,
        wheels_bytes: [0x4C, 0x8D, 0xA7, 0x5C, 0x01, 0x00, 0x00],
        wheel: 0x249_14F0,
        wheel_bytes: [0x41, 0x89, 0x4C, 0x24, 0xF8],
        hub: 0x249_158C,
        hub_bytes: [0x41, 0x89, 0x8C, 0x24, 0xF8, 0xFE, 0xFF, 0xFF],
        next: 0x249_1993,
        next_bytes: [0x49, 0x83, 0xC4, 0x40],
        ground: 0x249_1331,
        ground_bytes: [0x48, 0x8D, 0x87, 0xD4, 0x05, 0x00, 0x00],
        ground_x: 0x249_1651,
        ground_x_bytes: [0x89, 0x4A, 0xFC],
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;
    use crate::shared::{PHYSICS_MAY_PAUSE, PHYSICS_PAUSED, PHYSICS_STEP_END};

    #[test]
    fn the_bytes_of_the_frame_s_moment_name_the_places_the_mod_reads_and_writes() {
        for moment in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&moment.waited, &moment.copy] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(moment.traffic.goes_to(), Some(moment.traffic.thunk));
            let clock = jump_target(moment.waited.thunk, &moment.clock_thunk_bytes);
            assert_eq!(clock, Some(moment.clock));
            assert_eq!(
                displacement(&moment.took_bytes, 5),
                Some(LOOP_CLOCK + FRAME_CLOCK_TOOK)
            );
            // the three times one behind the other, the first read again right before the wait
            for (byte, at) in [
                (moment.waited.bytes[5], 0),
                (moment.took_bytes[14], 0),
                (moment.took_bytes[37], 4),
                (moment.own_bytes[5], 8),
                (moment.same_bytes[5], 8),
            ] {
                assert_eq!(usize::from(byte), LOOP_TOOK + at);
            }
            assert_eq!(usize::from(moment.evened_bytes[2]), FRAME_CLOCK_EVENED);
            assert_eq!(displacement(&moment.rate_bytes, 4), Some(PHYSICS_RATE));
            // both times grow by the same step, the one on the clock by as much of it as the rate says
            for (at, field) in [
                (8, PHYSICS_TIME),
                (16, PHYSICS_TIME),
                (24, PHYSICS_RATE),
                (47, PHYSICS_STEP_END),
            ] {
                let named = displacement(&moment.passes_bytes, at);
                assert_eq!(named, Some(field), "at {at}");
            }
            assert_eq!(
                displacement(&moment.length_bytes, 3),
                Some(PHYSICS_STEP_LENGTH)
            );
            let paused = &moment.paused_bytes;
            assert_eq!(displacement(paused, 6), Some(PHYSICS_MAY_PAUSE));
            assert_eq!(displacement(paused, 16), Some(PHYSICS_PAUSED));
            let car = &moment.car;
            assert_eq!(usize::from(car.body_bytes[2]), CAR_MATRICES);
            for (bytes, at) in [
                (&car.speed_bytes, CAR_SPEED),
                (&car.place_bytes, CAR_PLACE),
                (&car.turning_bytes, CAR_TURNING),
            ] {
                assert_eq!(displacement(bytes, 2), Some(at));
            }
            // wheels and hubs are written from the one address that moves on by a matrix each round
            let wheels = displacement(&car.wheels_bytes, 3).unwrap();
            let matrix = usize::from(car.next_bytes[3]);
            assert_eq!(matrix, 64);
            assert_eq!(usize::from(256 - u16::from(car.hub_bytes[4])), 8);
            assert_eq!(wheels - 8, CAR_MATRICES + 5 * matrix);
            assert_eq!(usize::from(256 - u16::from(car.wheel_bytes[4])), 8);
            // what the first wheel hangs on lies four matrices before it
            let back = u32::from_le_bytes(car.hub_bytes[4..8].try_into().unwrap()).wrapping_neg();
            let wheel = wheels - usize::try_from(back).unwrap();
            assert_eq!(wheel, CAR_MATRICES + matrix);
            assert_eq!(CAR_MATRICES + 9 * matrix, wheels - 8 + 4 * matrix);
            let ground = displacement(&car.ground_bytes, 3).unwrap();
            assert_eq!(usize::from(256 - u16::from(car.ground_x_bytes[2])), 4);
            assert_eq!(ground - 4, CAR_GROUND);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

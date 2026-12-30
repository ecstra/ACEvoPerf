//! Where the physics works out the places of a server's traffic. Each car has
//! a slot with its last packet and, in a list beside the slots, what a frame
//! gets of it.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// Once a step, the working out of all places, with the traffic into
    /// `rcx` and the physics' own time in milliseconds into `xmm2`.
    pub place: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub place_thunk_bytes: [u8; 5],
    pub places: usize,
    /// In there, the slots out of the traffic, `mov rdi,[rcx]`, and their end,
    /// `mov rdx,[rcx+..]`.
    pub slots: (usize, [u8; 3]),
    pub slots_end: (usize, [u8; 4]),
    /// The list, `mov r14,[r12+..]`, a car's number out of its slot and into
    /// the list, `movzx eax,word [rbx+rdi]`, `mov [r14+rsi+..],ax`, and
    /// whether the slot has a packet, `cmp byte [rbx+rdi+..],0`.
    pub list: (usize, [u8; 15]),
    pub filled: (usize, [u8; 8]),
    /// The bytes of a slot and of a place in the list, `add rbx,..`,
    /// `add rsi,..`.
    pub next: (usize, [u8; 11]),
    /// Where a packet goes into its slot, when it arrived, `vmovsd
    /// [r8+r9+..],xmm6`, and the first numbers of its place, of how the car is
    /// turned and of its speed, `mov [r8+r9+..],eax`.
    pub arrived: (usize, [u8; 10]),
    pub packet_place: (usize, [u8; 5]),
    pub packet_turned: (usize, [u8; 5]),
    pub packet_speed: (usize, [u8; 5]),
    /// The same out of the packet and into the list, how the car is turned and
    /// its speed, `mov [rdi+rbx+..],eax`.
    pub list_turned: (usize, [u8; 4]),
    pub list_speed: (usize, [u8; 4]),
}

/// In the traffic, the start and the end of the slots, and of the list.
pub const SLOTS: usize = 0x00;
pub const LIST: usize = 0x18;

/// A car's slot, and in it the car's number, a `u16`, the last packet's place,
/// how the car is turned and its speed, `f32` each, whether there is a packet,
/// a `u8`, and when it arrived by the physics' own time, an `f64`.
pub const SLOT_BYTES: usize = 0x98;
pub const SLOT_NUMBER: usize = 0x00;
pub const SLOT_PLACE: usize = 0x50;
pub const SLOT_TURNED: usize = 0x5C;
pub const SLOT_SPEED: usize = 0x6C;
pub const SLOT_FILLED: usize = 0x89;
pub const SLOT_ARRIVED: usize = 0x90;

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
    place: CallSpot {
        run: 0x159_39FE,
        bytes: &[
            0xC4, 0xC1, 0x7B, 0x10, 0x95, 0x70, 0x01, 0x00, 0x00, // vmovsd xmm2,[r13+170h]
            0xC5, 0xF8, 0x28, 0xCF, // vmovaps xmm1,xmm7
            0xE8, 0xFA, 0xEE, 0xAB, 0xFE, // call
        ],
        call_at: 13,
        thunk: 0x5_290A,
    },
    place_thunk_bytes: [0xE9, 0xA1, 0x66, 0x62, 0x02],
    places: 0x267_8FB0,
    slots: (0x267_8FC6, [0x48, 0x8B, 0x39]),
    slots_end: (0x267_8FD3, [0x48, 0x8B, 0x51, 0x08]),
    list: (
        0x267_9090,
        [
            0x0F, 0xB7, 0x04, 0x3B, // movzx eax,word [rbx+rdi]
            0x4D, 0x8B, 0x74, 0x24, 0x18, // mov r14,[r12+18h]
            0x66, 0x41, 0x89, 0x44, 0x36, 0x28, // mov [r14+rsi+28h],ax
        ],
    ),
    filled: (0x267_90A9, [0x80, 0xBC, 0x3B, 0x89, 0x00, 0x00, 0x00, 0x00]),
    next: (
        0x267_94D4,
        [
            0x48, 0x81, 0xC3, 0x98, 0x00, 0x00, 0x00, // add rbx,98h
            0x48, 0x83, 0xC6, 0x3C, // add rsi,3Ch
        ],
    ),
    arrived: (
        0x267_85D8,
        [0xC4, 0x81, 0x7B, 0x11, 0xB4, 0x08, 0x90, 0x00, 0x00, 0x00],
    ),
    packet_place: (0x267_864A, [0x43, 0x89, 0x44, 0x08, 0x50]),
    packet_turned: (0x267_866A, [0x43, 0x89, 0x44, 0x08, 0x5C]),
    packet_speed: (0x267_8682, [0x43, 0x89, 0x44, 0x08, 0x6C]),
    list_turned: (0x267_87DE, [0x89, 0x44, 0x1F, 0x0C]),
    list_speed: (0x267_87F3, [0x89, 0x44, 0x1F, 0x1C]),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;
    use crate::shared::{SERVER_CAR_BYTES, SERVER_CAR_SPEED, SERVER_CAR_TURNED};

    #[test]
    fn the_bytes_name_the_places_the_mod_reads_and_writes() {
        for traffic in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(traffic.place.goes_to(), Some(traffic.place.thunk));
            let places = jump_target(traffic.place.thunk, &traffic.place_thunk_bytes);
            assert_eq!(places, Some(traffic.places));
            let last = |bytes: &[u8]| bytes.last().copied().map(usize::from);
            // no byte behind the instruction, so no way into the traffic
            assert_eq!((traffic.slots.1[2] >> 6, SLOTS), (0, 0));
            assert_eq!(last(&traffic.slots_end.1), Some(SLOTS + 8));
            assert_eq!(usize::from(traffic.list.1[8]), LIST);
            assert_eq!((traffic.list.1[2] >> 6, SLOT_NUMBER), (0, 0));
            assert_eq!(displacement(&traffic.filled.1, 3), Some(SLOT_FILLED));
            assert_eq!(displacement(&traffic.next.1, 3), Some(SLOT_BYTES));
            assert_eq!(last(&traffic.next.1), Some(SERVER_CAR_BYTES));
            assert_eq!(displacement(&traffic.arrived.1, 6), Some(SLOT_ARRIVED));
            assert_eq!(last(&traffic.packet_place.1), Some(SLOT_PLACE));
            assert_eq!(last(&traffic.packet_turned.1), Some(SLOT_TURNED));
            assert_eq!(last(&traffic.packet_speed.1), Some(SLOT_SPEED));
            assert_eq!(last(&traffic.list_turned.1), Some(SERVER_CAR_TURNED));
            assert_eq!(last(&traffic.list_speed.1), Some(SERVER_CAR_SPEED));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

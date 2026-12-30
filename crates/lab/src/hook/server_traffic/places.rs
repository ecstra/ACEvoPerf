//! Where the physics takes a server's word on one of its traffic cars.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The call that takes a car's packet, with the traffic into `rcx`, the
    /// physics' time in milliseconds into `xmm1` and the packet into `r8`. The
    /// next packet lies `PACKET_BYTES` behind it.
    pub take: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub take_thunk_bytes: [u8; 5],
    pub takes: usize,
    /// In there, the reads of the car's number, `movzx ebp,word [r8+..]`, of
    /// the server's time, `mov rax,[rsi]`, and of the first
    /// numbers of its place and its speed, `mov eax,[rsi+..]`.
    pub number: (usize, [u8; 5]),
    pub sent: (usize, [u8; 3]),
    pub place: (usize, [u8; 3]),
    pub speed: (usize, [u8; 3]),
}

/// A packet, and in it the server's time, an `f64` in milliseconds, the car's
/// place and speed, an `f32` for each axis, and its number, a `u16`.
pub const PACKET_BYTES: usize = 0x40;
pub const PACKET_PLACE: usize = 0x08;
pub const PACKET_SPEED: usize = 0x24;
pub const PACKET_NUMBER: usize = 0x30;
pub const PACKET_SENT: usize = 0x00;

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
    take: CallSpot {
        run: 0x159_4AA3,
        bytes: &[
            0x4C, 0x8B, 0xC3, // mov r8,rbx
            0xC5, 0xF8, 0x28, 0xCF, // vmovaps xmm1,xmm7
            0xE8, 0x83, 0x85, 0xBE, 0xFE, // call
            0x48, 0x83, 0xC3, 0x40, // add rbx,40h
        ],
        call_at: 7,
        thunk: 0x17_D032,
    },
    take_thunk_bytes: [0xE9, 0x49, 0xB5, 0x4F, 0x02],
    takes: 0x267_8580,
    number: (0x267_858F, [0x41, 0x0F, 0xB7, 0x68, 0x30]),
    sent: (0x267_863F, [0x48, 0x8B, 0x06]),
    place: (0x267_87C0, [0x8B, 0x46, 0x08]),
    speed: (0x267_87F0, [0x8B, 0x46, 0x24]),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::jump_target;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for traffic in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(traffic.take.goes_to(), Some(traffic.take.thunk));
            let takes = jump_target(traffic.take.thunk, &traffic.take_thunk_bytes);
            assert_eq!(takes, Some(traffic.takes));
            let last = |bytes: &[u8]| bytes.last().copied().map(usize::from);
            assert_eq!(last(traffic.take.bytes), Some(PACKET_BYTES));
            assert_eq!(last(&traffic.number.1), Some(PACKET_NUMBER));
            // no byte behind the instruction, so the packet's first number
            assert_eq!((traffic.sent.1[2] >> 6, PACKET_SENT), (0, 0));
            assert_eq!(last(&traffic.place.1), Some(PACKET_PLACE));
            assert_eq!(last(&traffic.speed.1), Some(PACKET_SPEED));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

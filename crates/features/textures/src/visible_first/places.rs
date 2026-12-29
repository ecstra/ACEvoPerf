//! Where a pass of the texture streamer sorts what its textures ask for,
//! before it counts its room and grants them from the first on.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The call that sorts the asks. It takes their start, their end, their
    /// count and the rule to sort by, with the streamer in `r13`. The asks of
    /// one texture and level are down to one by then.
    pub sort: CallSpot,
    /// The thunk of that rule, which has the higher rank first and of equal
    /// ranks the coarser level.
    pub rule: usize,
    pub rule_bytes: [u8; 5],
    /// The rule itself, and how it starts.
    pub before: usize,
    pub before_bytes: [u8; 12],

    /// Where the pass has counted its room, in `edi`. It keeps that in its
    /// frame, which its loads are held against later, and notes it in the
    /// streamer. Then it takes each ask it grants off `edi`. No register a
    /// call may change is in use there.
    pub room: usize,
    pub room_bytes: &'static [u8],
    /// The seven bytes among them that note it in the streamer.
    pub room_note_at: usize,
}

/// In a streamed texture, the tiles its load under way still waits for. Read
/// on 0.10.2.
pub const TEXTURE_TILES_PENDING: usize = 0x184;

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
    sort: CallSpot {
        run: 0x218_9712,
        bytes: &[
            0x49, 0x8B, 0x55, 0x58, // mov rdx,[r13+58h], the asks' end
            0x49, 0x8B, 0x4D, 0x50, // mov rcx,[r13+50h], their start
            0x4C, 0x8B, 0xC2, // mov r8,rdx
            0x4C, 0x2B, 0xC1, // sub r8,rcx
            0x49, 0xC1, 0xF8, 0x04, // sar r8,4, their count
            0x4C, 0x8D, 0x0D, 0xE2, 0x55, 0x02, 0xFE, // lea r9, the rule's thunk
            0xE8, 0xA2, 0x22, 0xF8, 0xFD, // call
            0x45, 0x33, 0xF6, // xor r14d,r14d
        ],
        call_at: 25,
        thunk: 0x10_B9D2,
    },
    rule: 0x1A_ED0D,
    rule_bytes: [0xE9, 0xAE, 0xC2, 0xFD, 0x01],
    before: 0x218_AFC0,
    before_bytes: [
        0x0F, 0xB6, 0x42, 0x0A, // movzx eax,byte ptr [rdx+0Ah]
        0x44, 0x0F, 0xB6, 0x41, 0x0A, // movzx r8d,byte ptr [rcx+0Ah]
        0x44, 0x3A, 0xC0, // cmp r8b,al
    ],
    room: 0x218_98E6,
    room_bytes: &[
        0x8B, 0xF9, // mov edi,ecx, none
        0x85, 0xC0, // test eax,eax
        0x0F, 0x4F, 0xF8, // cmovg edi,eax, the room
        0x89, 0x7D, 0x2C, // mov [rbp+2Ch],edi
        0x8B, 0xF1, // mov esi,ecx
        0x45, 0x89, 0xB5, 0x54, 0x01, 0x00, 0x00, // mov [r13+154h],r14d
        0x41, 0x89, 0x95, 0x58, 0x01, 0x00, 0x00, // mov [r13+158h],edx
        0x41, 0x89, 0xBD, 0x5C, 0x01, 0x00, 0x00, // mov [r13+15Ch],edi
        0x45, 0x33, 0xF6, // xor r14d,r14d
    ],
    room_note_at: 26,
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;
    use game::layout;

    use super::*;

    #[test]
    fn the_asks_are_sorted_by_the_rule_the_mod_hands_on() {
        for order in Version::ALL.into_iter().filter_map(Places::of) {
            let sort = &order.sort;
            assert_eq!(sort.goes_to(), Some(sort.thunk));
            // the start and the end of the asks
            assert_eq!(usize::from(sort.bytes[7]), layout::STREAMER_ASKS);
            assert_eq!(usize::from(sort.bytes[3]), layout::STREAMER_ASKS + 8);
            // the rule's address is loaded right before the call
            let from_there = |at: usize, displacement: &[u8]| {
                let displacement = i32::from_le_bytes(displacement.try_into().unwrap());
                at.checked_add_signed(isize::try_from(displacement).unwrap())
            };
            let load = sort.call_at - 7;
            assert_eq!(sort.bytes[load..load + 3], [0x4C, 0x8D, 0x0D]);
            let rule = from_there(sort.run + sort.call_at, &sort.bytes[load + 3..load + 7]);
            assert_eq!(rule, Some(order.rule));
            assert_eq!(order.rule_bytes[0], 0xE9);
            let before = from_there(order.rule + 5, &order.rule_bytes[1..]);
            assert_eq!(before, Some(order.before));
            // the room goes third into the streamer's six counts
            let note = &order.room_bytes[order.room_note_at..order.room_note_at + 7];
            assert_eq!(note[..3], [0x41, 0x89, 0xBD]);
            assert_eq!(displacement(note, 3), Some(layout::STREAMER_BUDGET + 8));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

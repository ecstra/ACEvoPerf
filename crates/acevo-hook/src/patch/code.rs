//! The x64 encodings a patch reads and writes, kept apart from the calls
//! into Windows so they can be tested on plain bytes.

/// The opcode of a near call with a 32 bit displacement.
const CALL_REL32: u8 = 0xE8;

/// An instruction that does nothing, one byte long.
pub const NOP: u8 = 0x90;

/// The room one jump takes.
pub const JUMP_LEN: usize = 16;

/// `mov rax, target`, `jmp rax`, filled up with `int3`. A call in the exe
/// reaches only 2 GB and the mod may sit farther away, so it goes to such a
/// jump nearby, which touches no stack and no argument and so needs no unwind
/// data.
pub fn jump(target: usize) -> [u8; JUMP_LEN] {
    let [t0, t1, t2, t3, t4, t5, t6, t7] = target.to_le_bytes();
    [
        0x48, 0xB8, t0, t1, t2, t3, t4, t5, t6, t7, 0xFF, 0xE0, 0xCC, 0xCC, 0xCC, 0xCC,
    ]
}

/// The displacement a call or jump ending at `next_ip` needs to reach
/// `target`, where it fits in 32 bits.
pub fn rel32(next_ip: usize, target: usize) -> Option<i32> {
    let distance = i128::try_from(target).ok()? - i128::try_from(next_ip).ok()?;
    i32::try_from(distance).ok()
}

/// The five byte call at `site` that goes to `target`, where it reaches.
pub fn call(site: usize, target: usize) -> Option<[u8; 5]> {
    let [d0, d1, d2, d3] = rel32(site.checked_add(5)?, target)?.to_le_bytes();
    Some([CALL_REL32, d0, d1, d2, d3])
}

/// Where the five byte call at `site` goes, where the bytes are one.
pub fn call_target(site: usize, bytes: &[u8; 5]) -> Option<usize> {
    let [CALL_REL32, d0, d1, d2, d3] = *bytes else {
        return None;
    };
    let displacement = i32::from_le_bytes([d0, d1, d2, d3]);
    site.checked_add(5)?
        .checked_add_signed(isize::try_from(displacement).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forward_call_takes_the_distance_from_the_next_instruction() {
        assert_eq!(rel32(0x1000, 0x1100), Some(0x100));
    }

    #[test]
    fn a_backward_call_takes_a_negative_distance() {
        assert_eq!(
            rel32(0x7FF7_E01F_2BD2, 0x7FF7_DE1F_0336),
            Some(-0x0200_289C)
        );
    }

    #[test]
    fn a_target_past_two_gigabytes_cannot_be_reached() {
        assert_eq!(rel32(0x1_0000_0000, 0x1_8000_0000), None);
        assert_eq!(rel32(0x1_8000_0000, 0x1_0000_0000 - 1), None);
    }

    #[test]
    fn the_farthest_targets_still_reach() {
        assert_eq!(rel32(0x1_0000_0000, 0x1_7FFF_FFFF), Some(i32::MAX));
        assert_eq!(rel32(0x1_8000_0000, 0x1_0000_0000), Some(i32::MIN));
    }

    #[test]
    fn a_call_is_read_as_its_target() {
        // The slot loop's call at RVA 0x1E82BCD, to the thunk at RVA 0x180336.
        let bytes = [0xE8, 0x64, 0xD7, 0x2F, 0xFE];
        assert_eq!(call_target(0x1E8_2BCD, &bytes), Some(0x18_0336));
    }

    #[test]
    fn a_call_is_written_as_the_game_has_it() {
        assert_eq!(
            call(0x1E8_2BCD, 0x18_0336),
            Some([0xE8, 0x64, 0xD7, 0x2F, 0xFE])
        );
        assert_eq!(call(0x1_0000_0000, 0x2_0000_0000), None);
        assert_eq!(call(usize::MAX, 0x1000), None);
    }

    #[test]
    fn bytes_that_are_not_a_call_have_no_target() {
        let jump = [0xE9, 0x64, 0xD7, 0x2F, 0xFE];
        assert_eq!(call_target(0x1E8_2BCD, &jump), None);
    }

    #[test]
    fn a_call_and_its_target_round_trip() {
        let site = 0x7FF7_4300_0000;
        let target = 0x7FF7_1234_5678;
        let mut bytes = [0xE8, 0, 0, 0, 0];
        bytes[1..].copy_from_slice(&rel32(site + 5, target).unwrap().to_le_bytes());
        assert_eq!(call_target(site, &bytes), Some(target));
    }
}

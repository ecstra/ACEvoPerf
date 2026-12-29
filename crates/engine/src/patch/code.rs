//! The x64 encodings a patch reads and writes, kept apart from the calls
//! into Windows so they can be tested on plain bytes.

/// The opcodes of a near call and a near jump with a 32 bit displacement.
const CALL_REL32: u8 = 0xE8;
const JUMP_REL32: u8 = 0xE9;

/// An instruction that does nothing, one byte long.
pub const NOP: u8 = 0x90;

/// Instructions that do nothing, one for each length, as Intel's manual names
/// them.
const FILLERS: [&[u8]; 9] = [
    &[NOP],
    &[0x66, 0x90],
    &[0x0F, 0x1F, 0x00],
    &[0x0F, 0x1F, 0x40, 0x00],
    &[0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00],
    &[0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
];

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

/// The five byte jump at `site` that goes to `target`, where it reaches.
pub fn near_jump(site: usize, target: usize) -> Option<[u8; 5]> {
    // it differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] = call(site, target)?;
    Some([JUMP_REL32, d0, d1, d2, d3])
}

/// Where the five byte call at `site` goes, where the bytes are one.
pub fn call_target(site: usize, bytes: &[u8; 5]) -> Option<usize> {
    match *bytes {
        [CALL_REL32, d0, d1, d2, d3] => behind(site, [d0, d1, d2, d3]),
        _ => None,
    }
}

/// Where the five byte jump at `site` goes, where the bytes are one.
pub fn jump_target(site: usize, bytes: &[u8; 5]) -> Option<usize> {
    match *bytes {
        [JUMP_REL32, d0, d1, d2, d3] => behind(site, [d0, d1, d2, d3]),
        _ => None,
    }
}

/// Where a displacement leads from the end of the five bytes at `site`.
fn behind(site: usize, displacement: [u8; 4]) -> Option<usize> {
    let displacement = i32::from_le_bytes(displacement);
    site.checked_add(5)?
        .checked_add_signed(isize::try_from(displacement).ok()?)
}

/// The four bytes `at` in an instruction as the distance they stand for, such
/// as the 0x1B8 of `mov rcx,[rsi+1B8h]`. A place in an object of the game's is
/// held against the instruction it was read from by it.
pub fn displacement(bytes: &[u8], at: usize) -> Option<usize> {
    let distance = bytes.get(at..)?.first_chunk()?;
    usize::try_from(u32::from_le_bytes(*distance)).ok()
}

/// `own` instructions' room with `first` in it, the rest filled up with
/// instructions that do nothing. None where `first` is the longer one.
pub fn in_place_of(own: &[u8], first: &[u8]) -> Option<Vec<u8>> {
    let mut rest = own.len().checked_sub(first.len())?;
    let mut with = first.to_vec();
    for filler in FILLERS.iter().rev() {
        while let Some(shorter) = rest.checked_sub(filler.len()) {
            with.extend_from_slice(filler);
            rest = shorter;
        }
    }
    Some(with)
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
    fn a_near_jump_is_written_and_read_as_a_call_is() {
        let jump = [0xE9, 0x64, 0xD7, 0x2F, 0xFE];
        assert_eq!(near_jump(0x1E8_2BCD, 0x18_0336), Some(jump));
        assert_eq!(jump_target(0x1E8_2BCD, &jump), Some(0x18_0336));
        assert_eq!(near_jump(0x1_0000_0000, 0x2_0000_0000), None);
        let call = [0xE8, 0x64, 0xD7, 0x2F, 0xFE];
        assert_eq!(jump_target(0x1E8_2BCD, &call), None);
    }

    #[test]
    fn the_room_of_what_gives_way_is_filled_to_its_last_byte() {
        let first = [0xE8, 1, 2, 3, 4];
        assert_eq!(in_place_of(&[0; 5], &first), Some(first.to_vec()));
        assert_eq!(
            in_place_of(&[0; 7], &first),
            Some(vec![0xE8, 1, 2, 3, 4, 0x66, 0x90])
        );
        assert_eq!(
            in_place_of(&[0; 10], &first),
            Some(vec![0xE8, 1, 2, 3, 4, 0x0F, 0x1F, 0x44, 0x00, 0x00])
        );
        // the longest filler there is, and then one byte more
        let with = in_place_of(&[0; 15], &first).unwrap();
        assert_eq!(with.len(), 15);
        assert_eq!(with[5..], [FILLERS[8], &[NOP]].concat());
        assert_eq!(in_place_of(&[0; 4], &first), None);
    }

    #[test]
    fn a_distance_is_read_out_of_its_instruction() {
        // mov rcx,[rsi+1B8h]
        let load = [0x48, 0x8B, 0x8E, 0xB8, 0x01, 0x00, 0x00];
        assert_eq!(displacement(&load, 3), Some(0x1B8));
        assert_eq!(displacement(&load, 4), None);
        assert_eq!(displacement(&load, 9), None);
    }

    #[test]
    fn each_filler_is_as_long_as_its_place_says() {
        for (length, filler) in (1..).zip(FILLERS) {
            assert_eq!(filler.len(), length);
        }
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

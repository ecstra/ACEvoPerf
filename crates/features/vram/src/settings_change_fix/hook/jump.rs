//! The jumps the remaking's calls are pointed at.

use engine::patch::code::{JUMP_LEN, jump};

pub(super) const BUILD_AT: usize = 0;
pub(super) const REMAINDER_AT: usize = JUMP_LEN;

/// The length of the two jumps.
pub(super) const CAVE_LEN: usize = 2 * JUMP_LEN;

/// The jumps to `targets`, in the order of the places above.
pub(super) fn cave(targets: [usize; 2]) -> Vec<u8> {
    targets.into_iter().flat_map(jump).collect()
}

#[cfg(test)]
mod tests {
    use engine::patch::{Cave, Image};

    use super::*;

    #[test]
    fn a_jump_loads_its_target_and_goes_there() {
        assert_eq!(
            jump(0x7FF7_1122_3344),
            [
                0x48, 0xB8, 0x44, 0x33, 0x22, 0x11, 0xF7, 0x7F, 0x00, 0x00, 0xFF, 0xE0, 0xCC, 0xCC,
                0xCC, 0xCC
            ]
        );
    }

    extern "system-unwind" fn first(one: usize, two: usize, three: usize) -> usize {
        one * 100 + two * 10 + three
    }
    extern "system-unwind" fn second(one: usize, two: usize, three: usize) -> usize {
        1000 + first(one, two, three)
    }

    #[test]
    fn each_place_reaches_its_own_function_with_its_arguments() {
        type Three = extern "system-unwind" fn(usize, usize, usize) -> usize;
        let cave = Cave::reserve(Image::main().unwrap(), CAVE_LEN).unwrap();
        let functions: [Three; 2] = [first, second];
        let code = super::cave(functions.map(|function| function as usize));
        assert_eq!(code.len(), CAVE_LEN);
        cave.fill(&code).unwrap();
        for (at, expected) in [(BUILD_AT, 123), (REMAINDER_AT, 1123)] {
            // SAFETY: the cave holds a jump to a function of this type at each place, and lives as long as the process.
            let through = unsafe { std::mem::transmute::<usize, Three>(cave.address() + at) };
            assert_eq!(through(1, 2, 3), expected);
        }
    }
}

//! The jumps the remaking's calls are pointed at, since a call in the exe
//! reaches only 2 GB and the mod may sit farther away. Each jump touches no
//! stack and no argument, so it needs no unwind data.

/// The room one jump takes.
const JUMP_LEN: usize = 16;

pub(super) const FREE_QUEUE_AT: usize = 0;
pub(super) const DESTROY_AT: usize = JUMP_LEN;
pub(super) const BUILD_AT: usize = 2 * JUMP_LEN;
pub(super) const REMAINDER_AT: usize = 3 * JUMP_LEN;

/// The length of the four jumps.
pub(super) const CAVE_LEN: usize = 4 * JUMP_LEN;

/// The jumps to `targets`, in the order of the places above.
pub(super) fn cave(targets: [usize; 4]) -> Vec<u8> {
    targets.into_iter().flat_map(jump).collect()
}

/// `mov rax, target`, `jmp rax`, filled up with `int3`.
fn jump(target: usize) -> [u8; JUMP_LEN] {
    let [t0, t1, t2, t3, t4, t5, t6, t7] = target.to_le_bytes();
    [
        0x48, 0xB8, t0, t1, t2, t3, t4, t5, t6, t7, 0xFF, 0xE0, 0xCC, 0xCC, 0xCC, 0xCC,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch::{Cave, Image};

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
    extern "system-unwind" fn third(one: usize, two: usize, three: usize) -> usize {
        2000 + first(one, two, three)
    }
    extern "system-unwind" fn fourth(one: usize, two: usize, three: usize) -> usize {
        3000 + first(one, two, three)
    }

    #[test]
    fn each_place_reaches_its_own_function_with_its_arguments() {
        type Three = extern "system-unwind" fn(usize, usize, usize) -> usize;
        let cave = Cave::reserve(Image::main().unwrap(), CAVE_LEN).unwrap();
        let functions: [Three; 4] = [first, second, third, fourth];
        let code = super::cave(functions.map(|function| function as usize));
        assert_eq!(code.len(), CAVE_LEN);
        cave.fill(&code).unwrap();
        for (at, expected) in [
            (FREE_QUEUE_AT, 123),
            (DESTROY_AT, 1123),
            (BUILD_AT, 2123),
            (REMAINDER_AT, 3123),
        ] {
            // SAFETY: the cave holds a jump to a function of this type at each place, and lives as long as the process.
            let through = unsafe { std::mem::transmute::<usize, Three>(cave.address() + at) };
            assert_eq!(through(1, 2, 3), expected);
        }
    }
}

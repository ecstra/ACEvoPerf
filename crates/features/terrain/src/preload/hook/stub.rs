//! The cave the laying out of the ground goes through. Its first part jumps
//! on to the mod's count of the pieces at work. Its second takes the place of
//! the instruction that loads the lists' length into `edi` as a ground is
//! made, and marks that one was. Its third takes the place of the comparing
//! of the second kind with three, and compares with a number of the mod's.

use engine::patch::code;

/// Where the parts start in the cave.
pub(super) const MADE_AT: usize = code::JUMP_LEN;
pub(super) const SECOND_KIND_AT: usize = MADE_AT + 23;
pub(super) const LEN: usize = SECOND_KIND_AT + 24;

/// Where the cave's code goes and what it reads and writes, all addresses.
#[derive(Clone, Copy, Debug)]
pub(super) struct Places {
    pub(super) count: usize,
    /// A byte that is set to 1 as a ground is made, and where the game goes
    /// on from there.
    pub(super) made: usize,
    pub(super) after_made: usize,
    /// The most pieces of the second kind, a `u32`, and where the game goes
    /// on with a further one and without.
    pub(super) most: usize,
    pub(super) one_more: usize,
    pub(super) enough: usize,
}

/// The cave's bytes at the address `at`, or none where a place is out of a
/// jump's reach. In both of the last two parts the game has no use for `rax`,
/// since a call of its own comes right before or right behind.
pub(super) fn cave(at: usize, length: u8, places: &Places) -> Option<Vec<u8>> {
    let mut cave = code::jump(places.count).to_vec();
    let jump = |end: usize, to: usize| {
        let next = at.checked_add(end)?;
        Some(code::rel32(next, to)?.to_le_bytes())
    };
    cave.extend([0x48, 0xB8]); // mov rax, imm64
    cave.extend(places.made.to_le_bytes());
    cave.extend([0xC6, 0x00, 0x01]); // mov byte ptr [rax], 1
    cave.extend([0xBF, length, 0x00, 0x00, 0x00]); // mov edi, imm32
    cave.push(0xE9); // jmp
    cave.extend(jump(SECOND_KIND_AT, places.after_made)?);
    cave.extend([0x48, 0xB8]); // mov rax, imm64
    cave.extend(places.most.to_le_bytes());
    cave.extend([0x44, 0x3B, 0x28]); // cmp r13d, [rax]
    cave.extend([0x0F, 0x8D]); // jge
    cave.extend(jump(LEN - 5, places.enough)?);
    cave.push(0xE9); // jmp
    cave.extend(jump(LEN, places.one_more)?);
    Some(cave)
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use engine::patch::{Cave, Image};

    use super::*;

    extern "system" fn count(list: usize) -> i32 {
        i32::try_from(list + 1).unwrap()
    }

    /// Stands in for the game's code around both parts.
    const AS_MADE: [u8; 10] = [
        0x57, // push rdi
        0xE9, 0, 0, 0, 0, // jmp to the part
        0x89, 0xF8, // mov eax, edi
        0x5F, // pop rdi
        0xC3, // ret
    ];
    const SECOND_KIND: [u8; 22] = [
        0x41, 0x55, // push r13
        0x41, 0x89, 0xCD, // mov r13d, ecx
        0xE9, 0, 0, 0, 0, // jmp to the part
        0xB8, 1, 0, 0, 0, // mov eax, 1
        0x41, 0x5D, // pop r13
        0xC3, // ret
        0x31, 0xC0, // xor eax, eax
        0x41, 0x5D, // pop r13, and the ret is the byte behind
    ];

    /// The cave with both stand ins behind it.
    fn filled(made: *mut u8, most: *mut u32) -> Cave {
        let len = LEN + AS_MADE.len() + SECOND_KIND.len() + 1;
        let cave = Cave::reserve(Image::main().unwrap(), len).unwrap();
        let (as_made, second_kind) = (cave.address() + LEN, cave.address() + LEN + AS_MADE.len());
        let places = Places {
            count: (count as extern "system" fn(usize) -> i32) as usize,
            made: made.expose_provenance(),
            after_made: as_made + 6,
            most: most.expose_provenance(),
            one_more: second_kind + 10,
            enough: second_kind + 18,
        };
        let mut code = super::cave(cave.address(), 16, &places).unwrap();
        assert_eq!(code.len(), LEN);
        let to = |next: usize, part: usize| {
            code::rel32(next, cave.address() + part)
                .unwrap()
                .to_le_bytes()
        };
        let mut stand_in = AS_MADE;
        stand_in[2..6].copy_from_slice(&to(as_made + 6, MADE_AT));
        code.extend(stand_in);
        let mut stand_in = SECOND_KIND;
        stand_in[6..10].copy_from_slice(&to(second_kind + 10, SECOND_KIND_AT));
        code.extend(stand_in);
        code.push(0xC3);
        cave.fill(&code).unwrap();
        cave
    }

    /// The code at `at`, which takes a number and answers one.
    fn function(at: usize) -> extern "system" fn(usize) -> i32 {
        // SAFETY: every caller names the start of a function above that takes one number and answers one.
        unsafe { std::mem::transmute::<usize, extern "system" fn(usize) -> i32>(at) }
    }

    #[test]
    fn a_ground_is_marked_as_it_is_made_and_its_lists_get_the_length() {
        let (mut made, mut most) = (0, 3);
        let mark = &raw mut made;
        let cave = filled(mark, &raw mut most);
        assert_eq!(function(cave.address() + LEN)(0), 16);
        // SAFETY: the mark is the test's own, and the code that wrote it has returned.
        assert_eq!(unsafe { ptr::read_volatile(mark) }, 1);
    }

    #[test]
    fn the_second_kind_stops_at_the_mod_s_number() {
        let (mut made, mut most) = (0, 3);
        let number = &raw mut most;
        let cave = filled(&raw mut made, number);
        let one_more = function(cave.address() + LEN + AS_MADE.len());
        for (most, at_work, answer) in [
            (3, 0, 1),
            (3, 2, 1),
            (3, 3, 0),
            (15, 3, 1),
            (15, 14, 1),
            (15, 15, 0),
            (15, 16, 0),
        ] {
            // SAFETY: the number is the test's own, and no code reads it right now.
            unsafe { ptr::write_volatile(number, most) };
            assert_eq!(one_more(at_work), answer, "{at_work} of {most}");
        }
    }

    #[test]
    fn a_count_goes_on_to_the_mod() {
        let (mut made, mut most) = (0, 3);
        let cave = filled(&raw mut made, &raw mut most);
        assert_eq!(function(cave.address())(41), 42);
    }

    #[test]
    fn a_place_out_of_reach_gives_no_code() {
        let near = Places {
            count: 1,
            made: 2,
            after_made: 0x1000,
            most: 3,
            one_more: 0x1000,
            enough: 0x1000,
        };
        let far = 0x1_0000_0000;
        assert!(cave(0x2000, 16, &near).is_some());
        for places in [
            Places {
                after_made: far,
                ..near
            },
            Places {
                one_more: far,
                ..near
            },
            Places {
                enough: far,
                ..near
            },
        ] {
            assert_eq!(cave(0x2000, 16, &places), None, "{places:?}");
        }
    }
}

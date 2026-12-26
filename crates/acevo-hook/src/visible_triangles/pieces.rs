//! Has a depth pass of few draws cut in two, as the game cuts one of many.
//!
//! A piece has a list of its own, with nothing but the pass's draws in it. A
//! pass that is not cut is recorded into the list its preparing is in, where
//! the card works out how many things each draw has. The check asks for its
//! work behind that and before the first draw, which there is no place for
//! within one list.

use crate::patch::code;

/// From how many draws on the game cuts a pass by itself.
const MANY: u32 = 0x200;

/// Where the game goes on.
pub(super) struct Exits {
    /// With a pass that is not cut.
    pub(super) uncut: usize,
    /// With one it counts the pieces of itself.
    pub(super) counted: usize,
    /// With the number of pieces in `edi`.
    pub(super) taken: usize,
}

pub(super) const JUMP: u8 = 0xE9;
pub(super) const STUB_LEN: usize = 44;

/// The question in place of the game's, for a stub that lies at `at`. The
/// pass is in `r14` and the number of its draws in `r13d`, and it changes
/// nothing but `edi`, the number of pieces, and the flags.
pub(super) fn stub(at: usize, exits: &Exits) -> Option<Vec<u8>> {
    const LESS: [u8; 2] = [0x0F, 0x8C];
    let mut code = Vec::with_capacity(STUB_LEN);
    let go = |code: &mut Vec<u8>, jump: &[u8], to: usize| {
        code.extend(jump);
        let next = at.checked_add(code.len())?.checked_add(4)?;
        code.extend(code::rel32(next, to)?.to_le_bytes());
        Some(())
    };
    let many = MANY.to_le_bytes();
    code.extend([0x41, 0x81, 0xFD]); // cmp r13d, MANY
    code.extend(many);
    code.extend([0x7C, 0x05]); // jl past the next
    go(&mut code, &[JUMP], exits.counted)?;
    code.extend([0x41, 0x83, 0x3E, 0x01]); // cmp dword ptr [r14], 1
    go(&mut code, &[0x0F, 0x87], exits.uncut)?; // ja, neither of the depth passes
    code.extend([0x41, 0x83, 0xFD, 0x02]); // cmp r13d, 2
    go(&mut code, &LESS, exits.uncut)?;
    code.extend([0xBF, 0x02, 0x00, 0x00, 0x00]); // mov edi, 2
    go(&mut code, &[JUMP], exits.taken)?;
    Some(code)
}

#[cfg(test)]
mod tests {
    use std::arch::asm;

    use super::*;
    use crate::patch::{Cave, Image};

    /// Ends of the stub's, each of which says which it is.
    const UNCUT: usize = 64;
    const COUNTED: usize = 80;
    const TAKEN: usize = 96;

    /// Runs the stub for a pass of this kind with so many draws. Answers
    /// where it went on and with how many pieces.
    fn asked(kind: i32, draws: i32) -> (usize, i32) {
        let cave = Cave::reserve(Image::main().unwrap(), 112).unwrap();
        let at = cave.address();
        let exits = Exits {
            uncut: at + UNCUT,
            counted: at + COUNTED,
            taken: at + TAKEN,
        };
        let mut code = stub(at, &exits).unwrap();
        assert_eq!(code.len(), STUB_LEN);
        for end in [UNCUT, COUNTED, TAKEN] {
            code.resize(end, 0xCC);
            // mov eax, end and ret
            code.push(0xB8);
            code.extend(u32::try_from(end).unwrap().to_le_bytes());
            code.push(0xC3);
        }
        cave.fill(&code).unwrap();
        let (went, pieces): (usize, i32);
        // SAFETY: the stub reads the kind and touches neither the stack nor another register than `edi` and, at the test's own ends, `eax`.
        unsafe {
            asm!(
                "call {cave}",
                cave = in(reg) at,
                in("r14") &raw const kind,
                in("r13") i64::from(draws),
                inout("edi") 1 => pieces,
                out("rax") went,
            );
        }
        (went, pieces)
    }

    #[test]
    fn a_depth_pass_of_few_draws_is_cut_in_two() {
        for (kind, draws, expected) in [
            // both depth passes
            (0, 2, (TAKEN, 2)),
            (0, 511, (TAKEN, 2)),
            (1, 200, (TAKEN, 2)),
            // one draw is no two pieces
            (0, 1, (UNCUT, 1)),
            (1, 0, (UNCUT, 1)),
            // of many the game counts the pieces, whatever the pass
            (0, 512, (COUNTED, 1)),
            (1, 3_000, (COUNTED, 1)),
            (10, 512, (COUNTED, 1)),
            // and all other passes stay as they are
            (2, 511, (UNCUT, 1)),
            (10, 200, (UNCUT, 1)),
            (-1, 200, (UNCUT, 1)),
        ] {
            assert_eq!(asked(kind, draws), expected, "{draws} draws of {kind}");
        }
    }
}

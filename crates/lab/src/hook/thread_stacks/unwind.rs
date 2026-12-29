//! One step out of a function, by the tables a program carries for each of
//! its functions. They say what the function's start did to the stack and to
//! the registers, and a step out undoes that. Windows does the same for an
//! exception and reads wherever a register points, which ended the game once.
//! Here every address is asked for first, and one that cannot be had ends the
//! walk.

/// The registers a function gives back as it found them, among all, by the
/// numbers the tables and the processor have for them.
pub(super) const STACK: usize = 4;
pub(super) const ALL: usize = 16;

/// The most parts of one function whose tables are followed.
const MOST_PARTS: usize = 32;

/// The longest end of a function, a giving back of the stack, eight
/// registers and a jump.
const LONGEST_END: usize = 32;

/// Where a thread is, and its registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Registers {
    pub at: u64,
    pub own: [u64; ALL],
}

/// What a walk reads.
pub(super) trait Memory {
    /// Fills `bytes` from anywhere in the process, or answers that it cannot.
    fn read(&self, at: u64, bytes: &mut [u8]) -> bool;

    /// A word of the thread's own stack.
    fn stack(&self, at: u64) -> Option<u64>;

    /// The base of the module that has code at `at`, and what its tables have
    /// for it.
    fn entry(&self, at: u64) -> Option<(u64, Entry)>;
}

/// What the tables have for one part of a function, each a distance from the
/// base of its module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub start: u32,
    pub end: u32,
    pub data: u32,
}

impl Entry {
    const BYTES: usize = 12;

    /// The one at `at`.
    pub(super) fn read(memory: &impl Memory, at: u64) -> Option<Entry> {
        let mut bytes = [0; Entry::BYTES];
        if !memory.read(at, &mut bytes) {
            return None;
        }
        let [start, end, data] = *bytes.as_chunks().0 else {
            return None;
        };
        let [start, end, data] = [start, end, data].map(u32::from_le_bytes);
        Some(Entry { start, end, data })
    }

    /// Whether a jump to `to` from this part of a function in the module at
    /// `base` ends the function. One to another of its parts does not, and
    /// one to where it starts does, since it is called anew that way.
    fn is_left_for(self, base: u64, to: u64, memory: &impl Memory) -> bool {
        let first = self.first_part(base, memory).map(|first| first.start);
        let start = first.map(|start| base.wrapping_add(u64::from(start)));
        if start == Some(to) {
            return true;
        }
        let into = to.wrapping_sub(base);
        if (u64::from(self.start)..u64::from(self.end)).contains(&into) {
            return false;
        }
        let there = memory
            .entry(to)
            .and_then(|(base, entry)| entry.first_part(base, memory));
        first.is_none() || there.map(|there| there.start) != first
    }

    /// The part the function starts with.
    fn first_part(self, base: u64, memory: &impl Memory) -> Option<Entry> {
        let mut part = self;
        for _ in 0..MOST_PARTS {
            let next = if part.data & 1 == 1 {
                base.checked_add(u64::from(part.data & !1))?
            } else {
                match Info::read(memory, base.checked_add(u64::from(part.data))?)?.next {
                    Some(next) => next,
                    None => return Some(part),
                }
            };
            part = Entry::read(memory, next)?;
        }
        None
    }
}

impl Registers {
    /// Takes them back to what they are after the return from a function
    /// without tables, which keeps nothing on the stack.
    pub(super) fn step_out_of_a_leaf(&mut self, memory: &impl Memory) -> Option<()> {
        self.at = memory.stack(self.top())?;
        self.give_back(8);
        Some(())
    }

    /// Takes them back to what they are after the return from the function of
    /// `entry`, whose module lies at `base`. Only the innermost one can be
    /// inside its own end.
    pub(super) fn step_out(
        &mut self,
        base: u64,
        entry: Entry,
        innermost: bool,
        memory: &impl Memory,
    ) -> Option<()> {
        if innermost && let Some(after) = self.end(base, entry, memory) {
            *self = after;
            return Some(());
        }
        let (mut part, mut frame) = (entry, None);
        for _ in 0..MOST_PARTS {
            // a table may only name another one
            if part.data & 1 == 1 {
                let named = base.checked_add(u64::from(part.data & !1))?;
                part = Entry::read(memory, named)?;
                continue;
            }
            let table = Info::read(memory, base.checked_add(u64::from(part.data))?)?;
            // a part that lies before the function's start counts as far behind it
            let into = self
                .at
                .wrapping_sub(base.checked_add(u64::from(part.start))?);
            let frame = *frame.get_or_insert_with(|| table.frame(self, into));
            if table.undo(self, into, frame, memory)? == Undone::Interrupt {
                return Some(());
            }
            let Some(next) = table.next else {
                return self.step_out_of_a_leaf(memory);
            };
            part = Entry::read(memory, next)?;
        }
        None
    }

    /// What they are after the return where the thread is in the end of its
    /// function, a giving back of the stack, of registers and the return or a
    /// jump to another function. The tables do not have that, so it is read
    /// from the code.
    fn end(&self, base: u64, entry: Entry, memory: &impl Memory) -> Option<Registers> {
        let mut code = [0; LONGEST_END];
        if !memory.read(self.at, &mut code) {
            return None;
        }
        let mut after = *self;
        let mut rest = after.give_back_by_code(&code);
        loop {
            let (number, behind) = match rest {
                [own @ 0x58..=0x5F, behind @ ..] => (own & 7, behind),
                [0x41, own @ 0x58..=0x5F, behind @ ..] => ((own & 7) + 8, behind),
                _ => break,
            };
            let held = memory.stack(after.top())?;
            *after.own.get_mut(usize::from(number))? = held;
            after.give_back(8);
            rest = behind;
        }
        let leaves = |far: i64, long: u64| {
            let gone = LONGEST_END.checked_sub(rest.len());
            let gone = gone.and_then(|gone| u64::try_from(gone).ok());
            gone.is_some_and(|gone| {
                let next = self.at.wrapping_add(gone).wrapping_add(long);
                entry.is_left_for(base, next.wrapping_add_signed(far), memory)
            })
        };
        let over = match *rest {
            [0xC3 | 0xC2, ..] | [0xF3, 0xC3, ..] | [0xFF, 0x25, ..] => true,
            [0x48, 0xFF, kind, ..] => kind >> 3 & 7 == 4,
            [0xEB, far, ..] => leaves(i64::from(far.cast_signed()), 2),
            [0xE9, a, b, c, d, ..] => leaves(i64::from(i32::from_le_bytes([a, b, c, d])), 5),
            _ => false,
        };
        if !over {
            return None;
        }
        after.step_out_of_a_leaf(memory)?;
        Some(after)
    }

    /// Follows the instruction that gives a function's own room back, where
    /// `code` starts with one, and answers the code behind it.
    fn give_back_by_code<'a>(&mut self, code: &'a [u8]) -> &'a [u8] {
        let own = |number: u8, extended: bool| {
            let number = usize::from(number & 7) + if extended { 8 } else { 0 };
            self.own.get(number).copied().unwrap_or_default()
        };
        let (top, behind) = match *code {
            // add rsp
            [0x48, 0x83, 0xC4, more, ref behind @ ..] => {
                let more = i64::from(more.cast_signed());
                (self.top().wrapping_add_signed(more), behind)
            }
            [0x48, 0x81, 0xC4, a, b, c, d, ref behind @ ..] => {
                let more = i64::from(i32::from_le_bytes([a, b, c, d]));
                (self.top().wrapping_add_signed(more), behind)
            }
            // lea rsp from the register that holds the frame
            [
                rex @ (0x48 | 0x49),
                0x8D,
                from @ (0x60..=0x63 | 0x65..=0x67),
                more,
                ref behind @ ..,
            ] => {
                let more = i64::from(more.cast_signed());
                (own(from, rex == 0x49).wrapping_add_signed(more), behind)
            }
            [
                rex @ (0x48 | 0x49),
                0x8D,
                from @ (0xA0..=0xA3 | 0xA5..=0xA7),
                a,
                b,
                c,
                d,
                ref behind @ ..,
            ] => {
                let more = i64::from(i32::from_le_bytes([a, b, c, d]));
                (own(from, rex == 0x49).wrapping_add_signed(more), behind)
            }
            _ => return code,
        };
        self.set_top(top);
        behind
    }

    /// The top of the stack.
    pub(super) fn top(&self) -> u64 {
        self.own[STACK]
    }

    fn set_top(&mut self, to: u64) {
        self.own[STACK] = to;
    }

    fn give_back(&mut self, bytes: u64) {
        self.set_top(self.top().wrapping_add(bytes));
    }
}

/// How the undoing of a function's start ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Undone {
    /// The way back lies on top of the stack.
    Call,
    /// The processor itself had put the way back and the stack there, and
    /// both are taken from it.
    Interrupt,
}

/// The table of one part of a function.
struct Info {
    /// The register that holds the frame, where one does, and how far above
    /// the frame it points, in 16 bytes.
    register: u8,
    above: u8,
    /// What the start does, the last thing first, two bytes each, the second
    /// of which says what and with which register.
    steps: [[u8; 2]; 255],
    count: usize,
    /// Whether the last six bits that say what a step is have their newer
    /// meaning.
    newer: bool,
    /// Where the next part's entry lies.
    next: Option<u64>,
}

impl Info {
    fn read(memory: &impl Memory, at: u64) -> Option<Info> {
        let mut head = [0; 4];
        if !memory.read(at, &mut head) {
            return None;
        }
        let [kind, _, count, frame] = head;
        let newer = match kind & 7 {
            1 => false,
            2 => true,
            _ => return None,
        };
        let steps_at = at.checked_add(4)?;
        let count = usize::from(count);
        let mut steps = [[0; 2]; 255];
        let read = steps.get_mut(..count)?;
        // Windows is never asked for nothing
        if count != 0 && !memory.read(steps_at, read.as_flattened_mut()) {
            return None;
        }
        // the steps take an even number of places
        let behind = u64::try_from(count.next_multiple_of(2)).ok()?;
        let behind = steps_at.checked_add(behind.checked_mul(2)?)?;
        let goes_on = kind >> 3 & 4 != 0;
        Some(Info {
            register: frame & 15,
            above: frame >> 4,
            steps,
            count,
            newer,
            next: goes_on.then_some(behind),
        })
    }

    /// Each step, with how far into the function it is done, what it is, its
    /// register and the two places behind it.
    fn steps(&self) -> impl Iterator<Item = Option<Step>> {
        let steps = self.steps.get(..self.count).unwrap_or_default();
        let mut next = 0;
        std::iter::from_fn(move || {
            let [done, what] = *steps.get(next)?;
            let (kind, number) = (what & 15, what >> 4);
            let places = match kind {
                0 | 2 | 3 | 10 => 1,
                1 if number == 0 => 2,
                1 | 5 | 9 => 3,
                4 | 8 => 2,
                6 if self.newer => 1,
                7 if self.newer => 2,
                _ => {
                    next = usize::MAX;
                    return Some(None);
                }
            };
            let place = |behind: usize| {
                let at = next.checked_add(behind)?;
                steps.get(at).copied().map(u16::from_le_bytes)
            };
            let step = Step {
                done,
                kind,
                number,
                near: place(1).unwrap_or_default(),
                far: place(2).unwrap_or_default(),
            };
            next = next.saturating_add(places);
            Some(Some(step))
        })
    }

    /// What the function's places are counted from, `into` bytes into it. The
    /// register has it once the step that sets it is done, and a part that
    /// goes on with another has that step there.
    fn frame(&self, registers: &Registers, into: u64) -> u64 {
        let set = self.register != 0
            && (self.next.is_some()
                || self
                    .steps()
                    .flatten()
                    .any(|step| step.kind == 3 && into >= u64::from(step.done)));
        if set {
            self.frame_by_register(registers)
        } else {
            registers.top()
        }
    }

    fn frame_by_register(&self, registers: &Registers) -> u64 {
        let held = registers.own.get(usize::from(self.register));
        let above = u64::from(self.above).wrapping_mul(16);
        held.copied().unwrap_or_default().wrapping_sub(above)
    }

    /// Undoes what the function's start had done `into` bytes into it.
    fn undo(
        &self,
        registers: &mut Registers,
        into: u64,
        frame: u64,
        memory: &impl Memory,
    ) -> Option<Undone> {
        for step in self.steps() {
            let step = step?;
            if into < u64::from(step.done) {
                continue;
            }
            let number = usize::from(step.number);
            let long = (u64::from(step.far) << 16).wrapping_add(u64::from(step.near));
            match step.kind {
                // push
                0 => {
                    let held = memory.stack(registers.top())?;
                    *registers.own.get_mut(number)? = held;
                    registers.give_back(8);
                }
                1 if number == 0 => registers.give_back(u64::from(step.near).wrapping_mul(8)),
                1 => registers.give_back(long),
                2 => registers.give_back(u64::from(step.number).wrapping_mul(8).wrapping_add(8)),
                3 => {
                    let frame = self.frame_by_register(registers);
                    registers.set_top(frame);
                }
                // a register kept without a push
                4 | 5 => {
                    let far = if step.kind == 4 {
                        u64::from(step.near).wrapping_mul(8)
                    } else {
                        long
                    };
                    *registers.own.get_mut(number)? = memory.stack(frame.wrapping_add(far))?;
                }
                10 => {
                    // with a number of the fault below it or without
                    let from = registers
                        .top()
                        .wrapping_add(if number == 0 { 0 } else { 8 });
                    let at = memory.stack(from)?;
                    let top = memory.stack(from.wrapping_add(24))?;
                    registers.at = at;
                    registers.set_top(top);
                    return Some(Undone::Interrupt);
                }
                // registers of other kinds, which no walk needs, and where the ends lie
                _ => {}
            }
        }
        Some(Undone::Call)
    }
}

/// One step of a function's start.
struct Step {
    done: u8,
    kind: u8,
    number: u8,
    near: u16,
    far: u16,
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// Where the made up module, its tables and the stack lie.
    const BASE: u64 = 0x1_4000_0000;
    const TABLES: u32 = 0x5000;
    const TOP: u64 = 0x9000;

    const BACK: u64 = 0xBAC4;

    #[derive(Default)]
    struct Made {
        bytes: HashMap<u64, u8>,
        stack: HashMap<u64, u64>,
        entries: Vec<Entry>,
    }

    impl Memory for Made {
        fn read(&self, at: u64, bytes: &mut [u8]) -> bool {
            if bytes.is_empty() {
                return false;
            }
            for (at, byte) in (at..).zip(bytes) {
                match self.bytes.get(&at) {
                    Some(held) => *byte = *held,
                    None => return false,
                }
            }
            true
        }

        fn stack(&self, at: u64) -> Option<u64> {
            self.stack.get(&at).copied()
        }

        fn entry(&self, at: u64) -> Option<(u64, Entry)> {
            let into = u32::try_from(at - BASE).unwrap();
            let mut entries = self.entries.iter();
            let found = entries.find(|entry| (entry.start..entry.end).contains(&into))?;
            Some((BASE, *found))
        }
    }

    impl Made {
        fn put(&mut self, at: u64, bytes: &[u8]) {
            self.bytes.extend((at..).zip(bytes.iter().copied()));
        }

        /// A table, of so long a start, the frame's register and steps.
        fn table(&mut self, at: u32, head: [u8; 4], steps: &[[u8; 2]]) {
            let at = BASE + u64::from(at);
            self.put(at, &head);
            self.put(at + 4, steps.as_flattened());
        }
    }

    const FUNCTION: Entry = Entry {
        start: 0x1000,
        end: 0x1800,
        data: TABLES,
    };

    /// A thread so far into the function, with the numbers 100 and up in its
    /// registers.
    fn thread(into: u64) -> Registers {
        let mut own: [u64; ALL] = std::array::from_fn(|number| 100 + number as u64);
        own[STACK] = TOP;
        Registers {
            at: BASE + u64::from(FUNCTION.start) + into,
            own,
        }
    }

    /// After the step, the way back, the top of the stack above where it was
    /// and the registers that changed.
    type After = (u64, u64, Vec<(usize, u64)>);

    fn after(registers: Registers) -> After {
        let changed = registers
            .own
            .into_iter()
            .enumerate()
            .filter(|&(number, held)| number != STACK && held != 100 + number as u64)
            .collect();
        (registers.at, registers.top().wrapping_sub(TOP), changed)
    }

    fn out(made: &Made, into: u64) -> Option<After> {
        let mut registers = thread(into);
        registers.step_out(BASE, FUNCTION, false, made)?;
        Some(after(registers))
    }

    #[test]
    fn a_function_s_start_is_undone_as_far_as_it_got() {
        let mut made = Made::default();
        // push rbx, push rdi, push r12, sub rsp,40h
        let steps = [[12, 0x72], [8, 0xC0], [6, 0x70], [5, 0x30]];
        made.table(TABLES, [1, 12, 4, 0], &steps);
        made.stack = [
            (TOP, 7),
            (TOP + 8, 8),
            (TOP + 16, 9),
            (TOP + 24, BACK),
            (TOP + 0x40, 1),
            (TOP + 0x48, 2),
            (TOP + 0x50, 3),
            (TOP + 0x58, BACK),
        ]
        .into();
        let whole = Some((BACK, 0x60, vec![(3, 3), (7, 2), (12, 1)]));
        assert_eq!(out(&made, 0x100), whole);
        assert_eq!(out(&made, 12), whole);
        // before the room is made, and before any but the first push
        assert_eq!(
            out(&made, 8),
            Some((BACK, 0x20, vec![(3, 9), (7, 8), (12, 7)]))
        );
        assert_eq!(out(&made, 5), Some((8, 16, vec![(3, 7)])));
        assert_eq!(out(&made, 0), Some((7, 8, vec![])));
        // a stack that ends before the way back ends the walk
        made.stack.remove(&(TOP + 0x58));
        assert_eq!(out(&made, 0x100), None);
        made.stack.remove(&(TOP + 0x48));
        assert_eq!(out(&made, 0x100), None);
    }

    #[test]
    fn large_rooms_and_registers_kept_without_a_push_are_undone() {
        let mut made = Made::default();
        // sub rsp,2008h, with rsi and r15 kept in it
        let steps = [
            [20, 0xF5],
            [0x00, 0x10],
            [0x00, 0x00],
            [15, 0x64],
            [0x02, 0x00],
            [7, 0x01],
            [0x01, 0x04],
        ];
        made.table(TABLES, [1, 20, 7, 0], &steps);
        made.stack = [
            (TOP + 0x10, 61),
            (TOP + 0x1000, 151),
            (TOP + 0x2008, BACK),
            (TOP, 5),
        ]
        .into();
        assert_eq!(
            out(&made, 0x40),
            Some((BACK, 0x2010, vec![(6, 61), (15, 151)]))
        );
        assert_eq!(out(&made, 3), Some((5, 8, vec![])));
        // sub rsp,123450h, whose number takes two places
        made.table(
            TABLES,
            [1, 7, 3, 0],
            &[[7, 0x11], [0x50, 0x34], [0x12, 0x00]],
        );
        made.stack.insert(TOP + 0x12_3450, BACK);
        assert_eq!(out(&made, 0x40), Some((BACK, 0x12_3458, vec![])));
    }

    #[test]
    fn a_frame_held_by_a_register_is_found_again() {
        let mut made = Made::default();
        // push rbp, sub rsp,30h, lea rbp,[rsp+20h], and rbx kept in the frame
        let steps = [[14, 0x34], [0x01, 0x00], [10, 0x03], [5, 0x52], [1, 0x50]];
        made.table(TABLES, [1, 14, 5, 0x25], &steps);
        let frame = TOP + 0x500;
        made.stack = [
            (frame + 8, 33),
            (frame + 0x30, 55),
            (frame + 0x38, BACK),
            // for a thread still in the start
            (TOP + 0x30, 56),
            (TOP + 0x38, 6),
        ]
        .into();
        let at = |into: u64, held: u64| {
            let mut registers = thread(into);
            registers.own[5] = held;
            registers.step_out(BASE, FUNCTION, false, &made)?;
            Some(after(registers))
        };
        // the function moved the top since, and the register says where it was
        assert_eq!(
            at(0x80, frame + 0x20),
            Some((BACK, 0x540, vec![(3, 33), (5, 55)]))
        );
        // the register is set already, and rbx not kept yet
        assert_eq!(at(11, frame + 0x20), Some((BACK, 0x540, vec![(5, 55)])));
        // and not set yet
        assert_eq!(at(6, 1), Some((6, 0x40, vec![(5, 56)])));
        // a register that points nowhere ends the walk
        assert_eq!(at(0x80, 0xB7_0000_0005), None);
        assert_eq!(at(0x80, 0), None);
    }

    #[test]
    fn a_register_kept_in_the_frame_is_found_before_and_behind_the_frame_is_set() {
        let mut made = Made::default();
        // push rbp, sub rsp,30h, rbx kept in it, lea rbp,[rsp+20h], and more
        let steps = [[12, 0x03], [8, 0x34], [0x01, 0x00], [5, 0x52], [1, 0x50]];
        made.table(TABLES, [1, 18, 5, 0x25], &steps);
        let frame = TOP + 0x500;
        made.stack = [
            (frame + 8, 33),
            (frame + 0x30, 55),
            (frame + 0x38, BACK),
            (TOP + 8, 34),
            (TOP + 0x30, 56),
            (TOP + 0x38, 6),
        ]
        .into();
        for (into, wanted) in [
            (9, (6, 0x40, vec![(3, 34), (5, 56)])),
            (12, (BACK, 0x540, vec![(3, 33), (5, 55)])),
            (15, (BACK, 0x540, vec![(3, 33), (5, 55)])),
        ] {
            let mut registers = thread(into);
            registers.own[5] = frame + 0x20;
            registers.step_out(BASE, FUNCTION, false, &made).unwrap();
            assert_eq!(after(registers), wanted, "{into} bytes into it");
        }

        // a part without that step, which goes on with the one that has it
        made.table(
            TABLES + 0x100,
            [1 | 4 << 3, 4, 2, 0x25],
            &[[4, 0x64], [0x02, 0x00]],
        );
        let words = [FUNCTION.start, FUNCTION.end, FUNCTION.data].map(u32::to_le_bytes);
        made.put(BASE + u64::from(TABLES) + 0x108, words.as_flattened());
        made.stack.insert(frame + 0x10, 66);
        made.stack.insert(TOP + 0x10, 67);
        let part = Entry {
            data: TABLES + 0x100,
            ..FUNCTION
        };
        let mut registers = thread(0x80);
        registers.own[5] = frame + 0x20;
        registers.step_out(BASE, part, false, &made).unwrap();
        let wanted = (BACK, 0x540, vec![(3, 33), (5, 55), (6, 66)]);
        assert_eq!(after(registers), wanted);
    }

    #[test]
    fn a_function_in_parts_is_undone_part_by_part() {
        let mut made = Made::default();
        // a part that keeps rsi, and goes on with the part that has the pushes
        made.table(TABLES, [1 | 4 << 3, 4, 2, 0], &[[4, 0x64], [0x01, 0x00]]);
        let next = Entry {
            start: 0x7000,
            end: 0x7100,
            data: TABLES + 0x100,
        };
        let words = |entry: Entry| [entry.start, entry.end, entry.data].map(u32::to_le_bytes);
        let table = BASE + u64::from(TABLES);
        made.put(table + 8, words(next).as_flattened());
        made.table(next.data, [1, 9, 2, 0], &[[9, 0x32], [2, 0x30]]);
        made.stack = [(TOP + 8, 66), (TOP + 0x20, 33), (TOP + 0x28, BACK)].into();
        let whole = Some((BACK, 0x30, vec![(3, 33), (6, 66)]));
        assert_eq!(out(&made, 0x10), whole);

        // an entry that only names another
        let named = Entry {
            data: TABLES + 0x201,
            ..FUNCTION
        };
        made.put(table + 0x200, words(FUNCTION).as_flattened());
        let mut registers = thread(0x10);
        assert!(registers.step_out(BASE, named, false, &made).is_some());
        assert_eq!(Some(after(registers)), whole);
        // one that names itself, and one that names nothing
        let turning = Entry {
            data: TABLES + 0x301,
            ..FUNCTION
        };
        made.put(table + 0x300, words(turning).as_flattened());
        for entry in [
            turning,
            Entry {
                data: 0x40_0001,
                ..FUNCTION
            },
        ] {
            assert_eq!(
                thread(0x10).step_out(BASE, entry, false, &made),
                None,
                "{entry:?}"
            );
        }
    }

    #[test]
    fn what_the_processor_put_on_the_stack_says_the_way_back() {
        for (kind, more) in [(0x0A, 0), (0x1A, 8)] {
            let mut made = Made::default();
            made.table(TABLES, [1, 0, 1, 0], &[[0, kind]]);
            made.stack = [(TOP + more, BACK), (TOP + more + 24, TOP + 0x700)].into();
            assert_eq!(out(&made, 0x10), Some((BACK, 0x700, vec![])));
        }
    }

    #[test]
    fn newer_tables_say_where_the_ends_lie_and_older_ones_cannot() {
        let mut made = Made {
            stack: [(TOP + 8, BACK)].into(),
            ..Made::default()
        };
        // two places for the ends and a sub rsp,8
        let steps = [[2, 0x16], [0x40, 0x06], [4, 0x02]];
        made.table(TABLES, [2, 4, 3, 0], &steps);
        assert_eq!(out(&made, 0x10), Some((BACK, 16, vec![])));
        made.table(TABLES, [1, 4, 3, 0], &steps);
        assert_eq!(out(&made, 0x10), None);
        // the spare kind takes two places
        made.table(TABLES, [2, 4, 3, 0], &[[2, 0x07], [4, 0x02], [4, 0x02]]);
        assert_eq!(out(&made, 0x10), Some((BACK, 16, vec![])));
        made.table(TABLES, [1, 4, 3, 0], &[[2, 0x07], [4, 0x02], [4, 0x02]]);
        assert_eq!(out(&made, 0x10), None);
        // a kind nobody knows, a table of another kind and one that is not there
        made.table(TABLES, [2, 4, 1, 0], &[[2, 0x0B]]);
        assert_eq!(out(&made, 0x10), None);
        made.table(TABLES, [3, 0, 0, 0], &[]);
        assert_eq!(out(&made, 0x10), None);
        assert_eq!(out(&Made::default(), 0x10), None);
        // no steps at all
        made.table(TABLES, [1, 0, 0, 0], &[]);
        made.stack.insert(TOP, 5);
        assert_eq!(out(&made, 0x10), Some((5, 8, vec![])));
    }

    #[test]
    fn a_thread_in_the_end_of_its_function_goes_by_the_code() {
        // push rbx, sub rsp,20h
        let mut made = Made::default();
        made.table(TABLES, [1, 6, 2, 0], &[[6, 0x32], [2, 0x30]]);
        made.stack = (0..0x40).map(|word| (TOP + word * 8, word)).collect();
        made.stack.insert(TOP + 0x1000, 71);
        made.stack.insert(TOP + 0x1008, 72);
        let by_table = Some((5, 0x30, vec![(3, 4)]));
        let at = BASE + u64::from(FUNCTION.start) + 0x100;
        let mut ends = |code: &[u8], innermost: bool| {
            made.put(at, &[0xCC; LONGEST_END]);
            made.put(at, code);
            let mut registers = thread(0x100);
            registers.own[13] = TOP + 0x1010;
            registers.own[5] = TOP + 0x1100;
            registers.step_out(BASE, FUNCTION, innermost, &made)?;
            let (back, top, mut changed) = after(registers);
            // the two set above are no change
            changed.retain(|&(_, held)| held < TOP);
            Some((back, top, changed))
        };
        let table: [(&[u8], _); 14] = [
            // add rsp,30h, pop rbx, ret, more than the table says
            (
                &[0x48, 0x83, 0xC4, 0x30, 0x5B, 0xC3],
                (7, 0x40, vec![(3, 6)]),
            ),
            (&[0x5B, 0xC3], (1, 0x10, vec![(3, 0)])),
            (&[0xC3], (0, 8, vec![])),
            (&[0xF3, 0xC3], (0, 8, vec![])),
            (&[0xC2, 0x08, 0x00], (0, 8, vec![])),
            // add rsp,80h, pop r14, pop rdi, ret
            (
                &[0x48, 0x81, 0xC4, 0x80, 0, 0, 0, 0x41, 0x5E, 0x5F, 0xC3],
                (18, 0x98, vec![(7, 17), (14, 16)]),
            ),
            // lea rsp,[r13-10h], pop r12, ret
            (
                &[0x49, 0x8D, 0x65, 0xF0, 0x41, 0x5C, 0xC3],
                (72, 0x1010, vec![(12, 71)]),
            ),
            // lea rsp,[rbp-100h], pop rsi, ret
            (
                &[0x48, 0x8D, 0xA5, 0x00, 0xFF, 0xFF, 0xFF, 0x5E, 0xC3],
                (72, 0x1010, vec![(6, 71)]),
            ),
            // jumps to other functions, by a pointer, a register, far and near
            (&[0x5B, 0xFF, 0x25, 0, 0, 0, 0], (1, 0x10, vec![(3, 0)])),
            (&[0x48, 0xFF, 0xE0], (0, 8, vec![])),
            (&[0xE9, 0xFB, 0x06, 0, 0], (0, 8, vec![])),
            (
                &[0x5B, 0xE9, 0xF9, 0xFE, 0xFF, 0xFF],
                (1, 0x10, vec![(3, 0)]),
            ),
            (&[0x5B, 0xE9, 0, 0, 0, 0x7F], (1, 0x10, vec![(3, 0)])),
            // one to its own start, which calls it anew
            (&[0xE9, 0xFB, 0xFE, 0xFF, 0xFF], (0, 8, vec![])),
        ];
        for (code, wanted) in table {
            assert_eq!(ends(code, true), Some(wanted), "{code:X?}");
            // the way back into a caller is never in its end
            assert_eq!(ends(code, false), by_table, "{code:X?}");
        }
        let inside: [&[u8]; 8] = [
            // jumps within the function, the last to its second and its last byte
            &[0xEB, 0x10],
            &[0xE9, 0xFC, 0xFE, 0xFF, 0xFF],
            &[0xE9, 0xFA, 0x06, 0, 0],
            &[0x48, 0xFF, 0xC0],
            // a pop with something else behind it, and an add that is no end
            &[0x5B, 0x90],
            &[0x48, 0x83, 0xC4, 0x20, 0x90],
            &[0x48, 0x8D, 0x64, 0x24, 0x20],
            &[0x90],
        ];
        for code in inside {
            assert_eq!(ends(code, true), by_table, "{code:X?}");
        }
    }

    #[test]
    fn a_short_jump_ends_a_function_only_where_it_leaves_it() {
        // push rbx
        let mut made = Made::default();
        made.table(TABLES, [1, 2, 1, 0], &[[2, 0x30]]);
        made.stack = [(TOP, 7), (TOP + 8, BACK)].into();
        let start = BASE + u64::from(FUNCTION.start);
        for (far, wanted) in [
            // to the byte before the function, to its first, which calls it anew, and to its second
            (0xED, (7, 8, vec![])),
            (0xEE, (7, 8, vec![])),
            (0xEF, (BACK, 16, vec![(3, 7)])),
        ] {
            made.put(start + 0x10, &[0xCC; LONGEST_END]);
            made.put(start + 0x10, &[0xEB, far]);
            let mut registers = thread(0x10);
            registers.step_out(BASE, FUNCTION, true, &made).unwrap();
            assert_eq!(after(registers), wanted, "{far:X}");
        }
    }

    #[test]
    fn a_jump_from_one_part_of_a_function_to_another_does_not_end_it() {
        let words = |entry: Entry| [entry.start, entry.end, entry.data].map(u32::to_le_bytes);
        let mut made = Made::default();
        // the function pushes rbx, and its second part lies elsewhere and keeps rsi
        made.table(TABLES, [1, 2, 1, 0], &[[2, 0x30]]);
        let part = Entry {
            start: 0x3000,
            end: 0x3100,
            data: TABLES + 0x100,
        };
        made.table(part.data, [1 | 4 << 3, 0, 2, 0], &[[0, 0x64], [0x03, 0x00]]);
        let behind = BASE + u64::from(part.data) + 8;
        made.put(behind, words(FUNCTION).as_flattened());
        // a third part goes on with the second, and an entry names the second
        let third = Entry {
            start: 0x3800,
            end: 0x3900,
            data: TABLES + 0x200,
        };
        made.table(third.data, [1 | 4 << 3, 0, 0, 0], &[]);
        let behind = BASE + u64::from(third.data) + 4;
        made.put(behind, words(part).as_flattened());
        let named = Entry {
            start: 0x3A00,
            end: 0x3B00,
            data: TABLES + 0x301,
        };
        made.put(BASE + u64::from(TABLES + 0x300), words(part).as_flattened());
        // another function, and one whose table cannot be read
        let other = Entry {
            start: 0x4000,
            end: 0x4100,
            data: TABLES + 0x400,
        };
        made.table(other.data, [1, 0, 0, 0], &[]);
        let torn = Entry {
            start: 0x4800,
            end: 0x4900,
            data: 0x7000_0000,
        };
        made.entries = vec![FUNCTION, part, third, named, other, torn];
        made.stack = [(TOP, 7), (TOP + 8, BACK), (TOP + 0x18, 66)].into();
        let inside = (BACK, 0x10, vec![(3, 7), (6, 66)]);
        let over = (7, 8, vec![]);
        for (to, wanted) in [
            // to where the function starts, which calls it anew
            (0x1000, &over),
            (0x1001, &inside),
            (0x17FF, &inside),
            (0x3010, &inside),
            (0x3820, &inside),
            (0x3A10, &inside),
            (0x4000, &over),
            (0x4850, &over),
            // a function without tables
            (0x2000, &over),
        ] {
            let at = BASE + u64::from(part.start) + 0x40;
            let far: i32 = to - 0x3045;
            let mut code = [0xCC; LONGEST_END];
            code[0] = 0xE9;
            code[1..5].copy_from_slice(&far.to_le_bytes());
            made.put(at, &code);
            let mut registers = thread(0);
            registers.at = at;
            registers.step_out(BASE, part, true, &made).unwrap();
            assert_eq!(&after(registers), wanted, "{to:X}");
        }
    }

    #[test]
    fn a_leaf_has_its_way_back_on_top() {
        let mut made = Made::default();
        made.stack.insert(TOP, BACK);
        let mut registers = thread(0);
        assert_eq!(registers.step_out_of_a_leaf(&made), Some(()));
        assert_eq!(after(registers), (BACK, 8, vec![]));
        assert_eq!(registers.step_out_of_a_leaf(&made), None);
    }
}

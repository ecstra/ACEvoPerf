//! Where the game does what most of a car's going takes. It copies all cars
//! behind it one place down, and gives back its animations, a chain of small
//! blocks of each of its materials and the sets of those.

use base::game_build::Version;
use engine::patch::{CallSpot, CodeSpot, Thunk};

pub struct Places {
    /// The end of what a car's animations belong to. It lets go of the thing
    /// they move and then of the row of them, `lea rcx,[rsi+18h]` and the
    /// call to `row` through `row_way`, a jump.
    pub animations: usize,
    pub animations_bytes: [u8; 85],
    /// Where in it that call stands.
    pub call_at: usize,
    pub row_way: usize,
    pub row_way_bytes: [u8; 5],
    /// Letting go of a row of shared pointers, which takes the row in `rcx`,
    /// its start, its end and the end of its memory, and leaves it empty.
    pub row: usize,
    pub row_bytes: [u8; 94],
    /// In the end of a material, giving back its chain of blocks, whose head
    /// lies in the material. The head has the first block and the last, and
    /// each block starts with the next one. It closes the chain with a nought
    /// and then gives back each block and the head.
    pub chain: usize,
    pub chain_bytes: [u8; 71],
    /// Where in it the head is in `rcx`, and from where on all gives way.
    pub chain_at: usize,
    /// Giving back memory, which takes its address and its length, through
    /// `free_way`, a jump.
    pub free_way: usize,
    pub free_way_bytes: [u8; 5],
    pub free: usize,
    pub free_bytes: [u8; 5],
    /// The game keeps all its cars in one row, each whole in its place. One
    /// that goes leaves a gap, and every car behind it is copied one place
    /// down. The gap is in `rdi`, the row's end in `rsi`, and what gives way
    /// has the next car in `rbx` to begin with, `lea rbx,[rdi+46F0h]`,
    /// `cmp rbx,rsi`.
    pub gap: CodeSpot,
    /// What stands there instead, `lea rbx,[rsi-46F0h]`, `cmp rbx,rdi`. The
    /// last car alone goes into the gap, and none where the gap is the last.
    pub last_fills_gap: [u8; 10],
    /// The main loop's call of all that is done for the cars in a frame, with
    /// two things.
    pub update: CallSpot,
    /// In the end of a car's looks, the giving back of the tree that has its
    /// parts with their materials, with the tree twice and its first node in
    /// `r8`.
    pub sets: CallSpot,
    /// That function. It goes through the right side of each node, the node
    /// and its left side, and lets go of the shared pointer in it.
    pub erase: Thunk,
}

/// In a node of a tree, the nodes at its sides, whether it is none at all, a
/// `u8`, and the count of its shared pointer.
pub const NODE_LEFT: usize = 0x00;
pub const NODE_RIGHT: usize = 0x10;
pub const NODE_IS_NONE: usize = 0x19;
pub const NODE_COUNT: usize = 0x48;

/// In the count of a shared pointer, behind its function table, how many own
/// what it points to and how many look at the count, both `i32`. The table's
/// first function ends what is pointed to and the second the count itself.
pub const COUNT_OWNERS: usize = 0x08;
pub const COUNT_LOOKERS: usize = 0x0C;

/// The length of a block and of the head of a chain.
pub const BLOCK_LEN: usize = 0x20;

/// In the head of a chain, the last block. A block, and the head too, starts
/// with the next one.
pub const HEAD_LAST: usize = 8;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    /// Every run of bytes, as `Image::check` takes them.
    pub fn runs(&self) -> [(usize, &[u8]); 11] {
        let [erase_way, erase] = self.erase.places();
        [
            (self.animations, &self.animations_bytes),
            (self.row_way, &self.row_way_bytes),
            (self.row, &self.row_bytes),
            (self.chain, &self.chain_bytes),
            (self.free_way, &self.free_way_bytes),
            (self.free, &self.free_bytes),
            self.gap.place(),
            self.update.place(),
            self.sets.place(),
            erase_way,
            erase,
        ]
    }
}

static V0_10_2: Places = Places {
    animations: 0xDC_3370,
    animations_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x59, 0x38, 0x48,
        0x8B, 0xF1, 0x48, 0x85, 0xDB, 0x74, 0x36, 0x48, 0x89, 0x7C, 0x24, 0x30, 0xBF, 0xFF, 0xFF,
        0xFF, 0xFF, 0x8B, 0xC7, 0xF0, 0x0F, 0xC1, 0x43, 0x08, 0x83, 0xF8, 0x01, 0x75, 0x1B, 0x48,
        0x8B, 0x03, 0x48, 0x8B, 0xCB, 0xFF, 0x10, 0xF0, 0x0F, 0xC1, 0x7B, 0x0C, 0x83, 0xFF, 0x01,
        0x75, 0x09, 0x48, 0x8B, 0x03, 0x48, 0x8B, 0xCB, 0xFF, 0x50, 0x08, 0x48, 0x8B, 0x7C, 0x24,
        0x30, //
        0x48, 0x8D, 0x4E, 0x18, // lea rcx,[rsi+18h]
        0xE8, 0xED, 0x22, 0x2B, 0xFF, // the row of them
    ],
    call_at: 80,
    row_way: 0x7_56B2,
    row_way_bytes: [0xE9, 0x09, 0xCA, 0x93, 0x00],
    row: 0x9B_20C0,
    row_bytes: [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8B, 0xD9, //
        0x48, 0x8B, 0x09, // mov rcx,[rcx], the start
        0x48, 0x85, 0xC9, 0x74, 0x4D, // none where it is empty
        0x48, 0x8B, 0x53, 0x08, // mov rdx,[rbx+8], the end
        0x4C, 0x8B, 0xC3, 0xE8, 0x91, 0xAA, 0x7C, 0xFF, // each of them
        0x48, 0x8B, 0x0B, 0x48, 0x8B, 0x53, 0x10, // mov rdx,[rbx+10h]
        0x48, 0x2B, 0xD1, 0x48, 0x83, 0xE2, 0xF0, 0x48, 0x81, 0xFA, 0x00, 0x10, 0x00, 0x00, 0x72,
        0x18, 0x48, 0x8B, 0x41, 0xF8, 0x48, 0x83, 0xC2, 0x27, 0x48, 0x2B, 0xC8, 0x48, 0x83, 0xE9,
        0x08, 0x48, 0x83, 0xF9, 0x1F, 0x77, 0x1B, 0x48, 0x8B, 0xC8, //
        0xE8, 0x50, 0x28, 0x7A, 0xFF, // their memory
        0x33, 0xC0, 0x48, 0x89, 0x03, 0x48, 0x89, 0x43, 0x08, 0x48, 0x89, 0x43, 0x10,
    ],
    chain: 0x209_422F,
    chain_bytes: [
        0x48, 0x8B, 0x8F, 0xF0, 0x02, 0x00, 0x00, // mov rcx,[rdi+2F0h], the head
        0x48, 0x8B, 0x41, 0x08, // mov rax,[rcx+8], the last
        0x48, 0xC7, 0x00, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rax],0
        0x48, 0x8B, 0x09, 0x48, 0x85, 0xC9, 0x74, 0x1C, // the first, where there is one
        0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00, //
        0x48, 0x8B, 0x19, // mov rbx,[rcx], the next
        0xBA, 0x20, 0x00, 0x00, 0x00, 0xE8, 0x04, 0x07, 0x0C, 0xFE, // gives it back
        0x48, 0x8B, 0xCB, 0x48, 0x85, 0xDB, 0x75, 0xEB, //
        0xBA, 0x20, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x8F, 0xF0, 0x02, 0x00, 0x00, //
        0xE8, 0xEB, 0x06, 0x0C, 0xFE, // and the head
    ],
    chain_at: 7,
    free_way: 0x15_4961,
    free_way_bytes: [0xE9, 0x46, 0xEA, 0xFE, 0x02],
    free: 0x314_33AC,
    free_bytes: [0xE9, 0x40, 0x1B, 0x02, 0xFD],
    gap: CodeSpot {
        run: 0xA7_68EF,
        bytes: &[
            0x83, 0xA3, 0x5C, 0x01, 0x00, 0x00, 0xFB, // and dword ptr [rbx+15Ch],..
            0x48, 0x8B, 0x75, 0x30, // mov rsi,[rbp+30h], the end
            0x48, 0x63, 0xC7, // movsxd rax,edi, the car's number
            0x48, 0x69, 0xF8, 0xF0, 0x46, 0x00, 0x00, // imul rdi,rax,46F0h
            0x48, 0x03, 0x7D, 0x28, // add rdi,[rbp+28h], the start
            0x48, 0x8D, 0x9F, 0xF0, 0x46, 0x00, 0x00, // lea rbx,[rdi+46F0h]
            0x48, 0x3B, 0xDE, // cmp rbx,rsi
            0x74, 0x1E, // je
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xE8, 0x5B, 0xD1, 0x72, 0xFF, // call, which copies one onto the other
            0x48, 0x81, 0xC7, 0xF0, 0x46, 0x00, 0x00, // add rdi,46F0h
            0x48, 0x81, 0xC3, 0xF0, 0x46, 0x00, 0x00, // add rbx,46F0h
            0x48, 0x3B, 0xDE, // cmp rbx,rsi
            0x75, 0xE2, // jne
            0x48, 0x8B, 0x4D, 0x30, // mov rcx,[rbp+30h]
            0x48, 0x81, 0xE9, 0xF0, 0x46, 0x00, 0x00, // sub rcx,46F0h, the last, which goes
        ],
        at: 25,
        len: 10,
    },
    last_fills_gap: [
        0x48, 0x8D, 0x9E, 0x10, 0xB9, 0xFF, 0xFF, // lea rbx,[rsi-46F0h]
        0x48, 0x3B, 0xDF, // cmp rbx,rdi
    ],
    update: CallSpot {
        run: 0x79_E449,
        bytes: &[
            0x48, 0x8D, 0x95, 0xF0, 0x00, 0x00, 0x00, // lea rdx,[rbp+0F0h]
            0x49, 0x8D, 0x8E, 0xB0, 0x00, 0x00, 0x00, // lea rcx,[r14+0B0h]
            0xE8, 0x64, 0x62, 0x99, 0xFF, // call
        ],
        call_at: 14,
        thunk: 0x13_46C0,
    },
    sets: CallSpot {
        run: 0xC2_55C8,
        bytes: &[
            0x4C, 0x8B, 0x87, 0xC8, 0x04, 0x00, 0x00, // mov r8,[rdi+4C8h], the tree's head
            0x4D, 0x8B, 0x40, 0x08, // mov r8,[r8+8], its first node
            0x48, 0x8D, 0x97, 0xC8, 0x04, 0x00, 0x00, // lea rdx,[rdi+4C8h]
            0x48, 0x8D, 0x8F, 0xC8, 0x04, 0x00, 0x00, // lea rcx,[rdi+4C8h]
            0xE8, 0xC2, 0x55, 0x4A, 0xFF, // call
        ],
        call_at: 25,
        thunk: 0xC_ABA8,
    },
    erase: Thunk {
        at: 0xC_ABA8,
        jump: [0xE9, 0x23, 0x66, 0xB3, 0x00],
        function: 0xC0_11D0,
        bytes: &[
            0x40, 0x57, 0x41, 0x56, 0x41, 0x57, // three pushes
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x41, 0x80, 0x78, 0x19, 0x00, // cmp byte ptr [r8+19h],0
            0x49, 0x8B, 0xF8, // mov rdi,r8
            0x4C, 0x8B, 0xF2, // mov r14,rdx
            0x4C, 0x8B, 0xF9, // mov r15,rcx
            0x0F, 0x85, 0x8A, 0x00, 0x00, 0x00, // jne, done where it is none
            0x48, 0x89, 0x5C, 0x24, 0x40, // mov [rsp+40h],rbx
            0x48, 0x89, 0x6C, 0x24, 0x48, // mov [rsp+48h],rbp
            0x48, 0x89, 0x74, 0x24, 0x50, // mov [rsp+50h],rsi
            0x0F, 0x1F, 0x00, // nop
            0x4C, 0x8B, 0x47, 0x10, // mov r8,[rdi+10h], the right side
            0x49, 0x8B, 0xD6, 0x49, 0x8B, 0xCF, // mov rdx,r14, mov rcx,r15
            0xE8, 0x99, 0x99, 0x4C, 0xFF, // call, itself again
            0x48, 0x8B, 0xF7, // mov rsi,rdi
            0x48, 0x8B, 0x3F, // mov rdi,[rdi], the left side
            0x48, 0x8B, 0x5E, 0x48, // mov rbx,[rsi+48h], the count
            0x48, 0x85, 0xDB, 0x74, 0x2F, // none where it is nought
            0xB8, 0xFF, 0xFF, 0xFF, 0xFF, // mov eax,-1
            0xF0, 0x0F, 0xC1, 0x43, 0x08, // lock xadd [rbx+8],eax
            0x83, 0xF8, 0x01, 0x75, 0x20, // the last owner
            0x48, 0x8B, 0x03, 0x48, 0x8B, 0xCB, // mov rax,[rbx], mov rcx,rbx
            0xFF, 0x10, // call [rax]
            0xB8, 0xFF, 0xFF, 0xFF, 0xFF, // mov eax,-1
            0xF0, 0x0F, 0xC1, 0x43, 0x0C, // lock xadd [rbx+0Ch],eax
            0x83, 0xF8, 0x01, 0x75, 0x09, // the last to look at it
            0x48, 0x8B, 0x03, 0x48, 0x8B, 0xCB, // mov rax,[rbx], mov rcx,rbx
            0xFF, 0x50, 0x08, // call [rax+8]
        ],
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, rel32};

    use super::*;

    /// Whether the call or the jump, five bytes that start so far into a run,
    /// goes to `target`.
    fn goes_to(run: usize, bytes: &[u8], at: usize, target: usize) -> bool {
        let distance = i32::from_le_bytes(bytes[at + 1..at + 5].try_into().unwrap());
        matches!(bytes[at], 0xE8 | 0xE9) && rel32(run + at + 5, target) == Some(distance)
    }

    #[test]
    fn each_goes_on_to_the_next() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let row = goes_to(
                car.animations,
                &car.animations_bytes,
                car.call_at,
                car.row_way,
            );
            assert!(row);
            assert_eq!(car.call_at + 5, car.animations_bytes.len());
            assert!(goes_to(car.row_way, &car.row_way_bytes, 0, car.row));
            assert!(goes_to(car.row, &car.row_bytes, 76, car.free_way));
            for at in [41, 66] {
                assert!(goes_to(car.chain, &car.chain_bytes, at, car.free_way));
            }
            assert!(goes_to(car.free_way, &car.free_way_bytes, 0, car.free));
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_a_chain() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let bytes = &car.chain_bytes;
            assert_eq!(usize::from(bytes[car.chain_at + 3]), HEAD_LAST);
            for length in [37, 55] {
                assert_eq!(usize::from(bytes[length]), BLOCK_LEN);
            }
            // both read the head from the same place, the first right before all that gives way
            assert_eq!(bytes[..car.chain_at], bytes[59..66]);
        }
    }

    #[test]
    fn the_last_car_goes_into_the_gap() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let bytes = car.gap.bytes;
            let length = displacement(bytes, 17).unwrap();
            // the number of a car times its length, and one length further as it was
            let own = car.gap.own().unwrap();
            assert_eq!(displacement(own, 3), Some(length));
            let back = i32::from_le_bytes(car.last_fills_gap[3..7].try_into().unwrap());
            assert_eq!(usize::try_from(-back).unwrap(), length);
            // rbx from rdi as it was and from rsi now, held against rsi and against rdi now
            assert_eq!((own[2], car.last_fills_gap[2]), (0x9F, 0x9E));
            assert_eq!((own[9], car.last_fills_gap[9]), (0xDE, 0xDF));
            assert_eq!(own.len(), car.last_fills_gap.len());
            // both go on by one car, so after the one copy the row's end is reached
            for at in [48, 55] {
                assert_eq!(displacement(bytes, at + 3), Some(length));
            }
        }
    }

    #[test]
    fn the_calls_go_where_they_are_meant_to() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&car.update, &car.sets] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(car.sets.thunk, car.erase.at);
            assert_eq!(car.erase.goes_to(), Some(car.erase.function));
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_a_node_and_a_count() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let bytes = car.erase.bytes;
            for (at, place) in [
                (13, NODE_IS_NONE),
                (51, NODE_RIGHT),
                (72, NODE_COUNT),
                (87, COUNT_OWNERS),
                (110, COUNT_LOOKERS),
            ] {
                assert_eq!(usize::from(bytes[at]), place, "byte {at}");
            }
            // mov rdi,[rdi], which has no distance
            assert_eq!((&bytes[66..69], NODE_LEFT), (&[0x48, 0x8B, 0x3F][..], 0));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

//! Once a frame the game goes over the car's mirrors and asks its planner how
//! many of them get a new picture. The planner has a slot for them with a
//! number of times a second, which the game sets to 60 by the number of
//! mirrors in use.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The going over them, with all mirrors into `rcx` and the seconds
    /// since the last frame into `xmm1`, the car's matrix in `r15` and the
    /// view the frame is drawn from in `r13`, `vmovaps xmm1,xmm6`,
    /// `mov rcx,rdi`, `call`.
    pub round: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub round_thunk_bytes: [u8; 5],
    pub rounds: usize,
    pub rounds_bytes: [u8; 22],
    /// Before that, the taking of that view, `mov r13,r9`, of the car's
    /// matrix, `mov r15,r8`, of all mirrors, `mov rdi,rcx`, and of the
    /// seconds, `vmovaps xmm6,xmm1`.
    pub taking: usize,
    pub taking_bytes: [u8; 13],
    /// In there the asking, with the planner into `rcx`, the slot into `rdx`
    /// and the seconds into `xmm2`, `vmovaps xmm2,xmm6`, `call`,
    /// `mov ebp,eax`.
    pub plan: CallSpot,
    /// The jump that stands at that call's thunk, and the planner, up to its
    /// answer for one that plans nothing.
    pub plan_thunk_bytes: [u8; 5],
    pub planner: usize,
    pub planner_bytes: [u8; 43],
    /// Before the asking, the slot's place in the planner and its number,
    /// `lea rdx,[rax+30h]` and `vmovss [rdx],xmm0` at the end.
    pub slot: usize,
    pub slot_bytes: [u8; 44],
    /// Where the game itself works out the camera's place for a mirror. The
    /// view's matrix, `lea rdx,[r13+2Ch]`, the function that takes a place
    /// out of a matrix, `rdx` into `rcx`, and the adding of a shift that
    /// all mirrors hold, `vmovss xmm0,[rdi+0F8h]` and
    /// `vaddss xmm10,xmm0,[rax]` and so on.
    pub view: usize,
    pub view_bytes: [u8; 4],
    pub place: usize,
    pub place_bytes: [u8; 15],
    pub shift: usize,
    pub shift_bytes: [u8; 50],
    /// Where the going over the mirrors starts, `mov r8,[rdi+0B0h]` and
    /// `mov rcx,[rdi+0B8h]` with a number between them, and where it steps
    /// on, `add rbp,358h` behind two countings.
    pub list: usize,
    pub list_bytes: [u8; 24],
    pub step: usize,
    pub step_bytes: [u8; 11],
    /// Whether a mirror is in use, `cmp byte ptr [rbx+2F0h],0`, and the
    /// taking of its matrix on the car and of the car's own to put one
    /// behind the other, `lea r8,[rbx+260h]`, `mov rdx,r15`.
    pub in_use: usize,
    pub in_use_bytes: [u8; 7],
    pub on_car: usize,
    pub on_car_bytes: [u8; 10],
}

/// In the game's object with the car's mirrors, where its list of them starts
/// and ends, two `u64`, and what goes on top of the view's place for the
/// camera's, three `f32`, mostly nothing.
pub const MIRRORS_LIST: usize = 0xB0;
pub const MIRRORS_SHIFT: usize = 0xF8;

/// In a view the game draws from, its matrix, sixteen `f32`, and where it
/// stands in the world, the first three of that matrix' last row.
pub const VIEW_MATRIX: usize = 0x2C;
pub const VIEW_PLACE: usize = VIEW_MATRIX + 0x30;

/// How long a mirror in that list is, and in it whether it is in use, a byte,
/// its matrix on the car, sixteen `f32`, and where it is on the car, the first
/// three of that matrix' last row.
pub const MIRROR_LEN: usize = 0x358;
pub const MIRROR_IN_USE: usize = 0x2F0;
pub const MIRROR_MATRIX: usize = 0x260;
pub const MIRROR_ON_CAR: usize = MIRROR_MATRIX + 0x30;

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
    round: CallSpot {
        run: 0x202_8375,
        bytes: &[
            0xC5, 0xF8, 0x28, 0xCE, // vmovaps xmm1,xmm6
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xE8, 0x20, 0xE4, 0x04, 0xFE, // call
        ],
        call_at: 7,
        thunk: 0x7_67A1,
    },
    round_thunk_bytes: [0xE9, 0x8A, 0x28, 0xFB, 0x01],
    rounds: 0x202_9030,
    rounds_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
        0x48, 0x89, 0x6C, 0x24, 0x18, // mov [rsp+18h],rbp
        0x56, 0x57, // push rsi, push rdi
        0x41, 0x54, 0x41, 0x56, 0x41, 0x57, // push r12, push r14, push r15
        0x48, 0x83, 0xEC, 0x30, // sub rsp,30h
    ],
    taking: 0x202_8355,
    taking_bytes: [
        0x4D, 0x8B, 0xE9, // mov r13,r9
        0x4D, 0x8B, 0xF8, // mov r15,r8
        0x48, 0x8B, 0xF9, // mov rdi,rcx
        0xC5, 0xF8, 0x28, 0xF1, // vmovaps xmm6,xmm1
    ],
    plan: CallSpot {
        run: 0x202_9190,
        bytes: &[
            0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
            0xE8, 0x3C, 0xAD, 0x03, 0xFE, // call
            0x8B, 0xE8, // mov ebp,eax
        ],
        call_at: 4,
        thunk: 0x6_3ED5,
    },
    plan_thunk_bytes: [0xE9, 0xC6, 0x59, 0xF4, 0x01],
    planner: 0x1FA_98A0,
    planner_bytes: [
        0xC5, 0xFA, 0x11, 0x54, 0x24, 0x18, // vmovss [rsp+18h],xmm2
        0x48, 0x83, 0xEC, 0x18, // sub rsp,18h
        0x44, 0x8B, 0x42, 0x08, // mov r8d,[rdx+8]
        0x33, 0xC0, // xor eax,eax
        0x45, 0x85, 0xC0, // test r8d,r8d
        0xC5, 0xF8, 0x28, 0xCA, // vmovaps xmm1,xmm2
        0x44, 0x0F, 0x48, 0xC0, // cmovs r8d,eax
        0x38, 0x01, // cmp [rcx],al
        0x75, 0x0C, // jne
        0x44, 0x89, 0x42, 0x10, // mov [rdx+10h],r8d
        0x41, 0x8B, 0xC0, // mov eax,r8d
        0x48, 0x83, 0xC4, 0x18, // add rsp,18h
        0xC3, // ret
    ],
    slot: 0x202_913A,
    slot_bytes: [
        0x80, 0x78, 0x01, 0x00, // cmp byte ptr [rax+1],0
        0x48, 0x8D, 0x50, 0x30, // lea rdx,[rax+30h]
        0x75, 0x22, // jne
        0xC5, 0xFA, 0x10, 0x05, 0x34, 0x5F, 0x48, 0x01, // vmovss xmm0,[..], 60
        0x3B, 0xF5, // cmp esi,ebp
        0x89, 0x6A, 0x08, // mov [rdx+8],ebp
        0x8B, 0xC6, // mov eax,esi
        0x0F, 0x4C, 0xC5, // cmovl eax,ebp
        0xC5, 0xF0, 0x57, 0xC9, // vxorps xmm1,xmm1,xmm1
        0xC5, 0xF2, 0x2A, 0xC8, // vcvtsi2ss xmm1,xmm1,eax
        0xC5, 0xFA, 0x5E, 0xC1, // vdivss xmm0,xmm0,xmm1
        0xC5, 0xFA, 0x11, 0x02, // vmovss [rdx],xmm0
    ],
    view: 0x202_88A7,
    view_bytes: [0x49, 0x8D, 0x55, 0x2C],
    place: 0x2B6_2BA0,
    place_bytes: [
        0x8B, 0x42, 0x30, // mov eax,[rdx+30h]
        0x89, 0x01, // mov [rcx],eax
        0x8B, 0x42, 0x34, // mov eax,[rdx+34h]
        0x89, 0x41, 0x04, // mov [rcx+4],eax
        0x8B, 0x42, 0x38, // mov eax,[rdx+38h]
        0x89, // mov [rcx+8],eax
    ],
    shift: 0x202_88B8,
    shift_bytes: [
        0xC5, 0xFA, 0x10, 0x87, 0xF8, 0x00, 0x00, 0x00, // vmovss xmm0,[rdi+0F8h]
        0xC5, 0xFA, 0x10, 0x8F, 0xFC, 0x00, 0x00, 0x00, // vmovss xmm1,[rdi+0FCh]
        0x48, 0x8B, 0x8B, 0x58, 0x02, 0x00, 0x00, // mov rcx,[rbx+258h]
        0x4C, 0x8D, 0x44, 0x24, 0x30, // lea r8,[rsp+30h]
        0xC5, 0x7A, 0x58, 0x10, // vaddss xmm10,xmm0,[rax]
        0xC5, 0x72, 0x58, 0x58, 0x04, // vaddss xmm11,xmm1,[rax+4]
        0xC5, 0xFA, 0x10, 0x87, 0x00, 0x01, 0x00, 0x00, // vmovss xmm0,[rdi+100h]
        0xC5, 0x7A, 0x58, 0x60, 0x08, // vaddss xmm12,xmm0,[rax+8]
    ],
    list: 0x202_8381,
    list_bytes: [
        0x4C, 0x8B, 0x87, 0xB0, 0x00, 0x00, 0x00, // mov r8,[rdi+0B0h]
        0x49, 0xBC, 0x67, 0xBF, 0x10, 0x2B, 0x4A, 0xE3, 0x23, 0x13, // mov r12,..
        0x48, 0x8B, 0x8F, 0xB8, 0x00, 0x00, 0x00, // mov rcx,[rdi+0B8h]
    ],
    step: 0x202_9116,
    step_bytes: [
        0xFF, 0xC6, // inc esi
        0xFF, 0xC7, // inc edi
        0x48, 0x81, 0xC5, 0x58, 0x03, 0x00, 0x00, // add rbp,358h
    ],
    in_use: 0x202_8428,
    in_use_bytes: [0x80, 0xBB, 0xF0, 0x02, 0x00, 0x00, 0x00],
    on_car: 0x202_846D,
    on_car_bytes: [
        0x4C, 0x8D, 0x83, 0x60, 0x02, 0x00, 0x00, // lea r8,[rbx+260h]
        0x49, 0x8B, 0xD7, // mov rdx,r15
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;

    #[test]
    fn the_bytes_of_the_mirrors_plan_name_what_the_mod_reads() {
        for mirrors in Version::ALL.into_iter().filter_map(Places::of) {
            // each call goes to its thunk and the thunk to the function
            for (spot, thunk_bytes, function) in [
                (&mirrors.round, &mirrors.round_thunk_bytes, mirrors.rounds),
                (&mirrors.plan, &mirrors.plan_thunk_bytes, mirrors.planner),
            ] {
                assert_eq!(spot.goes_to(), Some(spot.thunk));
                assert_eq!(jump_target(spot.thunk, thunk_bytes), Some(function));
            }
            // the planner is asked within the going over the mirrors, after the slot's number is written
            assert!(mirrors.taking + mirrors.taking_bytes.len() <= mirrors.round.run);
            assert!(mirrors.rounds < mirrors.slot);
            assert!(mirrors.slot + mirrors.slot_bytes.len() <= mirrors.plan.run);
            // the camera's place is the view's with the shift on top
            assert_eq!(usize::from(mirrors.view_bytes[3]), VIEW_MATRIX);
            for (step, at) in [2, 7, 13].into_iter().enumerate() {
                assert_eq!(
                    VIEW_MATRIX + usize::from(mirrors.place_bytes[at]),
                    VIEW_PLACE + 4 * step
                );
            }
            for (step, at) in [4, 12, 41].into_iter().enumerate() {
                assert_eq!(
                    displacement(&mirrors.shift_bytes, at),
                    Some(MIRRORS_SHIFT + 4 * step)
                );
            }
            assert_eq!(displacement(&mirrors.list_bytes, 3), Some(MIRRORS_LIST));
            assert_eq!(
                displacement(&mirrors.list_bytes, 20),
                Some(MIRRORS_LIST + 8)
            );
            assert_eq!(displacement(&mirrors.step_bytes, 7), Some(MIRROR_LEN));
            assert_eq!(displacement(&mirrors.in_use_bytes, 2), Some(MIRROR_IN_USE));
            assert_eq!(displacement(&mirrors.on_car_bytes, 3), Some(MIRROR_MATRIX));
            // a mirror's place stands in its matrix where a view's does
            assert_eq!(
                MIRROR_MATRIX + usize::from(mirrors.place_bytes[2]),
                MIRROR_ON_CAR
            );
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

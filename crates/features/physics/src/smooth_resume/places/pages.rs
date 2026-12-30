//! Where the game has its pages run in each frame and what it asks of their
//! engine beside that.
//!
//! Once a frame the menus' object puts one job for all pages into the queue,
//! which runs their scripts, their layout and their painting. The end of the
//! frame waits for it and draws the picture of the pages onto the screen, with
//! the list the job painted with. A job that stands for a while has painted
//! nothing, so the frame needs a fresh list of its own for that.

use engine::patch::{CodeSpot, Thunk};

pub const LIBRARY: &str = "cohtml.WindowsDesktop.dll";
pub const SCRIPTS: &str = "v8.dll";

pub struct Pages {
    /// The start of the pages' turn in a frame, with the menus' object into
    /// `rcx`, the time into `xmm1` and one thing more into `r8`.
    pub start: Thunk,
    /// The part of the job that runs the scripts and the layout, with the
    /// menus' object into `rcx`, the time into `xmm1` and the list of views
    /// that have a turn into `r8`.
    pub run: Thunk,
    /// How it goes through those views, each a pointer, whose own first look
    /// is at the engine's view.
    pub views: (usize, [u8; 44]),
    /// The next of the pages' lists made fresh, with the menus' object into
    /// `rcx`.
    pub fresh_list: Thunk,
    /// The end's look at whether the pages had a turn, right behind its
    /// waiting for the job.
    pub had_turn: (usize, [u8; 9]),
    /// The names over the other cars, which the frame's own thread hands to
    /// their page in every frame, with three things.
    pub nameplates: Thunk,
    /// Something the game says to its pages, with what does into `rcx`, a
    /// pointer to the pointer of the message into `rdx` and where in the
    /// game's source it is said, 24 bytes, into `r8`.
    pub say: Thunk,
    pub said_at: (usize, [u8; 9]),
    /// The game's word to its pages that another page is to come, such as the
    /// menu as the player pauses, `mov rcx,rdi`, `call rsi`, with the message
    /// and its place in `rdx` and `r8` as above and what says it in `rsi`,
    /// the jump of `say`.
    pub change: CodeSpot,
    /// What every message's table has at `MESSAGE_MERGE`.
    pub merge: Thunk,
    /// Running the next job of a group, where there is one.
    pub run_one: (usize, [u8; 34]),

    /// The time stamp in the header of the pages' engine, and of that of the
    /// scripts.
    pub library_stamp: u32,
    pub scripts_stamp: u32,
    /// What each function the engine has for the game starts with. It takes
    /// nothing.
    pub enter: (usize, [u8; 10]),
    /// The call of a function of the game's by a page's script, `mov rcx,r13`,
    /// `call [rax+8]`, with what else it gets in `rdx`.
    pub handler: CodeSpot,
    /// How a view finds what its scripts run in.
    pub isolate: (usize, [u8; 22]),
}

/// In the menus' object, the count of its open jobs and whether the pages have
/// a turn in this frame, a `u8`.
pub const MENUS_OPEN: usize = 0xC8;
pub const MENUS_TURN: usize = 0xD0;

/// In one of the menus' views, the engine's view, a pointer.
pub const VIEW_OF_ENGINE: usize = 0x70;

/// In the engine's view, the pointer to its scripts, and in those the one to
/// the isolate they run in.
pub const VIEW_SCRIPTS: usize = 0x810;
pub const SCRIPTS_ISOLATE: usize = 0x08;

/// In the table of a message, its end, a new one of its kind, its merging and
/// its copying of another.
pub const MESSAGE_DELETE: usize = 0x00;
pub const MESSAGE_NEW: usize = 0x18;
pub const MESSAGE_MERGE: usize = 0x48;
pub const MESSAGE_COPY: usize = 0x78;

/// The first instruction of `enter`, whole, which gives way to a jump.
pub const ENTER_LEN: usize = 5;

impl Pages {
    /// Every run of bytes in the game's exe.
    pub fn game_runs(&self) -> Vec<(usize, &[u8])> {
        let thunks = [
            &self.start,
            &self.run,
            &self.fresh_list,
            &self.nameplates,
            &self.say,
            &self.merge,
        ];
        let mut runs: Vec<(usize, &[u8])> = thunks.into_iter().flat_map(Thunk::places).collect();
        runs.extend([
            (self.views.0, &self.views.1[..]),
            (self.had_turn.0, &self.had_turn.1),
            (self.said_at.0, &self.said_at.1),
            self.change.place(),
            (self.run_one.0, &self.run_one.1),
        ]);
        runs
    }

    /// Every run of bytes in the pages' engine.
    pub fn library_runs(&self) -> [(usize, &[u8]); 3] {
        [
            (self.enter.0, &self.enter.1),
            self.handler.place(),
            (self.isolate.0, &self.isolate.1),
        ]
    }
}

pub(super) const V0_10_2: Pages = Pages {
    start: Thunk {
        at: 0x16_7421,
        jump: [0xE9, 0x2A, 0x9C, 0xD0, 0x00],
        function: 0xE7_1050,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
            0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // seven pushes
            0x48, 0x8D, 0xAC, 0x24, 0xA0, 0xFD, 0xFF, 0xFF, // lea rbp,[rsp-260h]
            0x48, 0x81, 0xEC, 0x60, 0x03, 0x00, 0x00, // sub rsp,360h
            0xC5, 0xF8, 0x29, 0xB4, 0x24, 0x50, 0x03, 0x00, 0x00, // vmovaps [rsp+350h],xmm6
            0x48, 0x8B, 0x05, 0x41, 0x12, 0x91, 0x05, // mov rax,[rip+5911241h]
            0x48, 0x33, 0xC4, // xor rax,rsp
            0x48, 0x89, 0x85, 0x40, 0x02, 0x00, 0x00, // mov [rbp+240h],rax
            0x4D, 0x8B, 0xE0, // mov r12,r8
            0xC5, 0xF8, 0x28, 0xF1, // vmovaps xmm6,xmm1
            0x4C, 0x8B, 0xF1, // mov r14,rcx
        ],
    },
    run: Thunk {
        at: 0x6_3A0C,
        jump: [0xE9, 0x3F, 0xC4, 0xE0, 0x00],
        function: 0xE6_FE50,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
            0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
            0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // seven pushes
            0x48, 0x83, 0xEC, 0x60, // sub rsp,60h
        ],
    },
    views: (
        0xE6_FECD,
        [
            0x49, 0x8B, 0x14, 0x24, // mov rdx,[r12]
            0x49, 0x8B, 0x44, 0x24, 0x08, // mov rax,[r12+8]
            0x48, 0x2B, 0xC2, // sub rax,rdx
            0x48, 0xC1, 0xF8, 0x03, // sar rax,3
            0x48, 0x85, 0xC0, // test rax,rax
            0x0F, 0x84, 0x40, 0x01, 0x00, 0x00, // je
            0x8B, 0xF7, // mov esi,edi
            0xB9, 0x28, 0x06, 0x00, 0x00, // mov ecx,628h
            0x0F, 0x1F, 0x00, // nop
            0x48, 0x8B, 0x1C, 0x16, // mov rbx,[rsi+rdx]
            0x48, 0x83, 0x7B, 0x70, 0x00, // cmp qword ptr [rbx+70h],0
        ],
    ),
    fresh_list: Thunk {
        at: 0x10_80E3,
        jump: [0xE9, 0x48, 0x98, 0xD6, 0x00],
        function: 0xE7_1930,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x40, // sub rsp,40h
            0xC5, 0xF8, 0x29, 0x74, 0x24, 0x30, // vmovaps [rsp+30h],xmm6
        ],
    },
    had_turn: (
        0xE7_57AF,
        [
            0x80, 0xBB, 0xD0, 0x00, 0x00, 0x00, 0x00, // cmp byte ptr [rbx+0D0h],0
            0x74, 0x1C, // je
        ],
    ),
    nameplates: Thunk {
        at: 0x1C_6A25,
        jump: [0xE9, 0xB6, 0xE5, 0x6F, 0x00],
        function: 0x8C_4FE0,
        bytes: &[
            0x48, 0x8B, 0xC4, // mov rax,rsp
            0x55, 0x56, 0x41, 0x56, // three pushes
            0x48, 0x8D, 0x68, 0xA1, // lea rbp,[rax-5Fh]
            0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00, // sub rsp,0B0h
            0x80, 0x79, 0x38, 0x00, // cmp byte ptr [rcx+38h],0
            0x4D, 0x8B, 0xF0, // mov r14,r8
        ],
    },
    say: Thunk {
        at: 0x15_B6C6,
        jump: [0xE9, 0xD5, 0xB5, 0x72, 0x00],
        function: 0x88_6CA0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
            0x48, 0x89, 0x7C, 0x24, 0x18, // mov [rsp+18h],rdi
            0x55, 0x41, 0x56, 0x41, 0x57, // three pushes
            0x48, 0x8D, 0x6C, 0x24, 0xB9, // lea rbp,[rsp-47h]
            0x48, 0x81, 0xEC, 0x90, 0x00, 0x00, 0x00, // sub rsp,90h
            0x4C, 0x8B, 0xF1, // mov r14,rcx
            0x49, 0x8B, 0xF0, // mov rsi,r8
            0x48, 0x8B, 0x0A, // mov rcx,[rdx]
            0x48, 0x8B, 0xFA, // mov rdi,rdx
        ],
    },
    said_at: (
        0x88_6CFB,
        [
            0xC5, 0xF8, 0x10, 0x06, // vmovups xmm0,[rsi]
            0xC5, 0xFB, 0x10, 0x4E, 0x10, // vmovsd xmm1,[rsi+10h]
        ],
    ),
    change: CodeSpot {
        run: 0x7D_90A3,
        bytes: &[
            0x4C, 0x8D, 0x85, 0x10, 0x05, 0x00, 0x00, // lea r8,[rbp+510h], the place
            0x48, 0x8D, 0x54, 0x24, 0x30, // lea rdx,[rsp+30h], the message's pointer
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xFF, 0xD6, // call rsi
            0x90, // nop
        ],
        at: 12,
        len: 5,
    },
    merge: Thunk {
        at: 0xA_EC87,
        jump: [0xE9, 0xB4, 0xA3, 0xE1, 0x02],
        function: 0x2EC_9040,
        bytes: &[
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0xFF, 0xA0, 0x80, 0x00, 0x00, 0x00, // jmp [rax+80h]
        ],
    },
    run_one: (
        0x2A9_3D50,
        [
            0x40, 0x53, 0x56, 0x57, 0x41, 0x54, // four pushes
            0x48, 0x81, 0xEC, 0xC8, 0x00, 0x00, 0x00, // sub rsp,0C8h
            0x48, 0x8B, 0x05, 0x5C, 0xE5, 0xCE, 0x03, // mov rax,[rip+3CEE55Ch]
            0x48, 0x33, 0xC4, // xor rax,rsp
            0x48, 0x89, 0x84, 0x24, 0xB8, 0x00, 0x00, 0x00, // mov [rsp+0B8h],rax
            0x45, 0x33, 0xE4, // xor r12d,r12d
        ],
    ),
    library_stamp: 0x6754_39C7,
    scripts_stamp: 0x6705_063F,
    enter: (
        0x1C_F650,
        [
            0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
            0x48, 0x89, 0x7C, 0x24, 0x18, // mov [rsp+18h],rdi
        ],
    ),
    handler: CodeSpot {
        run: 0x59_2A68,
        bytes: &[
            0x49, 0x8B, 0x45, 0x00, // mov rax,[r13]
            0x48, 0x8D, 0x57, 0x10, // lea rdx,[rdi+10h]
            0xB9, 0x00, 0x00, 0x00, 0x00, // mov ecx,0
            0x48, 0x85, 0xFF, // test rdi,rdi
            0x48, 0x0F, 0x44, 0xD1, // cmove rdx,rcx
            0x49, 0x8B, 0xCD, // mov rcx,r13
            0xFF, 0x50, 0x08, // call [rax+8]
        ],
        at: 20,
        len: 6,
    },
    isolate: (
        0x47_D1E0,
        [
            0x48, 0x8B, 0x8B, 0x10, 0x08, 0x00, 0x00, // mov rcx,[rbx+810h]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x74, 0x0A, // je
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0xFF, 0x15, 0x3A, 0x48, 0x13, 0x00, // call [rip+13483Ah]
        ],
    ),
};

#[cfg(test)]
mod tests {
    use base::game_build::Version;
    use engine::patch::code::displacement;

    use super::super::Places;
    use super::*;

    fn all() -> impl Iterator<Item = &'static Places> {
        Version::ALL.into_iter().filter_map(Places::of)
    }

    #[test]
    fn each_thunk_goes_where_it_is_said_to() {
        for Places { pages, .. } in all() {
            for thunk in [
                &pages.start,
                &pages.run,
                &pages.fresh_list,
                &pages.nameplates,
                &pages.say,
                &pages.merge,
            ] {
                assert_eq!(thunk.goes_to(), Some(thunk.function), "{:#X}", thunk.at);
            }
        }
    }

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for places in all() {
            let pages = &places.pages;
            assert_eq!(displacement(places.menu.bytes, 10), Some(MENUS_OPEN));
            assert_eq!(displacement(&pages.had_turn.1, 2), Some(MENUS_TURN));
            assert_eq!(usize::from(pages.views.1[42]), VIEW_OF_ENGINE);
            assert_eq!(displacement(&pages.isolate.1, 3), Some(VIEW_SCRIPTS));
            assert_eq!(usize::from(pages.isolate.1[15]), SCRIPTS_ISOLATE);
            // the message's own merging follows its copying
            let merge = displacement(pages.merge.bytes, 6);
            assert_eq!(merge, Some(MESSAGE_COPY + 8));
        }
    }

    #[test]
    fn whole_instructions_give_way() {
        for Places { pages, .. } in all() {
            assert_eq!(
                pages.handler.own(),
                Some(&[0x49, 0x8B, 0xCD, 0xFF, 0x50, 0x08][..])
            );
            assert_eq!(
                pages.change.own(),
                Some(&[0x48, 0x8B, 0xCF, 0xFF, 0xD6][..])
            );
            // `mov [rsp+10h],rsi`, and the next one starts the same way
            assert_eq!(pages.enter.1[ENTER_LEN], pages.enter.1[0]);
        }
    }

    #[test]
    fn every_place_is_checked() {
        for Places { pages, .. } in all() {
            let game: Vec<_> = pages.game_runs().iter().map(|run| run.0).collect();
            for at in [
                pages.start.at,
                pages.start.function,
                pages.run.at,
                pages.views.0,
                pages.fresh_list.function,
                pages.had_turn.0,
                pages.nameplates.at,
                pages.say.at,
                pages.said_at.0,
                pages.change.run,
                pages.merge.function,
                pages.run_one.0,
            ] {
                assert!(game.contains(&at), "{at:#X}");
            }
            assert_eq!(game.len(), 17);
            let library = pages.library_runs().map(|run| run.0);
            let looked = [pages.enter.0, pages.handler.run, pages.isolate.0];
            assert_eq!(library, looked);
        }
    }
}

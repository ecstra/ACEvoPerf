//! One function records a stretch of a pass's draws into a command list, on
//! several threads at once, and three small ones of the renderer's hand the
//! models and the draws whose number the card worked out to the driver. All
//! four are reached through a thunk.

use base::game_build::Version;
use engine::patch::Thunk;

pub struct Places {
    /// The recording of a stretch, with the renderer into `rcx`, the pass into
    /// `rdx`, its view into `r8`, the list into `r9` and eight values behind
    /// them.
    pub record: Thunk,
    /// In there, the taking of the pass's kind, `mov ecx,[rsi]`, and of the
    /// part of the picture it draws into, `vmovups xmm0,[rsi+..]`.
    pub kind: usize,
    pub kind_bytes: [u8; 2],
    pub picture: usize,
    pub picture_bytes: [u8; 8],
    /// The list into `rcx`, the holder of the command's signature into `rdx`,
    /// the buffer of commands into `r8`, how far into it into `r9`, and how
    /// many commands behind them.
    pub draw: Thunk,
    /// The list into `rcx` and the view of the indices into `rdx`.
    pub indices: Thunk,
    /// The list into `rcx` and into `rdx` the start and the end of pointers
    /// to the views of the vertices.
    pub vertices: Thunk,
    /// The way of a frame's lists to the card, with the holder of the queue
    /// into `rcx` and into `rdx` the start and the end of pointers to the
    /// lists.
    pub submit: Thunk,
    /// In there, the taking of a list and of the queue.
    pub submitted: usize,
    pub submitted_bytes: [u8; 7],
    pub queue: usize,
    pub queue_bytes: [u8; 14],
    /// In the recording, the taking of its ninth value, `mov rax,[rbp+..]`,
    /// `mov [rbp+78h],rax` and `mov r14,[rbp+78h]`.
    pub ninth: [(usize, &'static [u8]); 3],
    /// What it points to, the card's address of the frame's values and of the
    /// pass's, each `mov r8,[r14+..]`.
    pub values: [(usize, &'static [u8]); 2],
    /// What makes the card's address of a table.
    pub table: usize,
    pub table_bytes: [u8; 19],
    /// The buffer with the places of the things, `mov rcx,[rbx+..]`,
    /// `lea rdx,[rbp+78h]` and `mov rcx,[rcx+..]`, then the start of the
    /// function that makes the card's address of its table, the number of its
    /// entry, `mov r8d,[rcx+..]`, none where that is -1, and the heap,
    /// `mov rcx,[rcx+..]` and `add rcx,..`.
    pub things: usize,
    pub things_bytes: [u8; 15],
    pub things_table: usize,
    pub things_table_bytes: [u8; 21],
    /// Where a list is told which heap its tables lie in,
    /// `mov rax,[r15+..]`.
    pub heap: usize,
    pub heap_bytes: [u8; 4],
    /// All else the recording tells its list, the heaps, the targets, the
    /// viewports, the scissors, the root signature, a buffer of values, a
    /// table, the pipeline, the topology, a few constants, and the shading
    /// rate in two ways. Each takes the list into `rcx`, reads Direct3D's out
    /// of it and has no more than four values.
    pub states: [Thunk; 12],
    /// Whether the recording opens and closes its list by itself,
    /// `cmp byte ptr [rbp+..],0` of its eleventh value.
    pub opens: usize,
    pub opens_bytes: [u8; 7],
    /// In there, the taking of the view of the depth, `mov rcx,[rsi+..]`.
    pub depth: usize,
    pub depth_bytes: [u8; 4],
    /// Where a view is made, the taking of its texture, `mov r9,[rdi+..]`,
    /// and of Direct3D's own texture, `mov rdx,[rdi+..]`.
    pub view: usize,
    pub view_bytes: [u8; 4],
    pub texture: usize,
    pub texture_bytes: [u8; 4],
    /// Where a frame's passes are set up, the writing of the kind at the start
    /// of one, `mov [rbp+..],ebx`, and of the number of the view it draws,
    /// `mov [rbp+..],esi`.
    pub start: usize,
    pub start_bytes: [u8; 6],
    pub number: usize,
    pub number_bytes: [u8; 6],
    /// In the recording, whether the pass draws both eyes at once,
    /// `cmp byte ptr [rsi+..],0`.
    pub both_eyes: usize,
    pub both_eyes_bytes: [u8; 7],
    /// Where the recording looks a pipeline up by its key, the key in an entry
    /// of the table, `cmp rdi,[rax+..]`, and the pipeline behind it,
    /// `add rax,..`.
    pub key: usize,
    pub key_bytes: [u8; 4],
    pub keyed: usize,
    pub keyed_bytes: [u8; 4],
    /// Where a key gets the bit of a pipeline that draws a thing for each eye,
    /// `mov rax,..` and `or rdi,rax`.
    pub each_eye: usize,
    pub each_eye_bytes: [u8; 13],
    /// Where a pipeline is made from its key, the taking of how it cuts a leaf
    /// out, `mov eax,r8d`, `and eax,7` and `mov [rsp+68h],eax`, and of the
    /// kind of pass it is for, `mov rax,r15`, `shr rax,15h` and `and eax,7Fh`.
    pub cut: usize,
    pub cut_bytes: [u8; 10],
    pub pass_of: usize,
    pub pass_of_bytes: [u8; 10],
    /// In there, the first of the four kinds whose shader spreads the samples
    /// of a leaf by the number of its triangle, where the leaf is cut out by
    /// them, `cmp eax,7`, `jne`, `mov rcx,rbx`, `cmp dword ptr [rsp+68h],2`
    /// and `jne`.
    pub numbered: usize,
    pub numbered_bytes: [u8; 15],
    /// In there, the taking of the kind of program a pipeline's corners go
    /// through, `mov r12,r15`, `shr r12,0Dh` and `and r12d,7`, and for the
    /// kind that is a program of its own, the taking of its number in the
    /// game's table of them, `cmp r12d,7`, `jne`, `mov rcx,r15`,
    /// `shr rcx,10h` and `and ecx,1Fh`.
    pub corners: usize,
    pub corners_bytes: [u8; 11],
    pub program: usize,
    pub program_bytes: [u8; 16],
    /// In the recording, the table with a material's own values on its way
    /// into the list, `mov rax,[rsp+78h]`, the renderer, and
    /// `mov edx,[rax+..]`, the number the table has in the root signature.
    pub material: usize,
    pub material_bytes: [u8; 11],
    /// The drawing of one thing by the processor's own numbers, the list into
    /// `rcx`, then how many corners, how many times, the first number of the
    /// list, what is added to each and the first time.
    pub one: Thunk,
    /// In the recording, a thing's own values on their way into the list, the
    /// renderer in `r9` and `mov edx,[r9+..]`, the number they have in the
    /// root signature.
    pub own_values: usize,
    pub own_values_bytes: [u8; 7],
    /// Where a pipeline is made from its key, the three kinds of program for
    /// corners that are neither the plain one nor one of the table's, each
    /// `cmp r12d,..`, and then the plain one, for both eyes and for one,
    /// `test rcx,rcx` and `je`.
    pub kinds: [(usize, [u8; 4]); 3],
    pub plain: usize,
    pub plain_bytes: [u8; 5],
    pub pieces: PassPieces,
}

/// A pass of many draws is cut into two pieces or more, each with a list of
/// its own. One of fewer is recorded into the list its preparing is in.
pub struct PassPieces {
    /// From `mov edi,1`, the number of pieces, up to where it is taken,
    /// `mov [rbp-58h],edi`. `r14` holds the pass and `r13d` how many draws it
    /// has.
    pub run: usize,
    pub bytes: &'static [u8],
    /// In there, `cmp r13d,200h` and `jl` to the place for a pass that is not
    /// cut, which give way.
    pub asks_at: usize,
    pub asks_len: usize,
    pub uncut: usize,
    /// In there, where the number of pieces is taken.
    pub taken_at: usize,
    /// Where a renderer makes the lists that all passes of a frame are cut
    /// into, `cmp rcx,30h`, `mov edx,30h` and `cmp edi,30h`, each with where
    /// in it their number stands, a byte.
    pub lists: [(usize, &'static [u8], usize); 3],
}

/// In a pass, its kind, a `u32`, and the part of the picture it draws into,
/// left, top, right and bottom, an `i32` each.
pub const PASS_KIND: usize = 0x00;
pub const PASS_PICTURE: usize = 0xA6C;

/// In a pass, the number of the view it draws, a `u32`, and whether it draws
/// two of them at once, a byte.
pub const PASS_VIEW: usize = 0xACC;
pub const PASS_BOTH_EYES: usize = 0xB25;

/// How far before a pipeline of the renderer's the key it was made for lies, a
/// `u64`, and the bit of one that draws each thing twice, once for each eye.
pub const PIPELINE_KEY_BEFORE: usize = 0x08;
pub const KEY_EACH_EYE: u64 = 1 << 40;

/// What of a key tells how a pipeline cuts a leaf out, and the one that does
/// it by the samples of a pixel. Then the kind of pass it is for.
pub const KEY_CUT: u64 = 7;
pub const KEY_CUT_BY_SAMPLES: u64 = 2;
pub const KEY_PASS_FROM: u32 = 21;
pub const KEY_PASS: u64 = 0x7F;

/// The passes whose pixels spread those samples by the number of the triangle
/// in its draw, so a leaf looks another way once that changes.
pub const PASSES_BY_NUMBER: [u64; 4] = [7, 8, 9, 10];

/// What of a key tells the kind of program a pipeline's corners go through,
/// the kind that is one of the game's table of programs, and the number it has
/// there.
pub const KEY_CORNERS_FROM: u32 = 13;
pub const KEY_CORNERS: u64 = 7;
pub const KEY_CORNERS_BY_PROGRAM: u64 = 7;
pub const KEY_PROGRAM_FROM: u32 = 16;
pub const KEY_PROGRAM: u64 = 0x1F;

/// The kinds whose program looks at bones or at a list of things. All that are
/// neither one of these nor out of the table have the plain one, which puts a
/// corner where the first matrix of the thing's own values says, three rows of
/// four numbers, told from the camera's place.
pub const KEY_CORNERS_WITH_MORE: [u64; 3] = [1, 2, 3];

/// The programs of that table that bend a plant in the wind, grass and all
/// else. Both work the wind out the same way, and no other one of the game's
/// knows it.
pub const PROGRAMS_IN_THE_WIND: [u64; 2] = [11, 13];

/// The one that places a corner by its tangent and by its number, a flat stand
/// in for something far away. In every other vertex program of the exe, in the
/// table or not, the tangent goes to the pixels alone.
pub const PROGRAM_BY_TANGENT: u64 = 2;

/// The kinds of pass that draw depth alone, of what stands still, of what
/// moves and of the sun's shadows, near and far.
pub const PASSES_OF_DEPTH: [u32; 4] = [0, 1, 6, 7];

/// In a renderer, the number the table with a material's own values has in the
/// root signature of a pass's draws, a `u32`.
pub const RENDERER_MATERIAL: usize = 0x21A4;

/// The one a thing's own values have there, a `u32`.
pub const RENDERER_OWN_VALUES: usize = 0x219C;

/// In the renderer's own command list, the pointer to Direct3D's, and in its
/// own buffer the pointer to Direct3D's.
pub const LIST_DIRECT: usize = 0x08;
pub const BUFFER_DIRECT: usize = 0x10;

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
    record: Thunk {
        at: 0xE_4ACB,
        jump: [0xE9, 0x30, 0xA0, 0xF0, 0x01],
        function: 0x1FE_EB00,
        bytes: &[
            0x40, 0x55, 0x53, 0x56, 0x57, // push rbp, rbx, rsi, rdi
            0x41, 0x54, 0x41, 0x55, 0x41, 0x56, // push r12, r13, r14
            0x48, 0x8D, 0xAC, 0x24, 0xB0, 0xFD, 0xFF, 0xFF, // lea rbp,[rsp-250h]
        ],
    },
    kind: 0x1FE_EF07,
    kind_bytes: [0x8B, 0x0E],
    picture: 0x1FE_EED5,
    picture_bytes: [0xC5, 0xF8, 0x10, 0x86, 0x6C, 0x0A, 0x00, 0x00],
    draw: Thunk {
        at: 0x12_1110,
        jump: [0xE9, 0xCB, 0xC3, 0xF5, 0x01],
        function: 0x207_D4E0,
        bytes: &[
            0x48, 0x83, 0xEC, 0x48, // sub rsp,48h
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x45, 0x33, 0xD2, // xor r10d,r10d
            0x48, 0x8B, 0x12, // mov rdx,[rdx]
            0x4C, 0x89, 0x54, 0x24, 0x30, // mov [rsp+30h],r10
            0x4C, 0x89, 0x54, 0x24, 0x28, // mov [rsp+28h],r10
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x4C, 0x89, 0x4C, 0x24, 0x20, // mov [rsp+20h],r9
            0x4D, 0x8B, 0x48, 0x10, // mov r9,[r8+10h]
            0x44, 0x8B, 0x44, 0x24, 0x70, // mov r8d,[rsp+70h]
            0xFF, 0x90, 0xD8, 0x01, 0x00, 0x00, // call [rax+1D8h]
        ],
    },
    indices: Thunk {
        at: 0xD_3087,
        jump: [0xE9, 0x34, 0x55, 0xFB, 0x01],
        function: 0x208_85C0,
        bytes: &[
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0xFF, 0xA0, 0x58, 0x01, 0x00, 0x00, // jmp [rax+158h]
        ],
    },
    vertices: Thunk {
        at: 0x9_9A99,
        jump: [0xE9, 0xC2, 0xEF, 0xFE, 0x01],
        function: 0x208_8A60,
        bytes: &[
            0x48, 0x81, 0xEC, 0x38, 0x02, 0x00, 0x00, // sub rsp,238h
            0x48, 0x8B, 0x05, 0x52, 0x98, 0x6F, 0x04, // mov rax,[..]
            0x48, 0x33, 0xC4, // xor rax,rsp
            0x48, 0x89, 0x84, 0x24, 0x20, 0x02, 0x00, 0x00, // mov [rsp+220h],rax
            0x4C, 0x8B, 0x12, // mov r10,[rdx]
            0x4C, 0x8B, 0x42, 0x08, // mov r8,[rdx+8]
            0x49, 0x8B, 0xD2, // mov rdx,r10
            0x4D, 0x3B, 0xD0, // cmp r10,r8
            0x74, 0x22, // je
            0x4C, 0x8D, 0x4C, 0x24, 0x20, // lea r9,[rsp+20h]
            0x0F, 0x1F, 0x00, // nop
            0x48, 0x8B, 0x02, // mov rax,[rdx]
            0x4D, 0x8D, 0x49, 0x10, // lea r9,[r9+10h]
            0x48, 0x83, 0xC2, 0x08, // add rdx,8
        ],
    },
    submit: Thunk {
        at: 0xF_7919,
        jump: [0xE9, 0x82, 0x57, 0xF8, 0x01],
        function: 0x207_D0A0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
            0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
            0x55, 0x56, 0x57, // push rbp, rsi, rdi
            0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
            0x48, 0x8B, 0xEC, // mov rbp,rsp
            0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
            0x4C, 0x8B, 0xF2, // mov r14,rdx
            0x4C, 0x8B, 0xE1, // mov r12,rcx
        ],
    },
    submitted: 0x207_D1B0,
    submitted_bytes: [
        0x49, 0x8B, 0x07, // mov rax,[r15]
        0x4C, 0x8B, 0x60, 0x08, // mov r12,[rax+8]
    ],
    queue: 0x207_D315,
    queue_bytes: [
        0x49, 0x8B, 0x4C, 0x24, 0x08, // mov rcx,[r12+8]
        0x48, 0x85, 0xC9, // test rcx,rcx
        0x75, 0x04, // jne
        0x49, 0x8B, 0x0C, 0x24, // mov rcx,[r12]
    ],
    ninth: [
        (0x1FE_EB5A, &[0x48, 0x8B, 0x85, 0xD0, 0x02, 0x00, 0x00]),
        (0x1FE_EB6D, &[0x48, 0x89, 0x45, 0x78]),
        (0x1FE_EF39, &[0x4C, 0x8B, 0x75, 0x78]),
    ],
    values: [
        (0x1FE_EF46, &[0x4D, 0x8B, 0x06]),
        (0x1FE_EF4E, &[0x4D, 0x8B, 0x46, 0x08]),
    ],
    table: 0x207_FA30,
    table_bytes: [
        0x49, 0x63, 0xC0, // movsxd rax,r8d
        0x48, 0x0F, 0xAF, 0x41, 0x08, // imul rax,[rcx+8]
        0x48, 0x03, 0x41, 0x18, // add rax,[rcx+18h]
        0x48, 0x89, 0x02, // mov [rdx],rax
        0x48, 0x8B, 0xC2, // mov rax,rdx
        0xC3, // ret
    ],
    things: 0x1FE_F0AF,
    things_bytes: [
        0x48, 0x8B, 0x4B, 0x28, // mov rcx,[rbx+28h]
        0x48, 0x8D, 0x55, 0x78, // lea rdx,[rbp+78h]
        0x48, 0x8B, 0x89, 0xB0, 0xD3, 0x00, 0x00, // mov rcx,[rcx+0D3B0h]
    ],
    things_table: 0x1EA_5B4B,
    things_table_bytes: [
        0x44, 0x8B, 0x41, 0x40, // mov r8d,[rcx+40h]
        0x41, 0x83, 0xF8, 0xFF, // cmp r8d,-1
        0x74, 0x29, // je
        0x48, 0x8B, 0x49, 0x20, // mov rcx,[rcx+20h]
        0x48, 0x81, 0xC1, 0xD8, 0x02, 0x00, 0x00, // add rcx,2D8h
    ],
    heap: 0x208_8229,
    heap_bytes: [0x49, 0x8B, 0x47, 0x20],
    states: [
        // the heaps
        Thunk {
            at: 0x9_1E48,
            jump: [0xE9, 0xC3, 0x62, 0xFF, 0x01],
            function: 0x208_8110,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
                0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
                0x55, 0x56, 0x57, // push rbp, rsi, rdi
                0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
                0x48, 0x8B, 0xEC, // mov rbp,rsp
            ],
        },
        // the targets and the depth
        Thunk {
            at: 0x13_92A1,
            jump: [0xE9, 0xCA, 0xF3, 0xF4, 0x01],
            function: 0x208_8670,
            bytes: &[
                0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, // sub rsp,98h
                0x48, 0x8B, 0x05, 0x42, 0x9C, 0x6F, 0x04, // mov rax,[..]
                0x48, 0x33, 0xC4, // xor rax,rsp
                0x48, 0x89, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00, // mov [rsp+80h],rax
                0x4C, 0x8B, 0x0A, // mov r9,[rdx]
                0x4C, 0x8B, 0xD9, // mov r11,rcx
                0x4C, 0x8B, 0x52, 0x08, // mov r10,[rdx+8]
            ],
        },
        // the viewports
        Thunk {
            at: 0x13_AF16,
            jump: [0xE9, 0xE5, 0xDB, 0xF4, 0x01],
            function: 0x208_8B00,
            bytes: &[
                0x48, 0x81, 0xEC, 0xB8, 0x01, 0x00, 0x00, // sub rsp,1B8h
                0x48, 0x8B, 0x05, 0xB2, 0x97, 0x6F, 0x04, // mov rax,[..]
                0x48, 0x33, 0xC4, // xor rax,rsp
                0x48, 0x89, 0x84, 0x24, 0xA0, 0x01, 0x00, 0x00, // mov [rsp+1A0h],rax
                0x4C, 0x8B, 0x4A, 0x08, // mov r9,[rdx+8]
                0x4C, 0x8B, 0xD2, // mov r10,rdx
                0x4C, 0x8B, 0x02, // mov r8,[rdx]
            ],
        },
        // the scissors
        Thunk {
            at: 0xB_8EA8,
            jump: [0xE9, 0xC3, 0xF9, 0xFC, 0x01],
            function: 0x208_8870,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
                0x57, // push rdi
                0x48, 0x81, 0xEC, 0x30, 0x01, 0x00, 0x00, // sub rsp,130h
                0x48, 0x8B, 0x05, 0x3C, 0x9A, 0x6F, 0x04, // mov rax,[..]
                0x48, 0x33, 0xC4, // xor rax,rsp
                0x48, 0x89, 0x84, 0x24, 0x20, 0x01, 0x00, 0x00, // mov [rsp+120h],rax
                0x4C, 0x8B, 0x5A, 0x08, // mov r11,[rdx+8]
            ],
        },
        // the root signature
        Thunk {
            at: 0xA_640B,
            jump: [0xE9, 0x70, 0x21, 0xFE, 0x01],
            function: 0x208_8580,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x12, // mov rdx,[rdx]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x48, 0xFF, 0xA0, 0xF0, 0x00, 0x00, 0x00, // jmp [rax+0F0h]
            ],
        },
        // a buffer of values
        Thunk {
            at: 0x18_5E21,
            jump: [0xE9, 0xBA, 0x26, 0xF0, 0x01],
            function: 0x208_84E0,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x48, 0xFF, 0xA0, 0x30, 0x01, 0x00, 0x00, // jmp [rax+130h]
            ],
        },
        // a table
        Thunk {
            at: 0x14_0236,
            jump: [0xE9, 0xC5, 0x82, 0xF4, 0x01],
            function: 0x208_8500,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x48, 0xFF, 0xA0, 0x00, 0x01, 0x00, 0x00, // jmp [rax+100h]
            ],
        },
        // the pipeline
        Thunk {
            at: 0x3_93EC,
            jump: [0xE9, 0xEF, 0xF1, 0x04, 0x02],
            function: 0x208_85E0,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x12, // mov rdx,[rdx]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x48, 0xFF, 0xA0, 0xC8, 0x00, 0x00, 0x00, // jmp [rax+0C8h]
            ],
        },
        // the topology
        Thunk {
            at: 0x19_E827,
            jump: [0xE9, 0xD4, 0x9D, 0xEE, 0x01],
            function: 0x208_8600,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
                0x57, // push rdi
                0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                0x48, 0x8B, 0x79, 0x08, // mov rdi,[rcx+8]
                0x8B, 0xCA, // mov ecx,edx
                0x48, 0x8B, 0x07, // mov rax,[rdi]
                0x48, 0x8B, 0x98, 0xA0, 0x00, 0x00, 0x00, // mov rbx,[rax+0A0h]
            ],
        },
        // a few constants
        Thunk {
            at: 0x4_52B9,
            jump: [0xE9, 0x62, 0x32, 0x04, 0x02],
            function: 0x208_8520,
            bytes: &[
                0x48, 0x83, 0xEC, 0x38, // sub rsp,38h
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x4D, 0x8B, 0xD1, // mov r10,r9
                0x49, 0xC1, 0xEA, 0x02, // shr r10,2
                0x4D, 0x8B, 0xC8, // mov r9,r8
                0x45, 0x8B, 0xC2, // mov r8d,r10d
                0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00, // mov dword ptr [rsp+20h],0
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0xFF, 0x90, 0x20, 0x01, 0x00, 0x00, // call [rax+120h]
            ],
        },
        // the shading rate of a pipeline
        Thunk {
            at: 0xA_50F1,
            jump: [0xE9, 0x4A, 0x38, 0xFE, 0x01],
            function: 0x208_8940,
            bytes: &[
                0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
                0x83, 0xBA, 0xC0, 0x07, 0x00, 0x00, 0x00, // cmp dword ptr [rdx+7C0h],0
                0x74, 0x50, // je
                0x80, 0x79, 0x10, 0x00, // cmp byte ptr [rcx+10h],0
                0x0F, 0xB6, 0x92, 0xC4, 0x07, 0x00, 0x00, // movzx edx,byte ptr [rdx+7C4h]
                0x48, 0x89, 0x5C, 0x24, 0x20, // mov [rsp+20h],rbx
                0x48, 0x8B, 0x59, 0x08, // mov rbx,[rcx+8]
            ],
        },
        // the picture of shading rates
        Thunk {
            at: 0x1_A74E,
            jump: [0xE9, 0x6D, 0xE2, 0x06, 0x02],
            function: 0x208_89C0,
            bytes: &[
                0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
                0x57, // push rdi
                0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                0x48, 0x8B, 0xF1, // mov rsi,rcx
                0x49, 0x8B, 0xF8, // mov rdi,r8
                0x48, 0x8B, 0xCA, // mov rcx,rdx
                0xE8, 0x18, 0xFF, 0xF7, 0xFD, // call
                0x84, 0xC0, // test al,al
                0x74, 0x55, // je
                0x48, 0x8B, 0x4E, 0x08, // mov rcx,[rsi+8]
            ],
        },
    ],
    opens: 0x1FE_EBFB,
    opens_bytes: [0x80, 0xBD, 0xE0, 0x02, 0x00, 0x00, 0x00],
    depth: 0x1FE_EC93,
    depth_bytes: [0x48, 0x8B, 0x4E, 0x58],
    view: 0x1E8_F2DA,
    view_bytes: [0x4C, 0x8B, 0x4F, 0x20],
    texture: 0x207_9A26,
    texture_bytes: [0x48, 0x8B, 0x57, 0x10],
    start: 0x1FB_FA04,
    start_bytes: [0x89, 0x9D, 0x10, 0x12, 0x00, 0x00],
    number: 0x1FB_FAD4,
    number_bytes: [0x89, 0xB5, 0xDC, 0x1C, 0x00, 0x00],
    both_eyes: 0x1FE_ED1B,
    both_eyes_bytes: [0x80, 0xBE, 0x25, 0x0B, 0x00, 0x00, 0x00],
    key: 0x1FC_92E2,
    key_bytes: [0x48, 0x3B, 0x78, 0x10],
    keyed: 0x1FC_9307,
    keyed_bytes: [0x48, 0x83, 0xC0, 0x18],
    each_eye: 0x213_1673,
    each_eye_bytes: [
        0x48, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, // mov rax,..
        0x48, 0x0B, 0xF8, // or rdi,rax
    ],
    cut: 0x1FA_BAA8,
    cut_bytes: [0x41, 0x8B, 0xC0, 0x83, 0xE0, 0x07, 0x89, 0x44, 0x24, 0x68],
    pass_of: 0x1FA_D021,
    pass_of_bytes: [0x49, 0x8B, 0xC7, 0x48, 0xC1, 0xE8, 0x15, 0x83, 0xE0, 0x7F],
    numbered: 0x1FA_D0E0,
    numbered_bytes: [
        0x83, 0xF8, 0x07, 0x75, 0x2E, // cmp eax,7 and jne
        0x48, 0x8B, 0xCB, // mov rcx,rbx
        0x83, 0x7C, 0x24, 0x68, 0x02, 0x75, 0x12, // cmp dword ptr [rsp+68h],2 and jne
    ],
    corners: 0x1FA_BF09,
    corners_bytes: [
        0x4D, 0x8B, 0xE7, // mov r12,r15
        0x49, 0xC1, 0xEC, 0x0D, // shr r12,0Dh
        0x41, 0x83, 0xE4, 0x07, // and r12d,7
    ],
    program: 0x1FA_CF3F,
    program_bytes: [
        0x41, 0x83, 0xFC, 0x07, 0x75, 0x2C, // cmp r12d,7 and jne
        0x49, 0x8B, 0xCF, // mov rcx,r15
        0x48, 0xC1, 0xE9, 0x10, // shr rcx,10h
        0x83, 0xE1, 0x1F, // and ecx,1Fh
    ],
    material: 0x1FE_F5F6,
    material_bytes: [
        0x48, 0x8B, 0x44, 0x24, 0x78, // mov rax,[rsp+78h]
        0x8B, 0x90, 0xA4, 0x21, 0x00, 0x00, // mov edx,[rax+21A4h]
    ],
    one: Thunk {
        at: 0x14_E354,
        jump: [0xE9, 0xA7, 0xE4, 0xF2, 0x01],
        function: 0x207_C800,
        bytes: &[
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x4C, 0x8B, 0x50, 0x68, // mov r10,[rax+68h]
            0x49, 0xFF, 0xE2, // jmp r10
        ],
    },
    own_values: 0x1FF_017F,
    own_values_bytes: [0x41, 0x8B, 0x91, 0x9C, 0x21, 0x00, 0x00],
    kinds: [
        (0x1FA_CF71, [0x41, 0x83, 0xFC, 0x01]),
        (0x1FA_CFA0, [0x41, 0x83, 0xFC, 0x02]),
        (0x1FA_CFCC, [0x41, 0x83, 0xFC, 0x03]),
    ],
    plain: 0x1FA_CFF8,
    plain_bytes: [0x48, 0x85, 0xC9, 0x74, 0x0F],
    pieces: PassPieces {
        run: 0x1FE_E07C,
        bytes: &[
            0xBF, 0x01, 0x00, 0x00, 0x00, // mov edi,1
            0x45, 0x38, 0xAE, 0xD8, 0x0A, 0x00, 0x00, // cmp [r14+0AD8h],r13b
            0x0F, 0x84, 0x06, 0x01, 0x00, 0x00, // je
            0x41, 0x8B, 0x0E, // mov ecx,[r14]
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0xC7, 0x6A, 0x00, 0x00, // call
            0x4C, 0x8B, 0x6D, 0xC8, // mov r13,[rbp-38h]
            0x84, 0xC0, // test al,al
            0x0F, 0x84, 0xF3, 0x00, 0x00, 0x00, // je
            0x41, 0x81, 0xFD, 0x00, 0x02, 0x00, 0x00, // cmp r13d,200h
            0x0F, 0x8C, 0xE6, 0x00, 0x00, 0x00, // jl
            0x41, 0x8B, 0xC5, // mov eax,r13d
            0x99, // cdq
            0x0F, 0xB6, 0xD2, // movzx edx,dl
            0x03, 0xC2, // add eax,edx
            0xC1, 0xF8, 0x08, // sar eax,8
            0xBF, 0x04, 0x00, 0x00, 0x00, // mov edi,4
            0x3B, 0xC7, // cmp eax,edi
            0x0F, 0x4C, 0xF8, // cmovl edi,eax
            0x89, 0x7D, 0xA8, // mov [rbp-58h],edi
        ],
        asks_at: 0x29,
        asks_len: 13,
        uncut: 0x1FE_E198,
        taken_at: 0x4C,
        lists: [
            (0x1FD_64F3, &[0x48, 0x83, 0xF9, 0x30], 3),
            (0x1FD_6550, &[0xBA, 0x30, 0x00, 0x00, 0x00], 1),
            (0x1FD_692E, &[0x83, 0xFF, 0x30], 2),
        ],
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;
    use game::layout::QUEUE_HOLDER;

    use super::*;

    fn known() -> impl Iterator<Item = &'static Places> {
        Version::ALL.into_iter().filter_map(Places::of)
    }

    #[test]
    fn the_bytes_of_a_pass_s_draws_name_the_places_the_mod_reads() {
        for draws in known() {
            for thunk in [&draws.record, &draws.draw, &draws.indices, &draws.vertices] {
                assert_eq!(thunk.goes_to(), Some(thunk.function), "at {:#X}", thunk.at);
            }
            assert_eq!(draws.kind_bytes, [0x8B, 0x0E]);
            assert_eq!(PASS_KIND, 0);
            assert_eq!(displacement(&draws.picture_bytes, 4), Some(PASS_PICTURE));
            for list in [draws.draw.bytes[7], draws.indices.bytes[3]] {
                assert_eq!(usize::from(list), LIST_DIRECT);
            }
            let buffer = usize::from(draws.draw.bytes[35]);
            assert_eq!(buffer, BUFFER_DIRECT);
        }
    }

    #[test]
    fn the_bytes_of_a_frame_s_lists_name_the_places_the_mod_reads() {
        for draws in known() {
            let submit = &draws.submit;
            assert_eq!(submit.goes_to(), Some(submit.function));
            let list = usize::from(draws.submitted_bytes[6]);
            assert_eq!(list, LIST_DIRECT);
            // `mov rcx,[r12]` names no distance, so the first pointer starts the holder
            assert_eq!(draws.queue_bytes[10..], [0x49, 0x8B, 0x0C, 0x24]);
            let second = usize::from(draws.queue_bytes[4]);
            assert_eq!(QUEUE_HOLDER, [0, second]);
        }
    }

    #[test]
    fn the_bytes_of_the_recording_name_the_ninth_value_and_the_eleventh() {
        for draws in known() {
            // seven pushes and the frame lie below what the caller left on the stack
            let frame = 0x250 + 7 * 8;
            let [ninth, kept, taken] = draws.ninth;
            assert_eq!(displacement(ninth.1, 3), Some(frame + 9 * 8));
            assert_eq!(kept.1[3], taken.1[3]);
            // two values behind the ninth
            assert_eq!(displacement(&draws.opens_bytes, 2), Some(frame + 11 * 8));
        }
    }

    #[test]
    fn all_else_a_list_is_told_goes_through_a_function_of_its_own() {
        for draws in known() {
            for (number, thunk) in draws.states.iter().enumerate() {
                assert_eq!(thunk.goes_to(), Some(thunk.function), "at {:#X}", thunk.at);
                // each is a function of its own
                let same = |other: &Thunk| other.function == thunk.function;
                assert_eq!(draws.states.iter().position(same), Some(number));
            }
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_view_name_the_places_the_mod_reads() {
        for draws in known() {
            let start = displacement(&draws.start_bytes, 2).unwrap() - PASS_KIND;
            let number = displacement(&draws.number_bytes, 2).unwrap() - start;
            assert_eq!(number, PASS_VIEW);
            let both_eyes = displacement(&draws.both_eyes_bytes, 2);
            assert_eq!(both_eyes, Some(PASS_BOTH_EYES));
            let [key, pipeline] = [draws.key_bytes[3], draws.keyed_bytes[3]];
            assert_eq!(usize::from(pipeline - key), PIPELINE_KEY_BEFORE);
            let bit = u64::from_le_bytes(draws.each_eye_bytes[2..10].try_into().unwrap());
            assert_eq!(bit, KEY_EACH_EYE);
            let [cut, pass] = [draws.cut_bytes[5], draws.pass_of_bytes[9]].map(u64::from);
            assert_eq!([cut, pass], [KEY_CUT, KEY_PASS]);
            let from = u32::from(draws.pass_of_bytes[6]);
            assert_eq!(from, KEY_PASS_FROM);
            let [first, by_samples] = [2, 12].map(|at| u64::from(draws.numbered_bytes[at]));
            assert_eq!(first, PASSES_BY_NUMBER[0]);
            assert_eq!(by_samples, KEY_CUT_BY_SAMPLES);
        }
    }

    #[test]
    fn the_bytes_of_a_plant_s_program_name_the_places_the_mod_reads() {
        for draws in known() {
            let (corners, program) = (&draws.corners_bytes, &draws.program_bytes);
            assert_eq!(u32::from(corners[6]), KEY_CORNERS_FROM);
            assert_eq!(u64::from(corners[10]), KEY_CORNERS);
            assert_eq!(u64::from(program[3]), KEY_CORNERS_BY_PROGRAM);
            assert_eq!(u32::from(program[12]), KEY_PROGRAM_FROM);
            assert_eq!(u64::from(program[15]), KEY_PROGRAM);
            let material = displacement(&draws.material_bytes, 7);
            assert_eq!(material, Some(RENDERER_MATERIAL));
        }
    }

    #[test]
    fn the_bytes_of_a_draw_of_one_thing_name_the_places_the_mod_reads() {
        for draws in known() {
            let one = &draws.one;
            assert_eq!(one.goes_to(), Some(one.function));
            assert_eq!(usize::from(one.bytes[3]), LIST_DIRECT);
            // Direct3D's own function for it is the 13th of a list's
            assert_eq!(usize::from(one.bytes[10]), 13 * size_of::<usize>());
            let values = displacement(&draws.own_values_bytes, 3);
            assert_eq!(values, Some(RENDERER_OWN_VALUES));
            let kinds = draws.kinds.map(|(_, bytes)| u64::from(bytes[3]));
            assert_eq!(kinds, KEY_CORNERS_WITH_MORE);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_pieces_name_where_the_question_leads() {
        for draws in known() {
            let pieces = &draws.pieces;
            let end = pieces.asks_at + pieces.asks_len;
            let asks = &pieces.bytes[pieces.asks_at..end];
            assert_eq!(asks[..7], [0x41, 0x81, 0xFD, 0x00, 0x02, 0x00, 0x00]);
            assert_eq!(asks[7..9], [0x0F, 0x8C]);
            let uncut = pieces.run + end + displacement(asks, 9).unwrap();
            assert_eq!(uncut, pieces.uncut);
            assert_eq!(pieces.bytes[pieces.taken_at..], [0x89, 0x7D, 0xA8]);
            // the pass is still in `r14` where its kind is taken
            assert_eq!(pieces.bytes[18..21], [0x41, 0x8B, 0x0E]);
            // all three name the same number of lists
            for (_, bytes, number) in pieces.lists {
                assert_eq!(bytes[number], 48);
            }
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

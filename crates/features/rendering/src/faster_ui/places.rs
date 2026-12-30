//! Where the engine behind the game's pages holds an element against the
//! rules of a style sheet, `cohtml.WindowsDesktop.dll`.
//!
//! A rule is one selector with its parts, `.menu div.title` has two, and each
//! part is a row of conditions. The last part is for the element itself and
//! lies in the rule, the others are for those it lies in, the nearest first.
//! The engine files a rule by the class its last part starts with, and all
//! whose last part starts otherwise lie in one list, some 2,100 for the
//! game's pages. It goes through the list of each class the element has and
//! through that one, and holds the element against every rule in them.

use base::game_build::Version;
use engine::patch::CallSpot;

/// The library the game shows its pages with.
pub const LIBRARY: &str = "cohtml.WindowsDesktop.dll";

pub struct Places {
    /// The time stamp in the library's header.
    pub stamp: u32,
    /// The search for the rules of one element in one sheet, which has both
    /// loops below, and the only two calls of it. It takes four things.
    pub search: usize,
    pub search_calls: [usize; 2],
    pub search_call_bytes: [[u8; 5]; 2],
    /// The two loops over a list of rules, for each class and for the rest,
    /// `mov rdx,[rbx]`, `lea rcx,[rbp-29h]`, `call`, `add rbx,8`,
    /// `cmp rbx,rdi`, `jne`, with the list's next rule in `rbx`, its end in
    /// `rdi` and what the engine knows of the element at `rbp-29h`.
    pub loops: [usize; 2],
    pub loop_bytes: [[u8; LOOP_LEN]; 2],
    /// Holding the element against one rule, which takes what the engine
    /// knows in `rcx` and the rule in `rdx`. The element is the first thing
    /// the first pointer in there goes to.
    pub rule: usize,
    pub rule_bytes: [u8; 127],
    /// Holding an element against a part.
    pub part: usize,
    pub part_bytes: [u8; 142],
    /// The conditions it asks for one after the other, up to where the name
    /// of an element of a page's own kind is held against the rule's, and the
    /// table that says where each kind of condition is looked at.
    pub condition: usize,
    pub condition_bytes: [u8; 205],
    pub kinds: usize,
    pub kinds_bytes: [u8; 32],
    /// Going from an element to all it lies in, to the one right above it,
    /// and what says which of the two a rule asks for.
    pub above: usize,
    pub above_bytes: [u8; 76],
    pub right_above: usize,
    pub right_above_bytes: [u8; 44],
    pub which: usize,
    pub which_bytes: [u8; 42],
    /// What answers with the name of an element of a page's own kind, in
    /// small letters, and how it reads the text the element keeps it in.
    pub own_name: usize,
    pub own_name_bytes: [u8; 24],
    pub text: usize,
    pub text_bytes: [u8; 40],
    /// What answers with the name of all others, up to where that is a text
    /// of the element's. The rest have one that is always the same, such as
    /// `#document` for the page itself, which is an element by its flags and
    /// has a tag of a page's own kinds.
    pub fixed_name: usize,
    pub fixed_name_bytes: [u8; 45],
    /// Putting a rule into a sheet's lists and taking one out, the only two
    /// that change them.
    pub changes: [Change; 2],
    /// Where a text is bound to a value of the game's that cannot be worked
    /// out just now, such as a name a player does not have, and so is set to
    /// an empty one, `test r12b,r12b`, `jne` past it, and with what binds it
    /// in `r15` the element, `mov rcx,[r15+10h]`, and its own function for
    /// that. It does so in every frame, though the text is empty already.
    pub empty_text: usize,
    pub empty_text_bytes: [u8; 32],
    /// Where it goes on past that, and needs none of the registers.
    pub empty_text_past: usize,
    pub empty_text_past_bytes: [u8; 12],
    /// In what that function comes to, whether the element has anything in
    /// it to be taken out.
    pub children: usize,
    pub children_bytes: [u8; 33],
    /// Handing a view a script that runs in each page it loads from then on,
    /// before the page's own. It takes the view and a text that ends in a
    /// nought, and keeps a copy.
    pub add_script: usize,
    pub add_script_bytes: [u8; 56],
    /// In the exe and not in the library, where the game has just made the
    /// view of its menus and the driving screen and sets it up, `mov
    /// rcx,[rdi+1C8h]`, `mov rax,[rcx]`, two numbers, the view's own function
    /// for a limit of its caches, and last what keeps the view.
    pub new_view: usize,
    pub new_view_bytes: [u8; 62],
    /// The rest is in the exe too. Putting the pages' job into its group's
    /// queue, `lea rdx,[r14+0C8h]`, `lea r8,[rbp-80h]`, `mov rcx,rbx` and the
    /// call, with what counts the job in `rdx`.
    pub post: CallSpot,
    /// Where the thunk goes, with the part of it that says where a job keeps
    /// what counts it, `mov [rdi+48h],r14`.
    pub posts: usize,
    pub posts_keep: usize,
    pub posts_keep_bytes: [u8; 28],
    /// Waiting until a number of jobs is done, which runs others meanwhile,
    /// with the group in `rcx` and the number in `rdx`. The whole function,
    /// which gives way.
    pub wait: usize,
    pub wait_bytes: [u8; 64],
    /// Running the next job of a group, up to where it has taken that out of
    /// the queue.
    pub run_one: usize,
    pub run_one_bytes: [u8; 115],
}

/// In a group of the game's jobs, how many stand in its queue and which slot
/// the next one is in, both an `i32`, and where the slots start and end.
pub const GROUP_COUNT: usize = 0x140;
pub const GROUP_HEAD: usize = 0x138;
pub const GROUP_RING: usize = 0x120;
pub const GROUP_RING_END: usize = 0x128;

/// In a job, the pointer to what counts it.
pub const JOB_COUNTED_BY: usize = 0x48;

/// Where the call of the view's function stands in `Places::new_view`, whole
/// with its place in the view's table.
pub const LIMIT_CALL: usize = 21;
pub const LIMIT_CALL_LEN: usize = 6;

/// In the function table of a view, the one for a limit of its caches.
pub const TABLE_LIMIT: usize = 0x188;

/// How much of `Places::empty_text` gives way, up to the element in `rcx`.
pub const EMPTY_TEXT_LEN: usize = 13;

/// A function whose first instructions give way to a jump.
pub struct Change {
    pub function: usize,
    pub bytes: [u8; 32],
}

impl Change {
    /// The bytes that give way, whole instructions.
    pub fn start(&self) -> [u8; START_LEN] {
        let [b0, b1, b2, b3, b4, ..] = self.bytes;
        [b0, b1, b2, b3, b4]
    }
}

/// The length of a loop.
pub const LOOP_LEN: usize = 21;

/// How much of a function's start a jump takes the place of.
pub const START_LEN: usize = 5;

/// In a rule, its last part. From there, the pointer to the parts above, how
/// many there are, a `u32`, and the pointer to one byte for each that says
/// how it is reached.
pub const RULE_LAST: usize = 0x20;
pub const LAST_ABOVE: usize = 0x40;
pub const LAST_ABOVE_COUNT: usize = 0x48;
pub const LAST_REACHES: usize = 0x50;

/// The bytes that say a part is for anything the element lies in and for what
/// it lies right in. Others are for what stands beside it.
pub const REACH_ABOVE: u8 = 0;
pub const REACH_RIGHT_ABOVE: u8 = 1;

/// The length of a part. In it, its first condition, the pointer to the
/// others and how many of those there are, a `u32`.
pub const PART_LEN: usize = 0x40;
pub const PART_FIRST: usize = 0;
pub const PART_OTHERS: usize = 0x30;
pub const PART_OTHER_COUNT: usize = 0x38;

/// The length of a condition. In it, its kind, a byte, its value, and the
/// pointer to the name where it asks for a page's own kind of element.
pub const CONDITION_LEN: usize = 0x30;
pub const CONDITION_KIND: usize = 0;
pub const CONDITION_VALUE: usize = 8;
pub const CONDITION_KIND_NAME: usize = 0x10;

/// The kinds the mod looks at itself. A tag's value is one byte, a name's and
/// a class' a pointer to its text.
pub const KIND_ANYTHING: u8 = 0;
pub const KIND_TAG: u8 = 1;
pub const KIND_NAME: u8 = 2;
pub const KIND_CLASS: u8 = 3;

/// The two tags an element of a page's own kind has, which is told by its
/// name too.
pub const OWN_KINDS: [u8; 2] = [0x97, 0x99];

/// The bit of an element's flags that says its name is a text of its own,
/// where `Places::fixed_name` answers.
pub const NAMED_BY_TEXT: u8 = 1 << 6;

/// In an element, its flags, whose first bit says that it is one and no text
/// or the like, its tag, a byte, what it lies in, how much lies in it, a
/// `u32`, the pointer to its name, whose text is empty where it has none, the
/// pointer to its classes and how many of those there are, a `u32`.
pub const ELEMENT_FLAGS: usize = 0x20;
pub const ELEMENT_TAG: usize = 0x28;
pub const ELEMENT_PARENT: usize = 0x30;
pub const ELEMENT_CHILD_COUNT: usize = 0xC0;
pub const ELEMENT_NAME: usize = 0x1E8;
pub const ELEMENT_CLASSES: usize = 0x1F0;
pub const ELEMENT_CLASS_COUNT: usize = 0x1F8;

/// In the function table of an element, the one that answers with the name of
/// its kind. Where that is `Places::own_name`, the element keeps it in a text.
pub const TABLE_KIND_NAME: usize = 0x130;
pub const ELEMENT_KIND_NAME: usize = 0x238;

/// Where a text has its letters. The first bit of its first byte says that
/// they lie in the text itself, behind that byte, which holds twice their
/// number. Otherwise a pointer to them stands further back, and the first
/// eight bytes hold that number.
pub const TEXT_WITHIN: usize = 1;
pub const TEXT_ELSEWHERE: usize = 0x10;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    /// The bytes of the exe, as `Image::check` takes them.
    pub fn game_runs(&self) -> [(usize, &[u8]); 5] {
        [
            (self.new_view, &self.new_view_bytes),
            self.post.place(),
            (self.posts_keep, &self.posts_keep_bytes),
            (self.wait, &self.wait_bytes),
            (self.run_one, &self.run_one_bytes),
        ]
    }

    /// Every run of bytes of the library.
    pub fn runs(&self) -> [(usize, &[u8]); 20] {
        let [first_call, second_call] = self.search_calls;
        let [first_call_bytes, second_call_bytes] = &self.search_call_bytes;
        let [classes, rest] = self.loops;
        let [classes_bytes, rest_bytes] = &self.loop_bytes;
        let [add, remove] = &self.changes;
        [
            (first_call, first_call_bytes),
            (second_call, second_call_bytes),
            (classes, classes_bytes),
            (rest, rest_bytes),
            (self.rule, &self.rule_bytes),
            (self.part, &self.part_bytes),
            (self.condition, &self.condition_bytes),
            (self.kinds, &self.kinds_bytes),
            (self.above, &self.above_bytes),
            (self.right_above, &self.right_above_bytes),
            (self.which, &self.which_bytes),
            (self.own_name, &self.own_name_bytes),
            (self.text, &self.text_bytes),
            (self.fixed_name, &self.fixed_name_bytes),
            (add.function, &add.bytes),
            (remove.function, &remove.bytes),
            (self.empty_text, &self.empty_text_bytes),
            (self.empty_text_past, &self.empty_text_past_bytes),
            (self.children, &self.children_bytes),
            (self.add_script, &self.add_script_bytes),
        ]
    }
}

static V0_10_2: Places = Places {
    stamp: 0x6754_39C7,
    search: 0x3E_EC00,
    search_calls: [0x3E_F678, 0x3E_FD12],
    search_call_bytes: [
        [0xE8, 0x83, 0xF5, 0xFF, 0xFF],
        [0xE8, 0xE9, 0xEE, 0xFF, 0xFF],
    ],
    loops: [0x3E_EE50, 0x3E_EDF2],
    loop_bytes: [
        [
            0x48, 0x8B, 0x13, 0x48, 0x8D, 0x4D, 0xD7, 0xE8, 0x14, 0x00, 0x00, 0x00, 0x48, 0x83,
            0xC3, 0x08, 0x48, 0x3B, 0xDF, 0x75, 0xEB,
        ],
        [
            0x48, 0x8B, 0x13, 0x48, 0x8D, 0x4D, 0xD7, 0xE8, 0x72, 0x00, 0x00, 0x00, 0x48, 0x83,
            0xC3, 0x08, 0x48, 0x3B, 0xDF, 0x75, 0xEB,
        ],
    ],
    rule: 0x3E_EE70,
    rule_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x6C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18,
        0x57, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xEC, 0x60, //
        0x48, 0x8B, 0x01, // mov rax,[rcx]
        0x48, 0x8D, 0x7A, 0x20, // lea rdi,[rdx+20h], the last part
        0x48, 0x8B, 0x69, 0x08, 0x48, 0x8B, 0xF2, 0x4C, 0x8B, 0xF1, 0x4C, 0x8B, 0xC5, 0x48, 0x8B,
        0xCF, //
        0x4C, 0x8B, 0x38, // mov r15,[rax], the element
        0x49, 0x8B, 0xD7, 0xE8, 0xC6, 0xED, 0xFF, 0xFF, // against the last part
        0x8B, 0xD8, 0x85, 0xC0, 0x74, 0x3F, // done where it is a no
        0x8B, 0x4F, 0x48, // mov ecx,[rdi+48h], how many are above
        0x48, 0xFF, 0xC1, 0x48, 0x83, 0xF9, 0x01, 0x76, 0x33, 0x49, 0x8B, 0xD7, 0x48, 0x89, 0x7C,
        0x24, 0x40, 0x48, 0x8D, 0x4C, 0x24, 0x40, 0x48, 0xC7, 0x44, 0x24, 0x48, 0x01, 0x00, 0x00,
        0x00, 0x48, 0x89, 0x6C, 0x24, 0x50, 0xE8, 0xF4, 0xF2, 0xFF, 0xFF, 0x8B, 0xC8, 0x85, 0xC0,
        0x75, 0x04, 0x33, 0xDB, 0xEB, 0x09, 0x8D, 0x43, 0xFE, 0x83, 0xF8, 0x01, 0x0F, 0x47, 0xD9,
    ],
    part: 0x3E_DC70,
    part_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x6C, 0x24, 0x18, 0x56, 0x57, 0x41, 0x56, 0x48,
        0x83, 0xEC, 0x30, //
        0x8B, 0x71, 0x38, // mov esi,[rcx+38h], how many others
        0x33, 0xDB, 0x48, 0xFF, 0xC6, 0xC7, 0x44, 0x24, 0x50, 0x01, 0x00, 0x00, 0x00, 0x49, 0x8B,
        0xE8, 0x4C, 0x8B, 0xF2, 0x48, 0x8B, 0xF9, 0x0F, 0x1F, 0x44, 0x00, 0x00, 0x48, 0x3B, 0xDE,
        0x74, 0x42, 0x48, 0x85, 0xDB, 0x75, 0x05, 0x48, 0x8B, 0xCF, 0xEB, 0x13, //
        0x48, 0x8B, 0x47, 0x30, // mov rax,[rdi+30h], the others
        0x48, 0x8D, 0x0C, 0x5B, 0x48, 0xC1, 0xE1, 0x04, // times 30h
        0x48, 0x83, 0xC0, 0xD0, 0x48, 0x03, 0xC8, 0x48, 0x8D, 0x44, 0x24, 0x50, 0x45, 0x33, 0xC9,
        0x4C, 0x8B, 0xC5, 0x48, 0x89, 0x44, 0x24, 0x20, 0x49, 0x8B, 0xD6, 0xE8, 0xF6, 0xFC, 0xFF,
        0xFF, 0x84, 0xC0, 0x74, 0x05, 0x48, 0xFF, 0xC3, 0xEB, 0xBD, 0x33, 0xC0, 0xEB, 0x04, 0x8B,
        0x44, 0x24, 0x50, 0x48, 0x8B, 0x5C, 0x24, 0x58, 0x48, 0x8B, 0x6C, 0x24, 0x60, 0x48, 0x83,
        0xC4, 0x30, 0x41, 0x5E, 0x5F, 0x5E, 0xC3,
    ],
    condition: 0x3E_D9D0,
    condition_bytes: [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8B, 0xD9, 0x4C, 0x8B, 0xDA, //
        0x0F, 0xB6, 0x09, // movzx ecx,byte ptr [rcx], the kind
        0x83, 0xF9, 0x07, 0x77, 0x4A, 0x48, 0x8D, 0x15, 0x15, 0x26, 0xC1, 0xFF, //
        0x44, 0x8B, 0x94, 0x8A, 0x48, 0xDC, 0x3E, 0x00, // mov r10d,[rdx+rcx*4+3EDC48h]
        0x4C, 0x03, 0xD2, 0x41, 0xFF, 0xE2, //
        0xB0, 0x01, 0x48, 0x83, 0xC4, 0x40, 0x5B, 0xC3, // anything, a yes
        0x49, 0x8B, 0x8B, 0xF0, 0x01, 0x00, 0x00, // a class, mov rcx,[r11+1F0h]
        0x41, 0x8B, 0x83, 0xF8, 0x01, 0x00, 0x00, // mov eax,[r11+1F8h]
        0x48, 0x8D, 0x14, 0xC1, 0x48, 0x3B, 0xCA, 0x74, 0x16, //
        0x48, 0x8B, 0x43, 0x08, // mov rax,[rbx+8]
        0x0F, 0x1F, 0x40, 0x00, 0x48, 0x39, 0x01, 0x74, 0xD4, 0x48, 0x83, 0xC1, 0x08, 0x48, 0x3B,
        0xCA, 0x75, 0xF2, 0x32, 0xC0, 0x48, 0x83, 0xC4, 0x40, 0x5B, 0xC3, //
        0x49, 0x8B, 0x83, 0xE8, 0x01, 0x00, 0x00, // a name, mov rax,[r11+1E8h]
        0x48, 0x39, 0x43, 0x08, 0x75, 0xEB, 0x80, 0x38, 0x00, 0x74, 0xE6, 0xB0, 0x01, 0x48, 0x83,
        0xC4, 0x40, 0x5B, 0xC3, //
        0x0F, 0xB6, 0x43, 0x08, // a tag, movzx eax,byte ptr [rbx+8]
        0x41, 0x3A, 0x43, 0x28, // cmp al,[r11+28h]
        0x74, 0x0B, 0x32, 0xDB, 0x0F, 0xB6, 0xC3, 0x48, 0x83, 0xC4, 0x40, 0x5B, 0xC3, //
        0x04, 0x69, 0xA8, 0xFD, // add al,69h, test al,0FDh, a page's own kinds
        0x74, 0x0B, 0xB3, 0x01, 0x0F, 0xB6, 0xC3, 0x48, 0x83, 0xC4, 0x40, 0x5B, 0xC3, //
        0x49, 0x8B, 0x03, 0x48, 0x8D, 0x54, 0x24, 0x20, 0x49, 0x8B, 0xCB, //
        0xFF, 0x90, 0x30, 0x01, 0x00, 0x00, // call [rax+130h], the element's kind
        0xF6, 0x00, 0x01, // test byte ptr [rax],1
        0x48, 0x8D, 0x50, 0x01, // lea rdx,[rax+1]
        0x75, 0x04, 0x48, 0x8B, 0x50, 0x10, // mov rdx,[rax+10h]
        0x48, 0x8D, 0x4B, 0x10, // lea rcx,[rbx+10h], the rule's
        0xE8, 0xD3, 0xC2, 0x00, 0x00,
    ],
    kinds: 0x3E_DC48,
    kinds_bytes: [
        0xF9, 0xD9, 0x3E, 0x00, 0x50, 0xDA, 0x3E, 0x00, 0x36, 0xDA, 0x3E, 0x00, 0x01, 0xDA, 0x3E,
        0x00, 0x2E, 0xDA, 0x3E, 0x00, 0xF9, 0xDA, 0x3E, 0x00, 0xFA, 0xDB, 0x3E, 0x00, 0x38, 0xDC,
        0x3E, 0x00,
    ],
    above: 0x3E_DD00,
    above_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x18, 0x57, 0x48, 0x83, 0xEC, 0x60, //
        0x48, 0x8B, 0x7A, 0x30, // mov rdi,[rdx+30h]
        0x48, 0x8B, 0xD9, 0x48, 0x85, 0xFF, 0x0F, 0x84, 0xD9, 0x00, 0x00, 0x00, //
        0xF6, 0x47, 0x20, 0x01, // test byte ptr [rdi+20h],1
        0x0F, 0x84, 0xCF, 0x00, 0x00, 0x00, 0x48, 0x89, 0x6C, 0x24, 0x70, 0x48, 0x89, 0x74, 0x24,
        0x78, 0x48, 0x8B, 0x71, 0x08, 0x48, 0x8B, 0x09, 0x48, 0x85, 0xF6, 0x74, 0x12, //
        0x48, 0x8B, 0x49, 0x40, // mov rcx,[rcx+40h], the parts above
        0x48, 0x8B, 0xD6, 0x48, 0xC1, 0xE2, 0x06, // times 40h
        0x48, 0x83, 0xC1, 0xC0, 0x48, 0x03, 0xCA,
    ],
    right_above: 0x3E_E2C7,
    right_above_bytes: [
        0x0F, 0x10, 0x0B, //
        0x48, 0x8B, 0x47, 0x30, // mov rax,[rdi+30h]
        0xF2, 0x0F, 0x10, 0x43, 0x10, 0x33, 0xDB, 0x0F, 0x29, 0x4C, 0x24, 0x30, 0xF2, 0x0F, 0x11,
        0x44, 0x24, 0x40, 0x48, 0x85, 0xC0, 0x0F, 0x84, 0xC0, 0x00, 0x00, 0x00, //
        0xF6, 0x40, 0x20, 0x01, // test byte ptr [rax+20h],1
        0x8B, 0xFB, 0x48, 0x0F, 0x45, 0xF8,
    ],
    which: 0x3E_E225,
    which_bytes: [
        0x48, 0x8B, 0x03, //
        0x48, 0x8B, 0x48, 0x50, // mov rcx,[rax+50h]
        0x0F, 0xB6, 0x44, 0x31, 0xFF, // movzx eax,byte ptr [rcx+rsi-1]
        0x0F, 0xB6, 0xC8, 0x84, 0xC0, 0x0F, 0x84, 0x81, 0x01, 0x00, 0x00, // 0, all above
        0x83, 0xE9, 0x01, 0x0F, 0x84, 0x82, 0x00, 0x00, 0x00, // 1, right above
        0x83, 0xE9, 0x01, 0x74, 0x4B, 0x83, 0xF9, 0x01, 0x74, 0x14,
    ],
    own_name: 0x1A_E4C0,
    own_name_bytes: [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0xDA, //
        0x48, 0x8D, 0x91, 0x38, 0x02, 0x00, 0x00, // lea rdx,[rcx+238h]
        0x48, 0x8B, 0xCB, 0xE8, 0xC8, 0x06, 0xF3, 0xFF,
    ],
    text: 0xD_EBC0,
    text_bytes: [
        0x48, 0x8B, 0xF9, //
        0x0F, 0xB6, 0x02, 0xA8, 0x01, 0x74, 0x11, // movzx eax,byte ptr [rdx], test al,1
        0x8B, 0xD8, 0x48, 0x8D, 0x72, 0x01, // lea rsi,[rdx+1]
        0x48, 0xD1, 0xEB, 0x48, 0xFF, 0xC3, 0x48, 0x03, 0xDA, 0xEB, 0x0D, //
        0x48, 0x8B, 0x1A, // mov rbx,[rdx]
        0x48, 0x8B, 0x72, 0x10, // mov rsi,[rdx+10h]
        0x48, 0xD1, 0xEB, 0x48, 0x03, 0xDE,
    ],
    fixed_name: 0x39_25B0,
    fixed_name_bytes: [
        0x40, 0x56, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8B, 0xF2, //
        0x8B, 0x51, 0x20, // mov edx,[rcx+20h]
        0x8B, 0xC2, 0xC1, 0xE8, 0x06, 0xA8, 0x01, // shr eax,6, test al,1
        0x74, 0x18, // on to the others
        0x48, 0x8D, 0x91, 0x68, 0x01, 0x00, 0x00, // lea rdx,[rcx+168h]
        0x48, 0x8B, 0xCE, 0xE8, 0xCC, 0xC5, 0xD4, 0xFF, 0x48, 0x8B, 0xC6, 0x48, 0x83, 0xC4, 0x40,
        0x5E, 0xC3,
    ],
    changes: [
        Change {
            function: 0x3E_9C40,
            bytes: [
                0x48, 0x89, 0x54, 0x24, 0x10, // mov [rsp+10h],rdx
                0x53, 0x56, 0x57, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x7A, 0x68, 0x00, 0x48, 0x8B, 0xF2,
                0x4C, 0x89, 0x64, 0x24, 0x68, 0x48, 0x8B, 0xD9, 0x45, 0x0F, 0xB6, 0xE0, 0x75,
            ],
        },
        Change {
            function: 0x3F_0100,
            bytes: [
                0x40, 0x53, 0x56, 0x41, 0x56, // push rbx, push rsi, push r14
                0x48, 0x83, 0xEC, 0x30, 0x83, 0x7A, 0x68, 0x00, 0x4C, 0x8B, 0xF2, 0x48, 0x8B, 0xD9,
                0x0F, 0x85, 0xC9, 0x00, 0x00, 0x00, 0x83, 0x7A, 0x58, 0x00, 0x0F, 0x85, 0xBF,
            ],
        },
    ],
    empty_text: 0x12_E540,
    empty_text_bytes: [
        0x45, 0x84, 0xE4, // test r12b,r12b
        0x0F, 0x85, 0x0B, 0x01, 0x00, 0x00, // jne past it
        0x49, 0x8B, 0x4F, 0x10, // mov rcx,[r15+10h]
        0x48, 0x8D, 0x55, 0xE7, 0x48, 0x8B, 0x01, //
        0x66, 0xC7, 0x45, 0xE7, 0x01, 0x00, // an empty text
        0xFF, 0x90, 0xF8, 0x00, 0x00, 0x00, // call [rax+0F8h]
    ],
    empty_text_past: 0x12_E654,
    empty_text_past_bytes: [
        0xF6, 0x45, 0xFF, 0x01, 0x4C, 0x8B, 0xBC, 0x24, 0x80, 0x00, 0x00, 0x00,
    ],
    children: 0x39_012F,
    children_bytes: [
        0x8B, 0x8E, 0xC0, 0x00, 0x00, 0x00, // mov ecx,[rsi+0C0h]
        0x85, 0xC9, 0x0F, 0x84, 0x6B, 0x01, 0x00, 0x00, // nothing in it
        0x8B, 0x46, 0x24, 0xC1, 0xE8, 0x1A, 0xA8, 0x01, 0x74, 0x09, 0x83, 0xF9, 0x01, 0x0F, 0x84,
        0x58, 0x01, 0x00, 0x00,
    ],
    add_script: 0x47_9CE0,
    add_script_bytes: [
        0x40, 0x55, 0x48, 0x83, 0xEC, 0x50, 0x48, 0x89, 0x74, 0x24, 0x70, //
        0x48, 0x8B, 0xE9, 0x48, 0x8B, 0xF2, // mov rbp,rcx, mov rsi,rdx
        0xE8, 0x5A, 0x59, 0xD5, 0xFF, 0x48, 0x8D, 0x4C, 0x24, 0x60, 0xE8, 0x20, 0x3F, 0xC3, 0xFF,
        0x48, 0x85, 0xF6, 0x0F, 0x84, 0x6D, 0x01, 0x00, 0x00, // no script
        0x48, 0x89, 0x5C, 0x24, 0x68, 0x48, 0xC7, 0xC3, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0x89, 0x7C,
    ],
    new_view: 0xE7_AD4A,
    new_view_bytes: [
        0x48, 0x8B, 0x8F, 0xC8, 0x01, 0x00, 0x00, // mov rcx,[rdi+1C8h]
        0x48, 0x8B, 0x01, // mov rax,[rcx]
        0xBA, 0x04, 0x00, 0x00, 0x00, 0x41, 0xB8, 0x80, 0x00, 0x00, 0x00, //
        0xFF, 0x90, 0x88, 0x01, 0x00, 0x00, // call [rax+188h]
        0x48, 0x8B, 0x8F, 0xB8, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x87, 0xC8, 0x01, 0x00, 0x00, 0x48,
        0x89, 0x81, 0xF8, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x8F, 0xB8, 0x01, 0x00, 0x00, 0x48, 0x8B,
        0x87, 0xF8, 0x00, 0x00, 0x00,
    ],
    post: CallSpot {
        run: 0xE7_1597,
        bytes: &[
            0x49, 0x8D, 0x96, 0xC8, 0x00, 0x00, 0x00, // lea rdx,[r14+0C8h]
            0x4C, 0x8D, 0x45, 0x80, 0x48, 0x8B, 0xCB, //
            0xE8, 0xC5, 0xB6, 0x29, 0xFF, // call
        ],
        call_at: 14,
        thunk: 0x10_CC6F,
    },
    posts: 0x2A9_5BB0,
    posts_keep: 0x2A9_5C58,
    posts_keep_bytes: [
        0x4C, 0x89, 0x77, 0x48, // mov [rdi+48h],r14
        0x48, 0xC7, 0x47, 0x50, 0x00, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x34, 0xC8, 0x48, 0xC7, 0x47,
        0x58, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3C, 0x2E, 0x00,
    ],
    wait: 0x2A9_6200,
    wait_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83, 0xEC, 0x20, //
        0x48, 0x8B, 0xF9, 0x48, 0x8B, 0xCA, 0xE8, 0xA6, 0xE5, 0x6D, 0xFD, //
        0x48, 0x8B, 0xD8, 0x8B, 0x10, 0x90, 0x85, 0xD2, 0x7E, 0x16, 0x90, // none left
        0x48, 0x8B, 0xCF, 0xE8, 0xB2, 0x53, 0x59, 0xFD, // the next job
        0x84, 0xC0, 0x75, 0x02, 0xF3, 0x90, 0x8B, 0x03, 0x90, 0x85, 0xC0, 0x7F, 0xEB, //
        0x48, 0x8B, 0x5C, 0x24, 0x30, 0x48, 0x83, 0xC4, 0x20, 0x5F, 0xC3,
    ],
    run_one: 0x2A9_3D50,
    run_one_bytes: [
        0x40, 0x53, 0x56, 0x57, 0x41, 0x54, 0x48, 0x81, 0xEC, 0xC8, 0x00, 0x00, 0x00, 0x48, 0x8B,
        0x05, 0x5C, 0xE5, 0xCE, 0x03, 0x48, 0x33, 0xC4, 0x48, 0x89, 0x84, 0x24, 0xB8, 0x00, 0x00,
        0x00, 0x45, 0x33, 0xE4, 0x48, 0x8B, 0xD9, 0x41, 0x8B, 0xFC, 0xE8, 0x49, 0x71, 0x60, 0xFD,
        0x8B, 0xB3, 0x40, 0x01, 0x00, 0x00, // mov esi,[rbx+140h]
        0x85, 0xF6, 0x0F, 0x84, 0xE6, 0x00, 0x00, 0x00, 0x44, 0x8B, 0xCE, 0x66, 0x90, //
        0x48, 0x8B, 0x8B, 0x20, 0x01, 0x00, 0x00, 0x33, 0xD2, // mov rcx,[rbx+120h]
        0x48, 0x63, 0x83, 0x38, 0x01, 0x00, 0x00, 0xFF, 0xCE, // movsxd rax,[rbx+138h]
        0x4C, 0x8B, 0x83, 0x28, 0x01, 0x00, 0x00, 0x4C, 0x2B, 0xC1, // mov r8,[rbx+128h]
        0x49, 0xC1, 0xF8, 0x03, 0x48, 0x8B, 0x3C, 0xC1, 0x8B, 0x83, 0x38, 0x01, 0x00, 0x00, 0xFF,
        0xC0, 0x48, 0x98, 0x49, 0xF7, 0xF0, 0x41, 0x8D,
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::call_target;

    use super::*;

    /// Where the call in a run of bytes goes that starts so far into it.
    fn call(run: usize, bytes: &[u8], at: usize) -> Option<usize> {
        call_target(run + at, bytes[at..at + 5].try_into().unwrap())
    }

    fn word(bytes: &[u8], at: usize) -> usize {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    fn known() -> impl Iterator<Item = &'static Places> {
        Version::ALL.into_iter().filter_map(Places::of)
    }

    #[test]
    fn each_goes_on_to_the_next() {
        for pages in known() {
            for (run, bytes) in pages.search_calls.into_iter().zip(&pages.search_call_bytes) {
                assert_eq!(call(run, bytes, 0), Some(pages.search));
            }
            for (run, bytes) in pages.loops.into_iter().zip(&pages.loop_bytes) {
                assert_eq!(call(run, bytes, 7), Some(pages.rule));
                assert!((pages.search..pages.rule).contains(&run));
            }
            assert_eq!(call(pages.rule, &pages.rule_bytes, 53), Some(pages.part));
            // the way above starts a little before it says which way that is
            let above = call(pages.rule, &pages.rule_bytes, 103).unwrap();
            assert!(above < pages.which && pages.which - above < 0x80);
            let which = &pages.which_bytes;
            let right_above = pages.which + 32 + word(which, 28);
            assert_eq!(right_above, pages.right_above);
            assert_eq!(
                call(pages.part, &pages.part_bytes, 101),
                Some(pages.condition)
            );
            assert_eq!(word(&pages.condition_bytes, 31), pages.kinds);
            let text = call(pages.own_name, &pages.own_name_bytes, 19).unwrap();
            assert!(text < pages.text && pages.text - text < 0x40);
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_a_rule() {
        for pages in known() {
            assert_eq!(usize::from(pages.rule_bytes[30]), RULE_LAST);
            assert_eq!(usize::from(pages.rule_bytes[66]), LAST_ABOVE_COUNT);
            assert_eq!(usize::from(pages.above_bytes[61]), LAST_ABOVE);
            assert_eq!(1 << pages.above_bytes[68], PART_LEN);
            assert_eq!(usize::from(pages.which_bytes[6]), LAST_REACHES);
            assert_eq!(usize::from(pages.part_bytes[20]), PART_OTHER_COUNT);
            assert_eq!(usize::from(pages.part_bytes[66]), PART_OTHERS);
            assert_eq!(3 << pages.part_bytes[74], CONDITION_LEN);
            assert_eq!(usize::from(pages.condition_bytes[199]), CONDITION_KIND_NAME);
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_an_element() {
        for pages in known() {
            let conditions = &pages.condition_bytes;
            let [any, tag, name, class] = [KIND_ANYTHING, KIND_TAG, KIND_NAME, KIND_CLASS]
                .map(|kind| word(&pages.kinds_bytes, usize::from(kind) * 4) - pages.condition);
            assert_eq!(conditions[any..any + 2], [0xB0, 0x01]);
            assert_eq!(word(conditions, class + 3), ELEMENT_CLASSES);
            assert_eq!(word(conditions, class + 10), ELEMENT_CLASS_COUNT);
            assert_eq!(usize::from(conditions[class + 26]), CONDITION_VALUE);
            assert_eq!(word(conditions, name + 3), ELEMENT_NAME);
            assert_eq!(usize::from(conditions[name + 10]), CONDITION_VALUE);
            assert_eq!(usize::from(conditions[tag + 3]), CONDITION_VALUE);
            assert_eq!(usize::from(conditions[tag + 7]), ELEMENT_TAG);
            // the two tags that pass `add al,69h`, `test al,0FDh`
            let own = (0..=255_u8)
                .filter(|kind| kind.wrapping_add(conditions[tag + 22]) & conditions[tag + 24] == 0);
            assert!(own.eq(OWN_KINDS));
            assert_eq!(word(conditions, tag + 51), TABLE_KIND_NAME);

            for (bytes, parent, flags) in [
                (&pages.above_bytes[..], 13, 28),
                (&pages.right_above_bytes[..], 6, 36),
            ] {
                assert_eq!(usize::from(bytes[parent]), ELEMENT_PARENT);
                assert_eq!(usize::from(bytes[flags]), ELEMENT_FLAGS);
                assert_eq!(bytes[flags + 1], 1);
            }
            assert_eq!(usize::from(pages.fixed_name_bytes[11]), ELEMENT_FLAGS);
            assert_eq!(1 << pages.fixed_name_bytes[16], NAMED_BY_TEXT);
            assert_eq!(word(&pages.own_name_bytes, 12), ELEMENT_KIND_NAME);
            assert_eq!(usize::from(pages.text_bytes[15]), TEXT_WITHIN);
            assert_eq!(usize::from(pages.text_bytes[33]), TEXT_ELSEWHERE);
        }
    }

    #[test]
    fn the_bytes_name_the_way_past_an_empty_text() {
        for pages in known() {
            let bytes = &pages.empty_text_bytes;
            assert_eq!(pages.empty_text + 9 + word(bytes, 5), pages.empty_text_past);
            // the element is in rcx right where the engine goes on
            assert_eq!(bytes[9..EMPTY_TEXT_LEN], [0x49, 0x8B, 0x4F, 0x10]);
            assert_eq!(bytes[EMPTY_TEXT_LEN..][..2], [0x48, 0x8D]);
            assert_eq!(word(&pages.children_bytes, 2), ELEMENT_CHILD_COUNT);
        }
    }

    #[test]
    fn a_new_view_s_limit_is_set_where_the_mod_stands() {
        for pages in known() {
            let bytes = &pages.new_view_bytes;
            let call = &bytes[LIMIT_CALL..LIMIT_CALL + LIMIT_CALL_LEN];
            assert_eq!(call[..2], [0xFF, 0x90]);
            assert_eq!(word(call, 2), TABLE_LIMIT);
            // the view is taken out of the place it is kept behind it again
            assert_eq!(bytes[..3], [0x48, 0x8B, 0x8F]);
            assert_eq!(bytes[34..37], [0x48, 0x8B, 0x87]);
            assert_eq!(word(bytes, 3), word(bytes, 37));
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_a_queue() {
        for pages in known() {
            assert_eq!(pages.post.goes_to(), Some(pages.post.thunk));
            assert_eq!(pages.post.call_at + 5, pages.post.bytes.len());
            assert!((pages.posts..pages.posts + 0x160).contains(&pages.posts_keep));
            assert_eq!(
                pages.posts_keep_bytes[..3],
                [0x4C, 0x89, 0x77],
                "the job is in rdi"
            );
            assert_eq!(usize::from(pages.posts_keep_bytes[3]), JOB_COUNTED_BY);
            let run = &pages.run_one_bytes;
            assert_eq!(word(run, 47), GROUP_COUNT);
            assert_eq!(word(run, 67), GROUP_RING);
            assert_eq!(word(run, 76), GROUP_HEAD);
            assert_eq!(word(run, 85), GROUP_RING_END);
            // the next job goes to the function above, by way of a thunk
            assert_eq!(pages.wait_bytes[32..36], [0x48, 0x8B, 0xCF, 0xE8]);
        }
    }

    #[test]
    fn what_gives_way_to_a_jump_is_whole_instructions() {
        for pages in known() {
            let [add, remove] = &pages.changes;
            assert_eq!(add.start(), [0x48, 0x89, 0x54, 0x24, 0x10]);
            assert_eq!(remove.start(), [0x40, 0x53, 0x56, 0x41, 0x56]);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

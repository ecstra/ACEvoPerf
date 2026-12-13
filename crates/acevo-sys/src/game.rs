//! Places in the game's exe, by the build they were read from. Every
//! address is an RVA from the exe's base. Nothing here checks itself, so
//! `acevo-hook` checks the build stamp and the bytes before any use.

/// 0.10.1+release.112.
pub mod v0_10_1 {
    /// The exe's link time stamp.
    pub const EXE_STAMP: u32 = 0x6B1B_DFE2;

    /// In the texture tile pool's slot loop (RVA `0x1E82A10`), the loading
    /// of the yield context and the call to the fiber yield through its
    /// thunk, `mov rax,[rbp+58h]`, `mov rcx,[rax+8]`, `call`.
    pub const SLOT_WAIT_YIELD: usize = 0x1E8_2BC5;
    pub const SLOT_WAIT_YIELD_BYTES: [u8; 13] = [
        0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0x64, 0xD7, 0x2F, 0xFE,
    ];
    /// Where the call starts in that run.
    pub const SLOT_WAIT_YIELD_CALL_AT: usize = 8;

    /// The thunk the call goes to, which jumps to the yield at RVA
    /// `0x2A78B10`.
    pub const YIELD_THUNK: usize = 0x18_0336;

    /// The loop's head, `movzx ecx,byte ptr [rdi]`, `nop`, `test cl,cl`,
    /// `jne`, which leaves the loop on a set cancel flag.
    pub const SLOT_WAIT_FLAG_CHECK: usize = 0x1E8_2B50;
    pub const SLOT_WAIT_FLAG_CHECK_BYTES: [u8; 8] =
        [0x0F, 0xB6, 0x0F, 0x90, 0x84, 0xC9, 0x0F, 0x85];

    /// The loop's take from the pool, `mov rcx,[r14+0D3C0h]`, which shows
    /// `r14` holds the streaming object.
    pub const SLOT_WAIT_POOL_READ: usize = 0x1E8_2B66;
    pub const SLOT_WAIT_POOL_READ_BYTES: [u8; 7] = [0x49, 0x8B, 0x8E, 0xC0, 0xD3, 0x00, 0x00];

    /// In the streaming object, the pointer to the renderer's frame counter,
    /// which picks the list a freed slot waits in until its frame comes round.
    pub const FRAME_COUNTER_POINTER: usize = 0xC0_D6A8;

    /// The renderer handing itself (`rcx`) and the mesh streamer's budget
    /// block (`r8`) to the pool sizing at RVA `0x1ED5E50`,
    /// `lea r8,[r15+13B8h]`, `lea rdx,[r15+1190h]`, `mov rcx,[r15+8]`,
    /// `call`.
    pub const POOL_SIZING_HANDOFF: usize = 0x1F5_8E68;
    pub const POOL_SIZING_HANDOFF_BYTES: [u8; 23] = [
        0x4D, 0x8D, 0x87, 0xB8, 0x13, 0x00, 0x00, 0x49, 0x8D, 0x97, 0x90, 0x11, 0x00, 0x00, 0x49,
        0x8B, 0x4F, 0x08, 0xE8, 0x77, 0x86, 0x14, 0xFE,
    ];
    /// Where the call starts in that run.
    pub const POOL_SIZING_CALL_AT: usize = 18;
    /// The thunk the call goes to, which jumps to the sizing.
    pub const POOL_SIZING_THUNK: usize = 0xA_14F6;

    /// In the renderer, the pointer to the streaming object.
    pub const RENDERER_STREAMING: usize = 0x10;

    /// In the streaming object, the pointer to the texture tile pool, whose
    /// size in tiles, tiles in use and peak follow from `+0x08`.
    pub const STREAMING_TILE_POOL: usize = 0xD3C0;
    pub const TILE_POOL_COUNTS: usize = 0x08;

    /// In the mesh streamer's budget block, the budget in bytes the sizing
    /// stores.
    pub const MESH_BUDGET: usize = 0x98;

    /// The game's `tile_pool_mb` setting, an `i32` the game reads when it
    /// makes the tile pool, 0 for its own sizing.
    pub const TILE_POOL_MB_SETTING: usize = 0x720_3520;
}

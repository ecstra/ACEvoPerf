//! The texture tile pool's slot loop, in which a texture load takes its tiles
//! from the pool and yields its fiber where the pool is full.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// In the texture tile pool's slot loop, the loading of the yield
    /// context and the call to the fiber yield through its thunk,
    /// `mov rax,[rbp+58h]`, `mov rcx,[rax+8]`, `call`.
    pub yields: CallSpot,
    /// The loop's head, which leaves the loop on a set cancel flag, with
    /// `SLOT_WAIT_FLAG_CHECK_BYTES` there.
    pub flag_check: usize,
    /// The loop's take from the pool, with `SLOT_WAIT_POOL_READ_BYTES` there.
    pub pool_read: usize,
}

/// `movzx ecx,byte ptr [rdi]`, `nop`, `test cl,cl`, `jne`.
pub const SLOT_WAIT_FLAG_CHECK_BYTES: [u8; 8] = [0x0F, 0xB6, 0x0F, 0x90, 0x84, 0xC9, 0x0F, 0x85];

/// `mov r12,[rbp+68h]`, `mov r13,[rbp+60h]` and a no-op of seven bytes, right
/// before the flag check. From there on `r12` holds the address of the
/// waiting texture's `TEXTURE_TILES`.
pub const SLOT_WAIT_TEXTURE_BYTES: [u8; 15] = [
    0x4C, 0x8B, 0x65, 0x68, 0x4C, 0x8B, 0x6D, 0x60, 0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00,
];

/// `mov rcx,[r14+0D3C0h]`, which shows `r14` holds the streaming object.
pub const SLOT_WAIT_POOL_READ_BYTES: [u8; 7] = [0x49, 0x8B, 0x8E, 0xC0, 0xD3, 0x00, 0x00];

impl Places {
    /// The places in this version.
    pub fn of(version: Version) -> &'static Places {
        match version {
            Version::V0_10_1 => &V0_10_1,
            Version::V0_10_2 => &V0_10_2,
        }
    }
}

/// The slot loop itself lies at `0x1E82A10` and the yield at `0x2A78B10`.
static V0_10_1: Places = Places {
    yields: CallSpot {
        run: 0x1E8_2BC5,
        bytes: &[
            0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0x64, 0xD7, 0x2F, 0xFE,
        ],
        call_at: 8,
        thunk: 0x18_0336,
    },
    flag_check: 0x1E8_2B50,
    pool_read: 0x1E8_2B66,
};

/// The same code as 0.10.1's moved whole, its yield at `0x2A96250`.
static V0_10_2: Places = Places {
    yields: CallSpot {
        run: 0x1EA_0485,
        bytes: &[
            0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0xFF, 0x11, 0x2E, 0xFE,
        ],
        call_at: 8,
        thunk: 0x18_1691,
    },
    flag_check: 0x1EA_0410,
    pool_read: 0x1EA_0426,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_version_s_call_lands_on_its_own_thunk() {
        for version in Version::ALL {
            let wait = Places::of(version);
            assert_eq!(
                wait.yields.goes_to(),
                Some(wait.yields.thunk),
                "{version:?}"
            );
            assert_eq!(wait.pool_read - wait.flag_check, 0x16, "{version:?}");
        }
    }
}

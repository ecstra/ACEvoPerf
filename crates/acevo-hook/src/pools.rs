//! The game's video memory pools, read for the diagnostics at each known
//! build's own spots. At startup and after a video settings change the game
//! hands its renderer and the mesh streamer's budget block to its pool
//! sizing. That call is pointed at a stub that keeps both, so the texture
//! tile pool and the mesh budget can be read from then on.

mod stub;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use acevo_sys::game::{self, Build, layout};

use crate::patch::{Cave, Image, PatchError, redirect_call};
use crate::process;

/// Where the stub keeps the renderer and the mesh budget block. The game's
/// thread writes them through the stub, and the diagnostics read them.
static SLOTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// The texture tile pool's counts, in 64 KB tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilePool {
    pub capacity: u64,
    pub used: u64,
    pub peak: u64,
}

/// The texture streamer as its last pass left it, tiles of 64 KB. The places
/// it is read from are those of 0.10.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureStreamer {
    /// 0 between two passes, 1 where one is due, 2 while one runs.
    pub state: u32,
    /// The textures it looks after.
    pub textures: u64,
    pub capacity: u32,
    /// The tiles it cannot share out, held by textures it does not look
    /// after, and its margin.
    pub kept_out: u32,
    /// The tiles it had to share out.
    pub shared_out: u32,
    /// The finer levels its textures asked for, the ones it granted and
    /// the tiles of those.
    pub asked: u32,
    pub granted: u32,
    pub granted_tiles: u32,
    /// The tiles all loads under way still wait for.
    pub pending_tiles: u32,
    /// The loading threads' unfinished jobs. While there are any, a pass
    /// only drops.
    pub unfinished_jobs: u32,
}

/// The renderer and the mesh budget block the game handed its sizing.
#[derive(Clone, Copy, Debug)]
pub struct Pools {
    renderer: usize,
    mesh_block: usize,
}

impl Pools {
    /// The tile pool, read through the renderer's streaming object.
    pub fn tile_pool(&self) -> Option<TilePool> {
        let streaming = read_pointer(self.renderer.checked_add(layout::RENDERER_STREAMING)?)?;
        let pool = read_pointer(streaming.checked_add(layout::STREAMING_TILE_POOL)?)?;
        let [capacity, used, peak] = read_words(pool.checked_add(layout::TILE_POOL_COUNTS)?)?;
        Some(TilePool {
            capacity,
            used,
            peak,
        })
    }

    /// The texture streamer, which lies before the mesh budget block.
    pub fn texture_streamer(&self) -> Option<TextureStreamer> {
        let streamer = self
            .mesh_block
            .checked_sub(layout::MESH_BLOCK_AFTER_STREAMER)?;
        let streaming = read_pointer(streamer)?;
        let jobs = read_pointer(streamer.checked_add(layout::STREAMER_JOBS)?)?;
        let [state] = read_counts(streamer.checked_add(layout::STREAMER_STATE)?)?;
        let [textures] = read_words(streamer.checked_add(layout::STREAMER_TEXTURES)?)?;
        let [
            capacity,
            kept_out,
            shared_out,
            asked,
            granted,
            granted_tiles,
        ] = read_counts(streamer.checked_add(layout::STREAMER_BUDGET)?)?;
        let [pending_tiles] = read_counts(streaming.checked_add(layout::STREAMING_TILES_PENDING)?)?;
        let [unfinished_jobs] = read_counts(jobs.checked_add(layout::JOBS_UNFINISHED)?)?;
        Some(TextureStreamer {
            state,
            textures,
            capacity,
            kept_out,
            shared_out,
            asked,
            granted,
            granted_tiles,
            pending_tiles,
            unfinished_jobs,
        })
    }

    /// The mesh budget in bytes.
    pub fn mesh_budget(&self) -> Option<u64> {
        let [budget] = read_words(self.mesh_block.checked_add(layout::MESH_BUDGET)?)?;
        Some(budget)
    }

    /// The eight words from `+0x80` of the mesh budget block, the budget
    /// among them, to find which holds the meshes' use.
    pub fn mesh_block_words(&self) -> Option<[u64; 8]> {
        read_words(self.mesh_block.checked_add(0x80)?)
    }
}

/// The pools the game handed its sizing, once it has.
pub fn captured() -> Option<Pools> {
    let [renderer, mesh_block] = SLOTS.each_ref().map(|slot| slot.load(Ordering::Relaxed));
    (renderer != 0).then_some(Pools {
        renderer,
        mesh_block,
    })
}

/// Why the pools are not captured.
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the pools are already captured")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Points the pool sizing handoff at the stub, which keeps what the game
/// hands over from the next sizing on.
pub fn install_capture() -> Result<(), CaptureError> {
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return Err(CaptureError::AlreadyInstalled);
    }
    let (image, build) = this_build().map_err(|error| match error {
        BuildError::NoImage => CaptureError::NoImage,
        BuildError::NoStamp => CaptureError::NoStamp,
        BuildError::Other(stamp) => CaptureError::OtherBuild(stamp),
    })?;
    image.check(&[(build.pool_sizing_handoff, &build.pool_sizing_handoff_bytes)])?;
    let original = image
        .address(build.pool_sizing_thunk)
        .ok_or(PatchError::OutOfReach)?;
    let cave = Cave::reserve(image, stub::STUB_LEN)?;
    cave.fill(&stub::stub((&raw const SLOTS).addr(), original))?;
    redirect_call(
        image,
        build.pool_sizing_handoff + game::POOL_SIZING_CALL_AT,
        build.pool_sizing_thunk,
        cave.address(),
    )?;
    Ok(())
}

/// Why the game's tile pool setting was not set.
#[derive(Debug, thiserror::Error)]
pub enum SettingError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the game's tile pool setting could not be read")]
    Unreadable,
    #[error("the game's tile pool setting already reads {0}")]
    AlreadySet(i32),
    #[error("the game's tile pool setting could not be written")]
    Unwritable,
}

/// Sets the game's own `tile_pool_mb` setting, which it reads when it makes
/// the tile pool, so it makes the pool at that size and skips its sizing.
pub fn set_tile_pool_mb(megabytes: i32) -> Result<(), SettingError> {
    let (image, build) = this_build().map_err(|error| match error {
        BuildError::NoImage => SettingError::NoImage,
        BuildError::NoStamp => SettingError::NoStamp,
        BuildError::Other(stamp) => SettingError::OtherBuild(stamp),
    })?;
    let address = image
        .address(build.tile_pool_mb_setting)
        .ok_or(SettingError::Unreadable)?;
    set_if_unset(address, megabytes)
}

/// Writes `value` over the `i32` at `address` where it still reads 0.
fn set_if_unset(address: usize, value: i32) -> Result<(), SettingError> {
    let mut current = [0; 4];
    if !process::read_memory(address, &mut current) {
        return Err(SettingError::Unreadable);
    }
    match i32::from_le_bytes(current) {
        0 if process::write_memory(address, &value.to_le_bytes()) => Ok(()),
        0 => Err(SettingError::Unwritable),
        set => Err(SettingError::AlreadySet(set)),
    }
}

enum BuildError {
    NoImage,
    NoStamp,
    Other(u32),
}

/// The exe and its build's patch spots, where the mod holds them.
fn this_build() -> Result<(Image, &'static Build), BuildError> {
    let image = Image::main().ok_or(BuildError::NoImage)?;
    let stamp = image.stamp().ok_or(BuildError::NoStamp)?;
    let build = game::build(stamp).ok_or(BuildError::Other(stamp))?;
    Ok((image, build))
}

fn read_pointer(address: usize) -> Option<usize> {
    let mut bytes = [0; size_of::<usize>()];
    process::read_memory(address, &mut bytes).then(|| usize::from_le_bytes(bytes))
}

/// `N` little endian words at `address`.
fn read_words<const N: usize>(address: usize) -> Option<[u64; N]> {
    let mut bytes = [[0_u8; 8]; N];
    process::read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u64::from_le_bytes))
}

/// `N` little endian counts at `address`.
fn read_counts<const N: usize>(address: usize) -> Option<[u32; N]> {
    let mut bytes = [[0_u8; 4]; N];
    process::read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u32::from_le_bytes))
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::patch::Cave;

    fn words(values: &[u64]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    fn put(buffer: &mut [u8], at: usize, value: usize) {
        buffer[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn the_tile_pool_is_read_through_the_renderer_and_the_streaming_object() {
        let pool = words(&[0, 0x4000, 0x3F00, 0x4000]);
        let mut streaming = vec![0_u8; layout::STREAMING_TILE_POOL + 8];
        put(
            &mut streaming,
            layout::STREAMING_TILE_POOL,
            pool.as_ptr().addr(),
        );
        let mut renderer = vec![0_u8; layout::RENDERER_STREAMING + 8];
        put(
            &mut renderer,
            layout::RENDERER_STREAMING,
            streaming.as_ptr().addr(),
        );
        let pools = Pools {
            renderer: renderer.as_ptr().addr(),
            mesh_block: 0,
        };
        assert_eq!(
            pools.tile_pool(),
            Some(TilePool {
                capacity: 0x4000,
                used: 0x3F00,
                peak: 0x4000,
            })
        );
    }

    #[test]
    fn a_renderer_that_cannot_be_read_gives_no_pool() {
        let pools = Pools {
            renderer: 0x1000,
            mesh_block: 0x1000,
        };
        assert_eq!(pools.tile_pool(), None);
        assert_eq!(pools.mesh_budget(), None);
        assert_eq!(pools.mesh_block_words(), None);
    }

    #[test]
    fn the_mesh_budget_and_its_neighbours_are_read_from_the_block() {
        let mut block = [0_u8; 0xC0];
        let neighbours: Vec<u64> = (0..8).map(|word| 0x100 + word).collect();
        block[0x80..0xC0].copy_from_slice(&words(&neighbours));
        block[0x98..0xA0].copy_from_slice(&(1118_u64 << 20).to_le_bytes());
        let pools = Pools {
            renderer: 0,
            mesh_block: block.as_ptr().addr(),
        };
        assert_eq!(pools.mesh_budget(), Some(1118 << 20));
        let mut expected: [u64; 8] = neighbours.try_into().unwrap();
        expected[3] = 1118 << 20;
        assert_eq!(pools.mesh_block_words(), Some(expected));
    }

    #[test]
    fn the_texture_streamer_is_read_from_its_place_before_the_mesh_block() {
        let put_count = |buffer: &mut [u8], at: usize, value: u32| {
            buffer[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        let mut streaming = vec![0_u8; layout::STREAMING_TILES_PENDING + 4];
        put_count(&mut streaming, layout::STREAMING_TILES_PENDING, 17);
        let mut jobs = vec![0_u8; layout::JOBS_UNFINISHED + 4];
        put_count(&mut jobs, layout::JOBS_UNFINISHED, 11);

        let mut memory = vec![0_u8; layout::MESH_BLOCK_AFTER_STREAMER];
        put(&mut memory, 0, streaming.as_ptr().addr());
        put(&mut memory, layout::STREAMER_JOBS, jobs.as_ptr().addr());
        put_count(&mut memory, layout::STREAMER_STATE, 2);
        put(&mut memory, layout::STREAMER_TEXTURES, 1072);
        for (index, value) in [10_080, 9_550, 530, 2_548, 168, 519]
            .into_iter()
            .enumerate()
        {
            put_count(&mut memory, layout::STREAMER_BUDGET + index * 4, value);
        }
        let pools = Pools {
            renderer: 0,
            mesh_block: memory.as_ptr().addr() + layout::MESH_BLOCK_AFTER_STREAMER,
        };
        assert_eq!(
            pools.texture_streamer(),
            Some(TextureStreamer {
                state: 2,
                textures: 1072,
                capacity: 10_080,
                kept_out: 9_550,
                shared_out: 530,
                asked: 2_548,
                granted: 168,
                granted_tiles: 519,
                pending_tiles: 17,
                unfinished_jobs: 11,
            })
        );
    }

    #[test]
    fn a_texture_streamer_that_cannot_be_read_gives_nothing() {
        for mesh_block in [0, 0x1000] {
            let pools = Pools {
                renderer: 0,
                mesh_block,
            };
            assert_eq!(pools.texture_streamer(), None);
        }
    }

    #[test]
    fn a_setting_is_written_only_while_it_reads_zero() {
        let mut unset = 0_i32;
        let mut set = 1024_i32;
        assert!(set_if_unset((&raw mut unset).addr(), 1280).is_ok());
        assert!(matches!(
            set_if_unset((&raw mut set).addr(), 1280),
            Err(SettingError::AlreadySet(1024))
        ));
        // SAFETY: a live local, written through the process's memory functions above.
        let unset = unsafe { std::ptr::read_volatile(&raw const unset) };
        // SAFETY: a live local, left alone above.
        let set = unsafe { std::ptr::read_volatile(&raw const set) };
        assert_eq!((unset, set), (1280, 1024));
    }

    static CALLED_WITH: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn fake_sizing(renderer: usize) {
        CALLED_WITH.store(renderer, Ordering::SeqCst);
    }

    #[test]
    fn the_stub_keeps_the_renderer_and_the_block_then_calls_on() {
        let slots = [const { AtomicUsize::new(0) }; 2];
        let cave = Cave::reserve(Image::main().unwrap(), stub::STUB_LEN).unwrap();
        let original = fake_sizing as extern "system" fn(usize);
        cave.fill(&stub::stub((&raw const slots).addr(), original as usize))
            .unwrap();
        let (renderer, texture_manager, block) = (0x1111_usize, 0x2222_usize, 0x3333_usize);
        // SAFETY: the stub keeps every register the ABI says a call keeps and touches no stack, and the shadow space made here is the one the game's call site has.
        unsafe {
            asm!(
                "sub rsp, 0x20",
                "call {stub}",
                "add rsp, 0x20",
                stub = in(reg) cave.address(),
                in("rcx") renderer,
                in("rdx") texture_manager,
                in("r8") block,
                clobber_abi("system"),
            );
        }
        assert_eq!(
            slots.each_ref().map(|slot| slot.load(Ordering::SeqCst)),
            [renderer, block]
        );
        assert_eq!(CALLED_WITH.load(Ordering::SeqCst), renderer);
    }
}

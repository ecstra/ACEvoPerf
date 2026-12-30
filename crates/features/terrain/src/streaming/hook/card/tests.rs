//! Runs the card's work on the software graphics card every Windows has,
//! against textures laid out as the game's own.

use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::ptr;
use std::time::Instant;

use engine::software_gpu;
use engine::sys::d3d12::{
    D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
    D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3d12CopyPlace, D3d12PlacedFootprint,
    D3d12TextureCopyLocation, DxgiSampleDesc, ID3d12DeviceVtbl, IID_ID3D12_RESOURCE,
};
use engine::sys::dxgi::IUnknownVtbl;

use super::*;

pub(in crate::streaming::hook) struct Bench {
    device: Owned,
    queue: Owned,
}

impl Bench {
    pub(in crate::streaming::hook) fn new() -> Bench {
        Bench::on(software_gpu::device().unwrap())
    }

    fn on(device: Owned) -> Bench {
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        Bench { device, queue }
    }

    fn queue(&self) -> Queue<'_> {
        Queue::of(self.queue.as_ptr()).unwrap()
    }

    /// A texture with no memory behind it yet, as the game makes one for a
    /// square, but for what `change` changes.
    pub(in crate::streaming::hook) fn texture(
        &self,
        change: impl FnOnce(&mut D3d12ResourceDesc),
    ) -> Owned {
        let mut desc = D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: 4352,
            height: 4352,
            depth_or_array_size: 1,
            mip_levels: 8,
            format: DXGI_FORMAT_R32_UINT,
            sample_desc: DxgiSampleDesc {
                count: 1,
                quality: 0,
            },
            layout: D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE,
            ..D3d12ResourceDesc::default()
        };
        change(&mut desc);
        let mut out = ptr::null_mut();
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(self.device.as_ptr()) };
        // SAFETY: the description, the id and the out pointer outlive the call, and no clear value is given.
        let result = unsafe {
            (table.create_reserved_resource)(
                self.device.as_ptr(),
                &raw const desc,
                D3D12_RESOURCE_STATE_COMMON,
                ptr::null(),
                &IID_ID3D12_RESOURCE,
                &raw mut out,
            )
        };
        assert!(result >= 0, "{result:#010X}");
        Owned::from_out(out).unwrap()
    }

    fn heights(&self) -> Heights {
        let texture = self.texture(|_| {});
        Heights::hold(NonNull::new(texture.as_ptr()).unwrap()).unwrap()
    }

    /// The same made in the other format of as many bits and read in their
    /// own, where Direct3D can.
    fn heights_of_the_other_kind(&self) -> Option<Heights> {
        let own = com::description(self.heights().as_ptr());
        let format = DXGI_FORMAT_R16G16_UINT;
        let desc = D3d12ResourceDesc { format, ..own };
        let formats = [format, own.format];
        let texture = com::create_texture_for_formats(self.device.as_ptr(), &desc, &formats)?;
        Heights::hold(NonNull::new(texture.as_ptr()).unwrap())
    }

    /// The texels of one block as a shader would read them, copied by their
    /// places in the level and not by the block they lie in.
    fn read(&self, heights: &Heights, level: u8, x: u32, z: u32) -> Vec<u8> {
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let allocator = com::create_allocator(self.device.as_ptr(), kind).unwrap();
        let list = com::create_list(self.device.as_ptr(), kind, allocator.as_ptr()).unwrap();
        let landing = com::create_readback(self.device.as_ptr(), 0x1_0000).unwrap();
        let data = com::map(landing.as_ptr(), 0x1_0000).unwrap().cast::<u8>();
        assert!(com::reopen(list.as_ptr(), allocator.as_ptr()));
        // SAFETY: the list is a live ID3D12GraphicsCommandList.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list.as_ptr()) };
        let barrier = D3d12TransitionBarrier {
            kind: 0,
            flags: 0,
            resource: heights.as_ptr(),
            subresource: u32::from(level),
            before: D3D12_RESOURCE_STATE_COMMON,
            after: D3D12_RESOURCE_STATE_COPY_SOURCE,
        };
        let back = D3d12TransitionBarrier {
            before: barrier.after,
            after: barrier.before,
            ..barrier
        };
        let from = D3d12TextureCopyLocation {
            resource: heights.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            place: D3d12CopyPlace {
                subresource: u32::from(level),
            },
        };
        let to = D3d12TextureCopyLocation {
            resource: landing.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            place: D3d12CopyPlace {
                footprint: D3d12PlacedFootprint {
                    offset: 0,
                    format: com::description(heights.as_ptr()).format,
                    width: 128,
                    height: 128,
                    depth: 1,
                    row_pitch: 512,
                },
            },
        };
        // left, top, front, right, bottom and back, as Direct3D's box has them
        let area = [x * 128, z * 128, 0, x * 128 + 128, z * 128 + 128, 1_u32];
        // SAFETY: a plain transition of a live texture's level out of the state it is in.
        unsafe { (table.resource_barrier)(list.as_ptr(), 1, &raw const barrier) };
        // SAFETY: both places and the box outlive the call, and the buffer holds every row of the footprint.
        unsafe {
            (table.copy_texture_region)(
                list.as_ptr(),
                &raw const to,
                0,
                0,
                0,
                &raw const from,
                area.as_ptr().cast(),
            );
        }
        // SAFETY: as the first, back to the state it came in.
        unsafe { (table.resource_barrier)(list.as_ptr(), 1, &raw const back) };
        assert!(com::close(list.as_ptr()));
        let raw = list.as_ptr();
        // SAFETY: the queue is a live ID3D12CommandQueue.
        let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(self.queue.as_ptr()) };
        // SAFETY: one closed list of the queue's own device and kind, in an array that outlives the call.
        unsafe { (table.execute_command_lists)(self.queue.as_ptr(), 1, &raw const raw) };
        let fence = com::create_fence(self.device.as_ptr()).unwrap();
        assert!(com::signal(self.queue.as_ptr(), fence.as_ptr(), 1));
        until("a block was read", || com::completed(fence.as_ptr()) >= 1);
        // SAFETY: the mapping holds these bytes for as long as the buffer lives, and the card is done.
        unsafe { std::slice::from_raw_parts(data.as_ptr(), 0x1_0000) }.to_vec()
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed().as_secs() < 20,
            "it took too long until {what}"
        );
        std::thread::yield_now();
    }
}

/// The bytes of a block whose texels each say where they lie, told from
/// other blocks by `number`.
fn block(number: u32) -> Vec<u8> {
    (0..128_u32)
        .flat_map(|row| (0..128_u32).map(move |column| number << 16 | row << 8 | column))
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn fill<'a>(
    heights: &'a Heights,
    (level, x, z): (u8, u32, u32),
    place: u32,
    bytes: &'a [u8],
) -> Fill<'a> {
    Fill {
        heights,
        level,
        x,
        z,
        place,
        bytes,
    }
}

/// How many references a live object has.
fn references(heights: &Heights) -> u32 {
    references_to(heights.as_ptr())
}

pub(in crate::streaming::hook) fn references_to(object: *mut c_void) -> u32 {
    // SAFETY: the object is live, so its vtable starts with IUnknown's entries.
    let table = unsafe { vtbl::<IUnknownVtbl>(object) };
    // SAFETY: the reference taken here is given back by the next call.
    unsafe { (table.add_ref)(object) };
    // SAFETY: as above.
    unsafe { (table.release)(object) }
}

#[test]
fn blocks_land_on_their_own_texels() {
    blocks_land(&Bench::new());
}

#[test]
#[ignore = "runs on the machine's own graphics cards, by hand with --ignored"]
fn blocks_land_on_every_real_card() {
    let adapters = engine::dxgi::adapters().unwrap();
    let mut cards = 0;
    for adapter in adapters.iter().filter(|adapter| !adapter.is_software()) {
        let bench = Bench::on(software_gpu::device_on(adapter).unwrap());
        // more than have a turn at once, so places and turns come round
        for _ in 0..6 {
            blocks_land(&bench);
        }
        cards += 1;
    }
    assert!(cards > 0, "the machine has no graphics card of its own");
}

fn blocks_land(bench: &Bench) {
    let queue = bench.queue();
    let first = bench.heights();
    let second = bench
        .heights_of_the_other_kind()
        .unwrap_or_else(|| bench.heights());
    let mut card = Card::new(&queue, 10).unwrap();
    // texture, block, its place in the mod's memory
    let blocks = [
        (&first, (0, 0, 0), 9),
        (&first, (0, 33, 33), 0),
        (&second, (0, 5, 20), 1),
        (&first, (1, 16, 2), 5),
        (&second, (1, 0, 16), 4),
    ];
    let bytes: Vec<Vec<u8>> = (1..=5).map(block).collect();
    let fills: Vec<Fill> = blocks
        .iter()
        .zip(&bytes)
        .map(|(&(heights, at, place), bytes)| fill(heights, at, place, bytes))
        .collect();
    card.fill(&queue, &fills).unwrap();
    for (&(heights, (level, x, z), _), bytes) in blocks.iter().zip(&bytes) {
        let read = bench.read(heights, level, x, z);
        assert!(read == *bytes, "block {x} {z} of level {level}");
    }
}

#[test]
fn a_place_given_to_another_block_holds_that_one() {
    let bench = Bench::new();
    let queue = bench.queue();
    let heights = bench.heights();
    let mut card = Card::new(&queue, 2).unwrap();
    let bytes: Vec<Vec<u8>> = (1..=4).map(block).collect();
    let other = fill(&heights, (1, 3, 3), 1, &bytes[3]);
    card.fill(&queue, &[fill(&heights, (0, 7, 7), 0, &bytes[0]), other])
        .unwrap();
    // more frames than have a turn at once, one after the other
    for round in 0..6 {
        let bytes = &bytes[1 + round % 2];
        let x = u32::try_from(round).unwrap();
        until("a turn was free", || card.is_done());
        assert_eq!(card.room(), BATCH);
        card.fill(&queue, &[fill(&heights, (0, x, 9), 0, bytes)])
            .unwrap();
        assert!(bench.read(&heights, 0, x, 9) == *bytes, "round {round}");
    }
    assert!(bench.read(&heights, 1, 3, 3) == bytes[3]);
}

#[test]
fn fills_wait_for_a_free_turn_and_hold_their_textures_until_the_card_is_done() {
    let bench = Bench::new();
    let queue = bench.queue();
    let heights = bench.heights();
    let mut card = Card::new(&queue, 8).unwrap();
    let alone = references(&heights);
    // the queue stands still until the fence is reached
    let gate = com::create_fence(bench.device.as_ptr()).unwrap();
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(bench.queue.as_ptr()) };
    // SAFETY: the fence is a live one of the queue's own device.
    let result = unsafe { (table.wait)(bench.queue.as_ptr(), gate.as_ptr(), 1) };
    assert!(result >= 0);

    let bytes = block(7);
    for place in 0..4 {
        assert_eq!(card.room(), BATCH);
        card.fill(&queue, &[fill(&heights, (0, 1, 2), place, &bytes)])
            .unwrap();
        assert!(!card.is_done());
    }
    assert_eq!(card.room(), 0);
    let late = [fill(&heights, (0, 1, 3), 5, &bytes)];
    assert_eq!(card.fill(&queue, &late), Err(CardError::Busy));
    assert_eq!(references(&heights), alone + 4);

    let other = com::create_queue(bench.device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
    assert!(com::signal(other.as_ptr(), gate.as_ptr(), 1));
    until("the card was done", || card.is_done());
    assert_eq!(card.room(), BATCH);
    assert_eq!(references(&heights), alone);
    card.fill(&queue, &late).unwrap();
    assert!(bench.read(&heights, 0, 1, 3) == bytes);
}

#[test]
fn a_block_that_fits_nowhere_is_refused() {
    let bench = Bench::new();
    let queue = bench.queue();
    let heights = bench.heights();
    let mut card = Card::new(&queue, 3).unwrap();
    let bytes = block(1);
    let good = fill(&heights, (0, 33, 33), 2, &bytes);
    card.fill(&queue, &[good]).unwrap();
    for bad in [
        fill(&heights, (0, 34, 0), 0, &bytes),
        fill(&heights, (0, 0, 34), 0, &bytes),
        fill(&heights, (1, 17, 0), 0, &bytes),
        fill(&heights, (8, 0, 0), 0, &bytes),
        fill(&heights, (255, 0, 0), 0, &bytes),
        fill(&heights, (0, 0, 0), 3, &bytes),
        fill(&heights, (0, 0, 0), 0, &bytes[1..]),
        fill(&heights, (0, 0, 0), 0, &[]),
    ] {
        assert_eq!(card.fill(&queue, &[bad]), Err(CardError::Misplaced));
        assert_eq!(card.fill(&queue, &[good, bad]), Err(CardError::Misplaced));
    }
    assert_eq!(card.fill(&queue, &[good; 9]), Err(CardError::Misplaced));
    until("the first block was there", || card.is_done());
    // nothing to fill takes no turn
    for _ in 0..10 {
        card.fill(&queue, &[]).unwrap();
        assert!(card.is_done());
    }
}

#[test]
#[expect(
    clippy::similar_names,
    reason = "what holds and what is held read best as they are"
)]
fn only_a_texture_laid_out_as_a_square_s_heights_is_held() {
    let bench = Bench::new();
    let hold = |texture: &Owned| Heights::hold(NonNull::new(texture.as_ptr()).unwrap());
    let texture = bench.texture(|_| {});
    let held = hold(&texture).unwrap();
    assert_eq!(held, held.clone());
    assert_ne!(held, bench.heights());
    // Windows' own card makes them in the other format of 32 bits too
    assert!(bench.heights_of_the_other_kind().is_some());
    for other in [
        bench.texture(|desc| desc.width = 4096),
        bench.texture(|desc| desc.height = 4096),
        bench.texture(|desc| desc.mip_levels = 7),
        // DXGI_FORMAT_R8G8B8A8_UNORM, the same four bytes a texel
        bench.texture(|desc| desc.format = 28),
    ] {
        assert!(hold(&other).is_none());
        assert_eq!(references(&Heights(other)), 1);
    }
}

#[test]
fn a_texture_is_told_from_another_by_where_it_lies() {
    let bench = Bench::new();
    let (first, second) = (bench.heights(), bench.heights());
    let at = |heights: &Heights| NonNull::new(heights.as_ptr());
    assert!(first.are_at(at(&first)));
    assert!(!first.are_at(at(&second)) && !first.are_at(None));
    let hashed =
        |heights: &Heights| BuildHasherDefault::<DefaultHasher>::default().hash_one(heights);
    assert_eq!(hashed(&first), hashed(&first.clone()));
    assert_ne!(hashed(&first), hashed(&second));
    assert_eq!(
        format!("{first:?}"),
        format!("Heights({:p})", first.as_ptr())
    );
}

#[test]
fn a_whole_batch_lands_at_once() {
    let bench = Bench::new();
    let queue = bench.queue();
    let heights = bench.heights();
    let mut card = Card::new(&queue, 8).unwrap();
    let bytes: Vec<Vec<u8>> = (1..=8).map(block).collect();
    let fills: Vec<Fill> = (0..8_u32)
        .zip(&bytes)
        .map(|(x, bytes)| fill(&heights, (0, x, 3), x, bytes))
        .collect();
    assert_eq!(fills.len(), BATCH);
    card.fill(&queue, &fills).unwrap();
    for (x, bytes) in (0..8).zip(&bytes) {
        assert!(bench.read(&heights, 0, x, 3) == *bytes, "block {x}");
    }
}

#[test]
fn each_level_changes_its_state_once() {
    let bench = Bench::new();
    let (first, second) = (bench.heights(), bench.heights());
    let fills = [
        fill(&first, (0, 1, 1), 0, &[]),
        fill(&first, (0, 2, 1), 1, &[]),
        fill(&second, (0, 1, 1), 2, &[]),
        fill(&first, (1, 1, 1), 3, &[]),
        fill(&second, (0, 9, 1), 4, &[]),
    ];
    assert_eq!(
        levels_of(fills.iter()),
        [
            (first.as_ptr(), 0),
            (second.as_ptr(), 0),
            (first.as_ptr(), 1)
        ]
    );
}

#[test]
fn a_card_serves_the_queue_it_was_made_for() {
    let bench = Bench::new();
    let card = Card::new(&bench.queue(), 1).unwrap();
    assert!(card.serves(&bench.queue()));
    let other = com::create_queue(bench.device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
    assert!(!card.serves(&Queue::of(other.as_ptr()).unwrap()));
    // a copy queue draws nothing
    let copies = com::create_queue(bench.device.as_ptr(), 3).unwrap();
    assert!(Queue::of(copies.as_ptr()).is_none());
    assert!(Queue::of(ptr::null_mut()).is_none());
}

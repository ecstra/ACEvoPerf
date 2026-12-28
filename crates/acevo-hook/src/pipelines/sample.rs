//! Pipelines to ask for on Windows' software graphics card, described as the
//! game describes its own. Only the tests of whoever answers them turn this
//! module on.

use acevo_sys::d3d12::DXGI_FORMAT_D32_FLOAT;
use acevo_sys::d3d12::drawing::{
    D3D12_COMPARISON_FUNC_ALWAYS, D3D12_CULL_MODE_NONE, D3D12_DEPTH_WRITE_MASK_ALL,
    D3D12_FILL_MODE_SOLID, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
};

use super::Asked;
use crate::gpu_timer::com::{self, Owned};
use crate::software_gpu::{self, Layout, SoftwareGpuError};

const CORNERS: &[u8] = include_bytes!("../software_gpu/samples_corners.dxil");
const DEPTH: &[u8] = include_bytes!("../software_gpu/samples_depth.dxil");

/// The same registers as in the programs' own root signature, handed over
/// another way.
const OTHER: Layout = Layout {
    constants: 0,
    buffers: &[0],
    texture: 1,
    outputs: &[],
};

/// The software card with what its pipelines are made with.
pub struct Card {
    pub(super) device: Owned,
    signature: Owned,
    other: Owned,
}

/// One pipeline, not made yet.
pub struct Sample<'a> {
    card: &'a Card,
    pub(super) row: Row,
}

impl Card {
    pub fn new() -> Result<Card, SoftwareGpuError> {
        let device = software_gpu::device()?;
        let signature = com::create_root_signature(device.as_ptr(), CORNERS)
            .ok_or(SoftwareGpuError::Failed("CreateRootSignature"))?;
        let other = software_gpu::root_signature(&device, OTHER)?;
        Ok(Card {
            device,
            signature,
            other,
        })
    }

    /// One that only writes depth, moved by so much.
    pub fn sample(&self, moved: u32) -> Sample<'_> {
        self.with(&self.signature, moved)
    }

    /// The same one but for its root signature.
    pub fn other(&self, moved: u32) -> Sample<'_> {
        self.with(&self.other, moved)
    }

    fn with(&self, signature: &Owned, moved: u32) -> Sample<'_> {
        let always = D3D12_COMPARISON_FUNC_ALWAYS.cast_unsigned();
        let keep = [1, 1, 1, always];
        let depth = [1, D3D12_DEPTH_WRITE_MASK_ALL.cast_unsigned(), always, 0, 0];
        let triangles = [
            D3D12_FILL_MODE_SOLID.cast_unsigned(),
            D3D12_CULL_MODE_NONE.cast_unsigned(),
            0,
            moved,
            0,
            0,
            1,
            0,
            0,
            0,
            0,
        ];
        let row = Row::default()
            .large(0, &[at(signature.as_ptr())])
            .program(1, CORNERS)
            .program(2, DEPTH)
            .small(10, &triangles)
            .small(11, &[&depth[..], &keep, &keep].concat())
            .large(12, &[0, 0])
            .small(
                14,
                &[D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE.cast_unsigned()],
            )
            .small(16, &[DXGI_FORMAT_D32_FLOAT])
            .small(17, &[4, 0]);
        Sample { card: self, row }
    }
}

impl Sample<'_> {
    /// As the game asks for it.
    pub fn asked(&self) -> Option<Asked<'_>> {
        let row = self.row.0.as_slice();
        // the last part, the samples of a pixel, fills half of its last word
        let bytes = size_of_val(row).checked_sub(size_of::<u32>())?;
        // SAFETY: the row points to programs that are part of this module and to a root signature of the card's, which outlives the sample.
        unsafe { Asked::of(self.card.device.as_ptr(), row.as_ptr().cast(), bytes) }
    }
}

/// A row of parts as Direct3D takes it, each at a word of its own.
#[derive(Clone, Default)]
pub(super) struct Row(pub(super) Vec<u64>);

impl Row {
    /// A part whose numbers stand right behind its kind.
    pub(super) fn small(mut self, kind: u32, numbers: &[u32]) -> Row {
        let all: Vec<u32> = [kind].iter().chain(numbers).copied().collect();
        let (pairs, last) = all.as_chunks();
        self.0.extend(
            pairs
                .iter()
                .map(|&[low, high]| u64::from(low) | u64::from(high) << 32),
        );
        self.0.extend(last.iter().map(|&low| u64::from(low)));
        self
    }

    /// One that has pointers, which stand at the next word.
    pub(super) fn large(mut self, kind: u32, words: &[u64]) -> Row {
        self.0.push(u64::from(kind));
        self.0.extend(words);
        self
    }

    /// One with a program.
    pub(super) fn program(self, kind: u32, program: &[u8]) -> Row {
        let place = if program.is_empty() {
            0
        } else {
            at(program.as_ptr())
        };
        let length = u64::try_from(program.len()).unwrap_or_default();
        self.large(kind, &[place, length])
    }
}

pub(super) fn at<T>(place: *const T) -> u64 {
    u64::try_from(place.expose_provenance()).unwrap_or_default()
}

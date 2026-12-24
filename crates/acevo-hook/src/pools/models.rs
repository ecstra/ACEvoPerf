//! What the mesh streamer's last pass made of each model, the step of its
//! detail it wants and the one it has. The list stays in memory until the
//! next pass starts.

use acevo_sys::game::layout;

use super::Pools;
use super::textures::{field, path_at, word};
use crate::process::{read_counts, read_memory, read_pointer, read_words};

/// The most models read, far above what the game has.
const MOST: usize = 0x1_0000;

/// The mesh streamer's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshStreamer {
    /// The models it looks after.
    pub tracked: u64,
    /// The loads and the drops it began since the start.
    pub loads: u64,
    pub drops: u64,
    /// The drops of its last pass that wait for their two seconds.
    pub drops_waiting: u32,
    /// The loads its budget held back in its last pass.
    pub held_back: u32,
}

/// A model the mesh streamer looks after. The steps count from the coarsest.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamedModel {
    pub path: String,
    pub steps: u32,
    /// The step the last frame asked for, and the one that is loaded.
    pub wanted: i32,
    pub loaded: i32,
    /// How far away the game takes it to be, in metres.
    pub metres: f32,
}

impl Pools {
    pub fn mesh_streamer(&self) -> Option<MeshStreamer> {
        let at = |place: usize| self.mesh_block.checked_add(place);
        let [tracked] = read_words(at(layout::MODELS_TRACKED)?)?;
        let [loads, drops] = read_words(at(layout::MODELS_LOADS)?)?;
        let [drops_waiting, held_back] = read_counts(at(layout::MODELS_DROPS_WAITING)?)?;
        Some(MeshStreamer {
            tracked,
            loads,
            drops,
            drops_waiting,
            held_back,
        })
    }

    /// Every model of the last pass. One the game changes while it is read
    /// is left out.
    pub fn streamed_models(&self) -> Option<Vec<StreamedModel>> {
        let [start, end] = read_words(self.mesh_block.checked_add(layout::MODELS_LIST)?)?;
        let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
        if bytes.div_ceil(layout::LISTED_BYTES) > MOST {
            return None;
        }
        let mut list = vec![0; bytes];
        if !read_memory(usize::try_from(start).ok()?, &mut list) {
            return None;
        }
        let listed = list.as_chunks::<{ layout::LISTED_BYTES }>().0;
        Some(listed.iter().filter_map(|listed| model(listed)).collect())
    }

    /// The bytes of video memory the mesh budget is held against.
    pub fn models_use(&self) -> Option<u64> {
        let streaming = read_pointer(self.streamer()?)?;
        let memory = read_pointer(streaming)?;
        layout::MODELS_USE.iter().try_fold(0_u64, |sum, place| {
            let [used] = read_words(memory.checked_add(*place)?)?;
            sum.checked_add(used)
        })
    }
}

/// The model of one entry of the list.
fn model(listed: &[u8]) -> Option<StreamedModel> {
    let mut bytes = [0; layout::MODEL_BYTES];
    if !read_memory(word(listed, 0)?, &mut bytes) {
        return None;
    }
    let steps = word(&bytes, layout::MODEL_STEPS + 8)?
        .checked_sub(word(&bytes, layout::MODEL_STEPS)?)?
        .checked_div(layout::MODEL_STEP_BYTES)?;
    let [loaded] = read_counts(word(&bytes, layout::MODEL_LOADED)?)?;
    Some(StreamedModel {
        path: path_at(&bytes, layout::MODEL_PATH)?,
        steps: u32::try_from(steps).ok()?,
        wanted: i32::from_le_bytes(field(listed, layout::LISTED_WANTED)?),
        loaded: loaded.cast_signed(),
        metres: f32::from_le_bytes(field(listed, layout::LISTED_METRES)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put<const N: usize>(buffer: &mut [u8], at: usize, bytes: [u8; N]) {
        buffer[at..at + N].copy_from_slice(&bytes);
    }

    fn address(buffer: &[u8]) -> [u8; 8] {
        buffer.as_ptr().addr().to_le_bytes()
    }

    fn pools(block: &[u8]) -> Pools {
        Pools {
            renderer: 0,
            mesh_block: block.as_ptr().addr(),
        }
    }

    /// A model as the game lays it out.
    fn model(path: &[u16], steps: usize, loaded: &[u8]) -> Vec<u8> {
        let mut model = vec![0; layout::MODEL_BYTES];
        put(
            &mut model,
            layout::MODEL_PATH,
            path.as_ptr().addr().to_le_bytes(),
        );
        put(
            &mut model,
            layout::MODEL_PATH + 16,
            path.len().to_le_bytes(),
        );
        put(
            &mut model,
            layout::MODEL_PATH + 24,
            path.len().to_le_bytes(),
        );
        put(&mut model, layout::MODEL_LOADED, address(loaded));
        let start = 0x5000_usize;
        put(&mut model, layout::MODEL_STEPS, start.to_le_bytes());
        let end = start + steps * layout::MODEL_STEP_BYTES;
        put(&mut model, layout::MODEL_STEPS + 8, end.to_le_bytes());
        model
    }

    fn listed(model: &[u8], wanted: i32, metres: f32) -> [u8; layout::LISTED_BYTES] {
        let mut listed = [0; layout::LISTED_BYTES];
        put(&mut listed, 0, address(model));
        put(&mut listed, layout::LISTED_WANTED, wanted.to_le_bytes());
        put(&mut listed, layout::LISTED_METRES, metres.to_le_bytes());
        listed
    }

    #[test]
    fn every_model_is_read_with_what_it_wants_and_has() {
        let road: Vec<u16> = "generated\\roadmeshes\\road_mesh_7.mesh"
            .encode_utf16()
            .collect();
        let tree: Vec<u16> = "vegetation\\beech_10_6_lod0.mesh".encode_utf16().collect();
        let loaded = [1_i32, 0].map(i32::to_le_bytes);
        let models = [model(&road, 3, &loaded[0]), model(&tree, 2, &loaded[1])];
        let gone = vec![0; layout::MODEL_BYTES];
        let list = [
            listed(&models[0], 2, 12.5),
            // the game let go of this one meanwhile
            listed(&gone, 1, 0.0),
            listed(&models[1], 0, 300.0),
        ]
        .concat();
        let mut block = vec![0; layout::MODELS_HELD_BACK + 4];
        put(&mut block, layout::MODELS_LIST, address(&list));
        let end = list.as_ptr().addr() + list.len();
        put(&mut block, layout::MODELS_LIST + 8, end.to_le_bytes());
        assert_eq!(
            pools(&block).streamed_models(),
            Some(vec![
                StreamedModel {
                    path: "generated\\roadmeshes\\road_mesh_7.mesh".to_owned(),
                    steps: 3,
                    wanted: 2,
                    loaded: 1,
                    metres: 12.5,
                },
                StreamedModel {
                    path: "vegetation\\beech_10_6_lod0.mesh".to_owned(),
                    steps: 2,
                    wanted: 0,
                    loaded: 0,
                    metres: 300.0,
                },
            ])
        );
    }

    #[test]
    fn a_list_no_game_has_is_not_read() {
        let mut block = vec![0; layout::MODELS_HELD_BACK + 4];
        // before the first pass
        assert_eq!(pools(&block).streamed_models(), Some(Vec::new()));
        put(
            &mut block,
            layout::MODELS_LIST,
            0x1_0000_usize.to_le_bytes(),
        );
        // one that ends before it starts, and one too long to be true
        for end in [0x5000_usize, 0x1_0000 + (MOST + 1) * layout::LISTED_BYTES] {
            put(&mut block, layout::MODELS_LIST + 8, end.to_le_bytes());
            assert_eq!(pools(&block).streamed_models(), None);
        }
        let nowhere = Pools {
            renderer: 0,
            mesh_block: 0,
        };
        assert_eq!(nowhere.streamed_models(), None);
        assert_eq!(nowhere.mesh_streamer(), None);
    }

    #[test]
    fn a_list_is_read_up_to_the_most_the_game_could_have() {
        // entries that name no model
        let list = vec![0; (MOST + 1) * layout::LISTED_BYTES];
        let mut block = vec![0; layout::MODELS_HELD_BACK + 4];
        put(&mut block, layout::MODELS_LIST, address(&list));
        for (entries, read) in [(1, Some(vec![])), (MOST, Some(vec![])), (MOST + 1, None)] {
            let end = list.as_ptr().addr() + entries * layout::LISTED_BYTES;
            put(&mut block, layout::MODELS_LIST + 8, end.to_le_bytes());
            assert_eq!(pools(&block).streamed_models(), read);
        }
    }

    #[test]
    fn the_memory_in_use_is_the_sum_of_the_four_kinds() {
        let mut memory = vec![0; layout::MODELS_USE[3] + 8];
        // the snapshot of 2026-12-22 had 562 MB of the first and 216 of the last
        for (place, used) in layout::MODELS_USE.into_iter().zip([562_u64, 7, 20, 216]) {
            put(&mut memory, place, used.to_le_bytes());
        }
        let streaming = address(&memory);
        let mut streamer = vec![0; layout::MESH_BLOCK_AFTER_STREAMER];
        put(&mut streamer, 0, address(&streaming));
        let pools = Pools {
            renderer: 0,
            mesh_block: streamer.as_ptr().addr() + streamer.len(),
        };
        assert_eq!(pools.models_use(), Some(805));
        let nowhere = Pools {
            renderer: 0,
            mesh_block: 0,
        };
        assert_eq!(nowhere.models_use(), None);
    }

    #[test]
    fn the_counts_come_from_their_places() {
        let mut block = vec![0; layout::MODELS_HELD_BACK + 4];
        put(&mut block, layout::MODELS_TRACKED, 891_u64.to_le_bytes());
        put(&mut block, layout::MODELS_LOADS, 40_u64.to_le_bytes());
        put(&mut block, layout::MODELS_DROPS, 11_u64.to_le_bytes());
        put(
            &mut block,
            layout::MODELS_DROPS_WAITING,
            3_u32.to_le_bytes(),
        );
        put(&mut block, layout::MODELS_HELD_BACK, 82_u32.to_le_bytes());
        assert_eq!(
            pools(&block).mesh_streamer(),
            Some(MeshStreamer {
                tracked: 891,
                loads: 40,
                drops: 11,
                drops_waiting: 3,
                held_back: 82,
            })
        );
    }
}

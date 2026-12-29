//! Safe wrappers over `acevo-sys` for hooks, COM objects, memory patches and
//! typed views of the game's structures. Feature crates reach the game only
//! through this crate. What knows nothing of the game lies in `engine` and is
//! passed through.

#![expect(
    unsafe_code,
    reason = "the safe wrappers over the raw bindings in acevo-sys"
)]

pub use engine::{
    clock, dialog, dstorage, dxgi, exit_hook, fine_timer, guard, import_calls, imports, patch,
    process, system, window,
};

use engine::listeners;

mod buffer_freeing;
pub mod car_pictures;
pub mod draw_threads;
pub mod drawn_things;
pub mod exceptions;
pub mod frame_end;
pub mod frame_moment;
pub mod frame_steps;
pub mod game_memory;
pub mod gpu_timer;
pub mod ground_detail;
pub mod ground_loads;
pub mod ground_materials;
pub mod ground_pieces;
pub mod ground_tiles;
pub mod jobs;
pub mod load_threads;
pub mod menu_pages;
pub mod menu_pictures;
pub mod mirrors;
pub mod model_lists;
pub mod model_pieces;
pub mod old_ground;
pub mod old_memory;
pub mod old_shapes;
pub mod pass_draws;
pub mod physics_steps;
pub mod physics_wait;
pub mod pictures;
pub mod pipelines;
pub mod pool_remake;
pub mod pools;
pub mod renderer_remake;
pub mod replays;
pub mod shader_handover;
#[cfg(any(test, feature = "software-gpu"))]
pub mod software_gpu;
pub mod texture_entries;
pub mod texture_loads;
pub mod texture_making;
pub mod texture_order;
pub mod thread_stacks;
pub mod tile_placing;
pub mod tile_wait;
pub mod traffic_ground;
pub mod views;
pub mod visible_triangles;
pub mod world_pause;

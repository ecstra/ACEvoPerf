//! The hooks that only listen to the game or drive it for a test. What a fix
//! hooks lies in that fix's own folder, and what knows nothing of the game in
//! `engine`.

#![expect(
    unsafe_code,
    reason = "the hooks a test build has in the game, and the functions of the game behind them"
)]

pub mod drawn_things;
pub mod exceptions;
pub mod frame_steps;
pub mod gpu_timer;
pub mod ground_materials;
pub mod jobs;
pub mod menu_pictures;
pub mod physics_steps;
pub mod pictures;
pub mod replays;
pub mod server_traffic;
pub mod system_memory;
pub mod thread_stacks;
pub mod views;
pub mod vtable_slot;

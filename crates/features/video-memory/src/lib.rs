//! What lies in video memory, how much room each part of the game gets there,
//! and how memory is given out and taken back without a frame waiting for it.

pub mod decompression;
pub mod model_pieces;
pub mod old_memory;
pub mod pool_sizing;
pub mod skeletons;
pub mod texture_entries;
pub mod tile_parts;
pub mod tile_wait;

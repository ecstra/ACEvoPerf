//! Where the game's objects keep what the check reads of a pass on its way to
//! the card. The instructions they were read from stand in the table of
//! `shared::pass_draws`, which checks them before it changes anything.

/// Which entry of the table with a material's own values has those of the
/// programs that bend a plant in the wind. It starts with `b3` in the shaders
/// and they stand in `b5`.
pub const MATERIAL_WIND: u32 = 2;

/// In a pass, the pointer to the view of the depth it draws into, in a view
/// the one to its texture, and in there the one to Direct3D's.
pub const PASS_DEPTH: usize = 0x58;
pub const VIEW_TEXTURE: usize = 0x20;
pub const TEXTURE_DIRECT: usize = 0x10;

/// In what the ninth value of a pass's recording points to, the card's
/// addresses of the frame's values and of the pass's.
pub const VALUES_FRAME: usize = 0x00;
pub const VALUES_PASS: usize = 0x08;

/// In the renderer, the pointer to what its passes share, and in there the
/// heap of all tables and the pointer to the buffer with the places of the
/// things.
pub const RENDERER_SHARED: usize = 0x28;
pub const SHARED_HEAP: usize = 0x2D8;
pub const SHARED_THINGS: usize = 0xD3B0;

/// In that buffer, the pointer back to what the passes share, and the number
/// of its entry in the heap, an `i32`, -1 where it has none.
pub const THINGS_SHARED: usize = 0x20;
pub const THINGS_ENTRY: usize = 0x40;

/// In that heap, the bytes from one entry to the next, the card's address of
/// the first, and the pointer to Direct3D's heap.
pub const HEAP_STEP: usize = 0x08;
pub const HEAP_START: usize = 0x18;
pub const HEAP_DIRECT: usize = 0x20;

#[cfg(test)]
mod tests {
    use base::game_build::Version;
    use engine::patch::code::displacement;

    use super::*;
    use crate::shared::pass_draws::places::Places;

    #[test]
    fn the_bytes_of_a_pass_s_values_name_the_places_the_mod_reads() {
        for draws in Version::ALL.into_iter().filter_map(Places::of) {
            // `mov r8,[r14]` names no distance, so the frame's address comes first
            let [values, pass] = draws.values;
            assert_eq!(values.1, [0x4D, 0x8B, 0x06]);
            assert_eq!(VALUES_FRAME, 0);
            assert_eq!(usize::from(pass.1[3]), VALUES_PASS);

            let things = &draws.things_bytes;
            assert_eq!(usize::from(things[3]), RENDERER_SHARED);
            assert_eq!(displacement(things, 11), Some(SHARED_THINGS));
            let table = &draws.things_table_bytes;
            assert_eq!(usize::from(table[3]), THINGS_ENTRY);
            assert_eq!(usize::from(table[13]), THINGS_SHARED);
            assert_eq!(displacement(table, 17), Some(SHARED_HEAP));

            assert_eq!(usize::from(draws.table_bytes[7]), HEAP_STEP);
            assert_eq!(usize::from(draws.table_bytes[11]), HEAP_START);
            assert_eq!(usize::from(draws.heap_bytes[3]), HEAP_DIRECT);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_depth_name_the_places_the_mod_reads() {
        for draws in Version::ALL.into_iter().filter_map(Places::of) {
            for (byte, own) in [
                (draws.depth_bytes[3], PASS_DEPTH),
                (draws.view_bytes[3], VIEW_TEXTURE),
                (draws.texture_bytes[3], TEXTURE_DIRECT),
            ] {
                assert_eq!(usize::from(byte), own);
            }
        }
    }
}

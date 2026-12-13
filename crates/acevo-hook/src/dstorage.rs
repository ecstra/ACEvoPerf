//! The game's own DirectStorage runtime, `dstoragecore.dll` in the game
//! folder, which every export of the mod's `dstorage.dll` hands its call to.

mod loader;

pub use acevo_sys::dstorage::{
    DStorageCompressionFormat, DStorageConfiguration, DStorageConfiguration1,
};
pub use acevo_sys::win32::{E_FAIL, GUID, HRESULT};
pub use loader::{Core, CoreError};

/// Widens the game's configuration to the struct the core takes, the way
/// Microsoft's forwarder does: all seven fields copied, file buffering off.
pub fn widen(game: &DStorageConfiguration) -> DStorageConfiguration1 {
    DStorageConfiguration1 {
        num_submit_threads: game.num_submit_threads,
        num_built_in_cpu_decompression_threads: game.num_built_in_cpu_decompression_threads,
        force_mapping_layer: game.force_mapping_layer,
        disable_bypass_io: game.disable_bypass_io,
        disable_telemetry: game.disable_telemetry,
        disable_gpu_decompression_metacommand: game.disable_gpu_decompression_metacommand,
        disable_gpu_decompression: game.disable_gpu_decompression,
        force_file_buffering: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acevo_sys::dstorage::DStorageConfiguration;

    #[test]
    fn widening_copies_all_seven_fields_and_leaves_file_buffering_off() {
        let game = DStorageConfiguration {
            num_submit_threads: 3,
            num_built_in_cpu_decompression_threads: -1,
            force_mapping_layer: 1,
            disable_bypass_io: 1,
            disable_telemetry: 1,
            disable_gpu_decompression_metacommand: 1,
            disable_gpu_decompression: 1,
        };
        let core = widen(&game);
        assert_eq!(core.num_submit_threads, 3);
        assert_eq!(core.num_built_in_cpu_decompression_threads, -1);
        assert_eq!(core.force_mapping_layer, 1);
        assert_eq!(core.disable_bypass_io, 1);
        assert_eq!(core.disable_telemetry, 1);
        assert_eq!(core.disable_gpu_decompression_metacommand, 1);
        assert_eq!(core.disable_gpu_decompression, 1);
        assert_eq!(core.force_file_buffering, 0);
    }
}

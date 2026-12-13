//! The game's video memory pools as `acevo_pools.csv` rows and summary
//! lines, from the values the sampler read.

use acevo_core::log::WallClock;
use acevo_hook::pools::TilePool;

/// The pools file's first line.
pub const POOLS_CSV_HEADER: &str = "counter,time,tiles_used,tiles_total,tiles_peak,mesh_budget_mb,tile_waits,mesh_w80,mesh_w88,mesh_w90,mesh_w98,mesh_wa0,mesh_wa8,mesh_wb0,mesh_wb8\n";

/// Tiles in a megabyte, at 64 KB a tile.
const TILES_PER_MB: u64 = 16;

/// One quarter second of the pools.
#[derive(Clone, Copy, Debug)]
pub struct PoolSample {
    pub counter: i64,
    pub at: WallClock,
    pub tiles: Option<TilePool>,
    /// The mesh budget in bytes.
    pub mesh_budget: Option<u64>,
    /// Passes through the tile wait since the last row.
    pub tile_waits: u64,
    pub mesh_words: Option<[u64; 8]>,
}

/// One row of `acevo_pools.csv`, with an empty field for each value that
/// could not be read.
pub fn pools_row(sample: &PoolSample) -> String {
    let at = sample.at;
    let mut fields = vec![
        sample.counter.to_string(),
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            at.hour, at.minute, at.second, at.millis
        ),
    ];
    match sample.tiles {
        Some(tiles) => {
            fields.extend([tiles.used, tiles.capacity, tiles.peak].map(|count| count.to_string()));
        }
        None => fields.extend([String::new(), String::new(), String::new()]),
    }
    fields.push(
        sample
            .mesh_budget
            .map_or_else(String::new, |budget| (budget >> 20).to_string()),
    );
    fields.push(sample.tile_waits.to_string());
    match sample.mesh_words {
        Some(words) => fields.extend(words.map(|word| format!("{word:#X}"))),
        None => fields.extend(std::iter::repeat_n(String::new(), 8)),
    }
    let mut row = fields.join(",");
    row.push('\n');
    row
}
/// The tile pool over one summary's stretch.
#[derive(Debug, Default)]
pub struct PoolWindow {
    last: Option<TilePool>,
    most_used: u64,
}

impl PoolWindow {
    pub fn add(&mut self, tiles: Option<TilePool>) {
        if let Some(tiles) = tiles {
            self.most_used = self.most_used.max(tiles.used);
            self.last = Some(tiles);
        }
    }

    /// The summary line of the stretch since the last one, where the pool
    /// was read in it, which starts the next stretch.
    pub fn summary(&mut self) -> Option<String> {
        let last = self.last.take()?;
        let most_used = std::mem::take(&mut self.most_used);
        Some(format!(
            "tile pool: {} of {} tiles in use ({} of {} MB), at most {most_used} in the last 10 s",
            last.used,
            last.capacity,
            last.used / TILES_PER_MB,
            last.capacity / TILES_PER_MB
        ))
    }
}

#[cfg(test)]
mod tests {
    use acevo_core::log::WallClock;
    use acevo_hook::pools::TilePool;

    use super::*;

    fn at() -> WallClock {
        WallClock {
            hour: 20,
            minute: 41,
            second: 5,
            millis: 250,
        }
    }

    fn full() -> TilePool {
        TilePool {
            capacity: 16_384,
            used: 16_384,
            peak: 16_384,
        }
    }

    #[test]
    fn the_header_names_every_column() {
        assert_eq!(
            POOLS_CSV_HEADER,
            "counter,time,tiles_used,tiles_total,tiles_peak,mesh_budget_mb,tile_waits,mesh_w80,mesh_w88,mesh_w90,mesh_w98,mesh_wa0,mesh_wa8,mesh_wb0,mesh_wb8\n"
        );
    }

    #[test]
    fn a_row_holds_the_pool_the_budget_the_waits_and_the_words() {
        let sample = PoolSample {
            counter: 12_345,
            at: at(),
            tiles: Some(full()),
            mesh_budget: Some(1118 << 20),
            tile_waits: 31,
            mesh_words: Some([1, 2, 3, 0x45E0_0000, 5, 6, 7, 0xFF]),
        };
        assert_eq!(
            pools_row(&sample),
            "12345,20:41:05.250,16384,16384,16384,1118,31,0x1,0x2,0x3,0x45E00000,0x5,0x6,0x7,0xFF\n"
        );
    }

    #[test]
    fn values_that_could_not_be_read_stay_empty() {
        let sample = PoolSample {
            counter: 1,
            at: at(),
            tiles: None,
            mesh_budget: None,
            tile_waits: 0,
            mesh_words: None,
        };
        assert_eq!(pools_row(&sample), "1,20:41:05.250,,,,,0,,,,,,,,\n");
    }

    #[test]
    fn the_summary_gives_the_pool_in_tiles_and_megabytes_with_the_most_used() {
        let mut window = PoolWindow::default();
        window.add(Some(TilePool {
            capacity: 16_384,
            used: 12_000,
            peak: 16_000,
        }));
        window.add(Some(full()));
        window.add(Some(TilePool {
            capacity: 16_384,
            used: 15_000,
            peak: 16_384,
        }));
        assert_eq!(
            window.summary().as_deref(),
            Some(
                "tile pool: 15000 of 16384 tiles in use (937 of 1024 MB), at most 16384 in the last 10 s"
            )
        );
    }

    #[test]
    fn a_summary_starts_a_new_window() {
        let mut window = PoolWindow::default();
        window.add(Some(full()));
        assert!(window.summary().is_some());
        assert_eq!(window.summary(), None);
    }

    #[test]
    fn a_window_with_no_pool_read_has_no_summary() {
        let mut window = PoolWindow::default();
        window.add(None);
        assert_eq!(window.summary(), None);
    }
}

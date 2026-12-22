//! The game's texture streamer as `acevo_streamer.csv` rows, to see why the
//! texture pool stays full, whether its pass still runs and how much of the
//! pool it has to share out.

use acevo_core::log::WallClock;
use acevo_hook::pools::TextureStreamer;

/// The streamer file's first line.
pub const STREAMER_CSV_HEADER: &str = "counter,time,state,textures,capacity,kept_out,shared_out,asked,granted,granted_tiles,pending_tiles,unfinished_jobs\n";

/// One row of `acevo_streamer.csv`, where the streamer could be read.
pub fn streamer_row(counter: i64, at: WallClock, streamer: &TextureStreamer) -> String {
    format!(
        "{counter},{:02}:{:02}:{:02}.{:03},{},{},{},{},{},{},{},{},{},{}\n",
        at.hour,
        at.minute,
        at.second,
        at.millis,
        streamer.state,
        streamer.textures,
        streamer.capacity,
        streamer.kept_out,
        streamer.shared_out,
        streamer.asked,
        streamer.granted,
        streamer.granted_tiles,
        streamer.pending_tiles,
        streamer.unfinished_jobs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_has_a_value_for_every_column_in_its_order() {
        let at = WallClock {
            hour: 20,
            minute: 6,
            second: 3,
            millis: 50,
        };
        let streamer = TextureStreamer {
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
        };
        let row = streamer_row(12_345, at, &streamer);
        assert_eq!(
            row,
            "12345,20:06:03.050,2,1072,10080,9550,530,2548,168,519,17,11\n"
        );
        assert_eq!(
            row.split(',').count(),
            STREAMER_CSV_HEADER.split(',').count()
        );
    }
}

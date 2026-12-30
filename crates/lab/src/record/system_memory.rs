//! What `acevo_system_memory.csv` says of the system memory the card can
//! reach, each block as it is taken and given back, and how much Windows
//! counts beside how much of it is known.

use std::collections::HashMap;

use base::log::WallClock;

use crate::hook::system_memory::{Kind, Taken};
use crate::record::memory::megabytes;

pub const SYSTEM_MEMORY: (&str, &str) = (
    "acevo_system_memory.csv",
    "counter,time,what,number,bytes,kind,shared_used_mb,known_mb,callers\n",
);

/// How far what Windows counts has to move for a line of its own.
const MOVES_BY: u64 = 1024 * 1024;

/// What Windows gives a block at least, in steps of this many bytes.
const PAGE: u64 = 64 * 1024;

/// The blocks in use, by their numbers, and what Windows counted last.
#[derive(Debug, Default)]
pub struct Known {
    blocks: HashMap<u32, u64>,
    bytes: u64,
    taken: u64,
    most: u64,
    shared: u64,
    written: u64,
}

impl Known {
    /// A block is taken. Answers its line, with the calls that led to it.
    pub fn taken(&mut self, counter: i64, at: WallClock, block: &Taken, callers: &str) -> String {
        let bytes = block.bytes.map_or(0, |bytes| {
            bytes.checked_next_multiple_of(PAGE).unwrap_or(bytes)
        });
        self.blocks.insert(block.number, bytes);
        self.bytes = self.bytes.saturating_add(bytes);
        self.taken = self.taken.saturating_add(1);
        self.most = self.most.max(self.bytes);
        let what = if block.heap { "heap" } else { "resource" };
        let kind = match block.kind {
            Kind::Upload => "upload",
            Kind::Readback => "readback",
            Kind::Custom => "custom",
        };
        let size = block
            .bytes
            .map_or_else(String::new, |bytes| bytes.to_string());
        self.line(
            counter,
            at,
            &format!("{what},{},{size},{kind}", block.number),
            callers,
        )
    }

    /// A block is given back. Answers its line, and none for one never heard
    /// of.
    pub fn gone(&mut self, counter: i64, at: WallClock, number: u32) -> Option<String> {
        let bytes = self.blocks.remove(&number)?;
        self.bytes = self.bytes.saturating_sub(bytes);
        Some(self.line(counter, at, &format!("gone,{number},,"), ""))
    }

    /// Windows counts `shared` bytes. Answers a line where that moved by a
    /// megabyte or more since the last one.
    pub fn counted(&mut self, counter: i64, at: WallClock, shared: u64) -> Option<String> {
        self.shared = shared;
        if shared.abs_diff(self.written) < MOVES_BY {
            return None;
        }
        self.written = shared;
        Some(self.line(counter, at, "counted,,,", ""))
    }

    fn line(&self, counter: i64, at: WallClock, block: &str, callers: &str) -> String {
        let WallClock {
            hour,
            minute,
            second,
            millis,
        } = at;
        format!(
            "{counter},{hour:02}:{minute:02}:{second:02}.{millis:03},{block},{},{},{callers}\n",
            megabytes(self.shared),
            megabytes(self.bytes),
        )
    }

    /// What the summary at the end of the log says.
    pub fn summary(&self) -> String {
        format!(
            "{} blocks of system memory were taken through Direct3D, {} of {} MB in use at the end are known, in {} blocks, and at most {} MB were",
            self.taken,
            megabytes(self.bytes),
            megabytes(self.shared),
            self.blocks.len(),
            megabytes(self.most),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::system_memory::CALLERS;

    const MB: u64 = 1024 * 1024;
    const AT: WallClock = WallClock {
        hour: 9,
        minute: 5,
        second: 7,
        millis: 42,
    };

    fn block(number: u32, bytes: Option<u64>) -> Taken {
        Taken {
            number,
            kind: Kind::Upload,
            heap: false,
            bytes,
            callers: [0; CALLERS],
        }
    }

    #[test]
    fn every_line_has_a_field_for_each_column() {
        let mut known = Known::default();
        let lines = [
            known.taken(1, AT, &block(1, Some(MB)), "game.exe+0x1 < game.exe+0x2"),
            known.gone(2, AT, 1).unwrap(),
            known.counted(3, AT, 2 * MB).unwrap(),
        ];
        let columns = SYSTEM_MEMORY.1.split(',').count();
        for line in lines {
            assert_eq!(line.split(',').count(), columns, "{line}");
            assert!(line.ends_with('\n'));
        }
    }

    #[test]
    fn a_block_s_line_says_what_it_is_and_what_is_known_with_it() {
        let mut known = Known::default();
        assert!(known.counted(10, AT, 40 * MB).is_some());
        let heap = Taken {
            kind: Kind::Readback,
            heap: true,
            ..block(7, Some(32 * MB))
        };
        assert_eq!(
            known.taken(11, AT, &heap, "game.exe+0x1"),
            "11,09:05:07.042,heap,7,33554432,readback,40,32,game.exe+0x1\n"
        );
        let custom = Taken {
            kind: Kind::Custom,
            ..block(8, Some(8 * MB))
        };
        assert_eq!(
            known.taken(12, AT, &custom, ""),
            "12,09:05:07.042,resource,8,8388608,custom,40,40,\n"
        );
        // a texture's size is nobody's to know
        assert_eq!(
            known.taken(13, AT, &block(9, None), ""),
            "13,09:05:07.042,resource,9,,upload,40,40,\n"
        );
        assert_eq!(
            known.gone(14, AT, 7).unwrap(),
            "14,09:05:07.042,gone,7,,,40,8,\n"
        );
        assert_eq!(known.gone(15, AT, 7), None);
        assert_eq!(
            known.summary(),
            "3 blocks of system memory were taken through Direct3D, 8 of 40 MB in use at the end are known, in 2 blocks, and at most 40 MB were"
        );
    }

    #[test]
    fn a_small_block_counts_as_whole_pages() {
        let mut known = Known::default();
        // sixteen of 64 KB make a megabyte, whatever each asked for
        for number in 0..15 {
            known.taken(1, AT, &block(number, Some(1)), "");
        }
        assert!(known.summary().contains(", 0 of 0 MB"));
        known.taken(1, AT, &block(15, Some(65_536)), "");
        assert!(known.summary().contains(", 1 of 0 MB"));
    }

    #[test]
    fn what_windows_counts_has_a_line_once_it_moved_by_a_megabyte() {
        let mut known = Known::default();
        for (shared, told) in [
            (MB - 1, false),
            (MB, true),
            (2 * MB - 1, false),
            (2 * MB, true),
            (MB + 1, false),
            (MB, true),
        ] {
            let line = known.counted(5, AT, shared);
            assert_eq!(line.is_some(), told, "{shared}");
        }
        assert_eq!(
            known.counted(6, AT, 3 * MB).unwrap(),
            "6,09:05:07.042,counted,,,,3,0,\n"
        );
    }
}

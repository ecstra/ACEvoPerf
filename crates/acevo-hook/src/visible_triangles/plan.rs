//! Which draws the check takes, how much room it has, and what it says about
//! a frame, as `check.hlsl` reads and writes them.

use std::sync::atomic::{AtomicU32, Ordering};

use acevo_sys::d3d12::DXGI_FORMAT_R16_UINT;

use crate::pass_draws::Draw;

/// The bytes of a corner in the game's two kinds of model that stand in many
/// places, whose corner starts with its place.
const CORNERS: [u32; 2] = [44, 60];

/// The bytes of an entry in the list of things a draw is for.
const THING: u32 = 8;

/// A smaller model costs next to nothing and may stand there a thousand
/// times, which would take a command each.
const FEWEST_TRIANGLES: u32 = 64;

/// The ground, whose corners the game's shader lifts to their height itself.
const GROUND_TRIANGLES: u32 = 8_192;

/// The bytes of one command, of the totals, of each draw's counts behind
/// them, and of what each draw asked for behind those.
pub(super) const COMMAND_BYTES: u32 = 32;
pub(super) const TOTALS_BYTES: u32 = 32;
pub(super) const COUNT_BYTES: u32 = 8;
const ASKED_BYTES: u32 = 4;

/// The threads of a group that makes levels, on each side.
const LEVEL_GROUP: u32 = 8;

/// How much the check has room for. A draw past it stays the game's own.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub draws: u32,
    /// The commands of all draws.
    pub commands: u32,
    /// The words of the list of corners, with two corners each.
    pub words: u32,
}

impl Room {
    /// What the mod ships with, 16 MB. The most measured in four frames is
    /// 1,228 draws, 5,522 commands, which take 75,000 with what is set aside
    /// for each draw, and 1.2 million words.
    pub const SHIPPED: Room = Room {
        draws: 2_048,
        commands: 256 << 10,
        words: 2 << 20,
    };

    pub(super) fn command_bytes(self) -> u64 {
        u64::from(self.commands) * u64::from(COMMAND_BYTES)
    }

    pub(super) fn corner_bytes(self) -> u64 {
        u64::from(self.words) * 4
    }

    pub(super) fn count_bytes(self) -> u64 {
        count_bytes(self.draws)
    }
}

/// The bytes of the totals and of all that is counted of so many draws.
pub(super) fn count_bytes(draws: u32) -> u64 {
    u64::from(TOTALS_BYTES) + u64::from(draws) * u64::from(COUNT_BYTES + ASKED_BYTES)
}

/// The commands each of these draws asked for, out of what was counted.
pub(super) fn asked(counted: &[u32], draws: u32) -> &[u32] {
    let first = (TOTALS_BYTES + draws * COUNT_BYTES) / 4;
    let own = first as usize..(first + draws) as usize;
    counted.get(own).unwrap_or_default()
}

/// Whether the check looks at a draw's triangles.
pub(super) fn is_checked(draw: &Draw) -> bool {
    let triangles = draw.indices.bytes / 6;
    draw.most == 1
        && draw.indices.format == DXGI_FORMAT_R16_UINT
        && CORNERS.contains(&draw.model.stride)
        && draw.things.at != 0
        && draw.things.stride == THING
        && triangles >= FEWEST_TRIANGLES
        && triangles != GROUND_TRIANGLES
        && u32::try_from(draw.at).is_ok()
}

/// A draw as the check's shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) vertices: u64,
    pub(super) indices: u64,
    pub(super) list: u64,
    pub(super) command: u32,
    pub(super) stride: u32,
    pub(super) first_command: u32,
    pub(super) most_commands: u32,
    pub(super) unused: [u32; 2],
}

const _: () = assert!(size_of::<Entry>() == 48);

/// Where a draw has its counts and its commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) number: u32,
    pub(crate) first: u32,
    pub(crate) commands: u32,
}

/// The entry of a draw the check takes, or none where its command lies too
/// far for it.
pub(super) fn entry(draw: &Draw, place: Place) -> Option<Entry> {
    Some(Entry {
        vertices: draw.model.at,
        indices: draw.indices.at,
        list: draw.things.at,
        command: u32::try_from(draw.at).ok()?,
        stride: draw.model.stride,
        first_command: place.first,
        most_commands: place.commands,
        unused: [0; 2],
    })
}

/// Gives out the room of one frame, on several threads at once.
#[derive(Debug, Default)]
pub(super) struct Shares {
    /// How many draws and commands were asked for, which goes on past the
    /// room there is.
    draws: AtomicU32,
    commands: AtomicU32,
}

impl Shares {
    /// A place with so many commands, or none where the room is out.
    pub(super) fn take(&self, commands: u32, room: Room) -> Option<Place> {
        let first = self.commands.fetch_add(commands, Ordering::Relaxed);
        let fits = first
            .checked_add(commands)
            .is_some_and(|end| end <= room.commands);
        if !fits {
            return None;
        }
        let number = self.draws.fetch_add(1, Ordering::Relaxed);
        (number < room.draws).then_some(Place {
            number,
            first,
            commands,
        })
    }

    /// How many draws have a place.
    pub(super) fn draws(&self, room: Room) -> u32 {
        self.draws.load(Ordering::Acquire).min(room.draws)
    }
}

/// The levels made of a picture's depth, each half as wide and high as the
/// one before. The first is half the picture rounded up to powers of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Levels {
    wide: u32,
    high: u32,
}

/// The widest and highest picture a card can have.
const LARGEST_PICTURE: u32 = 16_384;

impl Levels {
    /// Those of a picture of this size, or none for one that has none.
    pub(super) fn of([wide, high]: [u32; 2]) -> Option<Levels> {
        let sound = |side: u32| (2..=LARGEST_PICTURE).contains(&side);
        (sound(wide) && sound(high)).then(|| Levels {
            wide: wide.next_power_of_two(),
            high: high.next_power_of_two(),
        })
    }

    fn count(self) -> u32 {
        self.wide.ilog2().min(self.high.ilog2())
    }

    pub(super) fn bytes(self) -> u64 {
        (1..=self.count())
            .map(|level| u64::from(self.wide >> level) * u64::from(self.high >> level) * 4)
            .sum()
    }

    /// Each level's number with the groups that make it, across and down.
    pub(super) fn groups(self) -> impl Iterator<Item = (u32, [u32; 2])> {
        (1..=self.count()).map(move |level| {
            let across = [self.wide, self.high].map(|side| (side >> level).div_ceil(LEVEL_GROUP));
            (level, across)
        })
    }
}

/// A picture's size in one number, as the shaders hold it against the depth's.
pub(super) fn packed([wide, high]: [u32; 2]) -> u32 {
    wide + (high << 16)
}

/// Why the check rested for a whole pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// The picture has several samples a pixel.
    Samples,
    /// The pass draws a picture for each eye.
    TwoEyes,
    /// The depth has another size than the pass's picture.
    OtherPicture,
}

/// What the check did in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Totals {
    /// The triangles looked at and the ones of them that were drawn.
    pub looked_at: u32,
    pub kept: u32,
    /// The draws that went back to the game's own, and the words of the list
    /// of corners asked for.
    pub sent_back: u32,
    pub words: u32,
    /// Whether there was work and the graphics driver did none of it.
    pub undone: bool,
    pub rest: Option<Rest>,
}

impl Totals {
    /// Reads them as the shaders leave them.
    pub(super) fn read(words: [u32; TOTALS_BYTES as usize / 4]) -> Totals {
        let [taken, work, looked_at, kept, sent_back, rest, ..] = words;
        Totals {
            looked_at,
            kept,
            sent_back,
            words: taken,
            undone: work != 0 && looked_at == 0,
            rest: match rest {
                1 => Some(Rest::Samples),
                2 => Some(Rest::TwoEyes),
                3 => Some(Rest::OtherPicture),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pass_draws::{Indices, Pass, Vertices};

    /// A tree of 300 triangles.
    const TREE: Draw = Draw {
        pass: Pass {
            kind: 10,
            picture: [0, 0, 1443, 812],
        },
        indices: Indices {
            at: 0x1000,
            bytes: 1_800,
            format: 57,
        },
        model: Vertices {
            at: 0x2000,
            bytes: 8_800,
            stride: 44,
        },
        things: Vertices {
            at: 0x3000,
            bytes: 800,
            stride: 8,
        },
        at: 640,
        most: 1,
    };

    fn with(change: impl Fn(&mut Draw)) -> bool {
        let mut draw = TREE;
        change(&mut draw);
        is_checked(&draw)
    }

    #[test]
    fn a_draw_is_checked_where_the_shader_can_place_its_corners() {
        assert!(is_checked(&TREE));
        assert!(with(|draw| draw.model.stride = 60));
        assert!(!with(|draw| draw.model.stride = 52));
        assert!(!with(|draw| draw.indices.format = 42));
        assert!(!with(|draw| draw.things.at = 0));
        assert!(!with(|draw| draw.things.stride = 16));
        assert!(!with(|draw| draw.most = 2));
        assert!(!with(|draw| draw.at = 1 << 32));
    }

    #[test]
    fn a_small_model_and_the_ground_are_drawn_whole() {
        for (triangles, checked) in [
            (63, false),
            (64, true),
            (8_191, true),
            (8_192, false),
            (8_193, true),
        ] {
            let own = with(|draw| draw.indices.bytes = triangles * 6);
            assert_eq!(own, checked, "{triangles} triangles");
        }
    }

    const SMALL: Room = Room {
        draws: 3,
        commands: 100,
        words: 50,
    };

    fn place(number: u32, first: u32, commands: u32) -> Place {
        Place {
            number,
            first,
            commands,
        }
    }

    #[test]
    fn an_entry_says_where_the_draw_s_parts_lie() {
        let third = Entry {
            vertices: 0x2000,
            indices: 0x1000,
            list: 0x3000,
            command: 640,
            stride: 44,
            first_command: 200,
            most_commands: 70,
            unused: [0; 2],
        };
        assert_eq!(entry(&TREE, place(2, 200, 70)), Some(third));
        let far = Draw {
            at: 1 << 32,
            ..TREE
        };
        assert_eq!(entry(&far, place(2, 200, 70)), None);
    }

    #[test]
    fn each_draw_has_commands_of_its_own_until_the_room_is_out() {
        let shares = Shares::default();
        assert_eq!(shares.draws(SMALL), 0);
        assert_eq!(shares.take(48, SMALL), Some(place(0, 0, 48)));
        assert_eq!(shares.take(52, SMALL), Some(place(1, 48, 52)));
        // the hundred are gone, for a small one too
        assert_eq!(shares.take(1, SMALL), None);
        assert_eq!(shares.draws(SMALL), 2);

        let shares = Shares::default();
        for number in 0..3 {
            assert_eq!(shares.take(1, SMALL), Some(place(number, number, 1)));
        }
        // and three draws are all it has room for
        assert_eq!(shares.take(1, SMALL), None);
        assert_eq!(shares.draws(SMALL), 3);
    }

    #[test]
    fn the_room_in_bytes() {
        assert_eq!(SMALL.command_bytes(), 3_200);
        assert_eq!(SMALL.corner_bytes(), 200);
        assert_eq!(SMALL.count_bytes(), 68);
        let own = Room::SHIPPED;
        let all = own.command_bytes() + own.corner_bytes() + own.count_bytes();
        assert!(all < 17_000_000, "{all} bytes");
        // the largest frame measured takes 75,000 commands and 1.2 million words
        assert!(own.commands > 150_000 && own.words > 1_800_000);
    }

    #[test]
    fn what_each_draw_asked_for_stands_behind_the_counts() {
        // the totals, two counts for each of three draws, then the three
        let counted: Vec<u32> = (0..17).collect();
        assert_eq!(asked(&counted, 3), [14, 15, 16]);
        assert_eq!(asked(&counted, 2), [12, 13]);
        assert_eq!(asked(&counted, 0), []);
        assert_eq!(asked(&counted, 4), []);
    }

    #[test]
    fn the_levels_go_down_to_a_single_row() {
        let levels = Levels::of([20, 7]).unwrap();
        // 32 by 8 rounded up, then 16 by 4, 8 by 2 and 4 by 1
        let groups: Vec<_> = levels.groups().collect();
        assert_eq!(groups, [(1, [2, 1]), (2, [1, 1]), (3, [1, 1])]);
        assert_eq!(levels.bytes(), (64 + 16 + 4) * 4);
        // the owner's own picture and the largest of them
        let bytes = |picture| Levels::of(picture).unwrap().bytes();
        assert_eq!(bytes([1443, 812]), 2_796_200);
        assert_eq!(bytes([3840, 2160]), 22_369_620);
    }

    #[test]
    fn a_picture_with_no_levels_is_none() {
        for (picture, sound) in [
            ([0, 800], false),
            ([1, 800], false),
            ([800, 1], false),
            ([2, 2], true),
            ([16_384, 16_384], true),
            ([16_385, 800], false),
        ] {
            assert_eq!(Levels::of(picture).is_some(), sound, "{picture:?}");
        }
    }

    #[test]
    fn a_picture_s_size_goes_into_one_number() {
        assert_eq!(packed([1443, 812]), 1443 + 812 * 65_536);
    }

    #[test]
    fn the_totals_are_read_as_the_shaders_leave_them() {
        let read = Totals::read([900, 7, 5_000, 600, 2, 0, 0, 0]);
        let own = Totals {
            looked_at: 5_000,
            kept: 600,
            sent_back: 2,
            words: 900,
            undone: false,
            rest: None,
        };
        assert_eq!(read, own);
        let rest = |number| Totals::read([0, 0, 0, 0, 9, number, 0, 0]);
        assert_eq!(rest(1).rest, Some(Rest::Samples));
        assert_eq!(rest(2).rest, Some(Rest::TwoEyes));
        assert_eq!(rest(3).rest, Some(Rest::OtherPicture));
        // a pass with no work left nothing undone
        assert!(!rest(0).undone);
        assert!(Totals::read([0, 7, 0, 0, 9, 0, 0, 0]).undone);
    }
}

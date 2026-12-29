//! Which draws the check takes, how much room it has, and what it says about
//! a frame, as `check.hlsl` reads and writes them.

use std::mem::offset_of;
use std::sync::atomic::{AtomicU32, Ordering};

use acevo_sys::d3d12::drawing::D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE;
use acevo_sys::d3d12::{
    D3D12_TEXTURE_DATA_PITCH_ALIGNMENT, D3d12ResourceDesc, DXGI_FORMAT_D32_FLOAT,
    DXGI_FORMAT_R16_UINT, DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_UINT,
};
use acevo_sys::game::layout;

use crate::pass_draws::{Asked, Draw, One};

/// The bytes of a corner in the game's two kinds of model that stand in many
/// places, whose corner starts with its place.
const CORNERS: [u32; 2] = [44, 60];

/// Those of a plant's corner, whose colour stands where the shaders look for
/// it.
const PLANT: u32 = 44;

/// The bytes of an entry in the list of things a draw is for.
const THING: u32 = 8;

/// A smaller model costs next to nothing and may stand there a thousand
/// times, which would take a command each.
const FEWEST_TRIANGLES: u32 = 64;

/// The ground, whose corners the game's shader lifts to their height itself.
const GROUND_TRIANGLES: u32 = 8_192;

/// The same as the fewest for a thing that stands once. In one measured city
/// the 166 draws of 727 that have more hold 9 in 10 of the triangles, and
/// with the smaller ones too the check costs what they win.
const FEWEST_ALONE: u32 = 512;

/// The triangles a group of the check looks at, and the most groups a
/// dispatch may have.
const PIECE: u32 = 256;
const MOST_PIECES: u32 = 65_535;

/// The words of the notes on what the guess drew of one of them.
const PIECE_WORDS: u32 = PIECE / 32;

/// The bytes of one command and of the totals. Behind those stand the counts
/// of each draw of the depth passes, then of each one of the main pass, then
/// what each of the depth passes' asked for.
pub(super) const COMMAND_BYTES: u32 = 32;
pub(super) const TOTALS_BYTES: u32 = 64;
const DEPTH_BYTES: u32 = 16;
const MAIN_BYTES: u32 = 8;
const ASKED_BYTES: u32 = 8;

/// The places of the table that finds a draw by what it draws, a word each,
/// and the bytes of a draw's key behind them.
pub(super) const KEY_PLACES: u32 = 8_192;
const KEY_BYTES: u32 = 32;

/// The bytes of the table that keeps which triangles showed, with a place of
/// 36 bytes for each of 65,536 pieces. The fullest frame measured looked at
/// 20,700 pieces, and only the ones that show something take a place.
pub(super) const SHOWN_BYTES: u64 = 65_536 * 36;

/// The threads of a group that makes levels, on each side.
const LEVEL_GROUP: u32 = 8;

/// How much the check has room for. A draw past it stays the game's own.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// The draws of the depth passes, and as many of the main one.
    pub draws: u32,
    /// The commands of all draws.
    pub commands: u32,
    /// The words of the list of corners, with two corners each.
    pub words: u32,
    /// The words that note what the guess drew, eight for each 256 triangles.
    pub masks: u32,
}

impl Room {
    /// What the mod ships with, 48 MB beside the table of what showed. The
    /// most a frame of the long replay asked for was 3.24 million words of
    /// corners, 170,000 of notes and 585,000 commands set aside, and an eye of
    /// a headset asked for 3.72 million words. Where leaves keep their number
    /// a forest takes a third more. With less room the fullest frames of a
    /// forest are drawn whole in part, which are the very ones that need the
    /// check. The city has the most draws, 1,900 in one measured frame.
    pub const SHIPPED: Room = Room {
        draws: 3_072,
        commands: 768 << 10,
        words: 5_120 << 10,
        masks: 384 << 10,
    };

    pub(super) fn command_bytes(self) -> u64 {
        u64::from(self.commands) * u64::from(COMMAND_BYTES)
    }

    pub(super) fn corner_bytes(self) -> u64 {
        u64::from(self.words) * 4
    }

    pub(super) fn mask_bytes(self) -> u64 {
        u64::from(self.masks) * 4
    }

    pub(super) fn key_bytes(self) -> u64 {
        u64::from(KEY_PLACES) * 4 + u64::from(self.draws) * u64::from(KEY_BYTES)
    }

    pub(super) fn count_bytes(self) -> u64 {
        let each = DEPTH_BYTES + MAIN_BYTES + ASKED_BYTES;
        u64::from(TOTALS_BYTES) + u64::from(self.draws) * u64::from(each)
    }

    /// Where the counts of a draw of the depth passes stand. The commands of
    /// the guess, then those of the second look, then whether the whole model
    /// comes after them.
    pub(crate) fn depth_counts(number: u32) -> [u64; 3] {
        let own = u64::from(TOTALS_BYTES) + u64::from(number) * u64::from(DEPTH_BYTES);
        [own, own + 8, own + 12]
    }

    /// Where the ones of a draw of the main pass stand, its commands and
    /// whether the whole model comes after them.
    pub(crate) fn main_counts(self, number: u32) -> [u64; 2] {
        let [behind, ..] = Room::depth_counts(self.draws);
        let own = behind + u64::from(number) * u64::from(MAIN_BYTES);
        [own, own + 4]
    }

    /// What each draw of the depth passes asked for in the guess and in the
    /// second look, out of all that was counted.
    pub(super) fn asked(self, counted: &[u32], draws: u32) -> &[[u32; 2]] {
        let [first, _] = self.main_counts(self.draws);
        let own = usize::try_from(first / 4).ok();
        own.and_then(|first| counted.get(first..))
            .and_then(|behind| behind.as_chunks().0.get(..draws as usize))
            .unwrap_or_default()
    }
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

/// The pieces of a thing that stands once, or none where the check does not
/// look at its triangles. A game that asks for each thing more often than the
/// view has eyes has something else in mind.
pub(super) fn pieces_of(one: &One, eyes: u32) -> Option<u32> {
    let Asked { corners, times, .. } = one.asked;
    let triangles = corners / 3;
    let known = [DXGI_FORMAT_R16_UINT, DXGI_FORMAT_R32_UINT].contains(&one.indices.format)
        && CORNERS.contains(&one.model.stride)
        && times == eyes
        && triangles >= FEWEST_ALONE
        // the shaders read words
        && [one.indices.at, one.model.at, one.values].iter().all(|at| at.is_multiple_of(4));
    let pieces = triangles.div_ceil(PIECE);
    (known && pieces <= MOST_PIECES).then_some(pieces)
}

/// Set in the bytes between two corners where a draw's pixels take their
/// samples by the number of a triangle, so each has to keep its own.
const BY_NUMBER: u32 = 1 << 31;

/// Set there where the numbers of its list have 32 bits.
const WIDE: u32 = 1 << 30;

/// The place of the command of a thing that stands once, which has none.
const NO_COMMAND: u32 = u32::MAX;

/// A draw of the depth passes as the check's shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct DepthEntry {
    pub(super) vertices: u64,
    pub(super) indices: u64,
    /// The list of things, or the own values of the one that stands once.
    pub(super) list: u64,
    pub(super) command: u32,
    pub(super) stride: u32,
    pub(super) first_guess: u32,
    pub(super) most_guess: u32,
    pub(super) first_look: u32,
    pub(super) most_look: u32,
    pub(super) wind: u32,
    /// For a thing that stands once, which the card draws whole from here
    /// where the check had no room, and the first of its pieces among those
    /// of all of them.
    pub(super) asked: Asked,
    pub(super) first_piece: u32,
    /// How far behind the start of the list the boxes around its triangles
    /// start, nought where it has none.
    pub(super) boxes: u32,
}

const _: () = assert!(size_of::<DepthEntry>() == 80);
const _: () = assert!(offset_of!(DepthEntry, asked) == 52);

/// The entry of the heap a draw has that no program of the game's bends in
/// the wind.
const NO_WIND: u32 = u32::MAX;

/// Where the entries of the game's heap lie, the card's address of the first
/// and the bytes from one to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tables {
    pub(crate) start: u64,
    pub(crate) step: u64,
}

impl Tables {
    /// The number of the entry with what the wind does to a material whose
    /// own table lies at this address of the card's.
    fn wind_of(self, material: u64) -> Option<u32> {
        let number = material.checked_sub(self.start)?.checked_div(self.step)?;
        u32::try_from(number)
            .ok()?
            .checked_add(layout::MATERIAL_WIND)
    }
}

/// A draw of the main pass as they read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct MainEntry {
    pub(super) indices: u64,
    pub(super) values: u64,
    pub(super) command: u32,
    pub(super) first: u32,
    pub(super) most: u32,
    pub(super) asked: Asked,
}

const _: () = assert!(size_of::<MainEntry>() == 48);
const _: () = assert!(offset_of!(MainEntry, asked) == 28);

/// Where a draw has its counts and its commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) number: u32,
    pub(crate) first: u32,
    /// The commands of the guess, and behind them those of the second look.
    /// The main pass has the ones of both in a row.
    pub(crate) guess: u32,
    pub(crate) look: u32,
}

impl Place {
    /// All commands it has room for.
    pub(crate) fn commands(self) -> u32 {
        self.guess + self.look
    }

    pub(crate) fn first_look(self) -> u32 {
        self.first + self.guess
    }
}

/// The entry of a draw of the depth passes the check takes, whose material
/// lies in one of these tables, or none where its command lies too far for it.
pub(super) fn depth_entry(draw: &Draw, tables: Tables, place: Place) -> Option<DepthEntry> {
    let is_plant = draw.model.stride == PLANT;
    let wind = draw.wind.filter(|_| is_plant);
    let wind = wind.and_then(|material| tables.wind_of(material));
    Some(DepthEntry {
        vertices: draw.model.at,
        indices: draw.indices.at,
        list: draw.things.at,
        command: u32::try_from(draw.at).ok()?,
        // a checked draw's stride is one of two small ones, so the mark is only ever added to it
        stride: draw.model.stride + if draw.by_number { BY_NUMBER } else { 0 },
        first_guess: place.first,
        most_guess: place.guess,
        first_look: place.first_look(),
        most_look: place.look,
        wind: wind.unwrap_or(NO_WIND),
        ..DepthEntry::default()
    })
}

/// The entry of one of the main pass.
pub(super) fn main_entry(draw: &Draw, place: Place) -> Option<MainEntry> {
    Some(MainEntry {
        indices: draw.indices.at,
        command: u32::try_from(draw.at).ok()?,
        first: place.first,
        most: place.commands(),
        ..MainEntry::default()
    })
}

/// The entry of a thing that stands once in the depth passes, whose notes
/// start with this piece.
pub(super) fn depth_entry_alone(one: &One, place: Place, first_piece: u32) -> DepthEntry {
    let mut stride = one.model.stride;
    for (is_set, mark) in [
        (one.by_number, BY_NUMBER),
        (one.indices.format == DXGI_FORMAT_R32_UINT, WIDE),
    ] {
        stride |= if is_set { mark } else { 0 };
    }
    DepthEntry {
        vertices: one.model.at,
        indices: one.indices.at,
        list: one.values,
        command: NO_COMMAND,
        stride,
        first_guess: place.first,
        most_guess: place.guess,
        first_look: place.first_look(),
        most_look: place.look,
        wind: NO_WIND,
        asked: one.asked,
        first_piece,
        boxes: 0,
    }
}

/// And in the main one.
pub(super) fn main_entry_alone(one: &One, place: Place) -> MainEntry {
    MainEntry {
        indices: one.indices.at,
        values: one.values,
        command: NO_COMMAND,
        first: place.first,
        most: place.commands(),
        asked: one.asked,
    }
}

/// Gives out the room of one frame, on several threads at once.
#[derive(Debug, Default)]
pub(super) struct Shares {
    /// How many draws of the depth passes and of the main one were asked for,
    /// and how many commands, which goes on past the room there is.
    depth: AtomicU32,
    main: AtomicU32,
    commands: AtomicU32,
    /// How many pieces of things that stand once have notes.
    pieces: AtomicU32,
}

impl Shares {
    /// The first of so many pieces in a row that have a place for their
    /// notes, or none where the room for those is out.
    pub(super) fn take_pieces(&self, pieces: u32, room: Room) -> Option<u32> {
        let (order, other) = (Ordering::AcqRel, Ordering::Acquire);
        let most = room.masks / PIECE_WORDS;
        let next = |taken: u32| taken.checked_add(pieces).filter(|&end| end <= most);
        self.pieces.try_update(order, other, next).ok()
    }

    /// How many of them have one.
    pub(super) fn pieces(&self) -> u32 {
        self.pieces.load(Ordering::Acquire)
    }

    /// A place for a draw of the depth passes or of the main one, with so
    /// many commands for the guess and for the second look, or none where the
    /// room is out.
    pub(super) fn take(
        &self,
        is_depth: bool,
        [guess, look]: [u32; 2],
        room: Room,
    ) -> Option<Place> {
        let first = self.commands.fetch_add(guess + look, Ordering::Relaxed);
        let fits = first
            .checked_add(guess + look)
            .is_some_and(|end| end <= room.commands);
        if !fits {
            return None;
        }
        let draws = if is_depth { &self.depth } else { &self.main };
        let number = draws.fetch_add(1, Ordering::Relaxed);
        (number < room.draws).then_some(Place {
            number,
            first,
            guess,
            look,
        })
    }

    /// How many draws of the depth passes and of the main one have a place.
    pub(super) fn draws(&self, room: Room) -> [u32; 2] {
        [&self.depth, &self.main].map(|draws| draws.load(Ordering::Acquire).min(room.draws))
    }

    /// How many commands were asked for, past the room there is too.
    pub(super) fn commands(&self) -> u32 {
        self.commands.load(Ordering::Acquire)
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

/// The bytes of a row of a picture's depth where it lies in a buffer.
pub(super) fn row_bytes(wide: u32) -> u32 {
    (wide * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT)
}

/// A picture's size in one number, as the shaders hold it against the depth's.
pub(super) fn packed([wide, high]: [u32; 2]) -> u32 {
    wide + (high << 16)
}

/// How many views of a frame the check has a part in. The game has four at
/// most, two for each eye of some headsets.
pub(super) const VIEWS: usize = 4;

/// One view of a frame, all of it on one screen, or an eye's or a screen's
/// part of it, and how the game draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Its number in the frame, from nought on.
    pub number: usize,
    /// Where its part of the depth starts, and how wide and high that is.
    pub at: [u32; 2],
    pub size: [u32; 2],
    /// Whether that is all of the depth.
    pub fills: bool,
    /// The samples of each pixel.
    pub samples: u32,
    /// Whether it is two views side by side, which are drawn at once.
    pub both_eyes: bool,
}

impl View {
    /// The view with this number that draws into this part of the depth,
    /// left, top, right and bottom, or why the check has no part in it.
    pub(crate) fn of(
        depth: &D3d12ResourceDesc,
        [left, top, right, bottom]: [i32; 4],
        number: u32,
        both_eyes: bool,
    ) -> Result<View, Rest> {
        let place = |side: i32| u32::try_from(side).ok().ok_or(Rest::Outside);
        let (at, end) = ([place(left)?, place(top)?], [place(right)?, place(bottom)?]);
        let size = [end[0].saturating_sub(at[0]), end[1].saturating_sub(at[1])];
        let inside = u64::from(end[0]) <= depth.width && end[1] <= depth.height;
        // each eye has a half, which starts at a whole pixel
        let halves = !both_eyes || size[0].is_multiple_of(2);
        let number = usize::try_from(number).ok().ok_or(Rest::Outside)?;
        if !inside || !halves || size.contains(&0) || number >= VIEWS {
            return Err(Rest::Outside);
        }
        let own = View {
            number,
            at,
            size,
            fills: u64::from(size[0]) == depth.width && size[1] == depth.height,
            samples: depth.sample_desc.count,
            both_eyes,
        };
        let read = depth.format == DXGI_FORMAT_R32_TYPELESS
            && depth.flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE == 0;
        let copied = [DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32_TYPELESS].contains(&depth.format);
        if read || (own.is_copied() && copied) {
            Ok(own)
        } else {
            Err(Rest::OtherKind)
        }
    }

    /// Whether Direct3D can copy its depth into a buffer. It copies a depth
    /// as a whole, and never one with several samples.
    pub(super) fn is_copied(&self) -> bool {
        self.fills && self.samples == 1
    }

    /// What the shaders have to know of it, a bit each.
    pub(super) fn ways(&self) -> u32 {
        u32::from(self.samples > 1) + u32::from(self.both_eyes) * 2
    }
}

/// Why the check has no part in a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// Its depth is of a kind no shader can read.
    OtherKind,
    /// Its part does not lie in the depth, or it is one of more views than
    /// there are.
    Outside,
    /// A depth pass has no list of its own, since it has a single draw or the
    /// game has no more of the 48 lists it cuts a frame's passes into.
    SharedList,
}

/// What the check did in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// The triangles looked at, the ones the guess drew and the ones the
    /// second look added.
    pub looked_at: u32,
    pub guessed: u32,
    pub added: u32,
    /// The draws of the depth passes that were drawn whole, and the ones of
    /// the main pass that found none of the depth passes to go by.
    pub sent_back: u32,
    pub alone: u32,
    /// The words asked for of the list of corners and of the notes on what
    /// the guess drew.
    pub words: u32,
    pub masks: u32,
    /// The commands set aside for all draws.
    pub commands: u32,
    /// The draws of the depth passes, the ones among them that were of a thing
    /// that stands once, and the ones whose triangles have boxes.
    pub draws: u32,
    pub once: u32,
    pub boxed: u32,
    /// Whether there was work and the graphics driver left some of it out.
    pub undone: bool,
}

impl Totals {
    /// Reads them as the shaders leave them, for a frame with so many
    /// commands set aside. The draws themselves the shaders do not count.
    pub(super) fn read(words: [u32; TOTALS_BYTES as usize / 4], commands: u32) -> Totals {
        let [
            words,
            _,
            looked_at,
            guessed,
            added,
            masks,
            asked,
            in_guess,
            in_look,
            sent_back,
            alone,
            ..,
        ] = words;
        Totals {
            looked_at,
            guessed,
            added,
            sent_back,
            alone,
            words,
            masks,
            commands,
            undone: in_guess != asked || in_look != asked,
            ..Totals::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use acevo_sys::d3d12::DxgiSampleDesc;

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
        by_number: false,
        wind: None,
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

    /// A house whose list has numbers of 32 bits and a part of 1,000
    /// triangles for this draw.
    const HOUSE: One = One {
        pass: TREE.pass,
        indices: Indices {
            at: 0x1000,
            bytes: 90_000,
            format: 42,
        },
        model: Vertices {
            at: 0x2000,
            bytes: 8_800,
            stride: 44,
        },
        asked: Asked {
            corners: 3_000,
            times: 1,
            first: 600,
            base: 7,
            first_time: 0,
        },
        values: 0x9100,
        by_number: false,
    };

    fn pieces_with(change: impl Fn(&mut One)) -> Option<u32> {
        let mut one = HOUSE;
        change(&mut one);
        pieces_of(&one, 1)
    }

    #[test]
    fn a_house_is_checked_in_pieces_where_the_shaders_can_read_it() {
        assert_eq!(pieces_of(&HOUSE, 1), Some(4));
        assert_eq!(pieces_with(|one| one.model.stride = 60), Some(4));
        assert_eq!(pieces_with(|one| one.indices.format = 57), Some(4));
        assert_eq!(pieces_with(|one| one.model.stride = 16), None);
        assert_eq!(pieces_with(|one| one.indices.format = 0), None);
        assert_eq!(pieces_with(|one| one.indices.at = 0x1002), None);
        assert_eq!(pieces_with(|one| one.model.at = 0x2001), None);
        assert_eq!(pieces_with(|one| one.values = 0x9102), None);
        // a dispatch has no more than 65,535 groups
        let long = |triangles: u32| pieces_with(|one| one.asked.corners = triangles * 3);
        assert_eq!(long(65_535 * 256), Some(65_535));
        assert_eq!(long(65_535 * 256 + 1), None);
        for (triangles, pieces) in [(0, None), (511, None), (512, Some(2)), (513, Some(3))] {
            assert_eq!(long(triangles), pieces, "{triangles} triangles");
        }
    }

    #[test]
    fn a_house_is_drawn_once_for_each_eye_and_no_more() {
        let own = |times, eyes| {
            let mut one = HOUSE;
            one.asked.times = times;
            pieces_of(&one, eyes).is_some()
        };
        assert!(own(1, 1) && own(2, 2));
        assert!(!own(2, 1) && !own(1, 2) && !own(0, 1) && !own(3, 2));
    }

    #[test]
    fn a_house_s_entries_have_what_the_game_asks_for() {
        let own = place(2, 200, [4, 4]);
        let depth = DepthEntry {
            vertices: 0x2000,
            indices: 0x1000,
            list: 0x9100,
            command: u32::MAX,
            stride: 0x4000_002C,
            first_guess: 200,
            most_guess: 4,
            first_look: 204,
            most_look: 4,
            wind: u32::MAX,
            asked: HOUSE.asked,
            first_piece: 30,
            boxes: 0,
        };
        assert_eq!(depth_entry_alone(&HOUSE, own, 30), depth);
        let mut short = HOUSE;
        short.indices.format = 57;
        assert_eq!(depth_entry_alone(&short, own, 30).stride, 44);
        short.by_number = true;
        assert_eq!(depth_entry_alone(&short, own, 30).stride, 0x8000_002C);
        let main = MainEntry {
            indices: 0x1000,
            values: 0x9100,
            command: u32::MAX,
            first: 200,
            most: 8,
            asked: HOUSE.asked,
        };
        assert_eq!(main_entry_alone(&HOUSE, own), main);
    }

    #[test]
    fn the_pieces_of_houses_have_notes_until_the_room_is_out() {
        // 40 words are the notes of five pieces
        let shares = Shares::default();
        assert_eq!(shares.take_pieces(6, SMALL), None);
        assert_eq!(shares.take_pieces(3, SMALL), Some(0));
        assert_eq!(shares.take_pieces(3, SMALL), None);
        // one that is refused leaves the rest to a smaller one
        assert_eq!(shares.take_pieces(2, SMALL), Some(3));
        assert_eq!(shares.take_pieces(1, SMALL), None);
        assert_eq!(shares.pieces(), 5);
        assert_eq!(shares.draws(SMALL), [0, 0]);
    }

    const SMALL: Room = Room {
        draws: 3,
        commands: 100,
        words: 50,
        masks: 40,
    };

    fn place(number: u32, first: u32, [guess, look]: [u32; 2]) -> Place {
        Place {
            number,
            first,
            guess,
            look,
        }
    }

    #[test]
    fn an_entry_says_where_the_draw_s_parts_lie() {
        let own = place(2, 200, [70, 50]);
        let depth = DepthEntry {
            vertices: 0x2000,
            indices: 0x1000,
            list: 0x3000,
            command: 640,
            stride: 44,
            first_guess: 200,
            most_guess: 70,
            first_look: 270,
            most_look: 50,
            wind: u32::MAX,
            ..DepthEntry::default()
        };
        let tables = Tables {
            start: 0x10_0000,
            step: 32,
        };
        let depth_entry = |draw: &Draw, place| depth_entry(draw, tables, place);
        assert_eq!(depth_entry(&TREE, own), Some(depth));
        let leaves = Draw {
            by_number: true,
            ..TREE
        };
        let marked = DepthEntry {
            stride: 0x8000_002C,
            ..depth
        };
        assert_eq!(depth_entry(&leaves, own), Some(marked));
        // what the wind does stands third in a material's table, here the one from 700 on
        for (material, wind) in [
            (0x10_0000 + 700 * 32, 702),
            (0x10_0000, 2),
            (0xF_FFE0, u32::MAX),
            (u64::MAX, u32::MAX),
        ] {
            let plant = Draw {
                wind: Some(material),
                ..TREE
            };
            let own = depth_entry(&plant, own);
            assert_eq!(own, Some(DepthEntry { wind, ..depth }), "{material:#X}");
        }
        // a corner of the other kind may have its colour elsewhere
        let mut other = Draw {
            wind: Some(0x10_0000),
            ..TREE
        };
        other.model.stride = 60;
        assert_eq!(depth_entry(&other, own).unwrap().wind, u32::MAX);
        let main = MainEntry {
            indices: 0x1000,
            command: 640,
            first: 200,
            most: 120,
            ..MainEntry::default()
        };
        assert_eq!(main_entry(&TREE, own), Some(main));
        let far = Draw {
            at: 1 << 32,
            ..TREE
        };
        assert_eq!(depth_entry(&far, own), None);
        assert_eq!(main_entry(&far, own), None);
    }

    #[test]
    fn each_draw_has_commands_of_its_own_until_the_room_is_out() {
        let shares = Shares::default();
        assert_eq!(shares.draws(SMALL), [0, 0]);
        let take = |is_depth, commands| shares.take(is_depth, commands, SMALL);
        assert_eq!(take(true, [20, 28]), Some(place(0, 0, [20, 28])));
        assert_eq!(take(false, [20, 28]), Some(place(0, 48, [20, 28])));
        assert_eq!(take(true, [1, 3]), Some(place(1, 96, [1, 3])));
        // the hundred are gone, for a small one too
        assert_eq!(take(true, [1, 0]), None);
        assert_eq!(shares.draws(SMALL), [2, 1]);
        assert_eq!(shares.commands(), 101);

        let shares = Shares::default();
        for number in 0..3 {
            let own = shares.take(true, [1, 1], SMALL);
            assert_eq!(own, Some(place(number, number * 2, [1, 1])));
        }
        // three draws are all it has room for, and three of the main pass
        assert_eq!(shares.take(true, [1, 1], SMALL), None);
        assert_eq!(shares.draws(SMALL), [3, 0]);
        assert_eq!(shares.take(false, [1, 1], SMALL), Some(place(0, 8, [1, 1])));
    }

    #[test]
    fn the_room_in_bytes() {
        assert_eq!(SMALL.command_bytes(), 3_200);
        assert_eq!(SMALL.corner_bytes(), 200);
        assert_eq!(SMALL.mask_bytes(), 160);
        assert_eq!(SMALL.key_bytes(), 32_768 + 96);
        assert_eq!(SMALL.count_bytes(), 64 + 96);
        // the shader writes to all of its places, whatever the room
        assert_eq!(SHOWN_BYTES, 2_359_296);
        let own = Room::SHIPPED;
        let all = own.command_bytes()
            + own.corner_bytes()
            + own.mask_bytes()
            + own.key_bytes()
            + own.count_bytes()
            + SHOWN_BYTES;
        // with the depth of the reference laptop's picture, its levels and the tables it stays below 59 MB
        assert!(all < 50_500_000, "{all} bytes");
        // the largest frames measured asked for this much, and leaves that keep their number for a third more
        assert!(own.commands > 585_236 && own.words > 3_722_909 / 3 * 4);
        assert!(own.masks > 2 * 170_448);
    }

    #[test]
    fn each_draw_has_its_counts_behind_the_totals() {
        assert_eq!(Room::depth_counts(0), [64, 72, 76]);
        assert_eq!(Room::depth_counts(2), [96, 104, 108]);
        // three draws of 16 bytes come first
        assert_eq!(SMALL.main_counts(0), [112, 116]);
        assert_eq!(SMALL.main_counts(2), [128, 132]);
    }

    #[test]
    fn what_each_draw_asked_for_stands_behind_the_counts() {
        // the totals take 16 words, three draws 12 more and the main pass's three 6
        let counted: Vec<u32> = (0..40).collect();
        assert_eq!(SMALL.asked(&counted, 3), [[34, 35], [36, 37], [38, 39]]);
        assert_eq!(SMALL.asked(&counted, 1), [[34, 35]]);
        assert_eq!(SMALL.asked(&counted, 0), [] as [[u32; 2]; 0]);
        assert_eq!(SMALL.asked(&counted, 4), [] as [[u32; 2]; 0]);
        assert_eq!(SMALL.asked(&counted[..20], 1), [] as [[u32; 2]; 0]);
    }

    #[test]
    fn the_levels_go_down_to_a_single_row() {
        let levels = Levels::of([20, 7]).unwrap();
        // 32 by 8 rounded up, then 16 by 4, 8 by 2 and 4 by 1
        let groups: Vec<_> = levels.groups().collect();
        assert_eq!(groups, [(1, [2, 1]), (2, [1, 1]), (3, [1, 1])]);
        assert_eq!(levels.bytes(), (64 + 16 + 4) * 4);
        // the reference laptop's own picture and the largest of them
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

    /// A depth the way the game makes its own.
    fn depth(size: [u32; 2], samples: u32) -> D3d12ResourceDesc {
        D3d12ResourceDesc {
            width: u64::from(size[0]),
            height: size[1],
            format: DXGI_FORMAT_R32_TYPELESS,
            sample_desc: DxgiSampleDesc {
                count: samples,
                quality: 0,
            },
            ..D3d12ResourceDesc::default()
        }
    }

    #[test]
    fn a_view_is_all_of_its_depth_or_a_part_of_it() {
        let screen = View::of(&depth([1443, 812], 1), [0, 0, 1443, 812], 0, false);
        let own = View {
            number: 0,
            at: [0, 0],
            size: [1443, 812],
            fills: true,
            samples: 1,
            both_eyes: false,
        };
        assert_eq!(screen, Ok(own));
        assert!(own.is_copied());
        assert_eq!(own.ways(), 0);
        // the right one of three screens, with edges smoothed
        let right = View::of(&depth([5760, 1080], 4), [3840, 0, 5760, 1080], 2, false);
        let own = View {
            number: 2,
            at: [3840, 0],
            size: [1920, 1080],
            fills: false,
            samples: 4,
            both_eyes: false,
        };
        assert_eq!(right, Ok(own));
        assert!(!own.is_copied());
        assert_eq!(own.ways(), 1);
        // both eyes at once, and an upper and a lower part
        let eyes = View::of(&depth([4000, 2000], 1), [0, 0, 4000, 2000], 0, true).unwrap();
        assert_eq!((eyes.ways(), eyes.is_copied()), (2, true));
        let lower = View::of(&depth([4000, 2000], 2), [0, 1000, 4000, 2000], 2, true).unwrap();
        assert_eq!((lower.at, lower.size), ([0, 1000], [4000, 1000]));
        assert_eq!((lower.ways(), lower.fills), (3, false));
    }

    #[test]
    fn a_view_that_is_not_in_its_depth_is_none() {
        let of = |part, number, both_eyes| {
            View::of(&depth([4000, 2000], 1), part, number, both_eyes).err()
        };
        let all = [0, 0, 4000, 2000];
        assert_eq!(of(all, 3, false), None);
        for (part, number, both_eyes) in [
            (all, 4, false),
            ([-1, 0, 4000, 2000], 0, false),
            ([0, -1, 4000, 2000], 0, false),
            ([0, 0, 4001, 2000], 0, false),
            ([0, 0, 4000, 2001], 0, false),
            ([100, 0, 100, 2000], 0, false),
            ([0, 200, 4000, 100], 0, false),
            // no half of it would start at a whole pixel
            ([0, 0, 3999, 2000], 0, true),
        ] {
            let rest = of(part, number, both_eyes);
            assert_eq!(rest, Some(Rest::Outside), "{part:?} {number}");
        }
        assert_eq!(of([0, 0, 3999, 2000], 0, false), None);
    }

    #[test]
    fn a_depth_is_copied_or_read_by_a_shader_or_left_alone() {
        const HIDDEN: u32 = D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE;
        // whether all of it, and a part of it, can be had
        for (format, flags, all, part) in [
            (DXGI_FORMAT_R32_TYPELESS, 0, true, true),
            // a copy asks for no shader
            (DXGI_FORMAT_R32_TYPELESS, HIDDEN, true, false),
            (DXGI_FORMAT_D32_FLOAT, 0, true, false),
            (41, 0, false, false),
            (55, 0, false, false),
        ] {
            let desc = |samples| D3d12ResourceDesc {
                format,
                flags,
                ..depth([400, 200], samples)
            };
            let sees = |samples, right| {
                let own = View::of(&desc(samples), [0, 0, right, 200], 0, false);
                assert!(!matches!(own, Err(Rest::Outside)));
                own.is_ok()
            };
            assert_eq!((sees(1, 400), sees(1, 399)), (all, part), "{format}");
            // several samples are read, whatever part it is
            assert_eq!(sees(4, 400), part, "{format}");
        }
    }

    #[test]
    fn a_picture_s_size_goes_into_one_number() {
        assert_eq!(packed([1443, 812]), 1443 + 812 * 65_536);
    }

    #[test]
    fn a_row_of_the_depth_ends_at_a_step_of_256_bytes() {
        assert_eq!([1, 64, 65, 1443].map(row_bytes), [256, 256, 512, 5_888]);
    }

    #[test]
    fn the_totals_are_read_as_the_shaders_leave_them() {
        let counted = [900, 7, 5_000, 600, 90, 80, 30, 30, 30, 2, 3, 0, 0, 0, 0, 0];
        let own = Totals {
            looked_at: 5_000,
            guessed: 600,
            added: 90,
            sent_back: 2,
            alone: 3,
            words: 900,
            masks: 80,
            commands: 700,
            draws: 0,
            once: 0,
            boxed: 0,
            undone: false,
        };
        assert_eq!(Totals::read(counted, 700), own);
        let with = |place: usize, number| {
            let mut counted = counted;
            counted[place] = number;
            Totals::read(counted, 0)
        };
        // work left out of either look is work undone
        assert!(with(7, 29).undone);
        assert!(with(8, 0).undone);
        // and a frame with no work left nothing undone
        assert!(!Totals::read([0; 16], 0).undone);
    }
}

//! One pass of the texture streamer as it is about to sort what its textures
//! ask for. The asks are read with what the graphics card saw of each
//! texture, and get the ranks a feature gives them.

use std::collections::{HashMap, HashSet};

use engine::process::{read_counts, read_memory, read_pointer};
use game::layout;
use game::pools::textures::{count, field, path, records, word};

use crate::visible_first::places;

/// The most textures the card's sights are read for, far above what the
/// game has room for.
const MOST_SIGHTS: usize = 0x10_0000;

/// The frames since a texture was seen, where it never was.
const NEVER: u16 = u16::MAX;

/// One ask as it lies in the game's list.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    /// The texture's key, the hash of its path.
    texture: u64,
    rank: u16,
    /// Always 1, and sorted by before the rank.
    kind: u8,
    unused: u8,
    tiles: u16,
    level: u8,
    unused_too: u8,
}

/// What the card reported of a texture. The detail is 32 more than the
/// exponent of how much of the texture one pixel spans, or from 64 on the
/// steps down from the finest level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// Not a pixel yet, on the screen or not, since many shaders report
    /// nothing.
    Never,
    /// Recently enough for the game to go by it.
    Now { detail: u32 },
    /// This many frames ago.
    Before { detail: u32, frames: u16 },
}

/// An ask for one more level of a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    /// What tells one texture from another.
    pub texture: u64,
    pub width: u32,
    pub height: u32,
    /// The levels the texture has, and the one asked for, counted from the
    /// coarsest on.
    pub levels: u32,
    pub level: u8,
    /// The finest level loaded, -1 for none.
    pub loaded: i32,
    /// The class the game ranked it in, 0 for the player's own car.
    pub class: u8,
    /// The game's own rank.
    pub rank: u16,
    pub sight: Sight,
    pub known: Known,
}

/// What the feature says of a texture by its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Nothing,
    /// Nobody sees it at its finest where it belongs to the player's own car.
    Hidden,
    /// A drawing on the road.
    Drawing,
    /// It is anything else of a track.
    OfATrack,
}

/// Everything a pass is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass {
    pub asks: Vec<Asked>,
    /// The tiles of 64 KB held by textures that ask for nothing, which the
    /// game would promise to others.
    pub held: u32,
}

/// What the feature said of each texture's path, by the texture's key. That
/// is the hash of the path, so a word once given holds for the session.
pub(super) struct Words {
    ask: fn(&str) -> Known,
    said: HashMap<u64, Known>,
}

impl Words {
    pub(super) fn new(ask: fn(&str) -> Known) -> Words {
        Words {
            ask,
            said: HashMap::new(),
        }
    }

    /// The feature's word on the texture with this key, whose object reads
    /// as `texture`. Of one whose path cannot be read nothing is known.
    fn of(&mut self, key: u64, texture: &[u8]) -> Known {
        if let Some(&said) = self.said.get(&key) {
            return said;
        }
        let Some(path) = path(texture) else {
            return Known::Nothing;
        };
        let said = (self.ask)(&path);
        self.said.insert(key, said);
        said
    }
}

/// Reads the pass the streamer at `streamer` is about to sort, or nothing
/// where any of it does not read as the mod knows it.
pub(super) fn read(streamer: usize, asks: &[Ask], words: &mut Words) -> Option<Pass> {
    let sights = Sights::read(streamer)?;
    let textures: HashMap<u64, Texture> = records(streamer)?
        .iter()
        .map(|record| Texture::read(record, &sights, words))
        .collect::<Option<_>>()?;
    let asked: HashSet<u64> = asks.iter().map(|ask| ask.texture).collect();
    let held = textures
        .iter()
        .filter(|(key, _)| !asked.contains(key))
        .fold(0_u32, |held, (_, texture)| {
            held.saturating_add(texture.tiles)
        });
    let asks = asks
        .iter()
        .map(|ask| {
            let texture = textures.get(&ask.texture)?;
            Some(Asked {
                level: ask.level,
                rank: ask.rank,
                ..texture.asked
            })
        })
        .collect::<Option<_>>()?;
    Some(Pass { asks, held })
}

/// Gives each ask its rank, where there is one for each.
pub(super) fn set_ranks(asks: &mut [Ask], ranks: &[u16]) {
    if asks.len() == ranks.len() {
        for (ask, &rank) in asks.iter_mut().zip(ranks) {
            ask.rank = rank;
        }
    }
}

/// A texture the streamer looks after.
struct Texture {
    /// What every ask of it has in common.
    asked: Asked,
    /// The tiles it holds and the ones its load under way still waits for.
    tiles: u32,
}

impl Texture {
    /// The texture of one of the streamer's records, by its key.
    fn read(record: &[u8], sights: &Sights, words: &mut Words) -> Option<(u64, Texture)> {
        let mut bytes = [0; layout::TEXTURE_BYTES];
        if !read_memory(word(record, layout::RECORD_TEXTURE)?, &mut bytes) {
            return None;
        }
        let levels = word(&bytes, layout::TEXTURE_LEVELS + 8)?
            .checked_sub(word(&bytes, layout::TEXTURE_LEVELS)?)?
            .checked_div(layout::LEVEL_BYTES)?;
        let key = u64::from_le_bytes(field(record, layout::RECORD_KEY)?);
        let texture = Texture {
            asked: Asked {
                texture: key,
                width: count(&bytes, layout::TEXTURE_SIZE)?,
                height: count(&bytes, layout::TEXTURE_SIZE + 4)?,
                levels: u32::try_from(levels).ok()?,
                level: 0,
                loaded: count(&bytes, layout::TEXTURE_LEVEL)?.cast_signed(),
                class: *record.get(layout::RECORD_CLASS)?,
                rank: 0,
                sight: sights.of(count(&bytes, layout::TEXTURE_NUMBER)?),
                known: words.of(key, &bytes),
            },
            tiles: count(&bytes, places::TEXTURE_TILES_PENDING)?
                .saturating_add(count(&bytes, layout::TEXTURE_TILES)?),
        };
        Some((key, texture))
    }
}

/// What the card saw of every texture, by the texture's number.
struct Sights {
    /// The number of the first texture.
    first: u32,
    /// The frames after which the game no longer goes by a sight.
    oldest: u32,
    ages: Vec<u8>,
    details: Vec<u8>,
}

impl Sights {
    fn read(streamer: usize) -> Option<Sights> {
        let streaming = read_pointer(streamer)?;
        let [first] = read_counts(streaming.checked_add(layout::STREAMING_ENTRIES)?)?;
        let at = read_pointer(streamer.checked_add(layout::STREAMER_FEEDBACK)?)?;
        let [oldest] = read_counts(at.checked_add(layout::FEEDBACK_OLDEST)?)?;
        let [size] = read_counts(at.checked_add(layout::FEEDBACK_SIZE)?)?;
        let size = usize::try_from(size)
            .ok()
            .filter(|&size| size <= MOST_SIGHTS)?;
        let list = |place: usize, each: usize| {
            let mut bytes = vec![0; size.checked_mul(each)?];
            let list = read_pointer(at.checked_add(place)?)?;
            read_memory(list, &mut bytes).then_some(bytes)
        };
        Some(Sights {
            first,
            oldest,
            ages: list(layout::FEEDBACK_AGES, 2)?,
            details: list(layout::FEEDBACK_DETAILS, 4)?,
        })
    }

    /// What was seen of the texture with this number of the whole list.
    fn of(&self, number: u32) -> Sight {
        let seen = || {
            let place = usize::try_from(number.checked_sub(self.first)?).ok()?;
            let frames = u16::from_le_bytes(field(&self.ages, place.checked_mul(2)?)?);
            let detail = count(&self.details, place.checked_mul(4)?)?;
            (frames != NEVER && detail != u32::MAX).then_some((frames, detail))
        };
        match seen() {
            None => Sight::Never,
            Some((frames, detail)) if u32::from(frames) < self.oldest => Sight::Now { detail },
            Some((frames, detail)) => Sight::Before { detail, frames },
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::RefCell;

    use super::*;

    pub(in crate::visible_first::hook) fn put<const N: usize>(
        buffer: &mut [u8],
        at: usize,
        bytes: [u8; N],
    ) {
        buffer[at..at + N].copy_from_slice(&bytes);
    }

    fn address(buffer: &[u8]) -> [u8; 8] {
        buffer.as_ptr().addr().to_le_bytes()
    }

    fn bytes_of(counts: &[u32]) -> Vec<u8> {
        counts
            .iter()
            .flat_map(|count| count.to_le_bytes())
            .collect()
    }

    pub(in crate::visible_first::hook) fn ask(texture: u64, rank: u16, level: u8) -> Ask {
        Ask {
            texture,
            rank,
            kind: 1,
            unused: 0,
            tiles: 32,
            level,
            unused_too: 0,
        }
    }

    /// Where the textures' numbers start in the list of the game.
    const FIRST: u32 = 0x9_4000;

    /// The game's memory with these textures in it, the keys from `0xA0` on.
    pub(in crate::visible_first::hook) struct Game {
        pub(in crate::visible_first::hook) streamer: Vec<u8>,
        feedback: Vec<u8>,
        /// The textures first, by their numbers, and all else behind them.
        kept: Vec<Vec<u8>>,
    }

    /// A texture's sides, levels, tiles waited for, tiles held, class and
    /// finest level loaded.
    pub(in crate::visible_first::hook) type Made = ([u32; 2], usize, [u32; 2], u8, i32);

    impl Game {
        pub(in crate::visible_first::hook) fn new(
            textures: &[Made],
            ages: &[u16],
            details: &[u32],
        ) -> Game {
            let mut head = vec![0_u8; layout::RECORD_BYTES];
            head[layout::RECORD_IS_HEAD] = 1;
            let mut kept = Vec::new();
            let mut records: Vec<Vec<u8>> = Vec::new();
            for (number, (size, levels, tiles, class, loaded)) in (0..).zip(textures) {
                let mut texture = vec![0; layout::TEXTURE_BYTES];
                put(&mut texture, layout::TEXTURE_LEVEL, loaded.to_le_bytes());
                put(&mut texture, layout::TEXTURE_SIZE, size[0].to_le_bytes());
                put(
                    &mut texture,
                    layout::TEXTURE_SIZE + 4,
                    size[1].to_le_bytes(),
                );
                let place: u32 = FIRST + number;
                put(&mut texture, layout::TEXTURE_NUMBER, place.to_le_bytes());
                let start = 0x5000_usize;
                put(&mut texture, layout::TEXTURE_LEVELS, start.to_le_bytes());
                let end = start + levels * layout::LEVEL_BYTES;
                put(&mut texture, layout::TEXTURE_LEVELS + 8, end.to_le_bytes());
                put(
                    &mut texture,
                    places::TEXTURE_TILES_PENDING,
                    tiles[0].to_le_bytes(),
                );
                put(&mut texture, layout::TEXTURE_TILES, tiles[1].to_le_bytes());

                let mut record = vec![0; layout::RECORD_BYTES];
                let key = 0xA0 + u64::from(number);
                put(&mut record, layout::RECORD_KEY, key.to_le_bytes());
                put(&mut record, layout::RECORD_TEXTURE, address(&texture));
                record[layout::RECORD_CLASS] = *class;
                put(&mut record, 0, address(&head));
                put(&mut record, 16, address(&head));
                // each record hangs under the one before
                if let Some(above) = records.last_mut() {
                    put(above, 16, address(&record));
                }
                records.push(record);
                kept.push(texture);
            }
            if let Some(first) = records.first() {
                put(&mut head, 8, address(first));
            } else {
                let itself = address(&head);
                put(&mut head, 8, itself);
            }

            let ages: Vec<u8> = ages.iter().flat_map(|age| age.to_le_bytes()).collect();
            let details = bytes_of(details);
            let mut feedback = vec![0_u8; layout::FEEDBACK_AGES + 8];
            let size = u32::try_from(details.len() / 4).unwrap();
            put(&mut feedback, layout::FEEDBACK_OLDEST, 60_u32.to_le_bytes());
            put(&mut feedback, layout::FEEDBACK_SIZE, size.to_le_bytes());
            put(&mut feedback, layout::FEEDBACK_DETAILS, address(&details));
            put(&mut feedback, layout::FEEDBACK_AGES, address(&ages));
            let mut streaming = vec![0_u8; layout::STREAMING_ENTRIES + 4];
            put(
                &mut streaming,
                layout::STREAMING_ENTRIES,
                FIRST.to_le_bytes(),
            );
            let mut streamer = vec![0_u8; layout::STREAMER_FEEDBACK + 8];
            put(&mut streamer, 0, address(&streaming));
            put(&mut streamer, layout::STREAMER_RECORDS, address(&head));
            put(&mut streamer, layout::STREAMER_FEEDBACK, address(&feedback));
            kept.extend([head, ages, details, streaming]);
            kept.extend(records);
            Game {
                streamer,
                feedback,
                kept,
            }
        }

        fn read(&self, asks: &[Ask]) -> Option<Pass> {
            read(self.streamer.as_ptr().addr(), asks)
        }

        /// Gives the texture of this number a path, as the game keeps it.
        fn name(&mut self, number: usize, path: &str) {
            let units: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let length = u64::try_from(units.len() / 2).unwrap();
            let texture = &mut self.kept[number];
            put(texture, layout::TEXTURE_PATH, address(&units));
            for at in [16, 24] {
                put(texture, layout::TEXTURE_PATH + at, length.to_le_bytes());
            }
            self.kept.push(units);
        }
    }

    /// A pass read by a feature that hides nothing.
    fn read(streamer: usize, asks: &[Ask]) -> Option<Pass> {
        super::read(streamer, asks, &mut Words::new(|_| Known::Nothing))
    }

    pub(in crate::visible_first::hook) const ROAD: Made = ([4096, 2048], 5, [0, 4], 6, 1);
    const CAR: Made = ([1024, 1024], 3, [16, 21], 0, -1);

    #[test]
    fn each_ask_comes_with_its_texture_and_what_the_card_saw_of_it() {
        let game = Game::new(
            &[ROAD, CAR, ROAD, ROAD],
            &[59, NEVER, 60, 7],
            &[22, u32::MAX, 23, u32::MAX],
        );
        let asks = [
            ask(0xA0, 34_850, 1),
            ask(0xA1, 58_000, 2),
            ask(0xA2, 35_000, 0),
            ask(0xA0, 34_700, 2),
            ask(0xA3, 1, 4),
        ];
        // each road's own rank above tells the three apart
        let road = |level, rank, sight| Asked {
            texture: match rank {
                35_000 => 0xA2,
                1 => 0xA3,
                _ => 0xA0,
            },
            width: 4096,
            height: 2048,
            levels: 5,
            level,
            loaded: 1,
            class: 6,
            rank,
            sight,
            known: Known::Nothing,
        };
        let car = Asked {
            texture: 0xA1,
            width: 1024,
            height: 1024,
            levels: 3,
            level: 2,
            loaded: -1,
            class: 0,
            rank: 58_000,
            sight: Sight::Never,
            known: Known::Nothing,
        };
        let before = Sight::Before {
            detail: 23,
            frames: 60,
        };
        assert_eq!(
            game.read(&asks),
            Some(Pass {
                asks: vec![
                    road(1, 34_850, Sight::Now { detail: 22 }),
                    car,
                    road(0, 35_000, before),
                    road(2, 34_700, Sight::Now { detail: 22 }),
                    // seen with no detail is as good as not seen
                    road(4, 1, Sight::Never),
                ],
                held: 0,
            })
        );
    }

    #[test]
    fn the_feature_hears_each_path_once_and_its_word_stays_with_the_texture() {
        thread_local! {
            static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        }
        let mut game = Game::new(&[CAR, ROAD, CAR], &[NEVER; 3], &[u32::MAX; 3]);
        game.name(0, r"content\characters\2_suits\suit_2.texture");
        game.name(1, r"content\roads\tarmac_ä.texture");
        // the third has a path the game never set
        let mut words = Words::new(|path| {
            HEARD.with_borrow_mut(|heard| heard.push(path.to_owned()));
            if path.contains("characters") {
                Known::Hidden
            } else {
                Known::Drawing
            }
        });
        let asks = [ask(0xA0, 9, 0), ask(0xA1, 9, 0), ask(0xA2, 9, 0)];
        for _ in 0..3 {
            let pass = super::read(game.streamer.as_ptr().addr(), &asks, &mut words).unwrap();
            let known: Vec<Known> = pass.asks.iter().map(|asked| asked.known).collect();
            assert_eq!(known, [Known::Hidden, Known::Drawing, Known::Drawing]);
            let said: Vec<bool> = known.iter().map(|&known| known == Known::Hidden).collect();
            assert_eq!(said, [true, false, false]);
        }
        let mut heard = HEARD.with_borrow_mut(std::mem::take);
        heard.sort_unstable();
        assert_eq!(
            heard,
            [
                "",
                r"content\characters\2_suits\suit_2.texture",
                r"content\roads\tarmac_ä.texture"
            ]
        );
    }

    #[test]
    fn a_path_that_cannot_be_read_hides_nothing_and_is_read_again() {
        let mut game = Game::new(&[CAR], &[NEVER], &[u32::MAX]);
        game.name(0, r"content\characters\2_suits\suit_2.texture");
        let good = game.kept[0].clone();
        put(
            &mut game.kept[0],
            layout::TEXTURE_PATH,
            0x10_u64.to_le_bytes(),
        );
        let mut words = Words::new(|_| Known::Hidden);
        let mut said = |game: &Game| {
            let asks = [ask(0xA0, 9, 0)];
            let pass = super::read(game.streamer.as_ptr().addr(), &asks, &mut words);
            pass.unwrap().asks[0].known == Known::Hidden
        };
        assert!(!said(&game));
        game.kept[0].copy_from_slice(&good);
        assert!(said(&game));
    }

    #[test]
    fn the_room_of_textures_that_ask_for_nothing_is_counted() {
        let ages = [NEVER; 3];
        let game = Game::new(&[ROAD, CAR, ROAD], &ages, &[u32::MAX; 3]);
        for (asks, held) in [
            (vec![ask(0xA0, 9, 0), ask(0xA1, 9, 0), ask(0xA2, 9, 0)], 0),
            // the car holds 21 tiles and waits for 16 more
            (vec![ask(0xA0, 9, 0), ask(0xA0, 8, 1), ask(0xA2, 9, 0)], 37),
            (vec![ask(0xA1, 9, 0)], 8),
            (vec![], 45),
        ] {
            assert_eq!(game.read(&asks).unwrap().held, held);
        }
    }

    #[test]
    fn a_texture_past_the_card_s_list_counts_as_never_seen() {
        let game = Game::new(&[ROAD, ROAD], &[3], &[22]);
        let pass = game.read(&[ask(0xA0, 9, 0), ask(0xA1, 9, 0)]).unwrap();
        let sights: Vec<Sight> = pass.asks.iter().map(|asked| asked.sight).collect();
        assert_eq!(sights, [Sight::Now { detail: 22 }, Sight::Never]);
    }

    #[test]
    fn a_pass_that_does_not_read_as_known_is_left_alone() {
        let mut game = Game::new(&[ROAD], &[3], &[22]);
        // an ask for a texture the streamer does not know
        assert_eq!(game.read(&[ask(0xA0, 9, 0), ask(0xB7, 9, 0)]), None);
        // a list no game has
        let size = u32::MAX.to_le_bytes();
        put(&mut game.feedback, layout::FEEDBACK_SIZE, size);
        assert_eq!(game.read(&[ask(0xA0, 9, 0)]), None);
        assert_eq!(read(0, &[]), None);
    }

    #[test]
    fn the_ranks_go_into_the_game_s_list_and_nothing_else_changes() {
        let before = [ask(0xA0, 34_850, 1), ask(0xA1, 58_000, 2)];
        let mut asks = before;
        set_ranks(&mut asks, &[60_000, 7]);
        assert_eq!(asks, [ask(0xA0, 60_000, 1), ask(0xA1, 7, 2)]);
        // a count that differs is no answer to this pass
        for ranks in [&[][..], &[1], &[1, 2, 3]] {
            let mut asks = before;
            set_ranks(&mut asks, ranks);
            assert_eq!(asks, before);
        }
    }

    #[test]
    fn an_ask_lies_as_the_game_s_does() {
        let mut bytes = [0_u8; 16];
        put(&mut bytes, 0, 0xA0_u64.to_le_bytes());
        put(&mut bytes, 8, 34_850_u16.to_le_bytes());
        bytes[10] = 1;
        put(&mut bytes, 12, 32_u16.to_le_bytes());
        bytes[14] = 3;
        // SAFETY: an ask is 16 bytes without padding, and any bytes make one.
        let read = unsafe { std::mem::transmute::<[u8; 16], Ask>(bytes) };
        assert_eq!(read, ask(0xA0, 34_850, 3));
    }
}

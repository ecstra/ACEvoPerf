//! What the texture streamer's last pass was asked for, ask by ask in the
//! order of their rank, and how each texture it looks after stands. The list
//! of a pass stays in memory until the next one starts, the asks it granted
//! first and the ones it turned down right behind them.

use acevo_sys::game::layout;

use super::Pools;
use crate::process::{read_counts, read_memory, read_pointer};

/// The most asks and textures read, far above what the game has.
const MOST: usize = 0x1_0000;

/// The longest path read, in UTF-16 units.
const LONGEST_PATH: usize = 600;

/// One ask for a texture up to a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The texture's key, the hash of its path.
    pub texture: u64,
    pub rank: u16,
    /// The tiles of 64 KB this level adds.
    pub tiles: u16,
    pub level: u8,
}

/// A pass's asks, the first `granted` of them granted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asks {
    pub asks: Vec<Ask>,
    pub granted: usize,
}

/// What the graphics card saw of a texture lately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The detail it wants, 32 more than the exponent of how much of the
    /// texture one pixel spans.
    pub detail: u32,
    /// The pixels that showed it, of one in 256.
    pub pixels: u32,
}

/// A texture the streamer looks after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamedTexture {
    pub texture: u64,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    /// The finest level loaded, counted from the coarsest, -1 for none.
    pub loaded: i32,
    /// The class its best ask was ranked in.
    pub class: u8,
    /// None where no pixel showed it in the last frames.
    pub seen: Option<Seen>,
}

impl Pools {
    /// The asks of the streamer's last pass, read between two passes.
    pub fn texture_asks(&self) -> Option<Asks> {
        const BYTES: usize = 16;
        let streamer = self.streamer()?;
        let list = read_pointer(streamer.checked_add(layout::STREAMER_ASKS)?)?;
        let [_, _, _, asked, granted, _] =
            read_counts(streamer.checked_add(layout::STREAMER_BUDGET)?)?;
        let asked = usize::try_from(asked).ok().filter(|&asked| asked <= MOST)?;
        let mut bytes = vec![0; asked.checked_mul(BYTES)?];
        if list == 0 || !read_memory(list, &mut bytes) {
            return None;
        }
        let asks = bytes
            .as_chunks::<BYTES>()
            .0
            .iter()
            .map(|ask| {
                Some(Ask {
                    texture: u64::from_le_bytes(field(ask, 0)?),
                    rank: u16::from_le_bytes(field(ask, 8)?),
                    tiles: u16::from_le_bytes(field(ask, 12)?),
                    level: *ask.get(14)?,
                })
            })
            .collect::<Option<Vec<Ask>>>()?;
        let granted = usize::try_from(granted).ok()?;
        Some(Asks { asks, granted })
    }

    /// Every texture the streamer looks after. One the game takes away while
    /// it is read is left out.
    pub fn streamed_textures(&self) -> Option<Vec<StreamedTexture>> {
        let streamer = self.streamer()?;
        let feedback = Feedback::read(streamer, read_pointer(streamer)?);
        let records = records(streamer)?;
        Some(
            records
                .iter()
                .filter_map(|record| texture(record, feedback.as_ref()))
                .collect(),
        )
    }
}

/// The records of all textures the streamer at `streamer` looks after.
pub(crate) fn records(streamer: usize) -> Option<Vec<[u8; layout::RECORD_BYTES]>> {
    let head = read_pointer(streamer.checked_add(layout::STREAMER_RECORDS)?)?;
    let first = read_pointer(head.checked_add(8)?)?;
    let mut records = Vec::new();
    let mut left = vec![first];
    // a tree that leads back into itself ends here too
    for _ in 0..MOST {
        let Some(at) = left.pop() else {
            break;
        };
        let mut record = [0; layout::RECORD_BYTES];
        if at == head || !read_memory(at, &mut record) {
            continue;
        }
        if record.get(layout::RECORD_IS_HEAD) != Some(&0) {
            continue;
        }
        left.extend([word(&record, 0), word(&record, 16)].into_iter().flatten());
        records.push(record);
    }
    Some(records)
}

/// The texture of one of the streamer's records.
fn texture(record: &[u8], feedback: Option<&Feedback>) -> Option<StreamedTexture> {
    let mut bytes = [0; layout::TEXTURE_BYTES];
    if !read_memory(word(record, layout::RECORD_TEXTURE)?, &mut bytes) {
        return None;
    }
    let levels = word(&bytes, layout::TEXTURE_LEVELS + 8)?
        .checked_sub(word(&bytes, layout::TEXTURE_LEVELS)?)?
        .checked_div(layout::LEVEL_BYTES)?;
    Some(StreamedTexture {
        texture: u64::from_le_bytes(field(record, layout::RECORD_KEY)?),
        path: path(&bytes)?,
        width: count(&bytes, layout::TEXTURE_SIZE)?,
        height: count(&bytes, layout::TEXTURE_SIZE + 4)?,
        levels: u32::try_from(levels).ok()?,
        loaded: count(&bytes, layout::TEXTURE_LEVEL)?.cast_signed(),
        class: *record.get(layout::RECORD_CLASS)?,
        seen: feedback.and_then(|feedback| feedback.of(count(&bytes, layout::TEXTURE_NUMBER)?)),
    })
}

/// The path of a texture whose object reads as this, in the game's package.
pub(crate) fn path(texture: &[u8]) -> Option<String> {
    path_at(texture, layout::TEXTURE_PATH)
}

/// The path `at` bytes into one of the game's objects, a `std::wstring`,
/// which holds a short one itself.
pub(super) fn path_at(object: &[u8], at: usize) -> Option<String> {
    /// The units a `std::wstring` holds without memory of its own.
    const OWN_ROOM: usize = 7;
    let length = word(object, at + 16)?;
    if length > LONGEST_PATH {
        return None;
    }
    let mut bytes = vec![0; length * 2];
    if word(object, at + 24)? > OWN_ROOM {
        if !read_memory(word(object, at)?, &mut bytes) {
            return None;
        }
    } else {
        bytes.copy_from_slice(object.get(at..at + length * 2)?);
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// What the card saw of each texture, by the texture's number.
struct Feedback {
    /// The number of the first texture.
    first: u32,
    oldest: u32,
    size: u32,
    details: usize,
    pixels: usize,
    ages: usize,
}

impl Feedback {
    fn read(streamer: usize, streaming: usize) -> Option<Feedback> {
        let [first] = read_counts(streaming.checked_add(layout::STREAMING_ENTRIES)?)?;
        let at = read_pointer(streamer.checked_add(layout::STREAMER_FEEDBACK)?)?;
        let counted = |place: usize| {
            let [count] = read_counts(at.checked_add(place)?)?;
            Some(count)
        };
        let list = |place: usize| read_pointer(at.checked_add(place)?);
        Some(Feedback {
            first,
            oldest: counted(layout::FEEDBACK_OLDEST)?,
            size: counted(layout::FEEDBACK_SIZE)?,
            details: list(layout::FEEDBACK_DETAILS)?,
            pixels: list(layout::FEEDBACK_PIXELS)?,
            ages: list(layout::FEEDBACK_AGES)?,
        })
    }

    /// What was seen of the texture with this number of the whole list,
    /// where that is recent enough for the game to go by it.
    fn of(&self, number: u32) -> Option<Seen> {
        let index = number.checked_sub(self.first)?;
        let place = usize::try_from(index).ok()?;
        let mut age = [0; 2];
        if index >= self.size || !read_memory(self.ages.checked_add(place * 2)?, &mut age) {
            return None;
        }
        if u32::from(u16::from_le_bytes(age)) >= self.oldest {
            return None;
        }
        let [detail] = read_counts(self.details.checked_add(place * 4)?)?;
        let [pixels] = read_counts(self.pixels.checked_add(place * 4)?)?;
        (detail != u32::MAX).then_some(Seen { detail, pixels })
    }
}

/// The `N` bytes of `bytes` from `at`.
pub(crate) fn field<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk().copied()
}

pub(crate) fn word(bytes: &[u8], at: usize) -> Option<usize> {
    field(bytes, at).map(usize::from_le_bytes)
}

pub(crate) fn count(bytes: &[u8], at: usize) -> Option<u32> {
    field(bytes, at).map(u32::from_le_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put<const N: usize>(buffer: &mut [u8], at: usize, bytes: [u8; N]) {
        buffer[at..at + N].copy_from_slice(&bytes);
    }

    fn address(buffer: &[u8]) -> [u8; 8] {
        buffer.as_ptr().addr().to_le_bytes()
    }

    /// The streamer with nothing in it, before the mesh block the pools are
    /// read from.
    fn streamer() -> Vec<u8> {
        vec![0; layout::MESH_BLOCK_AFTER_STREAMER]
    }

    fn pools(streamer: &[u8]) -> Pools {
        Pools {
            renderer: 0,
            mesh_block: streamer.as_ptr().addr() + layout::MESH_BLOCK_AFTER_STREAMER,
        }
    }

    fn ask(texture: u64, rank: u16, tiles: u16, level: u8) -> [u8; 16] {
        let mut ask = [0; 16];
        put(&mut ask, 0, texture.to_le_bytes());
        put(&mut ask, 8, rank.to_le_bytes());
        put(&mut ask, 12, tiles.to_le_bytes());
        ask[14] = level;
        ask
    }

    #[test]
    fn a_pass_s_asks_come_in_their_order_with_the_ones_turned_down() {
        let list = [
            ask(0xA1, 37_000, 1, 0),
            ask(0xB2, 34_850, 32, 1),
            ask(0xC3, 25_040, 128, 4),
            // behind the asks of this pass lies an older one's
            ask(0xD4, 9, 9, 9),
        ]
        .concat();
        let mut memory = streamer();
        put(&mut memory, layout::STREAMER_ASKS, address(&list));
        let end = list.as_ptr().addr() + 2 * 16;
        put(&mut memory, layout::STREAMER_ASKS + 8, end.to_le_bytes());
        // the pass was asked for three and granted two
        put(
            &mut memory,
            layout::STREAMER_BUDGET + 12,
            3_u32.to_le_bytes(),
        );
        put(
            &mut memory,
            layout::STREAMER_BUDGET + 16,
            2_u32.to_le_bytes(),
        );
        let one = |texture, rank, tiles, level| Ask {
            texture,
            rank,
            tiles,
            level,
        };
        assert_eq!(
            pools(&memory).texture_asks(),
            Some(Asks {
                asks: vec![
                    one(0xA1, 37_000, 1, 0),
                    one(0xB2, 34_850, 32, 1),
                    one(0xC3, 25_040, 128, 4),
                ],
                granted: 2,
            })
        );

        // a count no pass has means the memory is not what it was taken for
        put(
            &mut memory,
            layout::STREAMER_BUDGET + 12,
            u32::MAX.to_le_bytes(),
        );
        assert_eq!(pools(&memory).texture_asks(), None);
        assert_eq!(pools(&streamer()).texture_asks(), None);
    }

    /// A texture as the game lays it out, with a path that lies elsewhere.
    fn texture(path: &[u16], size: [u32; 2], levels: usize, loaded: i32, number: u32) -> Vec<u8> {
        let mut texture = vec![0; layout::TEXTURE_BYTES];
        let path_at = layout::TEXTURE_PATH;
        if path.len() > 7 {
            put(&mut texture, path_at, path.as_ptr().addr().to_le_bytes());
        } else {
            for (index, unit) in path.iter().enumerate() {
                put(&mut texture, path_at + index * 2, unit.to_le_bytes());
            }
        }
        put(&mut texture, path_at + 16, path.len().to_le_bytes());
        put(&mut texture, path_at + 24, path.len().max(7).to_le_bytes());
        put(&mut texture, layout::TEXTURE_SIZE, size[0].to_le_bytes());
        put(
            &mut texture,
            layout::TEXTURE_SIZE + 4,
            size[1].to_le_bytes(),
        );
        put(
            &mut texture,
            layout::TEXTURE_LEVELS,
            0x5000_usize.to_le_bytes(),
        );
        let end = 0x5000 + levels * layout::LEVEL_BYTES;
        put(&mut texture, layout::TEXTURE_LEVELS + 8, end.to_le_bytes());
        put(&mut texture, layout::TEXTURE_LEVEL, loaded.to_le_bytes());
        put(&mut texture, layout::TEXTURE_NUMBER, number.to_le_bytes());
        texture
    }

    #[test]
    fn every_texture_is_read_with_what_the_card_saw_of_it() {
        /// Where the textures' numbers start in the list of the game.
        const FIRST: u32 = 0x9_4000;
        let long: Vec<u16> = "content\\old_tarmac.texture".encode_utf16().collect();
        let short: Vec<u16> = "road".encode_utf16().collect();
        let textures = [
            texture(&long, [4096, 2048], 5, 0, FIRST + 1),
            texture(&short, [256, 256], 1, -1, FIRST + 2),
            texture(&short, [512, 512], 2, 1, FIRST + 3),
        ];
        // the game's tree, whose head stands for every missing branch
        let mut head = vec![0_u8; layout::RECORD_BYTES];
        head[layout::RECORD_IS_HEAD] = 1;
        let mut records: Vec<Vec<u8>> = (0..3_u8)
            .zip(&textures)
            .map(|(index, texture)| {
                let mut record = vec![0; layout::RECORD_BYTES];
                put(&mut record, 0, address(&head));
                put(&mut record, 16, address(&head));
                let key = 0xA0 + u64::from(index);
                put(&mut record, layout::RECORD_KEY, key.to_le_bytes());
                put(&mut record, layout::RECORD_TEXTURE, address(texture));
                record[layout::RECORD_CLASS] = 3 + index;
                record
            })
            .collect();
        let sides = [address(&records[1]), address(&records[2])];
        put(&mut records[0], 0, sides[0]);
        put(&mut records[0], 16, sides[1]);
        put(&mut head, 8, address(&records[0]));

        // the first was seen now, the second too long ago, the third never
        let ages: Vec<u8> = [0_u16, 2, 60, u16::MAX]
            .iter()
            .flat_map(|age| age.to_le_bytes())
            .collect();
        let details: Vec<u8> = [0_u32, 22, 23, u32::MAX]
            .iter()
            .flat_map(|detail| detail.to_le_bytes())
            .collect();
        let pixels: Vec<u8> = [0_u32, 310, 5, 0]
            .iter()
            .flat_map(|count| count.to_le_bytes())
            .collect();
        let mut feedback = vec![0_u8; layout::FEEDBACK_AGES + 8];
        put(&mut feedback, layout::FEEDBACK_OLDEST, 60_u32.to_le_bytes());
        put(&mut feedback, layout::FEEDBACK_SIZE, 4_u32.to_le_bytes());
        put(&mut feedback, layout::FEEDBACK_DETAILS, address(&details));
        put(&mut feedback, layout::FEEDBACK_PIXELS, address(&pixels));
        put(&mut feedback, layout::FEEDBACK_AGES, address(&ages));
        let mut streaming = vec![0_u8; layout::STREAMING_ENTRIES + 4];
        put(
            &mut streaming,
            layout::STREAMING_ENTRIES,
            FIRST.to_le_bytes(),
        );

        let mut memory = streamer();
        put(&mut memory, 0, address(&streaming));
        put(&mut memory, layout::STREAMER_RECORDS, address(&head));
        put(&mut memory, layout::STREAMER_FEEDBACK, address(&feedback));
        let mut read = pools(&memory).streamed_textures().unwrap();
        read.sort_by_key(|texture| texture.texture);
        let one =
            |texture, path: &str, side: [u32; 2], levels, loaded, class, seen| StreamedTexture {
                texture,
                path: path.to_owned(),
                width: side[0],
                height: side[1],
                levels,
                loaded,
                class,
                seen,
            };
        let seen = Seen {
            detail: 22,
            pixels: 310,
        };
        assert_eq!(
            read,
            [
                one(
                    0xA0,
                    "content\\old_tarmac.texture",
                    [4096, 2048],
                    5,
                    0,
                    3,
                    Some(seen)
                ),
                one(0xA1, "road", [256, 256], 1, -1, 4, None),
                one(0xA2, "road", [512, 512], 2, 1, 5, None),
            ]
        );
    }

    #[test]
    fn a_path_longer_than_any_of_the_game_s_is_not_read() {
        let units = vec![u16::from(b'a'); LONGEST_PATH + 1];
        let read = |length| path(&texture(&units[..length], [1, 1], 1, 0, 0));
        assert_eq!(read(LONGEST_PATH), Some("a".repeat(LONGEST_PATH)));
        assert_eq!(read(LONGEST_PATH + 1), None);
    }

    #[test]
    fn what_the_card_saw_lies_at_the_texture_s_own_number() {
        let ages = [u16::MAX, u16::MAX, u16::MAX, u16::MAX, u16::MAX, 5];
        let ages: Vec<u8> = ages.iter().flat_map(|age| age.to_le_bytes()).collect();
        let counts: Vec<u8> = (20_u32..26).flat_map(u32::to_le_bytes).collect();
        let feedback = Feedback {
            first: 100,
            oldest: 60,
            size: 6,
            details: counts.as_ptr().addr(),
            pixels: counts.as_ptr().addr(),
            ages: ages.as_ptr().addr(),
        };
        let seen = Seen {
            detail: 25,
            pixels: 25,
        };
        let all: Vec<Option<Seen>> = (99..107).map(|number| feedback.of(number)).collect();
        let none = None;
        assert_eq!(all, [none, none, none, none, none, none, Some(seen), none]);
    }

    #[test]
    fn a_streamer_that_cannot_be_read_gives_no_textures() {
        assert_eq!(pools(&streamer()).streamed_textures(), None);
        let nowhere = Pools {
            renderer: 0,
            mesh_block: 0,
        };
        assert_eq!(nowhere.streamed_textures(), None);
        assert_eq!(nowhere.texture_asks(), None);
    }

    #[test]
    fn a_tree_that_leads_back_into_itself_ends() {
        let mut record = vec![0_u8; layout::RECORD_BYTES];
        let itself = address(&record);
        put(&mut record, 0, itself);
        put(&mut record, 8, itself);
        put(&mut record, 16, itself);
        let mut memory = streamer();
        put(&mut memory, layout::STREAMER_RECORDS, itself);
        assert_eq!(pools(&memory).streamed_textures(), Some(Vec::new()));
    }
}

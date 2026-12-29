//! What the game and the menu's engine hold of the menu's pictures, read from
//! the game's interface object.

use std::collections::BTreeSet;

use engine::process::{read_counts, read_memory, read_pointer, read_words};
use game::layout;
use game::pools::textures::{count, path};

use super::places;

/// The pictures of the menu, the HUD and the car's displays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuPictures {
    /// Asked for by a page and still loading.
    pub waiting: u64,
    /// Handed to the engine, which has not said they are gone.
    pub handed: u64,
    /// The tiles of 64 KB the textures of the handed ones hold.
    pub handed_tiles: u64,
    /// The textures of the handed ones that are thumbnails, as those of the
    /// car selection are.
    pub thumbnails: u64,
    /// None where the engine does not read as the one the mod knows.
    pub engine: Option<EnginePictures>,
}

/// What the engine's own store of pictures says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnginePictures {
    /// The pictures it knows by their number and by their address.
    pub numbered: u64,
    pub named: u64,
    /// The ones no page uses any more, and their bytes.
    pub unused: u64,
    pub unused_bytes: u32,
}

/// The most places of a list followed, far above what a menu shows.
const MOST: usize = 0x1000;

/// The pictures that hang on the interface object at `interface`. The game
/// goes on while they are read, so a row can mix two moments.
pub(super) fn pictures(interface: usize) -> Option<MenuPictures> {
    let handler = read_pointer(interface.checked_add(places::MENU_HANDLER)?)?;
    let length = |list: usize| {
        let [length] = read_words(handler.checked_add(list)?.checked_add(8)?)?;
        Some(length)
    };
    let [first, second] = places::HANDLER_WAITING;
    let handed = length(places::HANDLER_HANDED)?;
    let head = read_pointer(handler.checked_add(places::HANDLER_HANDED)?)?;
    let textures = textures(head, handed);
    Some(MenuPictures {
        waiting: length(first)?.saturating_add(length(second)?),
        handed,
        handed_tiles: textures.iter().map(|texture| texture.tiles).sum(),
        thumbnails: textures
            .iter()
            .map(|texture| u64::from(texture.thumbnail))
            .sum(),
        engine: engine(interface),
    })
}

struct Texture {
    tiles: u64,
    thumbnail: bool,
}

/// The textures of the list with this head and length, each once however
/// often it was handed over.
fn textures(head: usize, length: u64) -> Vec<Texture> {
    let mut found = BTreeSet::new();
    let mut before = head;
    let length = usize::try_from(length).map_or(MOST, |length| length.min(MOST));
    for _ in 0..length {
        let Some(at) = read_pointer(before).filter(|&at| at != head) else {
            break;
        };
        let texture = at.checked_add(places::HANDED_TEXTURE);
        found.extend(texture.and_then(read_pointer));
        before = at;
    }
    found.into_iter().filter_map(texture).collect()
}

fn texture(at: usize) -> Option<Texture> {
    let mut bytes = [0; layout::TEXTURE_BYTES];
    if !read_memory(at, &mut bytes) {
        return None;
    }
    Some(Texture {
        tiles: u64::from(count(&bytes, layout::TEXTURE_TILES)?),
        thumbnail: path(&bytes)?.contains(r"\thumbnails\"),
    })
}

/// The engine's store of pictures. Its places hold for one build of the
/// engine, which its limits for unused pictures tell.
fn engine(interface: usize) -> Option<EnginePictures> {
    let engine = read_pointer(interface.checked_add(places::MENU_ENGINE)?)?;
    let store = engine.checked_add(places::ENGINE_PICTURES)?;
    let limits = read_counts(store.checked_add(places::PICTURES_LIMITS)?)?;
    if limits != places::UNUSED_LIMITS {
        return None;
    }
    let number = |at: usize| {
        let [number] = read_words(store.checked_add(at)?)?;
        Some(number)
    };
    let [unused_bytes] = read_counts(store.checked_add(places::PICTURES_UNUSED_BYTES)?)?;
    Some(EnginePictures {
        numbered: number(places::PICTURES_NUMBERED)?,
        named: number(places::PICTURES_NAMED)?,
        unused: number(places::PICTURES_UNUSED)?,
        unused_bytes,
    })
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

    /// A texture of the game's with this path and as many tiles.
    struct Texture {
        object: Vec<u8>,
        _path: Vec<u8>,
    }

    fn texture(path: &str, tiles: u32) -> Texture {
        let units: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let length = path.encode_utf16().count() as u64;
        let mut object = vec![0; layout::TEXTURE_BYTES];
        put(&mut object, layout::TEXTURE_PATH, address(&units));
        put(&mut object, layout::TEXTURE_PATH + 16, length.to_le_bytes());
        put(&mut object, layout::TEXTURE_PATH + 24, length.to_le_bytes());
        put(&mut object, layout::TEXTURE_TILES, tiles.to_le_bytes());
        Texture {
            object,
            _path: units,
        }
    }

    /// An interface object with its handler and its engine, laid out as the
    /// game's.
    struct Laid {
        interface: Vec<u8>,
        handler: Vec<u8>,
        engine: Vec<u8>,
        _places: Vec<Vec<u8>>,
    }

    impl Laid {
        fn new(handed: &[&Texture]) -> Laid {
            // the list's head and one place for each picture, in a ring
            let mut places = vec![vec![0; 0x28]; handed.len() + 1];
            let starts: Vec<[u8; 8]> = places.iter().map(|place| address(place)).collect();
            for (index, place) in places.iter_mut().enumerate() {
                put(place, 0, starts[(index + 1) % starts.len()]);
                if let Some(texture) = index.checked_sub(1).map(|index| handed[index]) {
                    put(place, places::HANDED_TEXTURE, address(&texture.object));
                }
            }
            let mut handler = vec![0; 0x188];
            put(&mut handler, places::HANDLER_HANDED, starts[0]);
            let length = handed.len() as u64;
            put(
                &mut handler,
                places::HANDLER_HANDED + 8,
                length.to_le_bytes(),
            );
            let mut engine = vec![0; places::ENGINE_PICTURES + 0x108];
            for (index, limit) in places::UNUSED_LIMITS.into_iter().enumerate() {
                let at = places::ENGINE_PICTURES + places::PICTURES_LIMITS + 4 * index;
                put(&mut engine, at, limit.to_le_bytes());
            }
            let mut interface = vec![0; 0x100];
            put(&mut interface, places::MENU_HANDLER, address(&handler));
            put(&mut interface, places::MENU_ENGINE, address(&engine));
            Laid {
                interface,
                handler,
                engine,
                _places: places,
            }
        }

        fn read(&self) -> Option<MenuPictures> {
            pictures(self.interface.as_ptr().addr())
        }
    }

    const CAR: &str = r"content\cars\ks_ferrari_296_gt3\generated\thumbnails\side.texturemips";
    const TILE: &str = r"uiresources\images\buttontiles\generic\a4.texture";

    #[test]
    fn the_handed_pictures_are_counted_with_their_tiles_and_the_thumbnails_apart() {
        let (car, tile) = (texture(CAR, 16), texture(TILE, 44));
        let read = Laid::new(&[&tile, &car]).read().unwrap();
        assert_eq!(
            (read.handed, read.handed_tiles, read.thumbnails),
            (2, 60, 1)
        );
    }

    #[test]
    fn a_texture_handed_over_twice_holds_its_tiles_once() {
        let (car, tile) = (texture(CAR, 16), texture(TILE, 44));
        let read = Laid::new(&[&tile, &car, &tile, &car]).read().unwrap();
        assert_eq!(
            (read.handed, read.handed_tiles, read.thumbnails),
            (4, 60, 1)
        );
    }

    #[test]
    fn both_lists_of_loading_pictures_count_as_waiting() {
        let mut laid = Laid::new(&[]);
        for (list, waiting) in places::HANDLER_WAITING.into_iter().zip([278_u64, 3]) {
            put(&mut laid.handler, list + 8, waiting.to_le_bytes());
        }
        let read = laid.read().unwrap();
        assert_eq!((read.waiting, read.handed, read.handed_tiles), (281, 0, 0));
    }

    #[test]
    fn the_engine_s_store_is_read_where_its_limits_are_the_known_ones() {
        let mut laid = Laid::new(&[]);
        let store = places::ENGINE_PICTURES;
        for (at, value) in [
            (places::PICTURES_NUMBERED, 46_u64),
            (places::PICTURES_NAMED, 29),
            (places::PICTURES_UNUSED, 7),
        ] {
            put(&mut laid.engine, store + at, value.to_le_bytes());
        }
        let bytes = 0x70_0000_u32.to_le_bytes();
        put(
            &mut laid.engine,
            store + places::PICTURES_UNUSED_BYTES,
            bytes,
        );
        assert_eq!(
            laid.read().unwrap().engine,
            Some(EnginePictures {
                numbered: 46,
                named: 29,
                unused: 7,
                unused_bytes: 0x70_0000,
            })
        );
        put(&mut laid.engine, store + places::PICTURES_LIMITS, [1]);
        let read = laid.read().unwrap();
        assert_eq!((read.handed, read.engine), (0, None));
    }

    #[test]
    fn an_interface_that_cannot_be_read_gives_nothing() {
        assert_eq!(pictures(0), None);
        assert_eq!(pictures(0x1000), None);
        let mut laid = Laid::new(&[]);
        put(&mut laid.interface, places::MENU_HANDLER, [0; 8]);
        assert_eq!(laid.read(), None);
    }

    #[test]
    fn a_list_that_never_comes_back_to_its_head_ends_anyway() {
        let tile = texture(TILE, 44);
        let mut laid = Laid::new(&[&tile]);
        let mut lost = vec![0; 0x28];
        let itself = address(&lost);
        put(&mut lost, 0, itself);
        put(&mut lost, places::HANDED_TEXTURE, address(&tile.object));
        let mut head = vec![0; 0x28];
        put(&mut head, 0, itself);
        put(&mut laid.handler, places::HANDLER_HANDED, address(&head));
        let read = laid.read().unwrap();
        assert_eq!((read.handed, read.handed_tiles), (1, 44));
    }
}

//! Every texture of the game's streamer as rows, once a second, to see how
//! sharp each is, what the graphics card saw of it, and which of the asks
//! for more went without. A texture is a small number in the rows, and one
//! file says once which number is which texture.

use std::collections::HashMap;

use acevo_core::log::WallClock;
use acevo_hook::pools::{Asks, StreamedTexture};

/// The files' names and first lines.
pub const NAMES: (&str, &str) = (
    "acevo_texture_names.csv",
    "texture,width,height,levels,path\n",
);
pub const TEXTURES: (&str, &str) = (
    "acevo_textures.csv",
    "time,texture,loaded,class,detail,pixels\n",
);
pub const ASKS: (&str, &str) = (
    "acevo_texture_asks.csv",
    "time,order,texture,rank,level,tiles,granted\n",
);

/// The rows one reading adds to each file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub names: String,
    pub textures: String,
    pub asks: String,
}

/// The numbers given to the textures so far.
#[derive(Debug, Default)]
pub struct TextureRecord {
    numbers: HashMap<u64, usize>,
}

impl TextureRecord {
    /// The rows of one reading. An ask for a texture that was not read is
    /// left out.
    pub fn rows(&mut self, at: WallClock, textures: &[StreamedTexture], asks: &Asks) -> Rows {
        let time = format!(
            "{:02}:{:02}:{:02}.{:03}",
            at.hour, at.minute, at.second, at.millis
        );
        let mut rows = Rows::default();
        for texture in textures {
            let new = self.numbers.len();
            let number = *self.numbers.entry(texture.texture).or_insert(new);
            if number == new {
                rows.names.extend([format!(
                    "{number},{},{},{},\"{}\"\n",
                    texture.width,
                    texture.height,
                    texture.levels,
                    texture.path.replace('"', "\"\"")
                )]);
            }
            let seen = texture.seen.map_or_else(
                || ",".to_owned(),
                |seen| format!("{},{}", seen.detail, seen.pixels),
            );
            rows.textures.extend([format!(
                "{time},{number},{},{},{seen}\n",
                texture.loaded, texture.class
            )]);
        }
        for (order, ask) in asks.asks.iter().enumerate() {
            if let Some(number) = self.numbers.get(&ask.texture) {
                rows.asks.extend([format!(
                    "{time},{order},{number},{},{},{},{}\n",
                    ask.rank,
                    ask.level,
                    ask.tiles,
                    u8::from(order < asks.granted)
                )]);
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use acevo_hook::pools::{Ask, Seen};

    use super::*;

    const AT: WallClock = WallClock {
        hour: 14,
        minute: 1,
        second: 17,
        millis: 5,
    };

    fn texture(texture: u64, path: &str, seen: Option<Seen>) -> StreamedTexture {
        StreamedTexture {
            texture,
            path: path.to_owned(),
            width: 4096,
            height: 2048,
            levels: 5,
            loaded: -1,
            class: 3,
            seen,
        }
    }

    fn ask(texture: u64, rank: u16, level: u8) -> Ask {
        Ask {
            texture,
            rank,
            tiles: 32,
            level,
        }
    }

    #[test]
    fn each_texture_is_named_once_and_goes_by_its_number() {
        let mut record = TextureRecord::default();
        let seen = Seen {
            detail: 22,
            pixels: 310,
        };
        let textures = [
            texture(0xAAAA, "road.texture", None),
            texture(0xBBBB, "old, worn \"tarmac\".texture", Some(seen)),
        ];
        let asks = Asks {
            asks: vec![
                ask(0xBBBB, 37_000, 0),
                ask(0xCCCC, 9, 9),
                ask(0xAAAA, 25_000, 4),
            ],
            granted: 1,
        };
        let first = record.rows(AT, &textures, &asks);
        assert_eq!(
            first,
            Rows {
                names: "0,4096,2048,5,\"road.texture\"\n1,4096,2048,5,\"old, worn \"\"tarmac\"\".texture\"\n"
                    .to_owned(),
                textures: "14:01:17.005,0,-1,3,,\n14:01:17.005,1,-1,3,22,310\n".to_owned(),
                asks: "14:01:17.005,0,1,37000,0,32,1\n14:01:17.005,2,0,25000,4,32,0\n".to_owned(),
            }
        );
        for (rows, header) in [(&first.textures, TEXTURES.1), (&first.asks, ASKS.1)] {
            let columns = header.split(',').count();
            assert!(rows.lines().all(|row| row.split(',').count() == columns));
        }

        let next = record.rows(
            AT,
            &[
                texture(0xDDDD, "new", None),
                texture(0xAAAA, "road.texture", None),
            ],
            &asks,
        );
        assert_eq!(next.names, "2,4096,2048,5,\"new\"\n");
        assert_eq!(
            next.textures,
            "14:01:17.005,2,-1,3,,\n14:01:17.005,0,-1,3,,\n"
        );
    }
}

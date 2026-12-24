//! Looks for the ground material that names a texture the game has deleted
//! (BUG-015). The game keeps its own copy of each material's values, with
//! the numbers of its textures among them. Here those are held against the
//! numbers the game gives back, and the writes to the card's material memory
//! against the places the ground's materials have there.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What the eight numbers of a ground material stand for, in their order.
pub const KINDS: [&str; 8] = [
    "colour",
    "normal",
    "roughness",
    "metalness",
    "reflectance",
    "occlusion",
    "detail mask",
    "satellite view",
];

/// One material of the ground as the game holds it in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    /// The numbers of its textures, -1 for none.
    pub textures: [i32; 8],
    /// What its values are on the card, which tells its own writes from
    /// another's.
    pub owner: usize,
    /// Where the values lie in the card's material memory, and their length.
    pub at: u64,
    pub bytes: u64,
}

/// Something that must not happen, or that explains what did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The game gives a number back that a ground material still names.
    StillNamed {
        material: usize,
        kind: &'static str,
        number: u32,
    },
    /// A ground material names another number than a frame ago. `given_back`
    /// is how long ago the new one was last given back, where it ever was.
    Changed {
        material: usize,
        kind: &'static str,
        old: i32,
        new: i32,
        given_back: Option<Duration>,
    },
    /// Something else is written over a ground material's values on the card.
    WrittenOver {
        material: usize,
        at: u64,
        bytes: u64,
    },
}

/// The ground's materials and every number given back.
#[derive(Debug, Default)]
pub struct GroundTextures {
    materials: Vec<Material>,
    given_back: HashMap<u32, Instant>,
    /// Textures deleted while named, until the next frame shows whether the
    /// ground is still drawn with them.
    unconfirmed: Vec<News>,
    confirmed: u64,
    frames: u64,
    still_named: u64,
    changed: u64,
    written_over: u64,
}

impl GroundTextures {
    /// The ground's materials in this frame, and what changed since the last.
    pub fn frame(&mut self, now: Instant, materials: Vec<Material>) -> Vec<News> {
        self.frames = self.frames.saturating_add(1);
        let news: Vec<_> = if self.is_another_ground(&materials) {
            Vec::new()
        } else {
            self.materials
                .iter()
                .zip(&materials)
                .enumerate()
                .flat_map(|(index, (old, new))| self.changes(now, index, old, new))
                .collect()
        };
        self.changed = self.changed.saturating_add(count(news.len()));
        self.materials = materials;
        news
    }

    /// Whether these are the materials of a ground not seen before, as after
    /// a change of the world, whose numbers have nothing to do with the last
    /// one's.
    fn is_another_ground(&self, materials: &[Material]) -> bool {
        self.materials.len() != materials.len()
            || self
                .materials
                .iter()
                .zip(materials)
                .all(|(old, new)| old.owner != new.owner)
    }

    fn changes(&self, now: Instant, material: usize, old: &Material, new: &Material) -> Vec<News> {
        KINDS
            .into_iter()
            .zip(old.textures.into_iter().zip(new.textures))
            .filter(|(_, (old, new))| old != new)
            .map(|(kind, (old, new))| News::Changed {
                material,
                kind,
                old,
                new,
                given_back: u32::try_from(new)
                    .ok()
                    .and_then(|number| self.given_back.get(&number))
                    .map(|&then| now.saturating_duration_since(then)),
            })
            .collect()
    }

    /// The game gives `number` back.
    pub fn given_back(&mut self, now: Instant, number: u32) -> Option<News> {
        self.given_back.insert(number, now);
        let news = self
            .materials
            .iter()
            .enumerate()
            .find_map(|(material, held)| {
                let (kind, _) = KINDS
                    .into_iter()
                    .zip(held.textures)
                    .find(|&(_, texture)| u32::try_from(texture) == Ok(number))?;
                Some(News::StillNamed {
                    material,
                    kind,
                    number,
                })
            })?;
        self.still_named = self.still_named.saturating_add(1);
        self.unconfirmed.push(news);
        Some(news)
    }

    /// The textures deleted since the last call that the ground, as of its
    /// newest frame, is still drawn with. A world that is taken down deletes
    /// its ground's textures too, and there no frame follows.
    pub fn confirm(&mut self) -> Vec<News> {
        let unconfirmed = std::mem::take(&mut self.unconfirmed);
        let confirmed: Vec<_> = unconfirmed
            .into_iter()
            .filter(|&news| self.is_still_so(news))
            .collect();
        self.confirmed = self.confirmed.saturating_add(count(confirmed.len()));
        confirmed
    }

    fn is_still_so(&self, news: News) -> bool {
        match news {
            News::StillNamed {
                material,
                kind,
                number,
            } => self.materials.get(material).is_some_and(|held| {
                KINDS
                    .into_iter()
                    .zip(held.textures)
                    .any(|(name, texture)| name == kind && u32::try_from(texture) == Ok(number))
            }),
            News::Changed { .. } | News::WrittenOver { .. } => false,
        }
    }

    /// How many textures were deleted while the ground was drawn with them.
    pub fn confirmed(&self) -> u64 {
        self.confirmed
    }

    /// The game writes `bytes` at `at` of the card's material memory, for the
    /// values `owner` is.
    pub fn written(&mut self, owner: usize, at: u64, bytes: u64) -> Option<News> {
        let end = at.checked_add(bytes).filter(|&end| end > at)?;
        let material = self.materials.iter().position(|held| {
            let held_end = held.at.checked_add(held.bytes);
            held.owner != owner && at < held_end.unwrap_or(0) && held.at < end
        })?;
        self.written_over = self.written_over.saturating_add(1);
        Some(News::WrittenOver {
            material,
            at,
            bytes,
        })
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        if self.materials.is_empty() {
            return "no ground with materials of its own was drawn".to_owned();
        }
        if self.still_named == 0 && self.changed == 0 && self.written_over == 0 {
            return format!(
                "the ground's materials kept their textures through {} frames, and none of those was deleted",
                self.frames
            );
        }
        format!(
            "of the ground's materials over {} frames, {} textures were deleted while still named, {} numbers changed and {} were written over by something else",
            self.frames, self.still_named, self.changed, self.written_over
        )
    }
}

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A material whose colour, normal and roughness are three numbers in a
    /// row and that has nothing else.
    fn material(first: i32, owner: usize, at: u64) -> Material {
        Material {
            textures: [first, first + 1, first + 2, -1, -1, -1, -1, -1],
            owner,
            at,
            bytes: 320,
        }
    }

    fn ground() -> Vec<Material> {
        vec![material(100, 0xA0, 1024), material(200, 0xB0, 2048)]
    }

    fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn the_first_frame_and_one_like_it_are_no_news() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        assert_eq!(textures.frame(now, ground()), []);
        assert_eq!(textures.frame(now, ground()), []);
        assert_eq!(
            textures.summary(),
            "the ground's materials kept their textures through 2 frames, and none of those was deleted"
        );
    }

    #[test]
    fn a_number_given_back_while_the_ground_names_it_is_news() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        assert_eq!(
            textures.given_back(now, 202),
            Some(News::StillNamed {
                material: 1,
                kind: "roughness",
                number: 202
            })
        );
        assert_eq!(textures.given_back(now, 203), None);
        assert_eq!(
            textures.summary(),
            "of the ground's materials over 1 frames, 1 textures were deleted while still named, 0 numbers changed and 0 were written over by something else"
        );
    }

    #[test]
    fn a_deleted_texture_is_confirmed_by_the_next_frame_that_names_it() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        let named = textures.given_back(now, 202);
        textures.given_back(now, 101);
        // the next frame names the first still and the second no more
        let mut next = ground();
        next[0].textures[1] = 300;
        textures.frame(now, next);
        assert_eq!(textures.confirm(), Vec::from_iter(named));
        assert_eq!(textures.confirmed(), 1);
        // and it is confirmed once
        textures.frame(now, ground());
        assert_eq!(textures.confirm(), []);
        assert_eq!(textures.confirmed(), 1);
    }

    #[test]
    fn a_ground_that_is_taken_down_confirms_nothing() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        assert!(textures.given_back(now, 202).is_some());
        // no frame draws it again, and the next world has a ground of its own
        assert_eq!(textures.confirmed(), 0);
        textures.frame(now, vec![material(500, 0xC0, 4096)]);
        assert_eq!(textures.confirm(), []);
        assert_eq!(textures.confirmed(), 0);
    }

    #[test]
    fn a_number_given_back_twice_is_news_each_time() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        assert!(textures.given_back(now, 100).is_some());
        assert!(textures.given_back(now, 100).is_some());
    }

    #[test]
    fn a_changed_number_says_how_long_ago_the_new_one_was_given_back() {
        let mut textures = GroundTextures::default();
        let start = Instant::now();
        textures.frame(start, ground());
        assert_eq!(textures.given_back(start, 777), None);
        let mut changed = ground();
        changed[0].textures[2] = 777;
        changed[1].textures[0] = 555;
        assert_eq!(
            textures.frame(start + seconds(2), changed.clone()),
            [
                News::Changed {
                    material: 0,
                    kind: "roughness",
                    old: 102,
                    new: 777,
                    given_back: Some(seconds(2)),
                },
                News::Changed {
                    material: 1,
                    kind: "colour",
                    old: 200,
                    new: 555,
                    given_back: None,
                },
            ]
        );
        // and it is news once
        assert_eq!(textures.frame(start + seconds(3), changed), []);
        assert_eq!(
            textures.summary(),
            "of the ground's materials over 3 frames, 0 textures were deleted while still named, 2 numbers changed and 0 were written over by something else"
        );
    }

    #[test]
    fn the_last_time_a_number_was_given_back_counts() {
        let mut textures = GroundTextures::default();
        let start = Instant::now();
        textures.frame(start, ground());
        textures.given_back(start, 777);
        textures.given_back(start + seconds(5), 777);
        let mut changed = ground();
        changed[0].textures[0] = 777;
        let news = textures.frame(start + seconds(6), changed);
        assert!(matches!(
            news[..],
            [News::Changed { given_back: Some(ago), .. }] if ago == seconds(1)
        ));
    }

    #[test]
    fn a_place_with_no_texture_never_matches_a_number() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        assert_eq!(textures.given_back(now, u32::MAX), None);
    }

    #[test]
    fn another_ground_starts_afresh() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        let other = vec![material(500, 0xC0, 4096)];
        assert_eq!(textures.frame(now, other), []);
        assert_eq!(textures.given_back(now, 100), None);
        assert!(textures.given_back(now, 500).is_some());
    }

    #[test]
    fn a_ground_as_large_with_every_material_another_starts_afresh() {
        let mut textures = GroundTextures::default();
        let now = Instant::now();
        textures.frame(now, ground());
        let other = vec![material(500, 0xC0, 1024), material(600, 0xD0, 2048)];
        assert_eq!(textures.frame(now, other.clone()), []);
        // where one stays, the other's new numbers are news
        let mixed = vec![other[0], material(700, 0xE0, 2048)];
        assert_eq!(textures.frame(now, mixed).len(), 3);
    }

    #[test]
    fn only_a_write_of_another_s_over_a_material_is_news() {
        // (owner, at, bytes, the material written over)
        let cases = [
            (0xA0, 1024, 320, None),
            (0xC0, 512, 512, None),
            (0xC0, 512, 513, Some(0)),
            (0xC0, 1343, 64, Some(0)),
            (0xC0, 1344, 64, None),
            (0xA0, 2048, 320, Some(1)),
            (0xC0, 2100, 0, None),
        ];
        for (owner, at, bytes, expected) in cases {
            let mut textures = GroundTextures::default();
            textures.frame(Instant::now(), ground());
            let expected = expected.map(|material| News::WrittenOver {
                material,
                at,
                bytes,
            });
            assert_eq!(
                textures.written(owner, at, bytes),
                expected,
                "{bytes} bytes at {at}"
            );
        }
    }

    #[test]
    fn a_material_with_no_room_on_the_card_is_never_written_over() {
        let mut textures = GroundTextures::default();
        textures.frame(Instant::now(), vec![material(100, 0xA0, u64::MAX)]);
        assert_eq!(textures.written(0xC0, u64::MAX - 10, 64), None);
    }

    #[test]
    fn before_the_first_frame_nothing_is_news() {
        let mut textures = GroundTextures::default();
        assert_eq!(textures.given_back(Instant::now(), 100), None);
        assert_eq!(textures.written(0xC0, 1024, 320), None);
        assert_eq!(
            textures.summary(),
            "no ground with materials of its own was drawn"
        );
    }
}

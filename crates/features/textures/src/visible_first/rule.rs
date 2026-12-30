//! In which order the texture streamer serves what its textures ask for.
//! Each ask falls into one of thirteen places, by what the graphics card
//! said of its texture and by how fine the level is.

use std::time::{Duration, Instant};

use super::hook::{Asked, Known, Pass, Sight};
use super::needs::Needs;

/// The class the game ranks the player's own car in, and the one of all that
/// has the material of particles and is before the camera.
const OWN_CAR: u8 = 0;
const PARTICLES: u8 = 5;

/// The longer side, in texels, of what everything gets before anything gets
/// more, and of the next step.
const LITTLE: u32 = 512;
const MIDDLING: u32 = 1024;

/// The frames a texture that left the screen holds on to its place, ten
/// seconds at 60 a second.
const LATELY: u16 = 600;

const TILES_A_MB: u64 = 16;

/// The places, the first served first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The coarsest level, which the game never gives back anyway.
    Coarsest,
    OwnCarLittle,
    /// What the card shows, up to the detail it needs there.
    OnScreen,
    OwnCarMiddling,
    /// What the card never reports, which may be on the screen or not, and
    /// all of a drawing on the road or a video beside it.
    UnreportedLittle,
    OwnCar,
    /// One level more than the card needs, for what comes nearer.
    Nearer,
    /// What the card showed a moment ago, up to the detail it needed.
    Lately,
    UnreportedMiddling,
    /// What nobody sees of the car at its finest, the driver's suit and the
    /// like.
    OwnCarHidden,
    Unreported,
    /// What it showed longer ago, up to the detail it needed.
    LongAgo,
    /// Finer than the card needs or needed.
    TooFine,
}

/// How many ranks there are for each place.
const SPAN: u16 = u16::MAX / 13;

pub fn place(asked: &Asked) -> Place {
    if asked.level == 0 {
        return Place::Coarsest;
    }
    // the places by how fine the level is, whatever the card said
    let by_texels = |little, middling, rest| match texels(asked) {
        texels if texels <= LITTLE => little,
        texels if texels <= MIDDLING => middling,
        _ => rest,
    };
    if asked.class == OWN_CAR {
        let rest = match asked.known {
            Known::Hidden => Place::OwnCarHidden,
            Known::Nothing | Known::Drawing | Known::OfATrack => Place::OwnCar,
        };
        return by_texels(Place::OwnCarLittle, Place::OwnCarMiddling, rest);
    }
    let level = u32::from(asked.level);
    match asked.sight {
        // a few of them, asked for only where they are before the camera
        Sight::Never if is_to_be_read(asked) => Place::UnreportedLittle,
        Sight::Never => by_texels(
            Place::UnreportedLittle,
            Place::UnreportedMiddling,
            Place::Unreported,
        ),
        Sight::Now { detail } => {
            let needed = needed(asked, detail);
            if level <= needed {
                Place::OnScreen
            } else if level == needed + 1 {
                Place::Nearer
            } else {
                Place::TooFine
            }
        }
        Sight::Before { detail, frames } => {
            if level > needed(asked, detail) {
                Place::TooFine
            } else if frames <= LATELY {
                Place::Lately
            } else {
                Place::LongAgo
            }
        }
    }
}

/// Whether this is something people look right at though the card never
/// reports it, a drawing on the road or what a track shows with the material
/// of particles. That is every screen with a video, every board that changes
/// and every light that blinks, and all of them on any track come to some
/// 12 MB at once. What flies about, smoke and sparks, is of no track.
fn is_to_be_read(asked: &Asked) -> bool {
    match asked.known {
        Known::Drawing => true,
        Known::OfATrack => asked.class == PARTICLES,
        Known::Nothing | Known::Hidden => false,
    }
}

/// How far a level is from the finest, in steps of half the texels.
fn steps_down(asked: &Asked) -> u32 {
    asked
        .levels
        .saturating_sub(1)
        .saturating_sub(asked.level.into())
}

/// The texels of the asked level's longer side.
fn texels(asked: &Asked) -> u32 {
    asked
        .width
        .max(asked.height)
        .checked_shr(steps_down(asked))
        .unwrap_or(0)
}

/// From here on a detail is the steps down from the finest level.
pub(crate) const STEPS: u32 = 64;

/// The steps down from the finest level the card needs for a detail, as the
/// game reads it from that.
pub(crate) fn steps_needed(asked: &Asked, detail: u32) -> u32 {
    detail.checked_sub(STEPS).unwrap_or_else(|| {
        let side = asked.width.max(asked.height).max(1);
        (detail + side.ilog2()).saturating_sub(32)
    })
}

/// The finest level the card needs for a detail.
fn needed(asked: &Asked, detail: u32) -> u32 {
    asked
        .levels
        .saturating_sub(1)
        .saturating_sub(steps_needed(asked, detail))
}

/// The rank that has the game serve the ask in its place.
pub fn rank(asked: &Asked) -> u16 {
    let place = place(asked);
    let within = match place {
        Place::Coarsest => turn_to_load(asked),
        Place::OwnCarLittle
        | Place::OnScreen
        | Place::OwnCarMiddling
        | Place::UnreportedLittle
        | Place::Nearer
        | Place::Lately => coarser_first(asked),
        Place::OwnCar
        | Place::UnreportedMiddling
        | Place::OwnCarHidden
        | Place::Unreported
        | Place::TooFine => share(asked.rank, SPAN),
        Place::LongAgo => latest_first(asked.sight),
    };
    (Place::TooFine as u16 - place as u16) * SPAN + within
}

/// By the next level the texture lacks, below `SPAN`, and `SPAN` where
/// nothing of it is there yet, since no place comes before this one. The
/// game loads the textures in the order of their first asks, each up to all
/// it was granted, until the pool has no more room, so these asks decide who
/// waits.
fn turn_to_load(asked: &Asked) -> u16 {
    let Ok(loaded) = u8::try_from(asked.loaded) else {
        return SPAN;
    };
    let level = loaded.saturating_add(1);
    if u32::from(level) < asked.levels {
        share(rank(&Asked { level, ..*asked }), SPAN)
    } else {
        0
    }
}

/// The game's rank on a scale of `most`, which it never reaches.
fn share(rank: u16, most: u16) -> u16 {
    let share = (u32::from(rank) * u32::from(most)) >> 16;
    u16::try_from(share).unwrap_or(0)
}

/// Below `SPAN`, by the level and among equal levels by the game's rank.
fn coarser_first(asked: &Asked) -> u16 {
    /// The game has no texture with more levels.
    const LEVELS: u16 = 8;
    const STEP: u16 = SPAN / LEVELS;
    let finer = LEVELS.saturating_sub(1).saturating_sub(asked.level.into());
    finer * STEP + share(asked.rank, STEP)
}

/// Below `SPAN`, by how long ago the card saw the texture, which is always
/// more than `LATELY` here.
fn latest_first(sight: Sight) -> u16 {
    match sight {
        Sight::Before { frames, .. } => SPAN - share(frames, SPAN),
        Sight::Never | Sight::Now { .. } => 0,
    }
}

/// The session's totals.
#[derive(Debug, Default)]
pub struct Totals {
    needs: Needs,
    /// When the last pass came.
    last: Option<Instant>,
    passes: u64,
    asks: u64,
    on_screen: u64,
    /// The tiles held by textures that asked for nothing, over all passes.
    held: u64,
    longest: Duration,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            needs: Needs::new(),
            last: None,
            passes: 0,
            asks: 0,
            on_screen: 0,
            held: 0,
            longest: Duration::ZERO,
        }
    }

    /// Ranks the asks of a pass that comes now and counts it.
    pub fn order(&mut self, pass: &Pass, now: Instant) -> Vec<u16> {
        let last = self.last.replace(now).unwrap_or(now);
        let passed = now.saturating_duration_since(last);
        let on_screen = pass
            .asks
            .iter()
            .filter(|asked| place(asked) == Place::OnScreen)
            .count();
        self.passes += 1;
        self.asks += count(pass.asks.len());
        self.on_screen += count(on_screen);
        self.held += u64::from(pass.held);
        let steady = self.needs.steady(&pass.asks, passed);
        steady.iter().map(rank).collect()
    }

    /// Counts how long a pass took the mod.
    pub fn took(&mut self, time: Duration) {
        self.longest = self.longest.max(time);
    }

    /// The line for the log's summary at the end of a session.
    pub fn summary(&self) -> String {
        if self.passes == 0 {
            return "the texture streamer never made a pass".to_owned();
        }
        format!(
            "{} passes, {} of 100 asks were for what the screen needs, {} MB held by textures that asked for nothing were counted out, {:.1} ms at the longest",
            self.passes,
            self.on_screen * 100 / self.asks.max(1),
            self.held / self.passes / TILES_A_MB,
            self.longest.as_secs_f64() * 1000.0
        )
    }
}

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A texture of the game's usual kind, five levels from 256 to 4096.
    const ROAD: Asked = Asked {
        texture: 1,
        width: 4096,
        height: 4096,
        levels: 5,
        class: 6,
        sight: Sight::Never,
        level: 1,
        loaded: 0,
        rank: 34_850,
        known: Known::Nothing,
    };

    /// The card's word for needing the level of this many texels of a
    /// texture of 4096, 32 more than the exponent of what one pixel spans.
    fn needs(texels: u32) -> u32 {
        32 - texels.ilog2()
    }

    fn at(level: u8, asked: Asked) -> Asked {
        Asked { level, ..asked }
    }

    #[test]
    fn each_ask_falls_into_its_place() {
        let car = Asked { class: 0, ..ROAD };
        // the card needs 1024 texels, which is level 2 of 0 to 4
        let detail = needs(1024);
        let seen = Asked {
            sight: Sight::Now { detail },
            ..ROAD
        };
        let before = |frames| Asked {
            sight: Sight::Before { detail, frames },
            ..ROAD
        };
        let cases = [
            (at(0, ROAD), Place::Coarsest),
            (at(0, car), Place::Coarsest),
            (at(0, before(9_000)), Place::Coarsest),
            (at(1, car), Place::OwnCarLittle),
            (at(2, car), Place::OwnCarMiddling),
            (at(3, car), Place::OwnCar),
            (at(4, car), Place::OwnCar),
            (at(1, seen), Place::OnScreen),
            (at(2, seen), Place::OnScreen),
            (at(3, seen), Place::Nearer),
            (at(4, seen), Place::TooFine),
            (at(1, ROAD), Place::UnreportedLittle),
            (at(2, ROAD), Place::UnreportedMiddling),
            (at(3, ROAD), Place::Unreported),
            (at(4, ROAD), Place::Unreported),
            (at(2, before(60)), Place::Lately),
            (at(2, before(600)), Place::Lately),
            (at(2, before(601)), Place::LongAgo),
            (at(3, before(60)), Place::TooFine),
            (at(3, before(9_000)), Place::TooFine),
        ];
        for (asked, expected) in cases {
            assert_eq!(place(&asked), expected, "{asked:?}");
        }
    }

    #[test]
    fn what_nobody_sees_of_the_car_gives_way_above_1024_texels() {
        let suit = Asked {
            class: 0,
            known: Known::Hidden,
            ..ROAD
        };
        for (asked, expected) in [
            (at(0, suit), Place::Coarsest),
            (at(1, suit), Place::OwnCarLittle),
            (at(2, suit), Place::OwnCarMiddling),
            (at(3, suit), Place::OwnCarHidden),
            (at(4, suit), Place::OwnCarHidden),
            // the same folders on another car, in the traffic or at the road
            (at(3, Asked { class: 6, ..suit }), Place::Unreported),
        ] {
            assert_eq!(place(&asked), expected, "{asked:?}");
        }
    }

    #[test]
    fn it_comes_after_the_world_at_1024_texels_and_before_the_world_at_more() {
        let detail = needs(1024);
        let least_and_most = |asked: Asked| [0, u16::MAX].map(|rank| Asked { rank, ..asked });
        let suit = Asked {
            class: 0,
            known: Known::Hidden,
            ..ROAD
        };
        let paint = Asked { class: 0, ..ROAD };
        let lately = Asked {
            sight: Sight::Before { detail, frames: 60 },
            ..ROAD
        };
        let [suit_least, suit_most] = [3, 4].map(|level| least_and_most(at(level, suit)));
        for before in [at(4, paint), at(2, lately), at(2, ROAD)] {
            for [before, suit] in [
                [least_and_most(before)[0], suit_least[1]],
                [least_and_most(before)[0], suit_most[1]],
            ] {
                assert!(rank(&before) > rank(&suit), "{before:?} {suit:?}");
            }
        }
        for after in least_and_most(at(3, ROAD)) {
            assert!(rank(&suit_least[0]) >= rank(&after), "{after:?}");
            assert!(rank(&suit_most[0]) >= rank(&after), "{after:?}");
        }
    }

    #[test]
    fn a_drawing_on_the_road_gets_all_of_its_detail_before_the_rest() {
        // a strip along the road, which the card never reports
        let drawing = Asked {
            width: 1024,
            height: 4096,
            levels: 4,
            known: Known::Drawing,
            ..ROAD
        };
        assert_eq!(place(&at(0, drawing)), Place::Coarsest);
        for level in 1..4 {
            assert_eq!(place(&at(level, drawing)), Place::UnreportedLittle);
        }
        // the finest comes behind the others of its place and before the paint of the car at its finest
        let little = at(1, ROAD);
        let paint = Asked {
            class: 0,
            rank: u16::MAX,
            ..at(4, ROAD)
        };
        assert!(rank(&little) > rank(&at(3, drawing)));
        assert!(rank(&at(3, drawing)) > rank(&paint));
        // where the card does report one it goes by that
        let seen = Asked {
            sight: Sight::Now { detail: needs(512) },
            ..drawing
        };
        assert_eq!(place(&at(1, seen)), Place::Nearer);
        assert_eq!(place(&at(3, seen)), Place::TooFine);
    }

    #[test]
    fn a_video_beside_the_road_gets_all_of_its_detail_and_smoke_does_not() {
        // a sheet of pictures on a screen, and what else has its material or its place
        let video = Asked {
            width: 2048,
            height: 2048,
            levels: 4,
            class: 5,
            known: Known::OfATrack,
            ..ROAD
        };
        let smoke = Asked {
            known: Known::Nothing,
            ..video
        };
        let wall = Asked { class: 7, ..video };
        for level in 1..4 {
            assert_eq!(place(&at(level, video)), Place::UnreportedLittle);
        }
        for other in [smoke, wall] {
            assert_eq!(place(&at(1, other)), Place::UnreportedLittle);
            assert_eq!(place(&at(2, other)), Place::UnreportedMiddling);
            assert_eq!(place(&at(3, other)), Place::Unreported);
        }
        assert_eq!(place(&at(0, video)), Place::Coarsest);
        // where the card does report one it goes by that
        let seen = Asked {
            sight: Sight::Now { detail: needs(512) },
            ..video
        };
        assert_eq!(place(&at(3, seen)), Place::TooFine);
    }

    #[test]
    fn the_detail_the_card_needs_names_a_level() {
        // width, height, levels, detail, the finest level it needs
        let cases = [
            (4096, 4096, 5, needs(4096), 4),
            // a pixel that spans less than a texel needs no more than all
            (4096, 4096, 5, 0, 4),
            (4096, 4096, 5, needs(2048), 3),
            (4096, 4096, 5, needs(16), 0),
            // the longer side counts
            (512, 2048, 4, needs(2048), 3),
            (2048, 512, 4, needs(1024), 2),
            // 3000 texels count as 2048, as the game counts them
            (3000, 3000, 4, needs(2048), 3),
            // from 64 on the detail names the step down from the finest
            (4096, 4096, 5, 64, 4),
            (4096, 4096, 5, 66, 2),
            (4096, 4096, 5, 90, 0),
            (256, 256, 1, needs(256), 0),
        ];
        for (width, height, levels, detail, finest) in cases {
            for level in 1..u8::try_from(levels).unwrap() {
                let asked = Asked {
                    width,
                    height,
                    levels,
                    level,
                    sight: Sight::Now { detail },
                    ..ROAD
                };
                let needed = place(&asked) == Place::OnScreen;
                assert_eq!(needed, level <= finest, "{asked:?}");
            }
        }
    }

    #[test]
    fn an_earlier_place_is_served_before_a_later_one_whatever_the_game_s_rank() {
        let detail = needs(1024);
        let of = |class, sight, level| {
            let asked = Asked {
                level,
                class,
                sight,
                ..ROAD
            };
            // the least and the most the game itself may give
            [0, u16::MAX].map(|rank| Asked { rank, ..asked })
        };
        let mut places: Vec<[Asked; 2]> = vec![
            of(6, Sight::Never, 0),
            of(0, Sight::Never, 1),
            of(6, Sight::Now { detail }, 2),
            of(0, Sight::Never, 2),
            of(6, Sight::Never, 1),
            of(0, Sight::Never, 3),
            of(6, Sight::Now { detail }, 3),
            of(6, Sight::Before { detail, frames: 60 }, 2),
            of(6, Sight::Never, 2),
            of(6, Sight::Never, 3),
            of(
                6,
                Sight::Before {
                    detail,
                    frames: 601,
                },
                2,
            ),
            of(6, Sight::Now { detail }, 4),
        ];
        // the last of a place comes before the first of the next
        while let Some([low, high]) = places.pop() {
            for [before_low, _] in &places {
                assert!(rank(before_low) > rank(&high), "{before_low:?} {high:?}");
            }
            assert!(rank(&high) >= rank(&low));
        }
    }

    #[test]
    fn the_coarsest_level_has_its_texture_load_in_the_turn_of_what_it_lacks() {
        // the game loads textures in the order of their first asks, each up
        // to all it was granted, until its room is used up
        let detail = needs(1024);
        let turn = |class, sight, loaded| {
            rank(&Asked {
                class,
                sight,
                level: 0,
                loaded,
                ..ROAD
            })
        };
        let seen = Sight::Now { detail };
        let turns = [
            // nothing of it is there yet
            turn(6, Sight::Never, -1),
            turn(0, Sight::Never, 0),
            turn(6, seen, 0),
            turn(0, Sight::Never, 1),
            turn(6, Sight::Never, 0),
            turn(0, Sight::Never, 2),
            turn(6, seen, 2),
            turn(6, Sight::Before { detail, frames: 60 }, 0),
            turn(6, Sight::Never, 1),
            turn(6, Sight::Never, 2),
            turn(6, seen, 3),
            // all of it is there
            turn(6, seen, 4),
        ];
        assert!(turns.is_sorted_by(|first, next| first > next), "{turns:?}");
        assert_eq!(turn(0, Sight::Never, 4), turn(6, seen, 4));
    }

    #[test]
    fn within_a_place_the_coarser_level_or_the_game_s_rank_decides() {
        let unreported = |level, rank| Asked {
            level,
            rank,
            ..ROAD
        };
        // four levels of up to 512 texels
        let small = |level, rank| Asked {
            width: 512,
            height: 512,
            levels: 4,
            ..unreported(level, rank)
        };
        assert!(rank(&small(1, 100)) > rank(&small(2, 60_000)));
        assert!(rank(&small(2, 30_000)) > rank(&small(2, 20_000)));
        // the step the game itself has between two levels still counts
        assert!(rank(&small(2, 30_100)) > rank(&small(2, 30_000)));
        // past what everything gets, the game's rank alone
        assert!(rank(&unreported(4, 34_400)) > rank(&unreported(3, 14_100)));
        let car = |level, rank| Asked {
            class: 0,
            ..unreported(level, rank)
        };
        assert!(rank(&car(4, 60_000)) > rank(&car(3, 58_500)));
        // of what was seen before the latest comes first
        let before = |frames| Asked {
            sight: Sight::Before {
                detail: needs(4096),
                frames,
            },
            ..ROAD
        };
        assert!(rank(&before(1_000)) > rank(&before(2_000)));
        assert!(rank(&before(2_000)) >= rank(&before(65_534)));
        assert!(rank(&before(10_000)) > rank(&before(10_060)));
    }

    #[test]
    fn a_finer_level_never_comes_before_a_coarser_one_of_its_texture() {
        let sights = [
            Sight::Never,
            Sight::Now { detail: 0 },
            Sight::Now { detail: 22 },
            Sight::Now { detail: 66 },
            Sight::Before {
                detail: 22,
                frames: 60,
            },
            Sight::Before {
                detail: 21,
                frames: 601,
            },
            Sight::Before {
                detail: 40,
                frames: 65_534,
            },
        ];
        for class in 0..9 {
            for sight in sights {
                for (side, levels) in [(4096, 5), (8192, 8), (512, 4), (64, 2), (1, 1)] {
                    // the loaded levels have 2,000 on top, the finer ones none
                    for loaded in 0..levels {
                        let ranks: Vec<u16> = (0..levels)
                            .map(|level| {
                                let more = if level <= loaded { 2_000 } else { 0 };
                                rank(&Asked {
                                    texture: 1,
                                    width: side,
                                    height: side / 2,
                                    levels,
                                    class,
                                    sight,
                                    level: u8::try_from(level).unwrap(),
                                    loaded: i32::try_from(loaded).unwrap(),
                                    rank: u16::try_from(15_000 + more - 300 * level).unwrap(),
                                    known: match (class, side) {
                                        (0, 4096) => Known::Hidden,
                                        (6, 4096) => Known::Drawing,
                                        _ => Known::Nothing,
                                    },
                                })
                            })
                            .collect();
                        assert!(
                            ranks.is_sorted_by(|coarser, finer| coarser >= finer),
                            "{class} {sight:?} {side} {loaded} {ranks:?}"
                        );
                    }
                }
            }
        }
    }

    /// Every level of a texture, the game's rank of the coarsest `top`.
    fn all_levels(class: u8, sight: Sight, top: u16, less: u16) -> Vec<Asked> {
        (0..5_u8)
            .map(|level| Asked {
                class,
                sight,
                level,
                rank: top - u16::from(level) * less,
                ..ROAD
            })
            .collect()
    }

    /// The finest level each texture is granted, as the game grants them,
    /// from the highest rank down until one does not fit. Every five asks
    /// are one texture's, each level four times the tiles of the one before.
    fn granted(asks: &[Asked], ranks: &[u16], mut room: u32) -> HashMap<usize, u8> {
        assert_eq!(ranks.len(), asks.len());
        let mut order: Vec<(usize, u8, u16)> = (0..)
            .zip(asks.iter().zip(ranks))
            .map(|(index, (asked, &rank))| (index / 5, asked.level, rank))
            .collect();
        order.sort_by_key(|&(_, level, rank)| (u16::MAX - rank, level));
        let mut levels = HashMap::new();
        for (texture, level, _) in order {
            let Some(left) = room.checked_sub(4_u32.pow(level.into())) else {
                break;
            };
            room = left;
            levels.insert(texture, level);
        }
        levels
    }

    #[test]
    fn a_full_pool_serves_the_screen_the_truck_and_the_car() {
        // ten textures of the car, twenty of roads behind the camera that
        // were seen before, the tarmac under the car and a truck beside it
        let gone = Sight::Before {
            detail: needs(4096),
            frames: 900,
        };
        let tarmac = Sight::Now {
            detail: needs(4096),
        };
        let asks = [
            all_levels(0, Sight::Never, 60_000, 500).repeat(10),
            all_levels(6, gone, 35_000, 150).repeat(20),
            all_levels(6, tarmac, 25_100, 100),
            all_levels(7, Sight::Never, 15_000, 300).repeat(4),
        ]
        .concat();
        let asks: Vec<Asked> = (0..)
            .zip(asks)
            .map(|(index, asked)| Asked {
                texture: index / 5,
                ..asked
            })
            .collect();
        let own: Vec<u16> = asks.iter().map(|asked| asked.rank).collect();
        let room = 6_000;
        let theirs = granted(&asks, &own, room);
        assert_eq!((theirs.get(&30), theirs.get(&31)), (None, None));

        let mut totals = Totals::new();
        let pass = Pass { asks, held: 800 };
        let now = Instant::now();
        let ours = granted(&pass.asks, &totals.order(&pass, now), room);
        assert_eq!(ours.get(&30), Some(&4));
        for car in 0..10 {
            assert_eq!(ours.get(&car), Some(&4));
        }
        for truck in 31..35 {
            assert!(ours[&truck] >= 2);
        }

        // with a quarter of the room the car gives way and the screen does not
        let ours = granted(&pass.asks, &totals.order(&pass, now), room / 4);
        assert_eq!(ours.get(&30), Some(&4));
        assert!((0..10).all(|car| ours[&car] >= 2));
        assert!((31..35).all(|truck| ours[&truck] >= 1));
    }

    #[test]
    fn a_pass_is_ranked_by_what_its_textures_needed_of_late() {
        let seen = |texels| {
            let sight = Sight::Now {
                detail: needs(texels),
            };
            all_levels(6, sight, 25_100, 100)
        };
        let ranks = |texels| seen(texels).iter().map(rank).collect::<Vec<_>>();
        let mut totals = Totals::new();
        let mut now = Instant::now();
        let mut order = |texels| {
            let asks = seen(texels);
            now += Duration::from_secs(1);
            totals.order(&Pass { asks, held: 0 }, now)
        };
        // two levels more than the card says, and as fine for eight seconds
        assert_eq!(order(256), ranks(1024));
        assert_eq!(order(1024), ranks(4096));
        for second in 1..8 {
            assert_eq!(order(256), ranks(4096), "after {second} s");
        }
        assert_eq!(order(256), ranks(1024));
    }

    #[test]
    fn the_summary_says_what_the_passes_were_like() {
        let mut totals = Totals::new();
        assert_eq!(totals.summary(), "the texture streamer never made a pass");
        let seen = Sight::Now {
            detail: needs(1024),
        };
        let asks = all_levels(6, seen, 25_100, 100);
        for held in [1_600, 800] {
            let asks = asks.clone();
            totals.order(&Pass { asks, held }, Instant::now());
        }
        totals.took(Duration::from_micros(2_340));
        totals.took(Duration::from_micros(1_200));
        // levels 1 and 2 of five are what the screen needs
        assert_eq!(
            totals.summary(),
            "2 passes, 40 of 100 asks were for what the screen needs, 75 MB held by textures that asked for nothing were counted out, 2.3 ms at the longest"
        );
    }
}

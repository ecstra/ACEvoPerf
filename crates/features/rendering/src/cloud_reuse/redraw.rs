//! Whether a change of the camera needs the clouds drawn anew.
//!
//! The clouds lie in a map of the whole sky around the camera, so a turn of
//! the view changes nothing in it. It is wrong only where the camera went far
//! or where the light or the weather jumped with it.

/// What the map of the clouds hangs on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// Where the camera is, in metres.
    pub camera: [f32; 3],
    /// Which way the sun and the moon are, each of length one.
    pub sun: [f32; 3],
    pub moon: [f32; 3],
    /// How much of the sky is under clouds, from none to one.
    pub weather: f32,
    /// The texture of the high clouds, or nought until it has loaded.
    pub high_clouds: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The game goes on with the part of the clouds it is at.
    Keep,
    /// All of them are drawn in this frame and the ones behind it, so many in
    /// all.
    Whole(u32),
}

/// How far a camera may go and still see the same clouds. The game moves them
/// 15 times as far as the camera, and they begin 10,000 high, so this turns
/// them by less than two degrees. A drive at 100 km/h is always further ahead
/// of its clouds than that.
const NEAR: f32 = 20.0;

/// How far the sun or the moon may turn, some three degrees.
const TURN: f32 = 0.05;

/// How much the weather may change.
const WEATHER: f32 = 0.05;

/// The whole frames until only new clouds are seen. The game shows a map from
/// the second frame behind the one that drew it, and fades from there to the
/// next, so one or two would leave the old sky in view for seconds.
const FRAMES: u32 = 3;

/// The game works out the light the clouds are drawn with behind them, so the
/// first frame of a new light still has the old one.
const FRAMES_OF_A_NEW_LIGHT: u32 = 4;

/// How many frames from a change of the camera on a jump still counts as part
/// of it, since a world that loads brings its sun and its weather in one after
/// another. The game draws them all whole.
const WATCHED: u32 = 32;

/// What there is to say of a change of the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct News {
    /// How far the camera went, in metres, or nothing where it is the first
    /// frame.
    pub went: Option<f32>,
    pub answer: Answer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Redraw {
    last: Option<Scene>,
    /// The frames left in which a jump counts.
    watched: u32,
    /// The changes of the camera that kept the clouds and those that did not,
    /// and the whole frames asked for in all.
    pub kept: u64,
    pub drawn: u64,
    pub frames: u64,
}

impl Redraw {
    pub const fn new() -> Redraw {
        Redraw {
            last: None,
            watched: 0,
            kept: 0,
            drawn: 0,
            frames: 0,
        }
    }

    /// Says what happens to the clouds in this frame. `cut` is whether the
    /// camera changed with it.
    pub fn frame(&mut self, scene: &Scene, cut: bool) -> (Answer, Option<News>) {
        let last = self.last.replace(*scene);
        if cut {
            self.watched = WATCHED;
        }
        if self.watched == 0 {
            return (Answer::Keep, None);
        }
        self.watched -= 1;
        let went = last.map(|last| apart(last.camera, scene.camera));
        let answer = match last {
            Some(last) => jumped(&last, scene),
            None => Answer::Whole(FRAMES_OF_A_NEW_LIGHT),
        };
        match answer {
            Answer::Keep if !cut => return (answer, None),
            Answer::Keep => self.kept += 1,
            Answer::Whole(frames) => {
                self.drawn += 1;
                self.frames += u64::from(frames);
            }
        }
        (answer, Some(News { went, answer }))
    }

    /// The line for the end of the log, or nothing where the camera never
    /// changed.
    pub fn summary(&self) -> Option<String> {
        let Redraw {
            kept,
            drawn,
            frames,
            ..
        } = self;
        (kept + drawn > 0).then(|| {
            format!(
                "{kept} changes of the camera kept the clouds and {drawn} drew them anew, in {frames} whole frames where the game takes 32 each"
            )
        })
    }
}

/// What the way from one frame to the next asks for.
fn jumped(last: &Scene, now: &Scene) -> Answer {
    let turned = [(last.sun, now.sun), (last.moon, now.moon)]
        .into_iter()
        .any(|(last, now)| is_over(apart(last, now), TURN));
    if turned || is_over((now.weather - last.weather).abs(), WEATHER) {
        Answer::Whole(FRAMES_OF_A_NEW_LIGHT)
    } else if is_over(apart(last.camera, now.camera), NEAR) || last.high_clouds != now.high_clouds {
        Answer::Whole(FRAMES)
    } else {
        Answer::Keep
    }
}

/// How far two points are from each other.
fn apart(one: [f32; 3], other: [f32; 3]) -> f32 {
    let [x, y, z] = one;
    let [to_x, to_y, to_z] = other;
    let (x, y, z) = (to_x - x, to_y - y, to_z - z);
    (x * x + y * y + z * z).sqrt()
}

/// Whether a distance is over the limit, which one that is no number is.
fn is_over(distance: f32, limit: f32) -> bool {
    distance.is_nan() || distance > limit
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Scene = Scene {
        camera: [-3_488.0, 412.0, 3_808.0],
        sun: [0.0, 1.0, 0.0],
        moon: [0.0, -1.0, 0.0],
        weather: 0.25,
        high_clouds: 0x5000,
    };

    /// The same place, so far away along the world's x.
    fn off(by: f32) -> Scene {
        Scene {
            camera: [-3_488.0 + by, 412.0, 3_808.0],
            ..HERE
        }
    }

    /// A rule that has seen a drive here.
    fn driven() -> Redraw {
        let mut redraw = Redraw::new();
        redraw.frame(&HERE, false);
        redraw
    }

    fn cut_to(scene: Scene) -> Answer {
        driven().frame(&scene, true).0
    }

    #[test]
    fn a_change_of_the_camera_close_by_keeps_the_clouds() {
        for by in [0.0, 6.0, -6.0, 20.0, -20.0] {
            assert_eq!(cut_to(off(by)), Answer::Keep, "{by} m");
        }
        // up and down and along the other way too
        let [x, y, z] = HERE.camera;
        for camera in [[x, y + 20.0, z], [x, y, z - 20.0], [x + 12.0, y, z + 16.0]] {
            assert_eq!(cut_to(Scene { camera, ..HERE }), Answer::Keep);
        }
    }

    #[test]
    fn a_change_of_the_camera_to_elsewhere_draws_them_anew() {
        for by in [20.25, -20.25, 300.0, 9_000.0] {
            assert_eq!(cut_to(off(by)), Answer::Whole(3), "{by} m");
        }
        let [x, y, z] = HERE.camera;
        for camera in [[x, y - 21.0, z], [x, y, z + 21.0], [x + 15.0, y, z + 20.0]] {
            assert_eq!(cut_to(Scene { camera, ..HERE }), Answer::Whole(3));
        }
        let above = Scene {
            camera: [x, y + 21.0, z],
            ..HERE
        };
        assert_eq!(cut_to(above), Answer::Whole(3));
    }

    #[test]
    fn another_light_or_weather_takes_one_frame_more() {
        // 0.25 along each of two axes is 0.35 in all
        let turned = [0.25, 0.75, 0.0];
        for scene in [
            Scene {
                sun: turned,
                ..HERE
            },
            Scene {
                moon: turned,
                ..HERE
            },
            Scene {
                weather: 0.5,
                ..HERE
            },
            Scene {
                weather: 0.0,
                ..off(300.0)
            },
        ] {
            assert_eq!(cut_to(scene), Answer::Whole(4), "{scene:?}");
        }
    }

    #[test]
    fn a_sun_that_goes_on_its_way_is_no_jump() {
        let scene = Scene {
            sun: [0.031_25, 1.0, 0.0],
            moon: [0.0, -1.0, 0.031_25],
            weather: 0.281_25,
            ..HERE
        };
        assert_eq!(cut_to(scene), Answer::Keep);
    }

    #[test]
    fn high_clouds_that_have_loaded_draw_them_anew() {
        let without = Scene {
            high_clouds: 0,
            ..HERE
        };
        let mut redraw = Redraw::new();
        redraw.frame(&without, false);
        assert_eq!(redraw.frame(&HERE, true).0, Answer::Whole(3));
    }

    #[test]
    fn what_is_not_known_counts_as_a_jump() {
        assert_eq!(Redraw::new().frame(&HERE, true).0, Answer::Whole(4));
        assert_eq!(cut_to(off(f32::NAN)), Answer::Whole(3));
        let dark = Scene {
            sun: [f32::NAN; 3],
            ..HERE
        };
        assert_eq!(cut_to(dark), Answer::Whole(4));
        let strange = Scene {
            weather: f32::NAN,
            ..HERE
        };
        assert_eq!(cut_to(strange), Answer::Whole(4));
    }

    #[test]
    fn a_jump_counts_for_32_frames_from_a_change_of_the_camera_on() {
        // behind the change so many frames nothing happens, and then the place jumps
        let jumps_after = |frames: u32| {
            let mut redraw = driven();
            redraw.frame(&HERE, true);
            for _ in 1..frames {
                assert_eq!(redraw.frame(&HERE, false).0, Answer::Keep);
            }
            redraw.frame(&off(300.0), false).0
        };
        assert_eq!(jumps_after(1), Answer::Whole(3));
        assert_eq!(jumps_after(31), Answer::Whole(3));
        assert_eq!(jumps_after(32), Answer::Keep);
        // without a change of the camera the game never drew them anew
        assert_eq!(driven().frame(&off(300.0), false).0, Answer::Keep);
    }

    #[test]
    fn a_drive_goes_on_from_the_place_of_the_frame_before() {
        let mut redraw = driven();
        // 60 m in all, 10 at a time, and a change of the camera at the end
        for step in 1_u8..6 {
            redraw.frame(&off(10.0 * f32::from(step)), false);
        }
        assert_eq!(redraw.frame(&off(60.0), true).0, Answer::Keep);
    }

    #[test]
    fn each_change_of_the_camera_and_each_jump_behind_it_is_told_of() {
        let mut redraw = driven();
        assert_eq!(redraw.frame(&off(0.0), false).1, None);
        let news = |went, answer| {
            Some(News {
                went: Some(went),
                answer,
            })
        };
        assert_eq!(redraw.frame(&off(6.0), true).1, news(6.0, Answer::Keep));
        assert_eq!(redraw.frame(&off(6.0), false).1, None);
        let far = news(300.0, Answer::Whole(3));
        assert_eq!(redraw.frame(&off(306.0), false).1, far);
        assert_eq!(
            Redraw::new().frame(&HERE, true).1,
            Some(News {
                went: None,
                answer: Answer::Whole(4)
            })
        );
    }

    #[test]
    fn the_end_of_the_log_counts_them() {
        assert_eq!(driven().summary(), None);
        let mut redraw = driven();
        redraw.frame(&off(6.0), true);
        // one that kept them is worth a line, and so is one of each
        assert!(redraw.summary().is_some());
        let mut each = redraw;
        each.frame(&off(300.0), true);
        assert!(each.summary().is_some());
        redraw.frame(&HERE, true);
        redraw.frame(&off(300.0), true);
        assert_eq!(
            redraw.summary().unwrap(),
            "2 changes of the camera kept the clouds and 1 drew them anew, in 3 whole frames where the game takes 32 each"
        );
        // a light that comes late is part of the change before it
        let late = Scene {
            weather: 0.75,
            ..off(300.0)
        };
        redraw.frame(&late, false);
        assert_eq!((redraw.kept, redraw.drawn, redraw.frames), (2, 2, 7));
    }

    /// The game's chain of maps, as its code has it. Two maps take turns, one
    /// is drawn into while the other stands, and a third keeps the one before.
    /// The sky fades from the third to the one that stands. A map is told by
    /// the frame each of its parts was drawn in.
    struct Sky {
        parts: usize,
        /// The part that is due, and the whole frames left.
        part: usize,
        whole: u32,
        maps: [Vec<i32>; 2],
        before: Vec<i32>,
        stands: usize,
    }

    impl Sky {
        fn new(parts: usize) -> Sky {
            let old = vec![-10_000; parts];
            Sky {
                parts,
                part: 0,
                whole: 0,
                maps: [old.clone(), old.clone()],
                before: old,
                stands: 0,
            }
        }

        /// Draws a frame and answers the frames the oldest and the newest part
        /// of the clouds on the screen are from.
        fn draw(&mut self, frame: i32) -> (i32, i32) {
            let parts = if self.whole == 0 { self.parts } else { 1 };
            self.whole = self.whole.saturating_sub(1);
            if self.part == parts - 1 {
                self.before.clone_from(&self.maps[self.stands]);
                self.stands = 1 - self.stands;
            }
            let into = &mut self.maps[1 - self.stands];
            if parts == 1 {
                into.fill(frame);
            } else {
                into[self.part] = frame;
            }
            self.part = (self.part + 1) % parts;
            // it fades by the part it is at, and at the first it has not begun
            let mut seen = self.before.clone();
            if self.part > 0 {
                seen.extend(&self.maps[self.stands]);
            }
            (*seen.iter().min().unwrap(), *seen.iter().max().unwrap())
        }
    }

    /// The last frame behind a cut at frame 0 in which old clouds are seen,
    /// where all of them are drawn in `whole` frames from there on and the cut
    /// comes at the part `phase` of a round.
    fn old_clouds_until(parts: usize, phase: usize, whole: u32) -> i32 {
        let mut sky = Sky::new(parts);
        for frame in 0..3 * parts + phase {
            sky.draw(i32::try_from(frame).unwrap() - 10_000);
        }
        sky.whole = whole;
        sky.part = 0;
        let rounds = i32::try_from(4 * parts).unwrap();
        (0..rounds)
            .filter(|&frame| sky.draw(frame).0 < 0)
            .max()
            .unwrap()
    }

    #[test]
    fn three_whole_frames_show_the_new_sky_as_soon_as_the_game_s_32() {
        // the parts at each quality of the clouds, and the fewest and the most a player may set
        for parts in [2, 64, 81, 121, 144] {
            for phase in (0..parts).step_by(7) {
                assert_eq!(old_clouds_until(parts, phase, 32), 1);
                assert_eq!(old_clouds_until(parts, phase, FRAMES), 1);
                // one frame fewer leaves the old sky in view for a whole round
                assert!(old_clouds_until(parts, phase, FRAMES - 1) >= 2);
            }
        }
        assert!(old_clouds_until(64, 0, FRAMES - 1) >= 64);
    }

    #[test]
    fn a_drive_s_clouds_are_always_further_behind_than_a_near_camera() {
        // the oldest part on the screen, in frames, at the fewest parts there are
        let mut sky = Sky::new(64);
        let mut youngest = i32::MAX;
        for frame in 0..640 {
            let (oldest, _) = sky.draw(frame);
            if frame >= 320 {
                youngest = youngest.min(frame - oldest);
            }
        }
        // 100 km/h at 72 frames a second
        let metres = 27.8 / 72.0 * f64::from(youngest);
        assert!(metres > f64::from(NEAR), "{metres:.0} m");
    }
}

//! What the game's own log says of a launch, when the menu was there, each
//! load with its parts, each stay in a world and each pause.

use super::{Span, TimeOfDay};

/// What one log says, all times in seconds since midnight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameLog {
    /// Its first line, which the game writes as it starts.
    pub started: Option<f64>,
    /// The first time the main menu stood.
    pub menu: Option<f64>,
    /// The making of the renderer's pipelines before the menu, how many there
    /// are and how long it took.
    pub pipelines: Option<Pipelines>,
    pub loads: Vec<Load>,
    pub stays: Vec<Stay>,
    pub pauses: Vec<Pause>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pipelines {
    pub count: String,
    from: f64,
    pub took: Option<f64>,
}

/// One load of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    /// The scene's file name without its folder or extension.
    pub scene: String,
    pub from: f64,
    /// When the world stood, and the game's own figure for all of it.
    pub to: Option<f64>,
    pub total: Option<String>,
    /// The parts the game names behind it, each with its time and its share
    /// of the load in percent. They run beside each other.
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub took: String,
    pub percent: f64,
}

/// A stay in a world, from its load to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Stay {
    pub scene: String,
    pub span: Span,
}

/// A pause, from the player's press to the next one, and when the driving
/// screen stood again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pause {
    pub from: f64,
    pub resumed: Option<f64>,
    pub screen: Option<f64>,
}

pub(super) fn read(text: &str) -> GameLog {
    let mut log = GameLog::default();
    let mut stay: Option<(String, f64)> = None;
    let mut last = 0.0;
    for line in text.lines() {
        let Some((at, message)) = log_line(line) else {
            continue;
        };
        last = at;
        log.started.get_or_insert(at);
        log.load_line(at, message);
        log.menu_line(at, message);
        if let Some((_, path)) = message.split_once("] Finished loading ") {
            stay = Some((scene(path), at));
        } else if message.contains("GameScenePresenter dtor")
            && let Some((scene, from)) = stay.take()
        {
            let span = Span { from, to: at };
            log.stays.push(Stay { scene, span });
        }
    }
    if let Some((scene, from)) = stay {
        let span = Span { from, to: last };
        log.stays.push(Stay { scene, span });
    }
    log
}

impl GameLog {
    /// Takes in what a line says of a load.
    fn load_line(&mut self, at: f64, message: &str) {
        if let Some((_, path)) = message.split_once("===== Loading started: ") {
            self.loads.push(Load {
                scene: scene(path.split(" =====").next().unwrap_or_default()),
                from: at,
                to: None,
                total: None,
                parts: Vec::new(),
            });
        } else if let Some(load) = self.loads.last_mut() {
            if message.contains("] Finished loading ") {
                load.to.get_or_insert(at);
            } else if let Some((_, rest)) = message.split_once("===== Loading complete: ") {
                load.total = rest
                    .rsplit_once(" - total ")
                    .map(|(_, total)| total.trim_end_matches(" =====").to_owned());
            } else if load.total.is_some()
                && let Some((_, rest)) = message.split_once("[LoadingProfiler]   ")
                && let Some(part) = part(rest)
            {
                load.parts.push(part);
            }
        }
    }

    /// Takes in what a line says of the start, the menu and the pauses.
    fn menu_line(&mut self, at: f64, message: &str) {
        if let Some((_, page)) = message.split_once("Last ui url loaded coui://uiresources/") {
            match page {
                "menu.html" => {
                    self.menu.get_or_insert(at);
                }
                "hud.html" => {
                    if let Some(pause) = self.pauses.last_mut()
                        && pause.resumed.is_some()
                    {
                        pause.screen.get_or_insert(at);
                    }
                }
                _ => {}
            }
        } else if let Some((_, rest)) = message.split_once("PSO Cache: preloading ") {
            self.pipelines.get_or_insert_with(|| Pipelines {
                count: rest.split(' ').next().unwrap_or_default().to_owned(),
                from: at,
                took: None,
            });
        } else if message.contains("PSO Cache: preload completed") {
            if let Some(pipelines) = &mut self.pipelines {
                pipelines.took.get_or_insert(at - pipelines.from);
            }
        } else if message.contains("request made GameModeRequestPause") {
            self.pauses.push(Pause {
                from: at,
                resumed: None,
                screen: None,
            });
        } else if message.contains("request made GameModeRequestResume")
            && let Some(pause) = self.pauses.last_mut()
        {
            pause.resumed.get_or_insert(at);
        }
    }
}

/// The time of day and the rest of a game log line, which starts
/// `[2026-12-13 21:41:22.126]`.
fn log_line(line: &str) -> Option<(f64, &str)> {
    let (stamp, message) = line.strip_prefix('[')?.split_once(']')?;
    let (_, time) = stamp.split_once(' ')?;
    Some((TimeOfDay::parse(time)?.seconds_of_day(), message))
}

/// A line of the table behind a load,
/// `Commit meshes    857 ms   26.9%  [Resource Manager Worker 2]`.
fn part(line: &str) -> Option<Part> {
    let (rest, _) = line.split_once('%')?;
    let mut words = rest.split_whitespace().rev();
    let percent = words.next()?.parse().ok()?;
    let (unit, amount) = (words.next()?, words.next()?);
    amount.parse::<f64>().ok()?;
    let mut name: Vec<&str> = words.collect();
    name.reverse();
    Some(Part {
        name: name.join(" "),
        took: format!("{amount} {unit}"),
        percent,
    })
}

/// A scene's file name without its folder or extension, `eifel` for
/// `content\tracks\eifel\eifel.scene`.
fn scene(path: &str) -> String {
    let file = path.trim().rsplit(['\\', '/']).next().unwrap_or_default();
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
[2026-12-13 09:59:50.000] [others] [info] Build release 0.10.2
[2026-12-13 09:59:51.000] [rendering] [info] PSO Cache: preloading 677 pipelines (loaded)
[2026-12-13 09:59:53.500] [rendering] [info] PSO Cache: preload completed, 677 PSOs in cache (677 compiled)
[2026-12-13 09:59:59.000] [gameplay] [info] GameScenePresenter dtor (0x1)
[2026-12-13 10:00:00.100] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\interns\\track_garage\\track_garage.scene =====
[2026-12-13 10:00:00.200] [dataUtils] [info] Finished loading content\\tracks\\interns\\car_dealership\\car_dealership.scene
[2026-12-13 10:00:00.300] [dataUtils] [info] [LoadingProfiler] ===== Loading complete: content\\tracks\\interns\\track_garage\\track_garage.scene - total 0.20 s =====
[2026-12-13 10:00:00.350] [dataUtils] [info] Last ui url loaded coui://uiresources/menu.html
[2026-12-13 10:00:00.400] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\eifel\\eifel.scene =====
[2026-12-13 10:00:00.450] [dataUtils] [info] [LoadingProfiler]   Collision world took 3.20 s - 10047 colliders
[2026-12-13 10:00:00.500] [gameplay] [info] GameScenePresenter dtor (0x1ff63865010)
not a log line, Finished loading content\\tracks\\wrong\\wrong.scene
[2026-12-13 99:00:00.000] [dataUtils] [info] Finished loading content\\tracks\\wrong\\wrong.scene
[2026-12-13 10:00:01.000] [dataUtils] [info] Finished loading content\\tracks\\eifel\\eifel.scene
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler] ===== Loading complete: content\\tracks\\eifel\\eifel.scene - total 1.10 s =====
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Track resources streaming                        659 ms   59.9%  [GameThread]
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Commit meshes                                    0.11 s   10.0%  [Resource Manager Worker 2]
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Cars: 2 loaded in 1.32 s (start +1.80 s)
[2026-12-13 10:00:01.300] [dataUtils] [info] Last ui url loaded coui://uiresources/hud.html
[2026-12-13 10:00:02.000] [gameface] [info] request made GameModeRequestPause
[2026-12-13 10:00:02.100] [dataUtils] [info] Last ui url loaded coui://uiresources/ingame.html
[2026-12-13 10:00:02.500] [gameface] [info] request made GameModeRequestResume
[2026-12-13 10:00:02.750] [dataUtils] [info] Last ui url loaded coui://uiresources/hud.html
[2026-12-13 10:00:02.800] [gameface] [info] request made GameModeRequestPause
[2026-12-13 10:00:03.000] [gameplay] [info] GameScenePresenter dtor (0x20000e2a820)
[2026-12-13 10:00:03.050] [dataUtils] [info] Last ui url loaded coui://uiresources/menu.html
[2026-12-13 10:00:03.100] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\monza\\monza.scene =====
";

    fn near(one: Option<f64>, other: f64) -> bool {
        one.is_some_and(|one| (one - other).abs() < 1e-6)
    }

    #[test]
    fn the_start_goes_to_the_first_menu() {
        let log = read(LOG);
        assert!(near(log.started, 35_990.0));
        assert!(near(log.menu, 36_000.35));
        let pipelines = log.pipelines.unwrap();
        assert_eq!(pipelines.count, "677");
        assert!(near(pipelines.took, 2.5));
    }

    #[test]
    fn a_load_has_its_ends_the_game_s_total_and_its_parts() {
        let loads = read(LOG).loads;
        let scenes: Vec<&str> = loads.iter().map(|load| load.scene.as_str()).collect();
        assert_eq!(scenes, ["track_garage", "eifel", "monza"]);
        let [garage, eifel, monza] = &loads[..] else {
            panic!("three loads")
        };
        assert!(near(Some(garage.from), 36_000.1) && near(garage.to, 36_000.2));
        assert_eq!(garage.total.as_deref(), Some("0.20 s"));
        assert_eq!(garage.parts, []);
        let part = |name: &str, took: &str, percent| Part {
            name: name.to_owned(),
            took: took.to_owned(),
            percent,
        };
        assert_eq!(
            eifel.parts,
            [
                part("Track resources streaming", "659 ms", 59.9),
                part("Commit meshes", "0.11 s", 10.0),
            ]
        );
        assert_eq!((monza.to, &monza.total), (None, &None));
    }

    #[test]
    fn a_stay_runs_from_its_load_until_the_world_goes() {
        let stays = read(LOG).stays;
        assert_eq!(stays.len(), 2);
        assert_eq!(stays[0].scene, "car_dealership");
        assert_eq!(stays[1].scene, "eifel");
        assert!(near(Some(stays[1].span.from), 36_001.0));
        assert!(near(Some(stays[1].span.to), 36_003.0));
        // one the log never ends runs to its last line
        let lines: Vec<&str> = LOG.lines().take(20).collect();
        let stays = read(&lines.join("\n")).stays;
        assert!(near(Some(stays[1].span.to), 36_002.0));
    }

    #[test]
    fn a_pause_ends_as_the_player_goes_on_and_the_screen_stands() {
        let pauses = read(LOG).pauses;
        assert_eq!(pauses.len(), 2);
        assert!(near(Some(pauses[0].from), 36_002.0));
        assert!(near(pauses[0].resumed, 36_002.5));
        assert!(near(pauses[0].screen, 36_002.75));
        assert_eq!((pauses[1].resumed, pauses[1].screen), (None, None));
    }

    #[test]
    fn a_log_with_nothing_of_it_is_empty() {
        assert_eq!(read(""), GameLog::default());
        assert_eq!(read("no log at all\n"), GameLog::default());
    }
}

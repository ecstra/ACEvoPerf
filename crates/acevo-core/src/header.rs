//! The lines that open the mod's log, what ran and on what, before any
//! feature writes its own.

use crate::log::Level;

/// The game build the exe's stamp names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameBuild {
    Known { name: &'static str, stamp: u32 },
    Unknown { stamp: u32 },
    Unread { error: String },
}

/// The system the game runs on. Under Wine the Windows version is the one
/// Wine pretends to be, so only Wine's own version and its host are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum System {
    Windows {
        major: u32,
        minor: u32,
        build: u32,
    },
    Wine {
        version: Option<String>,
        host: Option<String>,
    },
    Unknown,
}

/// One GPU as DXGI lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub driver: Option<[u16; 4]>,
    pub budget_mb: Option<u64>,
}

/// Everything the header says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub version: &'static str,
    pub commit: &'static str,
    pub game: GameBuild,
    pub system: System,
    pub gpus: Vec<Gpu>,
}

/// The header's lines in order, each with its level.
pub fn lines(facts: &Facts) -> Vec<(Level, String)> {
    let mut lines = vec![
        (
            Level::Info,
            format!(
                "ACEvoPerf {}, built from commit {}",
                facts.version, facts.commit
            ),
        ),
        game_line(&facts.game),
        system_line(&facts.system),
    ];
    let under_wine = matches!(facts.system, System::Wine { .. });
    if facts.gpus.is_empty() {
        lines.push((Level::Warning, "no GPU listed by DXGI".to_owned()));
    }
    for gpu in &facts.gpus {
        lines.push((Level::Info, gpu_line(gpu, under_wine)));
    }
    lines
}

fn game_line(game: &GameBuild) -> (Level, String) {
    match game {
        GameBuild::Known { name, stamp } => (
            Level::Info,
            format!("game build {name}, exe stamp {stamp:#010X}"),
        ),
        GameBuild::Unknown { stamp } => (
            Level::Warning,
            format!(
                "unknown game build, exe stamp {stamp:#010X}, so every patch stands down and DirectStorage only passes through"
            ),
        ),
        GameBuild::Unread { error } => (
            Level::Warning,
            format!("could not read the game's build stamp, {error}"),
        ),
    }
}

fn system_line(system: &System) -> (Level, String) {
    match system {
        System::Windows {
            major,
            minor,
            build,
        } => {
            // Windows 11 still reports itself as 10.0, so its build tells them apart.
            let name = match (major, minor) {
                (10, 0) if *build >= 22_000 => "Windows 11".to_owned(),
                (10, 0) => "Windows 10".to_owned(),
                _ => format!("Windows {major}.{minor}"),
            };
            (
                Level::Info,
                format!("{name}, version {major}.{minor}.{build}"),
            )
        }
        System::Wine { version, host } => {
            let text = match (version, host) {
                (Some(version), Some(host)) => format!("Wine {version} on {host}"),
                (Some(version), None) => format!("Wine {version}"),
                (None, Some(_) | None) => "Wine, version unknown".to_owned(),
            };
            (Level::Info, text)
        }
        System::Unknown => (Level::Warning, "system unknown".to_owned()),
    }
}

fn gpu_line(gpu: &Gpu, under_wine: bool) -> String {
    let driver = gpu.driver.map_or_else(
        || "unknown".to_owned(),
        |[a, b, c, d]| format!("{a}.{b}.{c}.{d}"),
    );
    let budget = gpu
        .budget_mb
        .map_or_else(|| "unknown".to_owned(), |budget| format!("{budget} MB"));
    let mut line = format!(
        "GPU {}, driver {driver}, video memory budget {budget}",
        gpu.name
    );
    if under_wine {
        line.push_str(", read through Proton's translation of DXGI, so the budget is not trusted");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            version: "0.5.0",
            commit: "abc1234",
            game: GameBuild::Known {
                name: "0.10.1+release.112",
                stamp: 0x6B1B_DFE2,
            },
            system: System::Windows {
                major: 10,
                minor: 0,
                build: 26_300,
            },
            gpus: vec![
                Gpu {
                    name: "NVIDIA GeForce RTX 3060 Laptop GPU".to_owned(),
                    driver: Some([32, 0, 15, 6614]),
                    budget_mb: Some(5226),
                },
                Gpu {
                    name: "AMD Radeon(TM) Graphics".to_owned(),
                    driver: None,
                    budget_mb: None,
                },
            ],
        }
    }

    #[test]
    fn the_header_names_the_mod_the_game_the_system_and_each_gpu() {
        assert_eq!(
            lines(&facts()),
            vec![
                (Level::Info, "ACEvoPerf 0.5.0, built from commit abc1234".to_owned()),
                (
                    Level::Info,
                    "game build 0.10.1+release.112, exe stamp 0x6B1BDFE2".to_owned()
                ),
                (Level::Info, "Windows 11, version 10.0.26300".to_owned()),
                (
                    Level::Info,
                    "GPU NVIDIA GeForce RTX 3060 Laptop GPU, driver 32.0.15.6614, video memory budget 5226 MB"
                        .to_owned()
                ),
                (
                    Level::Info,
                    "GPU AMD Radeon(TM) Graphics, driver unknown, video memory budget unknown"
                        .to_owned()
                ),
            ]
        );
    }

    #[test]
    fn windows_is_named_by_its_build() {
        for (major, minor, build, text) in [
            (10, 0, 22_000, "Windows 11, version 10.0.22000"),
            (10, 0, 21_999, "Windows 10, version 10.0.21999"),
            (6, 3, 9600, "Windows 6.3, version 6.3.9600"),
        ] {
            let mut facts = facts();
            facts.system = System::Windows {
                major,
                minor,
                build,
            };
            assert_eq!(lines(&facts)[2], (Level::Info, text.to_owned()));
        }
    }

    #[test]
    fn under_wine_the_system_is_wine_and_its_host() {
        for (version, host, text) in [
            (
                Some("9.0"),
                Some("Linux 6.12.1"),
                "Wine 9.0 on Linux 6.12.1",
            ),
            (Some("9.0"), None, "Wine 9.0"),
            (None, None, "Wine, version unknown"),
        ] {
            let mut facts = facts();
            facts.system = System::Wine {
                version: version.map(str::to_owned),
                host: host.map(str::to_owned),
            };
            assert_eq!(lines(&facts)[2], (Level::Info, text.to_owned()));
        }
    }

    #[test]
    fn under_wine_every_gpu_line_says_its_budget_is_not_trusted() {
        let mut facts = facts();
        facts.system = System::Wine {
            version: Some("9.0".to_owned()),
            host: None,
        };
        assert_eq!(
            lines(&facts)[3],
            (
                Level::Info,
                "GPU NVIDIA GeForce RTX 3060 Laptop GPU, driver 32.0.15.6614, video memory budget 5226 MB, read through Proton's translation of DXGI, so the budget is not trusted"
                    .to_owned()
            )
        );
        assert!(lines(&facts)[4].1.ends_with("so the budget is not trusted"));
    }

    #[test]
    fn an_unknown_game_or_system_or_no_gpu_is_a_warning() {
        let mut facts = facts();
        facts.game = GameBuild::Unknown { stamp: 0x1234 };
        facts.system = System::Unknown;
        facts.gpus.clear();
        assert_eq!(
            lines(&facts)[1..],
            [
                (
                    Level::Warning,
                    "unknown game build, exe stamp 0x00001234, so every patch stands down and DirectStorage only passes through"
                        .to_owned()
                ),
                (Level::Warning, "system unknown".to_owned()),
                (Level::Warning, "no GPU listed by DXGI".to_owned()),
            ]
        );
    }

    #[test]
    fn a_stamp_that_cannot_be_read_says_why() {
        let mut facts = facts();
        facts.game = GameBuild::Unread {
            error: "the file does not start with MZ".to_owned(),
        };
        assert_eq!(
            lines(&facts)[1],
            (
                Level::Warning,
                "could not read the game's build stamp, the file does not start with MZ".to_owned()
            )
        );
    }
}

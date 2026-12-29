//! The experiment file a development build reads at setup,
//! `acevo_experiment.txt` in `%LOCALAPPDATA%\ACEvoPerf`, as `key = value`
//! lines.

use std::ops::RangeInclusive;

/// The tile pool sizes an experiment may ask for, in MB.
const TILE_POOL_SIZES: RangeInclusive<i32> = 256..=8192;

/// What one launch changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Experiment {
    /// The size the game makes its tile pool at, instead of its own.
    pub tile_pool_mb: Option<i32>,
    /// The lines that were not understood, as written.
    pub ignored: Vec<String>,
}

/// Reads an experiment file's text. Blank lines and lines starting with `#`
/// are skipped, and any other line not understood is kept in `ignored`.
pub fn parse(text: &str) -> Experiment {
    let mut experiment = Experiment::default();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let understood = match line
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            Some(("tile_pool_mb", value)) => match value.parse::<i32>() {
                Ok(size) if TILE_POOL_SIZES.contains(&size) => {
                    experiment.tile_pool_mb = Some(size);
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if !understood {
            experiment.ignored.push(line.to_owned());
        }
    }
    experiment
}

impl Experiment {
    /// The log line saying what the launch changes.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(size) = self.tile_pool_mb {
            parts.push(format!("tile pool {size} MB"));
        }
        if !self.ignored.is_empty() {
            parts.push(format!("ignored {}", self.ignored.join(", ")));
        }
        if parts.is_empty() {
            "experiment: none, the game's own sizes".to_owned()
        } else {
            format!("experiment: {}", parts.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_changes_nothing() {
        assert_eq!(parse(""), Experiment::default());
    }

    #[test]
    fn a_tile_pool_size_is_read() {
        let experiment = parse("tile_pool_mb = 1280\n");
        assert_eq!(
            experiment,
            Experiment {
                tile_pool_mb: Some(1280),
                ignored: Vec::new(),
            }
        );
    }

    #[test]
    fn comments_blank_lines_and_spaces_are_skipped() {
        let experiment = parse("# launch 3 of 5\n\n   tile_pool_mb=1280   \r\n");
        assert_eq!(experiment.tile_pool_mb, Some(1280));
        assert_eq!(experiment.ignored, Vec::<String>::new());
    }

    #[test]
    fn a_size_outside_256_to_8192_mb_is_ignored_and_named() {
        let experiment = parse("tile_pool_mb = 64\n");
        assert_eq!(experiment.tile_pool_mb, None);
        assert_eq!(experiment.ignored, ["tile_pool_mb = 64"]);
        assert_eq!(parse("tile_pool_mb = 8192").tile_pool_mb, Some(8192));
        assert_eq!(parse("tile_pool_mb = 256").tile_pool_mb, Some(256));
        assert_eq!(parse("tile_pool_mb = 8193").tile_pool_mb, None);
    }

    #[test]
    fn unknown_keys_and_values_are_ignored_and_named() {
        let experiment = parse("tile_pool = 1280\ntile_pool_mb = maybe\nnonsense\n");
        assert_eq!(
            experiment.ignored,
            ["tile_pool = 1280", "tile_pool_mb = maybe", "nonsense"]
        );
        assert_eq!(
            experiment,
            Experiment {
                ignored: experiment.ignored.clone(),
                ..Experiment::default()
            }
        );
    }

    #[test]
    fn the_description_names_what_applies() {
        assert_eq!(
            Experiment::default().describe(),
            "experiment: none, the game's own sizes"
        );
        let experiment = parse("tile_pool_mb = 1280\nx = 1");
        assert_eq!(
            experiment.describe(),
            "experiment: tile pool 1280 MB, ignored x = 1"
        );
    }
}

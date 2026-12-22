//! What a frame's runs showed, as a table and a verdict.

/// How far two runs' picture of the same thing lie apart, in texels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    /// The texels that differ at all.
    pub any: usize,
    /// The ones whose difference shows.
    pub shown: usize,
}

impl Difference {
    /// The widest of several, or nothing where a run lacks the picture.
    pub fn widest(all: &[Option<Difference>]) -> Option<Difference> {
        let all: Option<Vec<Difference>> = all.iter().copied().collect();
        all?.into_iter().max_by_key(|one| (one.shown, one.any))
    }

    /// The narrowest of several, or nothing where a run lacks the picture.
    pub fn narrowest(all: &[Option<Difference>]) -> Option<Difference> {
        let all: Option<Vec<Difference>> = all.iter().copied().collect();
        all?.into_iter().min_by_key(|one| (one.shown, one.any))
    }
}

/// One picture held against the game's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub texels: usize,
    /// Two runs of the game's own shaders against each other, or nothing
    /// where only one of them has the picture.
    pub noise: Option<Difference>,
    /// The swapped shader against the game's.
    pub changed: Option<Difference>,
}

/// The texels of the depth picture that differ from a run with nothing
/// hidden, so something is missing there. Nothing where a run has no such
/// picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lost {
    pub by_the_game: Option<usize>,
    pub by_the_swapped: Option<usize>,
}

/// The GPU's time for the frame in milliseconds, once a round.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Times {
    pub game: Vec<f64>,
    pub swapped: Vec<f64>,
}

/// A line of the player's times that does not read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {0} of the player's times does not read")]
pub struct BadTimes(usize);

/// Everything one frame showed.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub rows: Vec<Row>,
    pub lost: Lost,
    pub times: Times,
    /// The pictures with several samples a texel, which are not compared.
    pub left_out: usize,
}

impl Times {
    /// Reads `times.csv`.
    pub fn read(text: &str) -> Result<Times, BadTimes> {
        let mut times = Times::default();
        let mut lines = text.lines();
        if lines.next() != Some("swapped,ms") {
            return Err(BadTimes(1));
        }
        for (index, line) in lines.enumerate() {
            let bad = || BadTimes(index + 2);
            let (side, ms) = line.split_once(',').ok_or_else(bad)?;
            let ms = ms.parse().ok().ok_or_else(bad)?;
            match side {
                "0" => times.game.push(ms),
                "1" => times.swapped.push(ms),
                _ => return Err(bad()),
            }
        }
        Ok(times)
    }
}

/// The middle of the times, which a round slowed by something else does not
/// move.
fn median(times: &[f64]) -> Option<f64> {
    let mut times = times.to_vec();
    times.sort_by(f64::total_cmp);
    let upper = *times.get(times.len() / 2)?;
    let lower = *times.get(times.len().checked_sub(1)? / 2)?;
    Some(f64::midpoint(lower, upper))
}

impl Row {
    /// Why the picture fails, or nothing where it passes. Glass, smoke and
    /// mirrors differ a little between any two runs, by an amount that jumps
    /// about, so those may show twice the noise and one texel in ten
    /// thousand. Every other picture has to stay as it is.
    fn failure(&self) -> Option<String> {
        let name = &self.name;
        let (Some(noise), Some(changed)) = (self.noise, self.changed) else {
            return Some(format!("{name} is not in every run"));
        };
        if noise.any == 0 {
            return (changed.any > 0).then(|| {
                format!(
                    "{name} changed, {} texels where two runs of the game agree on every one",
                    changed.any
                )
            });
        }
        let allowed = noise.shown.saturating_mul(2) + self.texels / 10_000;
        (changed.shown > allowed).then(|| {
            format!(
                "{name} changed, {} texels show a difference where the noise allows {allowed}",
                changed.shown
            )
        })
    }

    fn line(&self) -> String {
        let count = |count: Option<usize>| count.map_or("none".to_owned(), |n| n.to_string());
        let line = format!(
            "  {:<41} {:>9} {:>9} {:>9} {:>12}",
            self.name,
            self.texels,
            count(self.changed.map(|changed| changed.any)),
            count(self.changed.map(|changed| changed.shown)),
            count(self.noise.map(|noise| noise.shown)),
        );
        match self.failure() {
            Some(_) => format!("{line}  failed"),
            None => line,
        }
    }
}

impl Report {
    /// Why the frame fails, nothing where it passes.
    pub fn failures(&self) -> Vec<String> {
        let mut failures: Vec<String> = self.rows.iter().filter_map(Row::failure).collect();
        match (self.lost.by_the_game, self.lost.by_the_swapped) {
            (Some(game), Some(swapped)) if swapped > game => failures.push(format!(
                "{swapped} texels of depth are lost where the game loses {game}"
            )),
            (Some(_), Some(_)) => {}
            (None, _) | (_, None) => failures.push(
                "the depth picture is not in every run, so nothing says what is lost".to_owned(),
            ),
        }
        failures
    }

    /// The pictures that differ, then what the frame lost, its times and the
    /// verdict.
    pub fn table(&self) -> String {
        let same = |row: &&Row| row.changed == Some(Difference::default()) && row.noise.is_some();
        let (alike, differ): (Vec<&Row>, Vec<&Row>) = self.rows.iter().partition(same);
        let mut lines = Vec::new();
        if !differ.is_empty() {
            lines.push(format!(
                "  {:<41} {:>9} {:>9} {:>9} {:>12}",
                "picture", "texels", "changed", "shown", "noise shown"
            ));
            lines.extend(differ.into_iter().map(Row::line));
        }
        let left_out = match self.left_out {
            0 => String::new(),
            count => format!(", {count} left out for its several samples a texel"),
        };
        lines.push(format!(
            "  {} pictures, {} the same in every texel{left_out}",
            self.rows.len(),
            alike.len()
        ));
        if let (Some(game), Some(swapped)) = (self.lost.by_the_game, self.lost.by_the_swapped) {
            lines.push(format!(
                "  lost from the depth picture, the game {game} texels, the swapped shader {swapped}"
            ));
        }
        if let (Some(game), Some(swapped)) = (median(&self.times.game), median(&self.times.swapped))
        {
            lines.push(format!(
                "  GPU time, the game {game:.2} ms, the swapped shader {swapped:.2} ms"
            ));
        }
        let failures = self.failures();
        if failures.is_empty() {
            lines.push("  passed".to_owned());
        }
        lines.extend(
            failures
                .iter()
                .map(|failure| format!("  failed, {failure}")),
        );
        lines.push(String::new());
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, noise: (usize, usize), changed: (usize, usize)) -> Row {
        let difference = |(any, shown)| Some(Difference { any, shown });
        Row {
            name: name.to_owned(),
            texels: 1_171_716,
            noise: difference(noise),
            changed: difference(changed),
        }
    }

    fn report(rows: Vec<Row>) -> Report {
        Report {
            rows,
            lost: Lost {
                by_the_game: Some(0),
                by_the_swapped: Some(0),
            },
            times: Times {
                game: vec![26.9, 17.7, 17.5, 17.9],
                swapped: vec![13.4, 13.2, 16.4],
            },
            left_out: 1,
        }
    }

    #[test]
    fn the_times_of_both_sides_are_read() {
        assert_eq!(
            Times::read("swapped,ms\n0,17.5\n1,13.25\n0,18\n").unwrap(),
            Times {
                game: vec![17.5, 18.0],
                swapped: vec![13.25],
            }
        );
        for (text, line) in [
            ("", 1),
            ("ms\n", 1),
            ("swapped,ms\n0,1\n2,1\n", 3),
            ("swapped,ms\n0\n", 2),
            ("swapped,ms\n0,x\n", 2),
        ] {
            assert_eq!(Times::read(text), Err(BadTimes(line)), "{text:?}");
        }
    }

    #[test]
    fn the_widest_and_the_narrowest_go_by_what_shows_first() {
        let difference = |any, shown| Some(Difference { any, shown });
        let all = [difference(9, 1), difference(5, 3), difference(7, 3)];
        assert_eq!(Difference::widest(&all), difference(7, 3));
        assert_eq!(Difference::narrowest(&all), difference(9, 1));
        let one = [difference(2, 0)];
        assert_eq!(Difference::widest(&one), difference(2, 0));
        assert_eq!(Difference::narrowest(&one), difference(2, 0));
    }

    #[test]
    fn a_run_without_the_picture_leaves_nothing_to_say() {
        let there = Some(Difference::default());
        for all in [&[there, None][..], &[None, there], &[]] {
            assert_eq!(Difference::widest(all), None);
            assert_eq!(Difference::narrowest(all), None);
        }
    }

    #[test]
    fn a_picture_the_game_draws_the_same_twice_may_not_change_at_all() {
        assert_eq!(row("depth", (0, 0), (0, 0)).failure(), None);
        assert_eq!(
            row("depth", (0, 0), (1, 0)).failure().unwrap(),
            "depth changed, 1 texels where two runs of the game agree on every one"
        );
    }

    #[test]
    fn a_picture_with_noise_may_show_twice_the_noise_and_one_texel_in_ten_thousand() {
        // 2 x 35 + 117
        assert_eq!(
            row("msaaColor", (88_213, 35), (89_767, 187)).failure(),
            None
        );
        assert_eq!(
            row("msaaColor", (88_213, 35), (100, 188))
                .failure()
                .unwrap(),
            "msaaColor changed, 188 texels show a difference where the noise allows 187"
        );
        assert_eq!(row("mirror_0", (1, 0), (500_000, 117)).failure(), None);
        assert!(row("mirror_0", (1, 0), (500_000, 118)).failure().is_some());
    }

    #[test]
    fn a_picture_only_one_run_has_fails() {
        let mut gone = row("veil", (0, 0), (0, 0));
        gone.changed = None;
        assert_eq!(gone.failure().unwrap(), "veil is not in every run");
        let mut unsure = row("veil", (0, 0), (0, 0));
        unsure.noise = None;
        assert_eq!(unsure.failure().unwrap(), "veil is not in every run");
    }

    #[test]
    fn a_frame_fails_with_its_pictures_and_with_what_it_loses() {
        let mut frame = report(vec![
            row("depth", (0, 0), (0, 0)),
            row("velocity", (0, 0), (14, 14)),
        ]);
        assert_eq!(frame.failures().len(), 1);
        frame.rows.pop();
        assert_eq!(frame.failures(), Vec::<String>::new());
        frame.lost.by_the_swapped = Some(23);
        assert_eq!(
            frame.failures(),
            ["23 texels of depth are lost where the game loses 0"]
        );
        frame.lost.by_the_game = Some(23);
        assert_eq!(frame.failures(), Vec::<String>::new());
        frame.lost.by_the_game = None;
        assert_eq!(
            frame.failures(),
            ["the depth picture is not in every run, so nothing says what is lost"]
        );
    }

    #[test]
    fn the_table_shows_what_differs_and_counts_the_rest() {
        let mut frame = report(vec![
            row("depth", (0, 0), (23, 23)),
            row("csm", (0, 0), (0, 0)),
            row("msaaColor", (79_709, 41), (65_506, 60)),
        ]);
        frame.lost.by_the_swapped = Some(23);
        assert_eq!(
            frame.table(),
            "  picture                                      texels   changed     shown  noise shown\n\
             \x20 depth                                       1171716        23        23            0  failed\n\
             \x20 msaaColor                                   1171716     65506        60           41\n\
             \x20 3 pictures, 1 the same in every texel, 1 left out for its several samples a texel\n\
             \x20 lost from the depth picture, the game 0 texels, the swapped shader 23\n\
             \x20 GPU time, the game 17.80 ms, the swapped shader 13.40 ms\n\
             \x20 failed, depth changed, 23 texels where two runs of the game agree on every one\n\
             \x20 failed, 23 texels of depth are lost where the game loses 0\n"
        );
    }

    #[test]
    fn a_frame_with_nothing_wrong_says_passed() {
        let mut frame = report(vec![row("csm", (0, 0), (0, 0))]);
        frame.left_out = 0;
        frame.times = Times::default();
        assert_eq!(
            frame.table(),
            "  1 pictures, 1 the same in every texel\n\
             \x20 lost from the depth picture, the game 0 texels, the swapped shader 0\n\
             \x20 passed\n"
        );
    }
}

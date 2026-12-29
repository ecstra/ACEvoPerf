//! What the graphics card did in each frame, step by step, from
//! `gpu_steps.csv`. A drive of some minutes has millions of rows, so they are
//! read by hand and each step's name is kept once.

use std::collections::BTreeMap;

use super::SessionError;

pub(super) const FILE: &str = "gpu_steps.csv";

/// The name the game gives the lists a step's draws are split into.
const CHUNK: &str = "drawcallChunk";

/// The steps of the graphics card in the frames of a session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    names: Vec<String>,
    /// For each frame the steps by their number and their milliseconds.
    frames: Vec<BTreeMap<usize, f64>>,
}

impl Card {
    /// The steps of one frame, by its number in the frames the card was read
    /// for.
    pub fn frame(&self, frame: usize) -> impl Iterator<Item = (usize, f64)> {
        let steps = self.frames.get(frame);
        steps.into_iter().flatten().map(|(&step, &ms)| (step, ms))
    }

    /// How long the card worked on a frame.
    pub fn work(&self, frame: usize) -> f64 {
        self.frame(frame).map(|(_, ms)| ms).sum()
    }

    pub fn name(&self, step: usize) -> &str {
        self.names.get(step).map_or("", String::as_str)
    }
}

/// One timed list of commands.
struct Row {
    start: i64,
    gpu_ms: f64,
    queue: usize,
    step: usize,
}

/// Names in the order they came, each with a number of its own.
#[derive(Default)]
struct Names<'a> {
    numbers: BTreeMap<&'a str, usize>,
    names: Vec<String>,
}

impl<'a> Names<'a> {
    fn number(&mut self, name: &'a str) -> usize {
        *self.numbers.entry(name).or_insert_with(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        })
    }
}

/// Reads the steps and gives each to the last of the frames that started at or
/// before it. The last frame ends one usual frame on.
pub(super) fn read(text: &str, starts: &[i64]) -> Result<Card, SessionError> {
    let mut queues = Names::default();
    let mut steps = Names::default();
    let chunk = steps.number(CHUNK);
    let mut rows = Vec::new();
    for (line, number) in text.lines().zip(1..).skip(1) {
        let refused = || SessionError::Row {
            file: FILE,
            line: number,
        };
        // a step's name may have commas of its own and stands in quotes then
        let mut fields = line.splitn(5, ',');
        let mut next = || fields.next().ok_or_else(refused);
        let (start, _end, gpu_ms, queue, step) = (next()?, next()?, next()?, next()?, next()?);
        rows.push(Row {
            start: start.parse().ok().ok_or_else(refused)?,
            gpu_ms: gpu_ms.parse().ok().ok_or_else(refused)?,
            queue: queues.number(queue),
            step: steps.number(step_name(step.trim_matches('"'))),
        });
    }
    rows.sort_by_key(|row| row.start);
    let end = end_of(starts);
    let mut frames = vec![BTreeMap::new(); starts.len()];
    let mut owners: BTreeMap<usize, usize> = BTreeMap::new();
    for row in rows {
        // a chunk counts for the last list before it on its queue that is none
        let step = if row.step == chunk {
            owners.get(&row.queue).copied().unwrap_or(chunk)
        } else {
            owners.insert(row.queue, row.step);
            row.step
        };
        let after = starts.partition_point(|&start| start <= row.start);
        let frame = after.checked_sub(1).and_then(|frame| frames.get_mut(frame));
        if let Some(frame) = frame.filter(|_| row.start < end) {
            *frame.entry(step).or_default() += row.gpu_ms;
        }
    }
    Ok(Card {
        names: steps.names,
        frames,
    })
}

/// Where the last frame ends, which has none after it.
fn end_of(starts: &[i64]) -> i64 {
    let gaps = starts.iter().zip(starts.iter().skip(1));
    let mut gaps: Vec<i64> = gaps
        .map(|(start, next)| next.saturating_sub(*start))
        .collect();
    gaps.sort_unstable();
    let usual = gaps.get(gaps.len() / 2).copied().unwrap_or_default();
    starts
        .last()
        .map_or(i64::MIN, |last| last.saturating_add(usual))
}

/// The name of a list's step, its copy mark taken off: a trailing `#<n>`
/// or `#<n>.<m>`, a trailing `[<n>]`, or one digit straight after a letter.
/// A name that is nothing but its mark stays whole.
fn step_name(name: &str) -> &str {
    match hash_mark(name)
        .or_else(|| bracket_mark(name))
        .or_else(|| letter_digit_mark(name))
    {
        Some(step) if !step.is_empty() => step,
        _ => name,
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn hash_mark(name: &str) -> Option<&str> {
    let (step, mark) = name.rsplit_once('#')?;
    let numbered = match mark.split_once('.') {
        Some((copy, part)) => is_number(copy) && is_number(part),
        None => is_number(mark),
    };
    numbered.then(|| step.trim_end())
}

fn bracket_mark(name: &str) -> Option<&str> {
    let (step, copy) = name.strip_suffix(']')?.rsplit_once('[')?;
    is_number(copy).then_some(step)
}

fn letter_digit_mark(name: &str) -> Option<&str> {
    let step = name.strip_suffix(|last: char| last.is_ascii_digit())?;
    step.ends_with(|last: char| last.is_ascii_alphabetic())
        .then_some(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "start_counter,end_counter,gpu_ms,queue,step\n";

    /// The steps of one frame by name.
    fn steps(card: &Card, frame: usize) -> Vec<(&str, f64)> {
        card.frame(frame)
            .map(|(step, ms)| (card.name(step), ms))
            .collect()
    }

    #[test]
    fn each_step_counts_for_the_last_frame_that_started_before_it() {
        // out of order, as the queues hand them back
        let text = format!(
            "{HEADER}205,206,1.5,q1,shadows #1\n99,100,9.0,q1,early\n100,101,2.0,q1,shadows #0\n\
             199,204,0.5,q2,\"triangles, main\"\n299,310,1.0,q1,AO\n300,310,4.0,q1,late\n"
        );
        let card = read(&text, &[100, 200]).unwrap();
        assert_eq!(
            steps(&card, 0),
            [("shadows", 2.0), ("triangles, main", 0.5)]
        );
        assert_eq!(steps(&card, 1), [("shadows", 1.5), ("AO", 1.0)]);
        assert!((card.work(0) - 2.5).abs() < 1e-9);
        assert_eq!(steps(&card, 2), []);
        assert_eq!(card.name(99), "");
    }

    #[test]
    fn the_last_frame_ends_one_usual_frame_on() {
        assert_eq!(end_of(&[0, 100, 300, 600, 1000, 1500]), 1800);
        assert_eq!(end_of(&[]), i64::MIN);
    }

    #[test]
    fn a_row_that_does_not_read_names_its_line() {
        for row in ["1,2,3,q1", "x,2,3,q1,AO", "1,2,x,q1,AO"] {
            let text = format!("{HEADER}1,2,3,q1,AO\n{row}\n");
            let error = read(&text, &[0]).unwrap_err().to_string();
            assert_eq!(
                error,
                "gpu_steps.csv line 3 is cut short or no row of numbers"
            );
        }
    }

    #[test]
    fn a_copy_mark_comes_off_the_name() {
        for (name, step) in [
            ("postProcessingUpdate #1", "postProcessingUpdate"),
            ("volumetrics#0", "volumetrics"),
            ("convolutionCommandList1", "convolutionCommandList"),
            (
                "renderState.beforeRenderUploadCommandLists[0]",
                "renderState.beforeRenderUploadCommandLists",
            ),
            ("drawcallChunk #1.12", "drawcallChunk"),
            ("csm 0cmdlist #1", "csm 0cmdlist"),
            ("tileCulling#10", "tileCulling"),
        ] {
            assert_eq!(step_name(name), step, "{name}");
        }
    }

    #[test]
    fn digits_that_are_no_copy_mark_stay() {
        for name in [
            "reflectionProbe realtimeCubemap 0,1",
            "renderTargetOpen for backbuffer 0",
            "csm 0cmdlist",
            "unnamed list 3",
            "tileCulling",
            "#3",
            "[2]",
            "x[]",
            "list #",
            "chunk #1.",
            "7",
        ] {
            assert_eq!(step_name(name), name);
        }
    }

    #[test]
    fn a_chunk_counts_for_the_step_before_it_on_its_own_queue() {
        let rows = [
            (5, "q1", "drawcallChunk #0.0"),
            (10, "q1", "ZPrepass dynamic #0"),
            (30, "q1", "drawcallChunk #0.1"),
            (20, "q1", "drawcallChunk #0.0"),
            (25, "q2", "drawcallChunk #0.5"),
            (40, "q1", "LBuffer Opaque #1"),
            (50, "q1", "drawcallChunk #1.2"),
            (45, "q2", "AO #1"),
            (55, "q2", "drawcallChunk #1.3"),
        ];
        let rows = rows.map(|(start, queue, step)| format!("{start},{start},1.0,{queue},{step}\n"));
        let card = read(&format!("{HEADER}{}", rows.concat()), &[0, 1000]).unwrap();
        assert_eq!(
            steps(&card, 0),
            [
                ("drawcallChunk", 2.0),
                ("ZPrepass dynamic", 3.0),
                ("LBuffer Opaque", 2.0),
                ("AO", 2.0),
            ]
        );
    }
}

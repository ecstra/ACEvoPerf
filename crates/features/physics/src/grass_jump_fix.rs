//! Keeps cars from being thrown up on grass. The ground beside the road is one
//! large thing to the physics engine, and what a tyre's ray finds on it goes
//! through a list inside of that thing. The game has several threads at it at
//! once, so a tyre now and then read the height another car's ray had just
//! found, metres off, or found no ground at all. It lasted for one step and
//! kicked the car up or let it sink. Here each thread has a list of its own.

pub mod hook;
pub mod places;

use base::log::Feature;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics/grass-jump-fix");

/// Gives each thread its list, where the build is one the mod holds the
/// places of.
pub fn install() {
    match hook::install() {
        Ok(()) => LOG.info(
            "each thread of the physics has its own list for what a tyre finds on the ground",
        ),
        Err(error) => LOG.warning(&format!("{error}, so cars may be thrown up on grass")),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&line(hook::threads()));
}

fn line(threads: u32) -> String {
    match threads {
        0 => "nothing met the ground beside a road".to_owned(),
        1 => "one thread of the game looked for the ground beside a road".to_owned(),
        _ => format!(
            "{threads} threads of the game looked for the ground beside a road, each with a list of its own"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_how_many_threads_had_a_list() {
        for (threads, words) in [
            (0, "nothing met the ground"),
            (1, "one thread of the game looked"),
            (6, "6 threads of the game looked"),
        ] {
            let line = line(threads);
            assert!(line.starts_with(words), "{line}");
        }
    }
}

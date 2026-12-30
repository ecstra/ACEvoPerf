//! The testbench, which drives the game for a test by four keys, each with
//! Ctrl and Shift.
//!
//! - F6 holds the fix under test against the game's own way, in a drive by
//!   turns and in a replay by pictures too.
//! - F7 plays a replay from its start to its end, once for its speed and once
//!   for its pictures, which `acevo-tools replay` holds against another
//!   version's.
//! - F8 jumps about in a replay the same way each time, since a jump loads
//!   more at once than any drive.
//! - F9 has the game save the drive as a replay. It records free roam as it
//!   does the other modes, but has no button there.
//!
//! It can also have the game start as slowly as it does where the graphics
//! driver has lost its finished shaders. Only the mod's own crate depends on
//! this crate, behind its `diag` feature, so a player build never carries it.

pub mod jump_test;
mod loads;
pub mod pairs;
pub mod pass;
pub mod record;
pub mod save_key;
pub mod turns;
pub mod with_and_without;

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, TryLockError};
use std::time::Instant;

use base::log::Feature;
use engine::clock;
use engine::window::{self, Key, Sound};
use game::pools;
use loading::shader_cache::hook as pipelines;
use physics::path_cache::hook as paths;
use rendering::fast_math::hook as sums;

use crate::bench::jump_test::JumpTest;
use crate::bench::pass::{Pass, Run};
use crate::bench::record::{Recorder, Shown};
use crate::bench::save_key::SaveKey;
use crate::bench::with_and_without::WithAndWithout;
use crate::hook::pictures;
use crate::hook::replays::{self, Frame, Playing, Recording, Wish};
use crate::hook::views::{self, Made, Views};

/// The name the testbench's lines carry in the mod's log.
const LOG: Feature = Feature::new("testbench");

/// The keys that together start and stop each test, and save the drive.
const TEST_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F6];
const PASS_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F7];
const JUMP_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F8];
const SAVE_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F9];

/// The fix the first of them holds against the game's own way. The next one
/// that is built takes its place here and in `put_under_test`.
const UNDER_TEST: &str = "the faster math and the kept paths";

struct Bench {
    save: SaveKey,
    jumps: JumpTest,
    pass: Pass,
    test: WithAndWithout,
    /// The writing of the pass or the pairs of pictures under way.
    recorder: Option<Recorder>,
}

/// What is under way, looked at by the game's thread alone, so the lock is
/// never waited on.
static BENCH: Mutex<Bench> = Mutex::new(Bench {
    save: SaveKey::new(),
    jumps: JumpTest::new(),
    pass: Pass::new(),
    test: WithAndWithout::new(),
    recorder: None,
});

/// The launch's session folder, where the passes go.
static SESSION: OnceLock<PathBuf> = OnceLock::new();

/// Watches the keys, where the build is one the mod holds the places of. A
/// pass is written into `session`, and without one nothing of it is kept.
pub fn install(session: Option<PathBuf>) {
    if let Some(session) = session {
        SESSION.get_or_init(|| session);
    }
    if let Err(error) = pictures::install() {
        LOG.warning(&format!("{error}, so a pass keeps no pictures"));
    }
    match replays::install(step) {
        Ok(()) => {
            LOG.info(&format!(
                "Ctrl+Shift+F6 holds the fix under test, {UNDER_TEST}, against the game's own way, F7 with them plays a replay for its speed and its pictures, F8 jumps about in one, and F9 saves the drive as a replay"
            ));
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so no drive can be saved and no replay tested"
        )),
    }
}

/// Has the game draw the views of a headset or of three screens into its
/// window, by the game's own name for them. A renderer asks for them as it is
/// made, so this comes after the parts of the mod that look after that.
pub fn draw_views(name: &str) {
    let views = match name {
        "stereo" => Views::Stereo,
        "triple" => Views::Triple,
        "quad" => Views::Quad,
        other => {
            LOG.warning(&format!("the game has no {other} views"));
            return;
        }
    };
    match views::ask_for(views, renderer_made) {
        Ok(()) => LOG.info(&format!("each renderer is asked for the {name} views")),
        Err(error) => LOG.warning(&format!("{error}, so the game draws one view")),
    }
}

fn renderer_made(made: &Made) {
    LOG.info(&format!(
        "a renderer was made for view mode {:?}, the window had {:?} before, and the app asks for one view, {:?}",
        made.mode, made.before, made.alone
    ));
}

/// Has the graphics driver go without its finished shaders for this launch,
/// which is the slow start a player has whenever it has lost them. It happens
/// at the first shader the mod sees, so not where its kept shaders are left
/// out.
pub fn start_slowly() {
    pipelines::go_without_the_driver_s_store(|gone| {
        if gone {
            LOG.info("the graphics driver goes without its own finished shaders this time");
        } else {
            LOG.warning(
                "the graphics driver kept its own finished shaders, which Windows lets go of only in its developer mode",
            );
        }
    });
}

/// Once a frame, on the game's own thread.
fn step(recording: &Recording, playing: Option<Playing>, frame: &Frame) -> Wish {
    let mut bench = match BENCH.try_lock() {
        Ok(bench) => bench,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Wish::Nothing,
    };
    let now = Instant::now();
    let (saving, saved) = bench
        .save
        .step(now, window::keys_held(&SAVE_KEYS), recording);
    let (jump, jumped) =
        bench
            .jumps
            .step(now, window::keys_held(&JUMP_KEYS), playing, open_loads());
    let answer = bench.pass.step(
        now,
        window::keys_held(&PASS_KEYS),
        playing,
        open_loads(),
        frame.seconds,
    );
    let is_over = bench.pass.is_over();
    note(&mut bench.recorder, &answer, is_over, playing, frame);
    let test = bench
        .test
        .step(now, window::keys_held(&TEST_KEYS), playing, open_loads());
    note_pair(&mut bench.recorder, &test, playing, frame);
    drop(bench);
    if let Some(on) = test.check {
        put_under_test(on);
    }
    let sounds = [
        test.turn.and_then(take_turn),
        test.news.map(tell_of_pair),
        saved.and_then(|news| {
            tell_of_save(news);
            sound_of_save(news)
        }),
        jumped.and_then(|news| {
            tell_of_jumps(news);
            sound_of_jumps(news)
        }),
        answer.news.and_then(|news| {
            tell_of_pass(news);
            sound_of_pass(news)
        }),
    ];
    for sound in sounds.into_iter().flatten() {
        window::play(sound);
    }
    let jump = jump.map_or(Wish::Nothing, |to| Wish::JumpTo(seconds(to)));
    [saving, answer.wish, test.wish, jump]
        .into_iter()
        .find(|&wish| wish != Wish::Nothing)
        .unwrap_or(Wish::Nothing)
}

/// Has the fix under test do its work or leave the game its own way. All else
/// stays on.
fn put_under_test(on: bool) {
    sums::rest(!on);
    paths::rest(!on);
}

/// Turns what is under test on or off. Only the start and the end are heard,
/// so the driver looks for a change in the picture without being told when.
fn take_turn(news: turns::News) -> Option<Sound> {
    let (on, sound) = match news {
        turns::News::Started => (false, Some(Sound::Done)),
        turns::News::Turn { on } => (on, None),
        turns::News::Stopped => (true, Some(Sound::Done)),
        turns::News::Waits => {
            tell_of_turn("waits");
            return None;
        }
    };
    put_under_test(on);
    tell_of_turn(if on { "is on" } else { "is off" });
    sound
}

/// The line `acevo-tools turns` reads, with the counter every recording has.
fn tell_of_turn(what: &str) {
    let counter = clock::performance_counter().unwrap_or_default();
    LOG.info(&format!("the fix under test {what} at {counter}"));
}

/// Hands what the pass has to say of this frame to its writing, which starts
/// and ends with it.
fn note(
    recorder: &mut Option<Recorder>,
    answer: &pass::Answer,
    is_over: bool,
    playing: Option<Playing>,
    frame: &Frame,
) {
    if let Some(pass::News::Started { .. }) = answer.news {
        *recorder = start_writing();
    }
    write(recorder, answer.note, answer.picture, playing, frame);
    if is_over && let Some(pass::News::Played { .. } | pass::News::Stopped { .. }) = answer.news {
        end_writing(recorder);
    }
}

/// The same for the pairs of pictures.
fn note_pair(
    recorder: &mut Option<Recorder>,
    answer: &pairs::Answer,
    playing: Option<Playing>,
    frame: &Frame,
) {
    if let Some(pairs::News::Started { .. }) = answer.news {
        *recorder = start_writing();
    }
    write(recorder, answer.note, answer.picture, playing, frame);
    if let Some(pairs::News::Done | pairs::News::Stopped) = answer.news {
        end_writing(recorder);
    }
}

fn start_writing() -> Option<Recorder> {
    match Recorder::start(SESSION.get()?, pictures::collect) {
        Ok(recorder) => Some(recorder),
        Err(error) => {
            LOG.warning(&format!("the pass has no thread to write it, {error}"));
            None
        }
    }
}

/// Hands on what the frame before showed and asks for this one's picture.
fn write(
    recorder: &mut Option<Recorder>,
    note: Option<Run>,
    picture: Option<u32>,
    playing: Option<Playing>,
    frame: &Frame,
) {
    let Some(writing) = recorder else {
        return;
    };
    if let Some(((run, playing), counter)) = note.zip(playing).zip(clock::performance_counter()) {
        writing.shown(
            run,
            Shown {
                counter,
                at: playing.at,
                camera: frame.camera,
            },
        );
    }
    if let Some(number) = picture {
        pictures::ask(number);
        writing.picture(number);
    }
}

fn end_writing(recorder: &mut Option<Recorder>) {
    let lost = recorder.take().map_or(0, |recorder| recorder.lost());
    if lost > 0 {
        LOG.warning(&format!(
            "{lost} frames or pictures of the pass found no room and are not written"
        ));
    }
}

/// What the log and the driver hear of the pairs of pictures.
fn tell_of_pair(news: pairs::News) -> Sound {
    match news {
        pairs::News::Started { moments } => {
            LOG.info(&format!(
                "the replay stands still at {moments} moments, each kept twice with the fix under test and twice without"
            ));
            Sound::Done
        }
        pairs::News::Done => {
            LOG.info("the pictures and the speed are both done");
            Sound::Done
        }
        pairs::News::Stopped => {
            LOG.warning("the pairs of pictures were stopped");
            Sound::Refused
        }
    }
}

/// The game takes a moment as a 32 bit float, which is exact to a
/// thousandth of a second over the 1,000 s a replay is long at most.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a rounding far below a frame"
)]
fn seconds(moment: f64) -> f32 {
    moment as f32
}

/// The loads the game has open, where the diagnostics hold its pools.
fn open_loads() -> Option<u32> {
    Some(pools::captured()?.texture_streamer()?.unfinished_jobs)
}

/// What the driver hears of a save, since nothing on the screen shows it.
fn sound_of_save(news: save_key::News) -> Option<Sound> {
    match news {
        save_key::News::TakenUp => Some(Sound::Done),
        save_key::News::NothingRecorded | save_key::News::TakenBack => Some(Sound::Refused),
        save_key::News::Asked { .. } | save_key::News::AlreadyAsked => None,
    }
}

/// What the driver hears of a jump test, its start and its end.
fn sound_of_jumps(news: jump_test::News) -> Option<Sound> {
    match news {
        jump_test::News::Started { .. } | jump_test::News::Done { .. } => Some(Sound::Done),
        jump_test::News::NoReplay | jump_test::News::Stopped { .. } => Some(Sound::Refused),
        jump_test::News::Jump { .. } => None,
    }
}

/// What the driver hears of a pass, its start and the end of each run.
fn sound_of_pass(news: pass::News) -> Option<Sound> {
    match news {
        pass::News::Started { .. } | pass::News::Played { .. } => Some(Sound::Done),
        pass::News::NoReplay | pass::News::Stopped { .. } => Some(Sound::Refused),
        pass::News::SetOff { .. } => None,
    }
}

fn tell_of_save(news: save_key::News) {
    match news {
        save_key::News::Asked { seconds } => LOG.info(&format!(
            "asking the game to save the last {seconds:.0} s as a replay"
        )),
        save_key::News::NothingRecorded => {
            LOG.warning("the game has recorded nothing here, so there is nothing to save");
        }
        save_key::News::AlreadyAsked => {
            LOG.info("the game has a replay of its own to save, so this key press is left out");
        }
        save_key::News::TakenUp => {
            LOG.info("the game took the save up, and its own log says whether it was written");
        }
        save_key::News::TakenBack => LOG.warning(
            "the game did not save the replay in 5 s, so the mod takes the save back, and the game's own log says why",
        ),
    }
}

/// Each jump has its line before it is made, so the last line names the one
/// a crash came with.
fn tell_of_jumps(news: jump_test::News) {
    match news {
        jump_test::News::Started { length } => LOG.info(&format!(
            "the jump test starts, {} jumps in a replay of {length:.0} s",
            jump_test::JUMPS
        )),
        jump_test::News::NoReplay => {
            LOG.warning("no replay is playing, so there is nothing to jump about in");
        }
        jump_test::News::Jump {
            number,
            to,
            waited,
            open,
        } => LOG.info(&format!(
            "jump {number} of {} to {to:.1} s, {:.1} s after the last, with {} loads open",
            jump_test::JUMPS,
            waited.as_secs_f64(),
            counted(open)
        )),
        jump_test::News::Stopped { jumps } => {
            LOG.warning(&format!("the jump test was stopped after {jumps} jumps"));
        }
        jump_test::News::Done { jumps } => {
            LOG.info(&format!("the jump test is done, {jumps} jumps made"));
        }
    }
}

fn tell_of_pass(news: pass::News) {
    let name = |run| match run {
        Run::Speed => "speed",
        Run::Pictures => "pictures",
    };
    match news {
        pass::News::Started { length } => LOG.info(&format!(
            "a pass starts in a replay of {length:.0} s, once for its speed and once for its pictures"
        )),
        pass::News::NoReplay => {
            LOG.warning("no replay is playing, so there is no pass to start");
        }
        pass::News::SetOff { run, waited, open } => LOG.info(&format!(
            "the run for the {} sets off after {:.1} s, with {} loads open",
            name(run),
            waited.as_secs_f64(),
            counted(open)
        )),
        pass::News::Played { run } => {
            LOG.info(&format!("the run for the {} is done", name(run)));
        }
        pass::News::Stopped { run, at } => LOG.warning(&format!(
            "the pass was stopped {at:.0} s into the run for the {}",
            name(run)
        )),
    }
}

fn counted(open: Option<u32>) -> String {
    open.map_or_else(
        || "an unknown number of".to_owned(),
        |open| open.to_string(),
    )
}

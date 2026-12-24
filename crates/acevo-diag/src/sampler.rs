//! The memory sampler's thread, which reads the game's video memory and the
//! process's memory four times a second into `acevo_diag.csv`. It only calls
//! into Windows and writes files, so the owner's launch proves it, not a
//! unit test.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::events;
use acevo_core::log::WallClock;
use acevo_hook::dxgi::{self, Adapter};
use acevo_hook::pools::Pools;
use acevo_hook::{clock, process};

use crate::LOG;
use crate::memory::{
    AdapterUse, CSV_HEADER, Sample, VideoMemory, Window, csv_row, megabytes, pick_adapter,
};
use crate::pools::{POOLS_CSV_HEADER, PoolSample, PoolWindow, pools_row};
use crate::streamer::{STREAMER_CSV_HEADER, streamer_row};
use crate::texture_record::{self, TextureRecord};

/// How often the sampler reads.
const PERIOD: Duration = Duration::from_millis(250);

/// Samples between two summary lines in the log, ten seconds' worth.
const SAMPLES_PER_SUMMARY: u32 = 40;

/// Samples between two readings of every texture, a second's worth, as often
/// as the streamer runs a pass.
const SAMPLES_PER_TEXTURE_READING: u32 = 4;

/// The streamer's state while a pass runs.
const RUNNING: u32 = 2;

/// The running sampler. Its owner keeps the sender, so the thread runs until
/// the process ends, and a send or a drop of the sender stops it.
struct Running {
    _stop: SyncSender<()>,
    _thread: JoinHandle<()>,
}

static SAMPLER: OnceLock<Running> = OnceLock::new();

/// Starts the sampler, writing into the session folder `folder`, and points
/// the game's pool sizing at the stub that shows the sampler its pools.
pub fn start(folder: &Path) {
    match acevo_hook::pools::install_capture() {
        Ok(()) => LOG.info("the pools are read from the game's next pool sizing on"),
        Err(error) => LOG.warning(&format!("{error}, so the pools go unread")),
    }
    let path = folder.join("acevo_diag.csv");
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo-diag memory".to_owned())
        .spawn(move || run(&path, &stopped));
    match spawned {
        Ok(thread) => {
            let running = Running {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if SAMPLER.set(running).is_err() {
                LOG.warning("the memory sampler was already running");
            }
        }
        Err(error) => LOG.warning(&format!("could not start the memory sampler, {error}")),
    }
}

fn run(path: &Path, stopped: &Receiver<()>) {
    let mut csv = match File::create(path)
        .and_then(|mut csv| csv.write_all(CSV_HEADER.as_bytes()).map(|()| csv))
    {
        Ok(csv) => csv,
        Err(error) => {
            LOG.warning(&format!(
                "could not create acevo_diag.csv, {error}, so the memory sampler stops"
            ));
            return;
        }
    };
    LOG.info("the memory sampler writes acevo_diag.csv four times a second");
    let mut pools_csv = create_csv(path, "acevo_pools.csv", POOLS_CSV_HEADER);
    let mut streamer_csv = create_csv(path, "acevo_streamer.csv", STREAMER_CSV_HEADER);
    let mut textures = TextureFiles::create(path);
    let mut pool_window = PoolWindow::default();
    let mut waits_in_window = 0_u64;
    let adapters = dxgi::adapters().unwrap_or_else(|error| {
        LOG.warning(&format!("{error}, so video memory goes unread"));
        Vec::new()
    });
    let mut picked: Option<&Adapter> = None;
    let mut window = Window::default();
    let mut samples = 0_u32;
    let mut failure_logged = false;
    loop {
        match stopped.recv_timeout(PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        if picked.is_none() {
            picked = pick(&adapters);
            if let Some(adapter) = picked {
                LOG.info(&format!("video memory read on {}", adapter.name()));
            }
        }
        let (video, shared_mb) = read_video(picked, &mut failure_logged);
        let memory = process::process_memory();
        let sample = Sample {
            counter: clock::performance_counter().unwrap_or_default(),
            at: clock::local_time(),
            video,
            shared_mb,
            commit_mb: memory.map(|memory| megabytes(memory.commit)),
            working_set_mb: memory.map(|memory| megabytes(memory.working_set)),
        };
        if let Err(error) = csv.write_all(csv_row(&sample).as_bytes()) {
            LOG.warning(&format!(
                "acevo_diag.csv stopped taking rows, {error}, so the memory sampler stops"
            ));
            return;
        }
        window.add(video);
        let pools = acevo_hook::pools::captured();
        let tile_waits = events::TILE_POOL_WAITS.take();
        waits_in_window = waits_in_window.saturating_add(tile_waits);
        let pool_sample = PoolSample {
            counter: sample.counter,
            at: sample.at,
            tiles: pools.and_then(|pools| pools.tile_pool()),
            mesh_budget: pools.and_then(|pools| pools.mesh_budget()),
            tile_waits,
            mesh_words: pools.and_then(|pools| pools.mesh_block_words()),
        };
        pool_window.add(pool_sample.tiles);
        if let Some(file) = pools_csv.as_mut()
            && let Err(error) = file.write_all(pools_row(&pool_sample).as_bytes())
        {
            LOG.warning(&format!(
                "acevo_pools.csv stopped taking rows, {error}, so the pools go unwritten"
            ));
            pools_csv = None;
        }
        if let Some(streamer) = pools.and_then(|pools| pools.texture_streamer()) {
            write_streamer(
                &mut streamer_csv,
                &streamer_row(sample.counter, sample.at, &streamer),
            );
        }
        write_textures(&mut textures, samples, pools, sample.at);
        samples += 1;
        if samples == SAMPLES_PER_SUMMARY {
            samples = 0;
            if let Some(line) = window.summary() {
                LOG.info(&line);
            }
            if let Some(line) = pool_window.summary() {
                LOG.info(&line);
            }
            log_tile_waits(std::mem::take(&mut waits_in_window));
            log_texture_entries();
        }
    }
}

/// How often loads found the tile pool full over the last ten seconds, where
/// any did.
fn log_tile_waits(waits: u64) {
    let unread = events::TILE_WAIT_COUNTER_UNREAD.take();
    let longest_ms = events::TILE_WAIT_LONGEST_STOP_MS.take();
    if waits > 0 {
        LOG.info(&format!(
            "tile pool: full for {waits} passes of texture loads waiting on a tile in the last 10 s, frames stood still at most {:.1} s meanwhile, the frame counter unread in {unread}",
            Duration::from_millis(longest_ms).as_secs_f64()
        ));
    }
}

/// What emptying the entries of deleted textures cost over the last ten
/// seconds, so a drive's cost stands apart from a loading screen's.
fn log_texture_entries() {
    let emptied = events::TEXTURE_ENTRIES_EMPTIED.take();
    let longest = events::TEXTURE_ENTRIES_LONGEST_US.take();
    if emptied > 0 {
        LOG.info(&format!(
            "texture entries: {emptied} emptied in the last 10 s, with {longest} microseconds at most spent on it in one frame"
        ));
    }
}

/// Adds every texture to its files once a second. They end with a line in
/// the log at the first row that fails.
fn write_textures(
    files: &mut Option<TextureFiles>,
    samples: u32,
    pools: Option<Pools>,
    at: WallClock,
) {
    if samples.is_multiple_of(SAMPLES_PER_TEXTURE_READING)
        && let (Some(open), Some(pools)) = (files.as_mut(), pools)
        && let Err(error) = open.write(&pools, at)
    {
        LOG.warning(&format!(
            "the textures' files stopped taking rows, {error}, so the textures go unwritten"
        ));
        *files = None;
    }
}

/// The three files with every texture of the streamer.
struct TextureFiles {
    names: File,
    textures: File,
    asks: File,
    record: TextureRecord,
}

impl TextureFiles {
    fn create(beside: &Path) -> Option<TextureFiles> {
        let create = |(name, header)| create_csv(beside, name, header);
        Some(TextureFiles {
            names: create(texture_record::NAMES)?,
            textures: create(texture_record::TEXTURES)?,
            asks: create(texture_record::ASKS)?,
            record: TextureRecord::default(),
        })
    }

    /// Adds a reading, unless a pass of the streamer runs or ran meanwhile.
    fn write(&mut self, pools: &Pools, at: WallClock) -> std::io::Result<()> {
        let before = pools.texture_streamer().filter(|now| now.state != RUNNING);
        let read = pools.streamed_textures().zip(pools.texture_asks());
        let after = pools.texture_streamer().filter(|now| now.state != RUNNING);
        let still = before.zip(after).is_some_and(|(before, after)| {
            (before.asked, before.granted, before.granted_tiles)
                == (after.asked, after.granted, after.granted_tiles)
        });
        let Some((textures, asks)) = read.filter(|_| still) else {
            return Ok(());
        };
        let rows = self.record.rows(at, &textures, &asks);
        self.names.write_all(rows.names.as_bytes())?;
        self.textures.write_all(rows.textures.as_bytes())?;
        self.asks.write_all(rows.asks.as_bytes())
    }
}

/// Adds a row to the texture streamer's file, which ends with a line in the
/// log at the first row that fails.
fn write_streamer(csv: &mut Option<File>, row: &str) {
    if let Some(file) = csv.as_mut()
        && let Err(error) = file.write_all(row.as_bytes())
    {
        LOG.warning(&format!(
            "acevo_streamer.csv stopped taking rows, {error}, so the texture streamer goes unwritten"
        ));
        *csv = None;
    }
}

/// A file with its header beside the sampler's own, or None with a line in
/// the log where it could not be made.
fn create_csv(beside: &Path, name: &str, header: &str) -> Option<File> {
    match File::create(beside.with_file_name(name))
        .and_then(|mut csv| csv.write_all(header.as_bytes()).map(|()| csv))
    {
        Ok(csv) => Some(csv),
        Err(error) => {
            LOG.warning(&format!(
                "could not create {name}, {error}, so it goes unwritten"
            ));
            None
        }
    }
}

/// The adapter the game uses, once it uses one.
fn pick(adapters: &[Adapter]) -> Option<&Adapter> {
    let uses: Vec<AdapterUse> = adapters
        .iter()
        .map(|adapter| AdapterUse {
            software: adapter.is_software(),
            used_bytes: adapter.local().map_or(0, |info| info.used),
        })
        .collect();
    pick_adapter(&uses).and_then(|index| adapters.get(index))
}

/// The picked adapter's video memory and shared memory. The first failed
/// read is logged, and a failed value stays empty in the row.
fn read_video(
    picked: Option<&Adapter>,
    failure_logged: &mut bool,
) -> (Option<VideoMemory>, Option<u64>) {
    let Some(adapter) = picked else {
        return (None, None);
    };
    let local = adapter.local();
    let shared = adapter.non_local();
    if !*failure_logged && let Some(error) = local.as_ref().err().or(shared.as_ref().err()) {
        LOG.warning(&format!("{error}, so that value stays empty"));
        *failure_logged = true;
    }
    let video = local.ok().map(|info| VideoMemory {
        used_mb: megabytes(info.used),
        budget_mb: megabytes(info.budget),
    });
    (video, shared.ok().map(|info| megabytes(info.used)))
}

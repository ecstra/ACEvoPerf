//! The memory sampler's thread, which reads the game's video memory and the
//! process's memory four times a second into `acevo_diag.csv`. It only calls
//! into Windows and writes files, so a launch of the game proves it, not a
//! unit test.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use base::events;
use base::log::WallClock;
use engine::dxgi::{self, Adapter};
use engine::{clock, process};
use game::pools::Pools;
use terrain::culling::hook::{self as ground_tiles, GroundTiles};
use terrain::streaming::hook::{self as ground_detail, Question};

use crate::hook::menu_pictures;
use crate::record::LOG;
use crate::record::ground_record::{self, GroundRecord, Piece, Refused};
use crate::record::memory::{
    AdapterUse, CSV_HEADER, Sample, VideoMemory, Window, csv_row, megabytes, pick_adapter,
};
use crate::record::menu_pictures::{MENU_PICTURES, menu_pictures_row};
use crate::record::passes::{RECORDING, recording_rows};
use crate::record::pools::{POOLS_CSV_HEADER, PoolSample, PoolWindow, pools_row};
use crate::record::streamer::{STREAMER_CSV_HEADER, streamer_row};
use crate::record::texture_record::{self, TextureRecord};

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
    match game::pools::install_capture() {
        Ok(()) => LOG.info("the pools are read from the game's next pool sizing on"),
        Err(error) => LOG.warning(&format!("{error}, so the pools go unread")),
    }
    match menu_pictures::install_capture() {
        Ok(()) => LOG.info("the menu's pictures are read from the menu's next frame on"),
        Err(error) => LOG.warning(&format!("{error}, so the menu's pictures go unread")),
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
    let mut menu_csv = create_csv(path, MENU_PICTURES.0, MENU_PICTURES.1);
    let mut recording_csv = create_csv(path, RECORDING.0, RECORDING.1);
    let mut textures = TextureFiles::create(path);
    let mut ground = GroundFiles::create(path);
    if ground.is_some() {
        watch_ground();
    }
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
        let pools = game::pools::captured();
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
        write_pools(&mut pools_csv, &pool_sample);
        if let Some(streamer) = pools.and_then(|pools| pools.texture_streamer()) {
            write_streamer(
                &mut streamer_csv,
                &streamer_row(sample.counter, sample.at, &streamer),
            );
        }
        write_menu_pictures(&mut menu_csv, sample.counter, sample.at);
        write_recording(&mut recording_csv, sample.counter, sample.at);
        write_textures(&mut textures, samples, pools, sample.at);
        write_ground(&mut ground, samples, pools, sample.at);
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

/// Adds the ground and the roads around the camera to their files once a
/// second. They end with a line in the log at the first row that fails.
fn write_ground(
    files: &mut Option<GroundFiles>,
    samples: u32,
    pools: Option<Pools>,
    at: WallClock,
) {
    if samples.is_multiple_of(SAMPLES_PER_TEXTURE_READING)
        && let (Some(open), Some(pools)) = (files.as_mut(), pools)
        && let Err(error) = open.write(&pools, at)
    {
        LOG.warning(&format!(
            "the ground's files stopped taking rows, {error}, so the ground goes unwritten"
        ));
        *files = None;
    }
}

/// The game's thread adds to it and never waits, and the sampler holds it
/// only to take a frame out.
static GROUND: Mutex<GroundRecord> = Mutex::new(GroundRecord::new());

/// Has the ground's pieces heard from now on, once a feature takes them.
fn watch_ground() {
    let first = [
        ground_tiles::watch(on_drawn),
        ground_detail::watch(on_refused),
    ];
    if first.contains(&false) {
        LOG.warning("the ground's pieces were already watched");
    }
}

fn on_refused(question: &Question<'_>) {
    let width = 32.0 * f32::from(1_u16 << question.level.min(8));
    let corner = |place: i32| i16::try_from(place).map(|place| f32::from(place) * width);
    if let (Ok(mut ground), Ok(x), Ok(z)) =
        (GROUND.try_lock(), corner(question.x), corner(question.z))
    {
        ground.refuse(Refused {
            piece: Piece {
                level: question.level,
                x,
                z,
            },
            loaded: question.loaded,
        });
    }
}

fn on_drawn(tiles: &mut GroundTiles<'_>) {
    if let Ok(mut ground) = GROUND.try_lock() {
        ground.draw(tiles.iter_mut().map(|tile| Piece {
            level: tile.level,
            x: tile.x,
            z: tile.z,
        }));
    }
}

/// The three files with the ground, the roads and the counts of all models.
struct GroundFiles {
    ground: File,
    roads: File,
    models: File,
}

impl GroundFiles {
    fn create(beside: &Path) -> Option<GroundFiles> {
        let create = |(name, header)| create_csv(beside, name, header);
        Some(GroundFiles {
            ground: create(ground_record::GROUND)?,
            roads: create(ground_record::ROADS)?,
            models: create(ground_record::MODELS)?,
        })
    }

    fn write(&mut self, pools: &Pools, at: WallClock) -> std::io::Result<()> {
        let frame = GROUND.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(frame) = frame {
            self.ground
                .write_all(ground_record::ground_rows(at, &frame).as_bytes())?;
        }
        if let Some((streamer, models)) = pools.mesh_streamer().zip(pools.streamed_models()) {
            self.roads
                .write_all(ground_record::road_rows(at, &models).as_bytes())?;
            self.models
                .write_all(ground_record::models_row(at, &streamer, &models).as_bytes())?;
        }
        Ok(())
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

/// Adds a row to the menu's pictures' file once the game shows a menu. The
/// file ends with a line in the log at the first row that fails.
fn write_menu_pictures(csv: &mut Option<File>, counter: i64, at: WallClock) {
    if let (Some(file), Some(pictures)) = (csv.as_mut(), menu_pictures::now())
        && let Err(error) = file.write_all(menu_pictures_row(counter, at, &pictures).as_bytes())
    {
        LOG.warning(&format!(
            "acevo_menu_pictures.csv stopped taking rows, {error}, so the menu's pictures go unwritten"
        ));
        *csv = None;
    }
}

fn write_pools(csv: &mut Option<File>, sample: &PoolSample) {
    if let Some(file) = csv.as_mut()
        && let Err(error) = file.write_all(pools_row(sample).as_bytes())
    {
        LOG.warning(&format!(
            "acevo_pools.csv stopped taking rows, {error}, so the pools go unwritten"
        ));
        *csv = None;
    }
}

fn write_recording(csv: &mut Option<File>, counter: i64, at: WallClock) {
    if let Some(file) = csv.as_mut()
        && let Err(error) = file.write_all(recording_rows(counter, at).as_bytes())
    {
        LOG.warning(&format!(
            "{} stopped taking rows, {error}, so the passes' recording goes unwritten",
            RECORDING.0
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
pub(super) fn pick(adapters: &[Adapter]) -> Option<&Adapter> {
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

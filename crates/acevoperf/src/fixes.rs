//! Every fix of the mod, once. The settings file, the start and the summary
//! all go by this list, and a fix is out of the mod once its line here, its
//! file and its folder are gone.

use std::path::PathBuf;

use engine::dstorage::Core;

use crate::settings::Settings;

/// Where the mod runs.
pub(crate) struct Folders {
    /// The game's, with its exe.
    pub(crate) game: PathBuf,
    /// The mod's own in it, with all it reads and writes.
    pub(crate) own: PathBuf,
}

/// Fixes about the same thing, a crate of their own and a section of the
/// settings file.
pub(crate) struct Group {
    pub(crate) name: &'static str,
    pub(crate) fixes: &'static [Fix],
}

pub(crate) struct Fix {
    /// Its name in its section of the settings file, and in the log behind
    /// the group's.
    pub(crate) name: &'static str,
    /// What a player has from it, as the settings file says it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the text of the settings file is made in a test")
    )]
    pub(crate) does: &'static str,
    start: Start,
    /// Writes what it did into the log as the game exits.
    summary: Option<fn()>,
}

/// How a fix is started.
enum Start {
    Alone(fn()),
    With(fn(&Folders)),
    /// It sets up the game's DirectStorage before the game asks it for
    /// anything.
    AtTheCore(fn(&Core)),
}

const fn fix(name: &'static str, does: &'static str, start: Start, summary: Option<fn()>) -> Fix {
    Fix {
        name,
        does,
        start,
        summary,
    }
}

/// In the order they start in. The game's memory goes first, since the sooner
/// it does the fewer holes Windows' heap gets. Each runs with or without any
/// other, so no switch of the settings file can be a wrong one.
pub(crate) const GROUPS: [Group; 6] = [
    Group {
        name: "loading",
        fixes: &[
            fix(
                "faster-allocator",
                "Faster memory allocator (tracks load many seconds faster)",
                Start::Alone(loading::faster_allocator::install),
                Some(loading::faster_allocator::write_summary),
            ),
            fix(
                "multithreading",
                "Uses more CPU threads for loading (faster loading)",
                Start::Alone(loading::multithreading::install),
                None,
            ),
            fix(
                "shader-cache",
                "Keeps compiled shaders (no long wait at startup)",
                Start::With(|folders| loading::shader_cache::install(&folders.own)),
                Some(loading::shader_cache::write_summary),
            ),
            fix(
                "async-car-unload",
                "Removes other players' cars in the background (fewer stutters online)",
                Start::Alone(loading::async_car_unload::install),
                Some(loading::async_car_unload::write_summary),
            ),
        ],
    },
    Group {
        name: "terrain",
        fixes: &[
            fix(
                "culling",
                "Skips terrain hidden behind hills (more FPS)",
                Start::With(|folders| terrain::culling::install(&folders.game)),
                Some(terrain::culling::write_summary),
            ),
            fix(
                "streaming",
                "Loads full detail only around the car (much less VRAM)",
                Start::With(|folders| terrain::streaming::install(&folders.game)),
                Some(terrain::streaming::write_summary),
            ),
            fix(
                "vram-guard",
                "Waits for free VRAM before loading more (no sudden blur)",
                Start::Alone(terrain::vram_guard::install),
                Some(terrain::vram_guard::write_summary),
            ),
            fix(
                "preload",
                "Loads everything before the drive starts (no pop-in at the start)",
                Start::Alone(terrain::preload::install),
                Some(terrain::preload::write_summary),
            ),
            fix(
                "async-unload",
                "Unloads old terrain in the background (fewer stutters)",
                Start::Alone(terrain::async_unload::install),
                Some(terrain::async_unload::write_summary),
            ),
            fix(
                "road-cache",
                "Keeps nearby roads loaded (no missing road when you get back in your car)",
                Start::Alone(terrain::road_cache::install),
                Some(terrain::road_cache::write_summary),
            ),
        ],
    },
    Group {
        name: "textures",
        fixes: &[
            fix(
                "visible-first",
                "Loads what you are looking at first (less blur)",
                Start::Alone(textures::visible_first::install),
                Some(textures::visible_first::write_summary),
            ),
            fix(
                "faster-streaming",
                "Checks for blurry textures 4x as often (signs and roads get sharp sooner)",
                Start::Alone(textures::faster_streaming::install),
                Some(textures::faster_streaming::write_summary),
            ),
            fix(
                "thumbnail-cleanup",
                "Unloads car thumbnails after use (frees VRAM, the map opens faster)",
                Start::Alone(textures::thumbnail_cleanup::install),
                Some(textures::thumbnail_cleanup::write_summary),
            ),
            fix(
                "smaller-logos",
                "Loads car brand logos at the size you see (near instant)",
                Start::Alone(textures::smaller_logos::install),
                Some(textures::smaller_logos::write_summary),
            ),
        ],
    },
    Group {
        name: "vram",
        fixes: &[
            fix(
                "settings-change-fix",
                "Textures stay sharp after changing graphics settings",
                Start::Alone(vram::settings_change_fix::install),
                None,
            ),
            fix(
                "free-unused-buffers",
                "Clears buffers DirectStorage never uses (frees VRAM)",
                Start::AtTheCore(vram::free_unused_buffers::install),
                None,
            ),
            fix(
                "mesh-packing",
                "Packs small meshes together (less VRAM, more detailed scenery)",
                Start::Alone(vram::mesh_packing::install),
                Some(vram::mesh_packing::write_summary),
            ),
            fix(
                "gradual-cleanup",
                "Frees old VRAM bit by bit (no stutter every second)",
                Start::Alone(vram::gradual_cleanup::install),
                Some(vram::gradual_cleanup::write_summary),
            ),
            fix(
                "gpu-crash-fix",
                "Fixes a GPU crash of the game (keep this on)",
                Start::Alone(vram::gpu_crash_fix::install),
                Some(vram::gpu_crash_fix::write_summary),
            ),
            fix(
                "batched-uploads",
                "Uploads textures in small batches (fewer stutters)",
                Start::Alone(vram::batched_uploads::install),
                Some(vram::batched_uploads::write_summary),
            ),
            fix(
                "exit-freeze-fix",
                "Fixes a freeze of the game when leaving free roam (keep this on)",
                Start::Alone(vram::exit_freeze_fix::install),
                Some(vram::exit_freeze_fix::write_summary),
            ),
        ],
    },
    Group {
        name: "rendering",
        fixes: &[
            fix(
                "occlusion-culling",
                "Skips objects hidden behind others (more FPS)",
                Start::Alone(rendering::occlusion_culling::install),
                None,
            ),
            fix(
                "triangle-culling",
                "Skips triangles you can't see (more FPS in forests and towns)",
                Start::Alone(rendering::triangle_culling::install),
                Some(rendering::triangle_culling::write_summary),
            ),
            fix(
                "vertex-reuse",
                "Handles identical vertices only once (more FPS near fields and plants)",
                Start::Alone(rendering::vertex_reuse::install),
                Some(rendering::vertex_reuse::write_summary),
            ),
            fix(
                "cheaper-mirrors",
                "Updates mirrors less often in chase cam (more FPS)",
                Start::Alone(rendering::cheaper_mirrors::install),
                Some(rendering::cheaper_mirrors::write_summary),
            ),
            fix(
                "cloud-reuse",
                "Keeps the clouds when the camera changes (no FPS drop)",
                Start::Alone(rendering::cloud_reuse::install),
                Some(rendering::cloud_reuse::write_summary),
            ),
            fix(
                "multithreading",
                "Uses more CPU threads (more FPS when the CPU is the limit)",
                Start::Alone(rendering::multithreading::install),
                Some(rendering::multithreading::write_summary),
            ),
            fix(
                "better-ao",
                "Better ambient occlusion (no dark ghosting around moving objects)",
                Start::Alone(rendering::better_ao::install),
                None,
            ),
            fix(
                "faster-ui",
                "Faster HUD, map and menus (more FPS on the map, fewer stutters when you pause)",
                Start::Alone(rendering::faster_ui::install),
                Some(rendering::faster_ui::write_summary),
            ),
            fix(
                "fast-math",
                "Faster math for everything that moves (more FPS when the CPU is the limit)",
                Start::Alone(rendering::fast_math::install),
                None,
            ),
            fix(
                "async-submit",
                "Sends frames to the GPU on an extra thread (more FPS when the CPU is the limit)",
                Start::Alone(rendering::async_submit::install),
                Some(rendering::async_submit::write_summary),
            ),
        ],
    },
    Group {
        name: "physics",
        fixes: &[
            fix(
                "interpolation",
                "Smooth motion between physics steps (road and traffic stop shaking)",
                Start::Alone(physics::interpolation::install),
                Some(physics::interpolation::write_summary),
            ),
            fix(
                "traffic-jump-fix",
                "Traffic no longer jumps when it gets close",
                Start::Alone(physics::traffic_jump_fix::install),
                Some(physics::traffic_jump_fix::write_summary),
            ),
            fix(
                "traffic-smoothing",
                "Smooth traffic on online servers (cars stop jerking forward)",
                Start::Alone(physics::traffic_smoothing::install),
                Some(physics::traffic_smoothing::write_summary),
            ),
            fix(
                "grass-jump-fix",
                "Cars no longer get thrown into the air on grass",
                Start::Alone(physics::grass_jump_fix::install),
                Some(physics::grass_jump_fix::write_summary),
            ),
            fix(
                "path-cache",
                "Remembers the paths people walk on (more FPS when the CPU is the limit)",
                Start::Alone(physics::path_cache::install),
                Some(physics::path_cache::write_summary),
            ),
            fix(
                "idle-sleep",
                "Lets the CPU rest between physics steps (cooler CPU)",
                Start::Alone(physics::idle_sleep::install),
                Some(physics::idle_sleep::write_summary),
            ),
            fix(
                "async-cleanup",
                "Cleans up old collision shapes in the background (fewer stutters)",
                Start::Alone(physics::async_cleanup::install),
                Some(physics::async_cleanup::write_summary),
            ),
            fix(
                "smooth-resume",
                "Loads the HUD smoothly after a pause (no jumping car, no freeze online)",
                Start::Alone(physics::smooth_resume::install),
                Some(physics::smooth_resume::write_summary),
            ),
        ],
    },
];

/// The fixes these settings leave on.
fn on(settings: &Settings) -> impl Iterator<Item = &'static Fix> {
    GROUPS.iter().flat_map(|group| {
        let fixes = group.fixes.iter();
        fixes.filter(|fix| settings.is_on(group.name, fix.name))
    })
}

/// Starts all that need no DirectStorage.
pub(crate) fn start(settings: &Settings, folders: &Folders) {
    for fix in on(settings) {
        match fix.start {
            Start::Alone(start) => start(),
            Start::With(start) => start(folders),
            Start::AtTheCore(_) => {}
        }
    }
}

/// Starts the ones that set up the game's DirectStorage.
pub(crate) fn start_at_the_core(settings: &Settings, core: &Core) {
    for fix in on(settings) {
        match fix.start {
            Start::AtTheCore(start) => start(core),
            Start::Alone(_) | Start::With(_) => {}
        }
    }
}

/// Has each one that ran write what it did.
pub(crate) fn write_summaries(settings: &Settings) {
    for summary in on(settings).filter_map(|fix| fix.summary) {
        summary();
    }
}

//! Every fix of the mod, once. The settings file, the start and the summary
//! all go by this list, and a fix is out of the mod once its line here, its
//! file and its folder are gone.

use std::path::PathBuf;

use acevo_hook::dstorage::Core;
use drawing::{
    corner_shade, culling, draw_threads, far_mirrors, shared_corners, visible_triangles,
};
use driving::{old_shapes, own_moment, physics_rest, smooth_resume, traffic_ground};
use ground::{ground_detail, ground_room, hidden_ground, old_ground, ready_ground};
use loading::{game_memory, kept_shaders, load_threads};
use textures::{car_pictures, maker_logos, texture_loads, texture_order};
use video_memory::{
    decompression, model_pieces, old_memory, pool_sizing, skeletons, texture_entries, tile_parts,
    tile_wait,
};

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
    /// Its name in the settings file and in the log.
    pub(crate) name: &'static str,
    /// What a player has from it, as the settings file says it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the text of the settings file is made in a test")
    )]
    pub(crate) does: &'static str,
    /// The fix it does nothing without, which stands before it.
    pub(crate) needs: Option<&'static str>,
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
        needs: None,
        start,
        summary,
    }
}

/// In the order they start in. The game's memory goes first, since the sooner
/// it does the fewer holes Windows' heap gets.
pub(crate) const GROUPS: [Group; 6] = [
    Group {
        name: "loading",
        fixes: &[
            fix(
                "game-memory",
                "worlds load many seconds sooner",
                Start::Alone(game_memory::install),
                Some(game_memory::write_summary),
            ),
            fix(
                "load-threads",
                "the cars are ready sooner after the track",
                Start::Alone(load_threads::install),
                None,
            ),
            fix(
                "kept-shaders",
                "no long start when the graphics driver has lost its shaders",
                Start::With(|folders| kept_shaders::install(&folders.own)),
                Some(kept_shaders::write_summary),
            ),
        ],
    },
    Group {
        name: "ground",
        fixes: &[
            fix(
                "hidden-ground",
                "ground behind hills is not drawn, more fps",
                Start::With(|folders| hidden_ground::install(&folders.game)),
                Some(hidden_ground::write_summary),
            ),
            fix(
                "ground-detail",
                "the ground takes far less video memory, sharper textures",
                Start::With(|folders| ground_detail::install(&folders.game)),
                Some(ground_detail::write_summary),
            ),
            fix(
                "ground-room",
                "no blur when new ground arrives",
                Start::Alone(ground_room::install),
                Some(ground_room::write_summary),
            ),
            fix(
                "ready-ground",
                "ground and plants are complete when the drive begins",
                Start::Alone(ready_ground::install),
                Some(ready_ground::write_summary),
            ),
            fix(
                "old-ground",
                "no hitch when ground behind the car goes",
                Start::Alone(old_ground::install),
                Some(old_ground::write_summary),
            ),
        ],
    },
    Group {
        name: "textures",
        fixes: &[
            fix(
                "texture-order",
                "what is on the screen gets sharp first",
                Start::Alone(texture_order::install),
                Some(texture_order::write_summary),
            ),
            fix(
                "texture-loads",
                "blurry signs and roads get sharp sooner",
                Start::Alone(texture_loads::install),
                Some(texture_loads::write_summary),
            ),
            fix(
                "car-pictures",
                "the car picker gives its memory back, and the map opens at once",
                Start::Alone(car_pictures::install),
                Some(car_pictures::write_summary),
            ),
            fix(
                "maker-logos",
                "the makers' logos show at once in the car picker",
                Start::Alone(maker_logos::install),
                Some(maker_logos::write_summary),
            ),
        ],
    },
    Group {
        name: "video-memory",
        fixes: &[
            fix(
                "pool-sizing",
                "textures stay sharp after a change of the graphics settings",
                Start::Alone(pool_sizing::install),
                None,
            ),
            fix(
                "decompression",
                "some 260 MB more for textures and models",
                Start::AtTheCore(decompression::install),
                None,
            ),
            fix(
                "model-pieces",
                "more room for models, so less of the scenery is coarse",
                Start::Alone(model_pieces::install),
                Some(model_pieces::write_summary),
            ),
            Fix {
                needs: Some("model-pieces"),
                ..fix(
                    "skeletons",
                    "the same for people and birds, needs model-pieces",
                    Start::Alone(skeletons::install),
                    None,
                )
            },
            fix(
                "old-memory",
                "no hitch about once a second while driving",
                Start::Alone(old_memory::install),
                Some(old_memory::write_summary),
            ),
            fix(
                "texture-entries",
                "no crash of the graphics card when many textures go at once",
                Start::Alone(texture_entries::install),
                Some(texture_entries::write_summary),
            ),
            fix(
                "tile-parts",
                "fewer hitches while textures load",
                Start::Alone(tile_parts::install),
                Some(tile_parts::write_summary),
            ),
            fix(
                "tile-wait",
                "no hang when leaving free roam",
                Start::Alone(tile_wait::install),
                Some(tile_wait::write_summary),
            ),
        ],
    },
    Group {
        name: "drawing",
        fixes: &[
            fix(
                "culling",
                "hidden cars, houses and trees are not drawn, more fps",
                Start::Alone(culling::install),
                None,
            ),
            fix(
                "visible-triangles",
                "more fps in forests, villages and towns",
                Start::Alone(visible_triangles::install),
                Some(visible_triangles::write_summary),
            ),
            fix(
                "shared-corners",
                "more fps beside fields and plants",
                Start::Alone(shared_corners::install),
                Some(shared_corners::write_summary),
            ),
            fix(
                "far-mirrors",
                "cheaper mirrors when the camera is behind the car",
                Start::Alone(far_mirrors::install),
                Some(far_mirrors::write_summary),
            ),
            fix(
                "draw-threads",
                "more fps where the processor holds the game back",
                Start::Alone(draw_threads::install),
                Some(draw_threads::write_summary),
            ),
            fix(
                "corner-shade",
                "no dark veil around poles, cars and trees",
                Start::Alone(corner_shade::install),
                None,
            ),
        ],
    },
    Group {
        name: "driving",
        fixes: &[
            fix(
                "own-moment",
                "the road and the traffic no longer shake",
                Start::Alone(own_moment::install),
                Some(own_moment::write_summary),
            ),
            fix(
                "traffic-ground",
                "traffic cars no longer jump as they come near",
                Start::Alone(traffic_ground::install),
                Some(traffic_ground::write_summary),
            ),
            fix(
                "physics-rest",
                "a cooler processor",
                Start::Alone(physics_rest::install),
                Some(physics_rest::write_summary),
            ),
            fix(
                "old-shapes",
                "no short stall of the physics while driving",
                Start::Alone(old_shapes::install),
                Some(old_shapes::write_summary),
            ),
            fix(
                "smooth-resume",
                "the car no longer jumps after a pause",
                Start::Alone(smooth_resume::install),
                Some(smooth_resume::write_summary),
            ),
        ],
    },
];

/// The fixes these settings leave on.
fn on(settings: &Settings) -> impl Iterator<Item = &'static Fix> {
    GROUPS
        .iter()
        .flat_map(|group| group.fixes)
        .filter(|fix| settings.is_on(fix.name))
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

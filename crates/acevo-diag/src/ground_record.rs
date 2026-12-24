//! The ground and the roads around the camera as rows, once a second, to see
//! which of the two is too coarse where the ground comes through a road
//! (BUG-004). The game hands over its ground once a frame on its own thread,
//! so a frame is kept only where the sampler waits for one.

use acevo_core::log::WallClock;
use acevo_hook::pools::{MeshStreamer, StreamedModel};

/// The files' names and first lines.
pub const GROUND: (&str, &str) = ("acevo_ground.csv", "time,kind,level,x,z,loaded\n");
pub const ROADS: (&str, &str) = ("acevo_roads.csv", "time,road,steps,wanted,loaded,metres\n");
pub const MODELS: (&str, &str) = (
    "acevo_models.csv",
    "time,tracked,listed,short,loads,drops,drops_waiting,held_back\n",
);

/// The coarsest level of ground written down. The ones past it lie farther
/// away than a road shows from.
const COARSEST: u8 = 3;

/// The folder of the free roam world's road models.
const ROAD_FOLDER: &str = "\\roadmeshes\\";

/// A piece of the ground by its level and its corner, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub level: u8,
    pub x: f32,
    pub z: f32,
}

/// A piece the game asked for and did not get.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refused {
    pub piece: Piece,
    /// The finest level the game itself has loaded there.
    pub loaded: u8,
}

/// What one frame drew of the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroundFrame {
    pub drawn: Vec<Piece>,
    pub refused: Vec<Refused>,
}

/// The frame under way and the last one the sampler asked for.
#[derive(Debug, Default)]
pub struct GroundRecord {
    refused: Vec<Refused>,
    wanted: bool,
    kept: Option<GroundFrame>,
}

impl GroundRecord {
    pub const fn new() -> GroundRecord {
        GroundRecord {
            refused: Vec::new(),
            wanted: false,
            kept: None,
        }
    }

    /// The game asked for a piece and did not get it.
    pub fn refuse(&mut self, refused: Refused) {
        self.refused.push(refused);
    }

    /// The game drew its ground, which ends the frame.
    pub fn draw(&mut self, drawn: impl Iterator<Item = Piece>) {
        if std::mem::take(&mut self.wanted) {
            self.kept = Some(GroundFrame {
                drawn: drawn.collect(),
                refused: self.refused.clone(),
            });
        }
        self.refused.clear();
    }

    /// The frame kept since the last call, and asks for one more.
    pub fn take(&mut self) -> Option<GroundFrame> {
        self.wanted = true;
        self.kept.take()
    }
}

/// The rows of a frame's ground.
pub fn ground_rows(at: WallClock, frame: &GroundFrame) -> String {
    let time = time(at);
    let row = |kind: &str, piece: &Piece, loaded: &str| {
        let Piece { level, x, z } = piece;
        format!("{time},{kind},{level},{x},{z},{loaded}\n")
    };
    let near = |piece: &Piece| piece.level <= COARSEST;
    let drawn = frame.drawn.iter().filter(|piece| near(piece));
    let refused = frame
        .refused
        .iter()
        .filter(|refused| near(&refused.piece))
        .map(|refused| row("refused", &refused.piece, &refused.loaded.to_string()));
    drawn
        .map(|piece| row("drawn", piece, ""))
        .chain(refused)
        .collect()
}

/// The rows of the roads among the models, each road by the number its file
/// is named with.
pub fn road_rows(at: WallClock, models: &[StreamedModel]) -> String {
    let time = time(at);
    let roads = models.iter().filter_map(|model| {
        let (_, file) = model.path.split_once(ROAD_FOLDER)?;
        let name = file.trim_end_matches(".mesh");
        let number = name.strip_prefix("road_mesh_").unwrap_or(name);
        Some(format!(
            "{time},{number},{},{},{},{:.1}\n",
            model.steps, model.wanted, model.loaded, model.metres
        ))
    });
    roads.collect()
}

/// The row of the mesh streamer's counts. A model is short where it has less
/// than the last frame asked for.
pub fn models_row(at: WallClock, streamer: &MeshStreamer, models: &[StreamedModel]) -> String {
    let short = models.iter().filter(|model| model.loaded < model.wanted);
    format!(
        "{},{},{},{},{},{},{},{}\n",
        time(at),
        streamer.tracked,
        models.len(),
        short.count(),
        streamer.loads,
        streamer.drops,
        streamer.drops_waiting,
        streamer.held_back
    )
}

fn time(at: WallClock) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        at.hour, at.minute, at.second, at.millis
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: WallClock = WallClock {
        hour: 16,
        minute: 14,
        second: 5,
        millis: 74,
    };

    fn piece(level: u8, x: f32, z: f32) -> Piece {
        Piece { level, x, z }
    }

    #[test]
    fn a_frame_is_kept_where_the_sampler_waits_for_one() {
        let mut record = GroundRecord::new();
        let missing = Refused {
            piece: piece(0, 64.0, -32.0),
            loaded: 2,
        };
        // nobody asked yet
        record.refuse(missing);
        record.draw([piece(1, 64.0, -64.0)].into_iter());
        assert_eq!(record.take(), None);

        // the frame that follows is kept, with what it went without
        record.refuse(missing);
        record.draw([piece(1, 64.0, -64.0), piece(0, 0.0, 0.0)].into_iter());
        // the ones after it are not
        record.draw([piece(0, 9.0, 9.0)].into_iter());
        assert_eq!(
            record.take(),
            Some(GroundFrame {
                drawn: vec![piece(1, 64.0, -64.0), piece(0, 0.0, 0.0)],
                refused: vec![missing],
            })
        );

        // a frame that got all it asked for says so
        record.draw([piece(0, 0.0, 0.0)].into_iter());
        assert_eq!(record.take().unwrap().refused, []);
        // and with no ground at all there is nothing
        assert_eq!(record.take(), None);
    }

    #[test]
    fn the_ground_near_the_camera_goes_into_rows() {
        let frame = GroundFrame {
            drawn: vec![
                piece(0, 2944.0, 5344.0),
                piece(3, -256.0, 0.0),
                piece(4, 0.0, 512.0),
            ],
            refused: vec![
                Refused {
                    piece: piece(0, 2944.0, 5376.0),
                    loaded: 2,
                },
                Refused {
                    piece: piece(1, 2944.0, 5376.0),
                    loaded: 255,
                },
            ],
        };
        assert_eq!(
            ground_rows(AT, &frame),
            "16:14:05.074,drawn,0,2944,5344,\n\
             16:14:05.074,drawn,3,-256,0,\n\
             16:14:05.074,refused,0,2944,5376,2\n\
             16:14:05.074,refused,1,2944,5376,255\n"
        );
    }

    fn model(path: &str, wanted: i32, loaded: i32) -> StreamedModel {
        StreamedModel {
            path: path.to_owned(),
            steps: 3,
            wanted,
            loaded,
            metres: 12.34,
        }
    }

    #[test]
    fn the_roads_go_into_rows_and_every_model_into_the_counts() {
        let models = [
            model(
                "content\\eifel\\generated\\roadmeshes\\road_mesh_551.mesh",
                2,
                0,
            ),
            model("content\\common\\meshes\\beech_lod0.mesh", 1, 1),
            model("content\\common\\meshes\\oak_lod0.mesh", 2, 1),
            model(
                "content\\eifel\\generated\\roadmeshes\\road_mesh_7.mesh",
                0,
                2,
            ),
        ];
        assert_eq!(
            road_rows(AT, &models),
            "16:14:05.074,551,3,2,0,12.3\n16:14:05.074,7,3,0,2,12.3\n"
        );
        let streamer = MeshStreamer {
            tracked: 891,
            loads: 40,
            drops: 11,
            drops_waiting: 3,
            held_back: 82,
        };
        assert_eq!(
            models_row(AT, &streamer, &models),
            "16:14:05.074,891,4,2,40,11,3,82\n"
        );
    }
}

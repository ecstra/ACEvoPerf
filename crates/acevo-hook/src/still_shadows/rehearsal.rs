//! Plays whole frames of the sun's shadows with a stand in for the game's
//! part, on Windows' software graphics card, for the tests of the crate with
//! the rule and the shaders. The mod's part is the one the game calls.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use acevo_sys::d3d12::D3D12_COMMAND_LIST_TYPE_DIRECT;
use acevo_sys::game::layout;

use super::place::{Lies, Space};
use super::{
    Card, INSTALLED, Installed, Making, Policy, Room, STATE, Shaders, Step, counted, ends, on_cull,
    on_place, sent, single, starts, targets,
};
use crate::gpu_timer::com::{self, Owned};
use crate::pass_draws::{Pass, Piece, Stretch};
use crate::software_gpu::triangles::{Recorded, check_calls, complaint, recorded};
use crate::software_gpu::{SoftwareGpuError, device, execute};

/// How many pictures there are, how much of the distance each serves and
/// how far that goes.
pub const PICTURES: usize = 3;
pub const SHARES: [f32; PICTURES] = [0.1, 0.3, 1.0];
pub const FARTHEST: f32 = 650.0;

/// How long the making of the mod's pictures may take.
const LONGEST: Duration = Duration::from_secs(30);

/// Where the stand in for the game's function finds the camera.
static CAMERA: Mutex<[f32; 3]> = Mutex::new([0.0; 3]);

/// What a frame looks like to the game.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub camera: [f32; 3],
    /// How far the light has turned, in degrees.
    pub light: f32,
    pub eyes: i32,
    /// The texels a side of each picture.
    pub size: f32,
    /// Whether its lists reach the card.
    pub goes: bool,
    /// Whether each picture's list ends behind its pass.
    pub ends_lists: bool,
}

/// What became of one picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// Where the camera was when the place its pass is drawn from was worked
    /// out.
    pub drawn_from: [f32; 3],
    /// How far the box reaches around that.
    pub reaches: f32,
    /// Where in the world the lighting finds the middle of it.
    pub middle: [f32; 3],
    /// How far the picture serves.
    pub serves: f32,
    /// Whether the card leaves out what the camera did not see.
    pub unseen: bool,
    /// Whether what stands still was left out of the game's lists.
    pub left_out: bool,
}

/// The game's part of it.
pub struct Game {
    device: Owned,
    queue: Owned,
    pictures: Card,
}

/// Lays a box around the camera, as far as the picture serves.
unsafe extern "system-unwind" fn place(
    _views: usize,
    _eyes: i32,
    _around: usize,
    _sun: usize,
    _size: f32,
    share: f32,
    _share_before: f32,
    _blend: f32,
    nearest: f32,
    farthest: f32,
    space: usize,
    _depth: f32,
    view: usize,
    second: usize,
    third: usize,
    whole: usize,
    least: usize,
    greatest: usize,
    distance: usize,
    scale: usize,
    offset: usize,
) {
    let camera = CAMERA.lock().map_or([0.0; 3], |camera| *camera);
    let serves = nearest + (farthest - nearest) * share;
    // SAFETY: the places are the rehearsal's own, each as large as the game's.
    let matrix: [f32; 16] = unsafe { super::read(space) };
    let [first, second_row, third_row, shift] = [0, 4, 8, 12].map(|row| {
        let at = |column: usize| matrix.get(row + column).copied().unwrap_or_default();
        [at(0), at(1), at(2)]
    });
    let [x, y, z] = camera;
    let mut near = [0.0; 3];
    for (axis, own) in near.iter_mut().enumerate() {
        let part = |row: [f32; 3]| row.get(axis).copied().unwrap_or_default();
        *own = x * part(first) + y * part(second_row) + z * part(third_row) + part(shift) - serves;
    }
    let mut own = [0.0_f32; 16];
    let numbers = [x, y, z, serves];
    own.iter_mut()
        .zip(numbers)
        .for_each(|(own, number)| *own = number);
    for at in [view, second, third, whole] {
        // SAFETY: as above.
        unsafe { super::write(at, own) };
    }
    // SAFETY: as above.
    unsafe { super::write(least, camera) };
    // SAFETY: as above.
    unsafe { super::write(greatest, [serves; 3]) };
    // SAFETY: as above.
    unsafe { super::write(distance, serves) };
    // SAFETY: as above, with a fourth number the lighting has no use for.
    unsafe { super::write(scale, [0.5 / serves, 0.5 / serves, 0.5 / serves, 1.0]) };
    let [near_x, near_y, near_z] = near;
    // SAFETY: as above.
    unsafe { super::write(offset, [-near_x, -near_y, -near_z, 0.0]) };
}

/// Has the card leave out what the camera did not see.
unsafe extern "system-unwind" fn cull(
    _renderer: usize,
    _pass: usize,
    _third: usize,
    numbers: usize,
) -> usize {
    // SAFETY: the rehearsal's own numbers have the switch.
    unsafe { super::write(numbers.wrapping_add(layout::CULL_UNSEEN), 1_u32) };
    7
}

impl Game {
    /// The game's functions are taken over once a process, so there is one
    /// rehearsal in it.
    pub fn new(shaders: Shaders, policy: Policy, size: u32) -> Result<Game, SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let installed = Installed {
            place,
            cull,
            shaders,
            policy,
        };
        if INSTALLED.set(installed).is_err() {
            return Err(failed("a second rehearsal"));
        }
        check_calls();
        let device = device()?;
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT)
            .ok_or(failed("CreateCommandQueue"))?;
        let room = Room {
            pictures: u32::try_from(PICTURES).unwrap_or_default(),
            size,
        };
        let pictures = Card::on(&device, &shaders, room)
            .map_err(|error| SoftwareGpuError::Wrong(error.to_string()))?;
        Ok(Game {
            device,
            queue,
            pictures,
        })
    }

    /// Waits until the mod's pictures are made, where they are asked for.
    pub fn wait(&self) -> Result<(), SoftwareGpuError> {
        let start = Instant::now();
        while start.elapsed() < LONGEST {
            let making = STATE.lock().is_ok_and(
                |state| matches!(&state.making, Making::Asked(made) if !made.is_finished()),
            );
            if !making {
                return Ok(());
            }
            std::thread::yield_now();
        }
        Err(SoftwareGpuError::TookTooLong)
    }

    /// Plays a frame. Each picture's pass has one draw of what stands still
    /// and one of what moves.
    pub fn play(&self, frame: &Frame) -> Result<Vec<Seen>, SoftwareGpuError> {
        if let Ok(mut camera) = CAMERA.lock() {
            *camera = frame.camera;
        }
        let space = light(frame);
        let mut seen = Vec::new();
        for (picture, share) in SHARES.into_iter().enumerate() {
            seen.push(placed(frame, &space, picture, share)?);
        }
        let mut lists: Vec<Recorded> = Vec::new();
        for (picture, own) in seen.iter_mut().enumerate() {
            let mut pass = vec![0_u32; layout::PASS_ENDS_LIST / 4 + 1];
            let number = u32::try_from(picture).unwrap_or_default();
            let kind = if picture + 1 == PICTURES { 7 } else { 6 };
            for (at, value) in [(layout::PASS_KIND, kind), (layout::PASS_SHADOW, number)] {
                if let Some(own) = pass.get_mut(at / 4) {
                    *own = value;
                }
            }
            let mut numbers = [0_u32; 54];
            let (pass, own_numbers) = (
                pass.as_ptr().expose_provenance(),
                numbers.as_mut_ptr().expose_provenance(),
            );
            // SAFETY: the pass has its kind and its picture's number, and the numbers have the switch.
            let answer = unsafe { on_cull(1, pass, 3, own_numbers) };
            if answer != 7 {
                return Err(SoftwareGpuError::Failed("the game's own answer"));
            }
            // SAFETY: the numbers are as many as the game's and nobody else writes them.
            let unseen: u32 = unsafe { super::read(own_numbers.wrapping_add(layout::CULL_UNSEEN)) };
            own.unseen = unseen != 0;
            let list = recorded(&self.device, |list, _| {
                own.left_out = self.pass(list, number, kind, frame.ends_lists);
            })?;
            lists.push(list);
        }
        if frame.goes {
            let all: Vec<_> = lists.iter().map(|own| own.list.as_ptr()).collect();
            let direct: Vec<usize> = all.iter().map(|list| list.expose_provenance()).collect();
            sent(&direct);
            execute(&self.device, &self.queue, &all)?;
        }
        match complaint(&self.device) {
            Some(why) => Err(SoftwareGpuError::Wrong(why)),
            None => Ok(seen),
        }
    }

    /// Records a picture's pass. Answers whether what stands still was left
    /// out.
    fn pass(&self, list: *mut c_void, picture: u32, kind: u32, ends_list: bool) -> bool {
        let stretch = Stretch {
            pass: Pass {
                kind,
                picture: [0; 4],
            },
            at: 0,
            renderer: 0,
            list: list.expose_provenance(),
            values: 0,
            opens: false,
        };
        let piece = Piece {
            first: true,
            last: true,
            ends_list,
            shadow: i32::try_from(picture).unwrap_or(-1),
        };
        let (_, view) = self.pictures.seen(picture);
        starts(&stretch, piece);
        self.pictures.step(list, Step::Open, picture, view);
        self.pictures.step(list, Step::IntoGame, picture, view);
        targets(view);
        let left_out = counted();
        single();
        ends();
        // the lighting reads it behind the passes, and the next frame writes it anew
        self.pictures.rested(list, picture);
        left_out
    }
}

/// The shared space of a frame, turned like the light and moved with the
/// camera.
fn light(frame: &Frame) -> [f32; 16] {
    let (sine, cosine) = frame.light.to_radians().sin_cos();
    let [x, y, z] = frame.camera.map(|own| -(own / 100.0).round() * 100.0);
    [
        1.0, 0.0, 0.0, 0.0, 0.0, cosine, sine, 0.0, 0.0, -sine, cosine, 0.0, x, y, z, 1.0,
    ]
}

/// Has the mod place one picture as the game does, and looks at the answers
/// as the game would.
fn placed(
    frame: &Frame,
    space: &[f32; 16],
    picture: usize,
    share: f32,
) -> Result<Seen, SoftwareGpuError> {
    let mut matrices = [[0.0_f32; 16]; 4];
    let mut corners = [[0.0_f32; 3]; 2];
    let mut serves = 0.0_f32;
    let mut ends = [[0.0_f32; 4]; 2];
    let [view, second, third, whole] = matrices
        .each_mut()
        .map(|own| (&raw mut *own).expose_provenance());
    let [least, greatest] = corners
        .each_mut()
        .map(|own| (&raw mut *own).expose_provenance());
    let [scale, offset] = ends
        .each_mut()
        .map(|own| (&raw mut *own).expose_provenance());
    let eyes = u64::from(i32::cast_unsigned(frame.eyes));
    // SAFETY: the stand in and the mod look at these places alone, each as large as the game's.
    unsafe {
        on_place(
            0,
            eyes | (picture as u64) << 32,
            0,
            0,
            frame.size,
            share,
            0.0,
            0.0,
            0.0,
            FARTHEST,
            (&raw const *space).expose_provenance(),
            0.0,
            view,
            second,
            third,
            whole,
            least,
            greatest,
            (&raw mut serves).expose_provenance(),
            scale,
            offset,
        );
    };
    let [first, ..] = matrices;
    let [x, y, z, reaches, ..] = first;
    // the same numbers handed on, so every bit of them agrees
    let bits = |own: &[f32]| own.iter().map(|own| own.to_bits()).collect::<Vec<_>>();
    let [least, greatest] = corners.map(|corner| bits(&corner));
    if matrices.iter().any(|own| bits(own) != bits(&first))
        || least != bits(&[x, y, z])
        || greatest != bits(&[reaches; 3])
    {
        return Err(SoftwareGpuError::Failed("answers of one placing"));
    }
    let [scale, offset] = ends;
    let three = |[x, y, z, _]: [f32; 4]| [x, y, z];
    let lies = Lies {
        scale: three(scale),
        offset: three(offset),
    };
    let (Some(space), Some(corners)) = (Space::of(space), lies.corners()) else {
        return Err(SoftwareGpuError::Failed("a place for the lighting"));
    };
    let [near, far] = corners.map(|corner| space.in_world(corner));
    let mut middle = [0.0; 3];
    for (own, (near, far)) in middle.iter_mut().zip(near.into_iter().zip(far)) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the camera's own place has no more digits"
        )]
        let half = f64::midpoint(near, far) as f32;
        *own = half;
    }
    Ok(Seen {
        drawn_from: [x, y, z],
        reaches,
        middle,
        serves,
        unseen: true,
        left_out: false,
    })
}

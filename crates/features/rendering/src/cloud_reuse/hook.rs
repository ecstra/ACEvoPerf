//! The game's question whether the camera changed, as it is about to draw a
//! frame's clouds, at each known build's own spots. A feature answers it, and
//! the count of whole frames is set by its answer in place of the game's 32.
//! The fog of the frame starts anew either way, as the game has it.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the clouds and the views behind it"
)]

mod stub;

use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use engine::guard::guard;
use engine::patch::{Cave, PatchError};
use game::{Unknown, running};

use super::places::{
    CLOUDS_HIGH, CLOUDS_PART, CLOUDS_WEATHER, CLOUDS_WHOLE_FRAMES, Places, VIEW_CHANGED, VIEW_MOON,
    VIEW_PLACE, VIEW_SUN,
};
use super::redraw::{Answer, Scene};

/// What a feature is asked once a frame, on the thread that records the
/// clouds, so it answers at once. Nothing leaves the frame to the game.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub frame: fn(&Scene, cut: bool) -> Option<Answer>,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Policy> = OnceLock::new();

/// Whether the game's own way is asked for.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Why each change of the camera draws all clouds in 32 frames.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} draws its clouds")]
    NotOnThisBuild(&'static str),
    #[error("the clouds are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then asks `policy` in each frame.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&places.runs())?;
    if INSTALLED.set(policy).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: extern "system" fn(usize, usize) -> u32 = on_clouds;
    let camera = Cave::with(image, &stub::camera(ours as usize))?;
    // without it a stack walk stops at the cave, and nothing else is lost
    camera.register_unwind(stub::FUNCTION_ENTRY_AT);
    let fog = Cave::with(image, &stub::fog())?;
    // the fog's comes first, since it changes nothing by itself
    places.fog.call_instead(image, fog.address())?;
    places.camera.call_instead(image, camera.address())?;
    Ok(())
}

/// Asks for the game's own way, or for the feature's again, for a test that
/// holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The game is about to say how much of the clouds the frame draws, and
/// neither the renderer nor the first frame asks for all of them. Anything but
/// nought has it set its own 32 frames.
extern "system" fn on_clouds(clouds: usize, view: usize) -> u32 {
    if clouds == 0 || view == 0 {
        return 0;
    }
    // SAFETY: the game's own object and the first of its views, which it reads itself right after, on the one thread that records them.
    let (scene, cut) = unsafe { look(clouds, view) };
    let own_way = u32::from(cut);
    let answer = INSTALLED
        .get()
        .and_then(|policy| guard(None, || (policy.frame)(&scene, cut)));
    if RESTS.load(Ordering::Relaxed) {
        return own_way;
    }
    match answer {
        None => own_way,
        Some(Answer::Keep) => 0,
        Some(Answer::Whole(frames)) => {
            // SAFETY: as above, and the game writes both itself where it is told of a change.
            unsafe { draw_whole(clouds, frames) };
            0
        }
    }
}

/// What the clouds hang on in this frame, and whether the camera changed.
///
/// # Safety
/// `clouds` is the game's object of the fog and the clouds and `view` one of
/// its views, and no other thread changes them.
unsafe fn look(clouds: usize, view: usize) -> (Scene, bool) {
    // SAFETY: the caller vouches for the view, which has three floats at each of these.
    let three = |at: usize| unsafe { place::<[f32; 3]>(view, at).read() };
    let scene = Scene {
        camera: three(VIEW_PLACE),
        sun: three(VIEW_SUN),
        moon: three(VIEW_MOON),
        // SAFETY: the caller vouches for the object.
        weather: unsafe { place::<f32>(clouds, CLOUDS_WEATHER).read() },
        // SAFETY: as above.
        high_clouds: unsafe { place::<usize>(clouds, CLOUDS_HIGH).read() },
    };
    // SAFETY: as for the view above.
    let cut = unsafe { place::<u8>(view, VIEW_CHANGED).read() } != 0;
    (scene, cut)
}

/// Has the game draw all clouds in this frame and the ones behind it, as many
/// as `frames` or as it was about to where those are more.
///
/// # Safety
/// `clouds` is the game's object of the fog and the clouds, and no other
/// thread uses it.
unsafe fn draw_whole(clouds: usize, frames: u32) {
    let left = place::<u32>(clouds, CLOUDS_WHOLE_FRAMES);
    // SAFETY: the caller vouches for the object.
    let own = unsafe { left.read() };
    // SAFETY: as above.
    unsafe { left.write(own.max(frames)) };
    // SAFETY: as above.
    unsafe { place::<u32>(clouds, CLOUDS_PART).write(0) };
}

/// What stands `at` so far into an object of the game's.
fn place<T>(object: usize, at: usize) -> *mut T {
    ptr::with_exposed_provenance_mut(object.wrapping_add(at))
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::sync::Mutex;

    use engine::patch::Image;

    use super::*;
    use crate::cloud_reuse::places::{CLOUDS_PARTS, VIEW_CHANGED};

    /// An object of the game's, laid out as far as it is looked at.
    struct Laid(Vec<u64>);

    impl Laid {
        fn new(len: usize) -> Laid {
            Laid(vec![0; len.div_ceil(8)])
        }

        fn at(&self) -> usize {
            self.0.as_ptr().expose_provenance()
        }

        fn put(&mut self, at: usize, bytes: &[u8]) {
            let start = self.0.as_mut_ptr().cast::<u8>().wrapping_add(at);
            assert!(at + bytes.len() <= self.0.len() * 8);
            // SAFETY: the bytes lie within the object, as checked above.
            unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), start, bytes.len()) };
        }

        fn floats(&mut self, at: usize, floats: &[f32]) {
            for (index, float) in floats.iter().enumerate() {
                self.put(at + 4 * index, &float.to_le_bytes());
            }
        }

        fn word(&self, at: usize) -> u32 {
            // SAFETY: every place asked for lies within the object.
            unsafe { place::<u32>(self.at(), at).read() }
        }
    }

    fn clouds(whole_frames: u32) -> Laid {
        let mut clouds = Laid::new(CLOUDS_HIGH + 8);
        clouds.put(CLOUDS_PART, &17_u32.to_le_bytes());
        clouds.put(CLOUDS_PARTS, &64_u32.to_le_bytes());
        clouds.put(CLOUDS_WHOLE_FRAMES, &whole_frames.to_le_bytes());
        clouds.floats(CLOUDS_WEATHER, &[0.25]);
        clouds.put(CLOUDS_HIGH, &0x5000_u64.to_le_bytes());
        clouds
    }

    /// A view whose camera stands so far along the world's x.
    fn view(x: f32, cut: bool) -> Laid {
        let mut view = Laid::new(VIEW_CHANGED + 8);
        view.floats(VIEW_PLACE, &[x, 412.0, 3_808.0]);
        view.floats(VIEW_SUN, &[0.0, 1.0, 0.0]);
        view.floats(VIEW_MOON, &[0.0, -1.0, 0.5]);
        view.put(VIEW_CHANGED, &[u8::from(cut)]);
        view
    }

    static TOLD: Mutex<Vec<(Scene, bool)>> = Mutex::new(Vec::new());

    /// Draws anew by where the camera stands, and fails at one place.
    fn frame(scene: &Scene, cut: bool) -> Option<Answer> {
        TOLD.lock().unwrap().push((*scene, cut));
        let [x, ..] = scene.camera;
        assert!(x < 900.0, "the mod's own work fails");
        if x > 500.0 {
            None
        } else if x > 100.0 {
            Some(Answer::Whole(3))
        } else {
            Some(Answer::Keep)
        }
    }

    /// Runs what stands in the place of the game's question, as its function
    /// would, and answers whether it goes past the setting of its 32 frames
    /// and what is left in `r10`.
    fn asked(cave: &Cave, clouds: &Laid, view: &Laid) -> (bool, usize) {
        let views = [view.at()];
        let (past, kept): (u8, usize);
        // SAFETY: the cave keeps every register a call keeps and `r10`, and uses only the room it makes. The stack is on a border of 16 bytes before the call, as in the game's function.
        unsafe {
            asm!(
                "mov r15, rsp",
                "and rsp, -16",
                "call {cave}",
                "sete {past}",
                "mov rsp, r15",
                cave = in(reg) cave.address(),
                past = out(reg_byte) past,
                in("rsi") clouds.at(),
                in("r13") views.as_ptr().expose_provenance(),
                inout("r10") 0x1234_usize => kept,
                out("r15") _,
                out("rax") _, out("rcx") _, out("rdx") _,
                out("r8") _, out("r9") _, out("r11") _,
                out("xmm0") _, out("xmm1") _, out("xmm2") _,
                out("xmm3") _, out("xmm4") _, out("xmm5") _,
            );
        }
        (past != 0, kept)
    }

    #[test]
    fn the_answer_takes_the_place_of_the_game_s_32_frames() {
        let policy = Policy { frame };
        assert!(INSTALLED.set(policy).is_ok());
        let ours: extern "system" fn(usize, usize) -> u32 = on_clouds;
        let code = stub::camera(ours as usize);
        assert_eq!(code.len(), stub::CAVE_LEN);
        let cave = Cave::with(Image::main().unwrap(), &code).unwrap();
        assert!(cave.register_unwind(stub::FUNCTION_ENTRY_AT));

        // the frames that were left, where the camera stands and whether it changed, then whether the game goes past its own setting, and the part and the frames behind it
        let rows = [
            (0, 6.0, true, true, (17, 0)),
            (0, 6.0, false, true, (17, 0)),
            (2, 6.0, true, true, (17, 2)),
            (0, 300.0, true, true, (0, 3)),
            (2, 300.0, false, true, (0, 3)),
            // the renderer's own 32 frames are never made fewer
            (31, 300.0, true, true, (0, 31)),
            // with no answer and with a failed one the game has its way
            (0, 600.0, true, false, (17, 0)),
            (0, 600.0, false, true, (17, 0)),
            (0, 950.0, true, false, (17, 0)),
        ];
        for (left, x, cut, past, wanted) in rows {
            let (clouds, view) = (clouds(left), view(x, cut));
            assert_eq!(asked(&cave, &clouds, &view), (past, 0x1234), "{x} {cut}");
            let is = (clouds.word(CLOUDS_PART), clouds.word(CLOUDS_WHOLE_FRAMES));
            assert_eq!(is, wanted, "{x} {cut}");
            assert_eq!(clouds.word(CLOUDS_PARTS), 64);
            let scene = Scene {
                camera: [x, 412.0, 3_808.0],
                sun: [0.0, 1.0, 0.0],
                moon: [0.0, -1.0, 0.5],
                weather: 0.25,
                high_clouds: 0x5000,
            };
            assert_eq!(TOLD.lock().unwrap().pop(), Some((scene, cut)));
        }

        // where it rests the game has its way, and the feature still hears of each frame
        rest(true);
        for (cut, past) in [(true, false), (false, true)] {
            let (clouds, view) = (clouds(0), view(300.0, cut));
            assert_eq!(asked(&cave, &clouds, &view).0, past);
            assert_eq!(clouds.word(CLOUDS_WHOLE_FRAMES), 0);
            assert!(TOLD.lock().unwrap().pop().is_some());
        }
        rest(false);
        assert_eq!(on_clouds(0, 1), 0);
        assert_eq!(on_clouds(1, 0), 0);
        assert!(TOLD.lock().unwrap().is_empty());
    }

    #[test]
    fn the_fog_starts_anew_in_whole_frames_and_as_the_camera_changes() {
        let cave = Cave::with(Image::main().unwrap(), &stub::fog()).unwrap();
        for (parts, cut, anew) in [
            (64_u32, false, false),
            (64, true, true),
            (1, false, true),
            (1, true, true),
        ] {
            let mut clouds = clouds(0);
            clouds.put(CLOUDS_PARTS, &parts.to_le_bytes());
            let view = view(6.0, cut);
            assert_eq!(asked(&cave, &clouds, &view), (anew, 0x1234), "{parts}");
        }
    }

    #[test]
    fn it_stands_down_where_the_program_is_not_the_game() {
        let refused = install(Policy { frame });
        assert!(matches!(
            refused,
            Err(InstallError::Game(_) | InstallError::AlreadyInstalled)
        ));
    }
}

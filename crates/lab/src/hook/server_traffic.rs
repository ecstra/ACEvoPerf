//! What a server sends of its traffic, at each known build's own spots. The
//! game goes by the moment a packet arrives, so how evenly they come tells how
//! evenly its cars move. Nothing here changes what the game does.

pub mod places;

use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::PatchError;
use engine::process::read_memory;
use game::{Unknown, running};

use self::places::Places;

/// Takes a packet at this time of the physics. The last one is a time out of
/// the server's settings.
type Take = unsafe extern "system-unwind" fn(traffic: usize, now: f64, packet: usize, every: f64);

/// One car of the server's traffic, as a packet has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packet {
    /// When it arrived, on the physics' clock, in milliseconds.
    pub arrived: f64,
    /// When the server sent it, on the server's own clock, in milliseconds.
    pub sent: f64,
    /// Which car it is.
    pub number: u16,
    /// In metres, and in metres a second.
    pub place: [f32; 3],
    pub speed: [f32; 3],
}

/// Who hears of each packet, on the physics' thread, so it answers at once.
pub type Listener = fn(Packet);

struct Installed {
    take: Take,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why nothing is heard of a server's traffic.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} takes a server's traffic")]
    NotOnThisBuild(&'static str),
    #[error("a server's traffic is already listened to")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then tells `listener` of each packet.
pub fn install(listener: Listener) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let traffic = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        traffic.take.place(),
        (traffic.take.thunk, &traffic.take_thunk_bytes),
        (traffic.number.0, &traffic.number.1),
        (traffic.sent.0, &traffic.sent.1),
        (traffic.place.0, &traffic.place.1),
        (traffic.speed.0, &traffic.speed.1),
    ])?;
    let take = image.at(traffic.take.thunk)?;
    let installed = Installed {
        // SAFETY: the call checked above hands the thunk the traffic, the time, the packet and the server's setting, and reads nothing it answers.
        take: unsafe { std::mem::transmute::<usize, Take>(take) },
        listener,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Take = on_take;
    traffic.take.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// A packet arrived. The game takes it first.
unsafe extern "system-unwind" fn on_take(traffic: usize, now: f64, packet: usize, every: f64) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.take)(traffic, now, packet, every) };
    guard((), || {
        if let Some(packet) = read(now, packet) {
            (installed.listener)(packet);
        }
    });
}

/// The packet at `at`, which arrived at this time.
fn read(arrived: f64, at: usize) -> Option<Packet> {
    let mut bytes = [0; places::PACKET_BYTES];
    if !read_memory(at, &mut bytes) {
        return None;
    }
    let three = |at: usize| {
        let (numbers, _) = bytes.get(at..)?.as_chunks();
        let [x, y, z, ..] = *numbers else { return None };
        Some([x, y, z].map(f32::from_le_bytes))
    };
    Some(Packet {
        arrived,
        sent: f64::from_le_bytes(*bytes.get(places::PACKET_SENT..)?.first_chunk()?),
        number: u16::from_le_bytes(*bytes.get(places::PACKET_NUMBER..)?.first_chunk()?),
        place: three(places::PACKET_PLACE)?,
        speed: three(places::PACKET_SPEED)?,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Told {
        Take(usize, f64, usize, f64),
        Packet(Packet),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn take(traffic: usize, now: f64, packet: usize, every: f64) {
        let told = Told::Take(traffic, now, packet, every);
        TOLD.lock().unwrap().push(told);
    }

    #[test]
    fn the_game_takes_a_packet_and_the_listener_hears_what_is_in_it() {
        let installed = Installed {
            take,
            listener: |packet| TOLD.lock().unwrap().push(Told::Packet(packet)),
        };
        assert!(INSTALLED.set(installed).is_ok());

        let mut bytes = [0_u8; places::PACKET_BYTES];
        let mut put = |at: usize, value: &[u8]| bytes[at..at + value.len()].copy_from_slice(value);
        for (axis, (place, speed)) in [(3_510.5_f32, 22.25_f32), (611.0, 0.0), (-4_900.0, -1.5)]
            .into_iter()
            .enumerate()
        {
            put(0x08 + 4 * axis, &place.to_le_bytes());
            put(0x24 + 4 * axis, &speed.to_le_bytes());
        }
        put(0x30, &41_u16.to_le_bytes());
        put(0x00, &812_345.5_f64.to_le_bytes());
        let at = bytes.as_ptr().addr();
        // SAFETY: the stand in and the reading only look at the packet above.
        unsafe { on_take(7, 9_003.0, at, 100.0) };
        let packet = Packet {
            arrived: 9_003.0,
            sent: 812_345.5,
            number: 41,
            place: [3_510.5, 611.0, -4_900.0],
            speed: [22.25, 0.0, -1.5],
        };
        let told = std::mem::take(&mut *TOLD.lock().unwrap());
        assert_eq!(
            told,
            [Told::Take(7, 9_003.0, at, 100.0), Told::Packet(packet)]
        );

        // no packet lies at 8, and the game's own call goes on
        // SAFETY: as above.
        unsafe { on_take(7, 9_006.0, 8, 100.0) };
        let told = std::mem::take(&mut *TOLD.lock().unwrap());
        assert_eq!(told, [Told::Take(7, 9_006.0, 8, 100.0)]);
    }
}

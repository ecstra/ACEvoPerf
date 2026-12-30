//! The places of a server's traffic, at each known build's own spot. Once a
//! step the physics' thread works them out into a list, which nobody else has
//! until a frame copies it under the physics' lock. Here a feature may say
//! anew where each car is, right behind that.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

use std::sync::OnceLock;
use std::{ptr, slice};

use engine::guard::guard;
use engine::patch::PatchError;
use engine::process::read_words;
use game::{Unknown, running};

use super::path::{Packet, Shown};
use super::places::{self, Places};
use crate::shared::{SERVER_CAR_BYTES, SERVER_CAR_PLACE, SERVER_CAR_TURNED};

/// Works out where each car is at this time of the physics.
type Place = unsafe extern "system-unwind" fn(traffic: usize, first: f64, now: f64, physics: usize);

/// The most cars a list is read for, far above what a server sends.
const MOST: usize = 1_024;

/// What a feature answers, on the physics' thread, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The game goes over its cars once more.
    pub look: fn(),
    /// Where the car with this number and this last packet is now, or none to
    /// leave it.
    pub place: fn(number: u16, packet: Packet, now: f64) -> Option<Shown>,
}

struct Installed {
    place: Place,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why a server's traffic stands where the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} places a server's traffic")]
    NotOnThisBuild(&'static str),
    #[error("a server's traffic is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say where each car is.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let traffic = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        traffic.place.place(),
        (traffic.place.thunk, &traffic.place_thunk_bytes),
        (traffic.slots.0, &traffic.slots.1),
        (traffic.slots_end.0, &traffic.slots_end.1),
        (traffic.list.0, &traffic.list.1),
        (traffic.filled.0, &traffic.filled.1),
        (traffic.next.0, &traffic.next.1),
        (traffic.arrived.0, &traffic.arrived.1),
        (traffic.packet_place.0, &traffic.packet_place.1),
        (traffic.packet_turned.0, &traffic.packet_turned.1),
        (traffic.packet_speed.0, &traffic.packet_speed.1),
        (traffic.list_turned.0, &traffic.list_turned.1),
        (traffic.list_speed.0, &traffic.list_speed.1),
    ])?;
    let place = image.at(traffic.place.thunk)?;
    let installed = Installed {
        // SAFETY: the call checked above hands the thunk the traffic, two times and the physics, and reads nothing it answers.
        place: unsafe { std::mem::transmute::<usize, Place>(place) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Place = on_place;
    traffic.place.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// A step ends. The game works out its places first.
unsafe extern "system-unwind" fn on_place(traffic: usize, first: f64, now: f64, physics: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.place)(traffic, first, now, physics) };
    guard((), || {
        place_anew(installed.policy, traffic, now);
    });
}

/// Says anew where the cars of the `traffic` are. Nothing where that does not
/// read as the game lays it out.
fn place_anew(policy: Policy, traffic: usize, now: f64) -> Option<()> {
    let bounds = |at: usize| -> Option<(usize, usize)> {
        let [start, end] = read_words(traffic.checked_add(at)?)?;
        let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
        Some((usize::try_from(start).ok()?, bytes))
    };
    let (slots, slot_bytes) = bounds(places::SLOTS)?;
    let (list, list_bytes) = bounds(places::LIST)?;
    let count = slot_bytes / places::SLOT_BYTES;
    if slot_bytes != count * places::SLOT_BYTES
        || list_bytes != count * SERVER_CAR_BYTES
        || count > MOST
    {
        return None;
    }
    (policy.look)();
    if count == 0 {
        return Some(());
    }
    // SAFETY: the game's own function has just gone over all these slots on this thread, which alone changes them, and their start and end were read right above.
    let slots =
        unsafe { slice::from_raw_parts(ptr::with_exposed_provenance::<u8>(slots), slot_bytes) };
    // SAFETY: the same function has just written all of this list, which lies apart from the slots, and no other thread has it before this returns.
    let list = unsafe {
        slice::from_raw_parts_mut(ptr::with_exposed_provenance_mut::<u8>(list), list_bytes)
    };
    let (slots, _) = slots.as_chunks::<{ places::SLOT_BYTES }>();
    let (list, _) = list.as_chunks_mut::<SERVER_CAR_BYTES>();
    for (slot, car) in slots.iter().zip(list) {
        if let Some((number, packet)) = last_packet(slot)
            && let Some(shown) = (policy.place)(number, packet, now)
        {
            write(car, SERVER_CAR_PLACE, shown.place);
            write(car, SERVER_CAR_TURNED, shown.turned);
        }
    }
    Some(())
}

/// The car's number and its last packet, or nothing for a slot without one.
fn last_packet(slot: &[u8]) -> Option<(u16, Packet)> {
    if *slot.get(places::SLOT_FILLED)? == 0 {
        return None;
    }
    let packet = Packet {
        arrived: f64::from_le_bytes(*slot.get(places::SLOT_ARRIVED..)?.first_chunk()?),
        place: numbers(slot, places::SLOT_PLACE)?,
        turned: numbers(slot, places::SLOT_TURNED)?,
        speed: numbers(slot, places::SLOT_SPEED)?,
    };
    let number = *slot.get(places::SLOT_NUMBER..)?.first_chunk()?;
    Some((u16::from_le_bytes(number), packet))
}

fn numbers<const N: usize>(slot: &[u8], at: usize) -> Option<[f32; N]> {
    let (numbers, _) = slot.get(at..)?.as_chunks();
    Some(numbers.first_chunk::<N>()?.map(f32::from_le_bytes))
}

fn write<const N: usize>(car: &mut [u8], at: usize, numbers: [f32; N]) {
    let (places, _) = car.get_mut(at..).unwrap_or_default().as_chunks_mut();
    for (place, number) in places.iter_mut().zip(numbers) {
        *place = number.to_le_bytes();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Told {
        Game(usize, f64, f64, usize),
        Look,
        Car(u16, Packet, f64),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    /// Stands in for the game's own working out.
    unsafe extern "system-unwind" fn game(traffic: usize, first: f64, now: f64, physics: usize) {
        let told = Told::Game(traffic, first, now, physics);
        TOLD.lock().unwrap().push(told);
    }

    /// Moves every car but the one with the number 9.
    const POLICY: Policy = Policy {
        look: || TOLD.lock().unwrap().push(Told::Look),
        place: |number, packet, now| {
            TOLD.lock().unwrap().push(Told::Car(number, packet, now));
            (number != 9).then_some(Shown {
                place: [f32::from(number); 3],
                turned: [0.5; 4],
            })
        },
    };

    /// The packet of the car with this number.
    fn packet(number: u8) -> Packet {
        let first = f32::from(number);
        Packet {
            arrived: f64::from(number) * 100.0,
            place: [first, first + 1.0, first + 2.0],
            turned: [first + 3.0, first + 4.0, first + 5.0, first + 6.0],
            speed: [first + 7.0, first + 8.0, first + 9.0],
        }
    }

    fn slot(number: u8, filled: u8) -> [u8; places::SLOT_BYTES] {
        let mut slot = [0xEE; places::SLOT_BYTES];
        let mut put = |at: usize, value: &[u8]| slot[at..at + value.len()].copy_from_slice(value);
        let packet = packet(number);
        put(places::SLOT_NUMBER, &u16::from(number).to_le_bytes());
        put(places::SLOT_FILLED, &[filled]);
        put(places::SLOT_ARRIVED, &packet.arrived.to_le_bytes());
        for (at, numbers) in [
            (places::SLOT_PLACE, &packet.place[..]),
            (places::SLOT_TURNED, &packet.turned[..]),
            (places::SLOT_SPEED, &packet.speed[..]),
        ] {
            for (more, number) in numbers.iter().enumerate() {
                put(at + 4 * more, &number.to_le_bytes());
            }
        }
        slot
    }

    /// The traffic as the game has it, its two lists by their start, their end
    /// and the end of their room.
    fn traffic(slots: &[u8], list: &mut [u8]) -> [usize; 6] {
        let slots = slots.as_ptr_range();
        let list = list.as_mut_ptr_range();
        [
            slots.start.expose_provenance(),
            slots.end.expose_provenance(),
            0,
            list.start.expose_provenance(),
            list.end.expose_provenance(),
            0,
        ]
    }

    /// One test, since the calls of the game's and the policy have one place
    /// each to say what they were told.
    #[test]
    fn each_car_with_a_packet_is_placed_anew_behind_the_game() {
        let slots = [slot(4, 1), slot(9, 1), slot(5, 0), slot(6, 1)];
        let mut list = [[7_u8; SERVER_CAR_BYTES]; 4];
        let of_game = traffic(slots.as_flattened(), list.as_flattened_mut());
        let at = of_game.as_ptr().addr();
        assert_eq!(place_anew(POLICY, at, 812.0), Some(()));
        let cars = [4, 9, 6].map(|number| Told::Car(u16::from(number), packet(number), 812.0));
        let mut expected = vec![Told::Look];
        expected.extend(cars);
        assert_eq!(told(), expected);
        // the place and how the car is turned lie at the start, and nothing behind them is touched
        let moved = |number: f32| {
            let mut car = [7; SERVER_CAR_BYTES];
            let numbers = [number, number, number, 0.5, 0.5, 0.5, 0.5].map(f32::to_le_bytes);
            car[..28].copy_from_slice(numbers.as_flattened());
            car
        };
        let left = [7; SERVER_CAR_BYTES];
        assert_eq!(list, [moved(4.0), left, left, moved(6.0)]);

        // lists that are none, too long, of uneven lengths, or of the length of no car
        let mut list = [[7_u8; SERVER_CAR_BYTES]; 4];
        let of_game = traffic(slots.as_flattened(), list.as_flattened_mut());
        let [slots_at, slots_end, _, list_at, list_end, _] = of_game;
        for broken in [
            [slots_end, slots_at, 0, list_at, list_end, 0],
            [
                slots_at,
                slots_end,
                0,
                list_at,
                list_end - SERVER_CAR_BYTES,
                0,
            ],
            [
                slots_at,
                slots_end - 8,
                0,
                list_at,
                list_end - SERVER_CAR_BYTES,
                0,
            ],
            [
                slots_at,
                slots_at + (MOST + 1) * places::SLOT_BYTES,
                0,
                list_at,
                list_at + (MOST + 1) * SERVER_CAR_BYTES,
                0,
            ],
        ] {
            assert_eq!(place_anew(POLICY, broken.as_ptr().addr(), 812.0), None);
        }
        assert_eq!(place_anew(POLICY, 8, 812.0), None);
        assert_eq!((told(), list), (vec![], [left; 4]));

        // no cars, which the game has as two lists of nothing
        let none = [0_usize; 6];
        assert_eq!(place_anew(POLICY, none.as_ptr().addr(), 812.0), Some(()));
        assert_eq!(told(), [Told::Look]);
        // the most there may be, none of which has a packet
        let slots_of_most = vec![slot(4, 0); MOST];
        let mut list_of_most = vec![left; MOST];
        let most = traffic(
            slots_of_most.as_flattened(),
            list_of_most.as_flattened_mut(),
        );
        assert_eq!(place_anew(POLICY, most.as_ptr().addr(), 812.0), Some(()));
        assert_eq!(told(), [Told::Look]);

        let installed = Installed {
            place: game,
            policy: POLICY,
        };
        assert!(INSTALLED.set(installed).is_ok());
        let at = of_game.as_ptr().addr();
        // SAFETY: the stand in takes any numbers, and the mod looks at the lists above.
        unsafe { on_place(at, 1.0, 812.0, 3) };
        let mut first = told();
        assert_eq!(first.remove(0), Told::Game(at, 1.0, 812.0, 3));
        assert_eq!(first, expected);
        assert_eq!(list, [moved(4.0), left, left, moved(6.0)]);
    }

    #[test]
    fn a_slot_that_ends_early_has_no_packet() {
        let whole = slot(4, 1);
        assert!(last_packet(&whole).is_some());
        assert_eq!(last_packet(&whole[..places::SLOT_BYTES - 1]), None);
        assert_eq!(last_packet(&[]), None);
    }
}

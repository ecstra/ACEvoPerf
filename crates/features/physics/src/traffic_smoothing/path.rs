//! Where one traffic car of a server is shown, out of the packets it came in.
//!
//! A server moves its traffic by one beat and sends it by another, so a car
//! has driven a longer time from one packet to the next than went by between
//! the two, or a shorter one. Its way and its speed say how long that was.
//! From there the car is shown a little in the past, on its way between two
//! packets whose times are known.

use std::array;
use std::collections::VecDeque;

/// How far behind its packets a car is shown, in milliseconds, which is as
/// far as the game has it on average.
const BEHIND: f64 = 100.0;

/// The longest a car goes on past its last packet, in milliseconds.
const GOES_ON: f64 = 200.0;

/// The farthest a car goes on turning past its last packet, in ways from the
/// one before, as the game has it.
const TURNS_ON: f64 = 1.5;

/// The speed under which a car's way says too little about the time it took,
/// in metres a second.
const SLOW: f32 = 2.0;

/// A way shorter than this is none, in metres.
const STILL: f32 = 0.01;

/// The farthest the time a packet stands for may be from the moment it
/// arrived, in milliseconds.
const OFF: f64 = 60.0;

/// How much of that each packet takes back, so both clocks go on together.
const TAKEN_BACK: f64 = 0.1;

/// How long a car takes to ease over to where a new packet has it, in
/// milliseconds.
const EASES: f64 = 150.0;

/// A car that is this far from its last packet, in metres, and twice as far
/// as it can have driven was set there.
const FAR: f32 = 10.0;

/// The silence after which the game lets a car go, in milliseconds.
const SILENT: f64 = 450.0;

/// The packets kept, which is as many as lie within `BEHIND` and one more.
const KEPT: usize = 4;

/// How much longer or shorter than the time between two packets a car has to
/// have driven for the second to count as uneven, in milliseconds.
const UNEVEN: f64 = 10.0;

/// A car as a packet has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packet {
    /// When it arrived, on the physics' own clock, in milliseconds.
    pub arrived: f64,
    /// In metres.
    pub place: [f32; 3],
    /// How it is turned, as a quaternion.
    pub turned: [f32; 4],
    /// In metres a second.
    pub speed: [f32; 3],
}

/// Where a car is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub place: [f32; 3],
    pub turned: [f32; 4],
}

/// A packet with the time it stands for.
#[derive(Clone, Copy, Debug)]
struct State {
    time: f64,
    packet: Packet,
}

/// The way of one car.
#[derive(Clone, Debug, Default)]
pub struct Path {
    /// The last few, by their time.
    states: VecDeque<State>,
    /// How far from its way the car still is, and since when it eases back.
    off: [f32; 3],
    since: f64,
}

impl Path {
    /// A packet of this car arrived. Whether the car had driven for longer or
    /// shorter than the time since the last one.
    pub fn heard(&mut self, packet: Packet) -> bool {
        let Some(last) = self.states.back().copied() else {
            self.start(packet);
            return false;
        };
        let gap = packet.arrived - last.packet.arrived;
        let way = length(difference(packet.place, last.packet.place));
        let speed = f32::midpoint(length(packet.speed), length(last.packet.speed));
        let driven = speed * seconds(gap);
        if !(gap > 0.0 && gap <= SILENT) || way > FAR && way > 2.0 * driven {
            self.start(packet);
            return false;
        }
        let took = if speed < SLOW {
            gap
        } else if way < STILL {
            // the server has not moved it since
            return false;
        } else {
            f64::from(way / speed) * 1_000.0
        };
        let time = last.time + took;
        let time = time + (packet.arrived - time) * TAKEN_BACK;
        let time = time
            .clamp(packet.arrived - OFF, packet.arrived + OFF)
            .max(last.time + 1.0);
        let before = self.shown(packet.arrived);
        if self.states.len() >= KEPT {
            self.states.pop_front();
        }
        self.states.push_back(State { time, packet });
        if let (Some(before), Some(after)) = (before, self.on_its_way(packet.arrived - BEHIND)) {
            self.off = difference(before.place, after.place);
            self.since = packet.arrived;
        }
        (took - gap).abs() > UNEVEN
    }

    /// Where the car is shown at this time, or nothing before its first
    /// packet or for a time that is none.
    pub fn shown(&self, now: f64) -> Option<Shown> {
        if !now.is_finite() {
            return None;
        }
        let shown = self.on_its_way(now - BEHIND)?;
        let left = ratio((-(now - self.since).max(0.0) / EASES).exp());
        let place = array::from_fn(|axis| at(shown.place, axis) + at(self.off, axis) * left);
        place
            .iter()
            .all(|number| number.is_finite())
            .then_some(Shown { place, ..shown })
    }

    fn start(&mut self, packet: Packet) {
        self.states.clear();
        self.states.push_back(State {
            time: packet.arrived,
            packet,
        });
        self.off = [0.0; 3];
    }

    /// The first packet that stands for a later time.
    // #[gamma::skip(reason = "at the very time of a packet both ways lead to its place")]
    fn next(&self, time: f64) -> Option<usize> {
        self.states.iter().position(|state| state.time > time)
    }

    /// Where the packets have the car at the time `time`.
    fn on_its_way(&self, time: f64) -> Option<Shown> {
        let Some(next) = self.next(time) else {
            return self.past_the_last(time);
        };
        let to = self.states.get(next)?;
        let Some(from) = next.checked_sub(1).and_then(|last| self.states.get(last)) else {
            return Some(Shown {
                place: driven(&to.packet, time - to.time),
                turned: to.packet.turned,
            });
        };
        let part = ratio((time - from.time) / (to.time - from.time));
        Some(Shown {
            place: mixed(from.packet.place, to.packet.place, part),
            turned: turned(from.packet.turned, to.packet.turned, part),
        })
    }

    fn past_the_last(&self, time: f64) -> Option<Shown> {
        let last = self.states.back()?;
        let past = time - last.time;
        let before = self.states.iter().nth_back(1);
        Some(Shown {
            place: driven(&last.packet, past.min(GOES_ON)),
            turned: before.map_or(last.packet.turned, |before| {
                let ways = 1.0 + past / (last.time - before.time);
                turned(
                    before.packet.turned,
                    last.packet.turned,
                    ratio(ways.min(TURNS_ON)),
                )
            }),
        })
    }
}

/// Where the car of `packet` is so many milliseconds later at its speed.
fn driven(packet: &Packet, later: f64) -> [f32; 3] {
    let later = seconds(later);
    array::from_fn(|axis| at(packet.place, axis) + at(packet.speed, axis) * later)
}

/// Turned from `from` to `to` by this part of the way, the shorter way round.
fn turned(from: [f32; 4], to: [f32; 4], part: f32) -> [f32; 4] {
    let along: f32 = from.iter().zip(to).map(|(from, to)| from * to).sum();
    let to = if along < 0.0 {
        to.map(|number| -number)
    } else {
        to
    };
    let mixed = mixed(from, to, part);
    let long = length(mixed);
    if long > 0.0 {
        mixed.map(|number| number / long)
    } else {
        to
    }
}

fn mixed<const N: usize>(from: [f32; N], to: [f32; N], part: f32) -> [f32; N] {
    array::from_fn(|axis| at(from, axis) + (at(to, axis) - at(from, axis)) * part)
}

pub(super) fn difference(from: [f32; 3], less: [f32; 3]) -> [f32; 3] {
    array::from_fn(|axis| at(from, axis) - at(less, axis))
}

/// How long the vector of these numbers is.
pub(super) fn length<const N: usize>(numbers: [f32; N]) -> f32 {
    numbers
        .iter()
        .map(|number| number * number)
        .sum::<f32>()
        .sqrt()
}

/// The number on this axis, of which each vector here has enough.
fn at<const N: usize>(numbers: [f32; N], axis: usize) -> f32 {
    numbers.get(axis).copied().unwrap_or_default()
}

fn seconds(milliseconds: f64) -> f32 {
    ratio(milliseconds / 1_000.0)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a part of a way or a few seconds, which need no more than an f32 holds"
)]
fn ratio(number: f64) -> f32 {
    number as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step of the physics.
    const STEP: f64 = 3.0;

    /// A quaternion turned by this angle about the axis that points up.
    fn about_up(angle: f64) -> [f32; 4] {
        [
            0.0,
            ratio((angle / 2.0).sin()),
            0.0,
            ratio((angle / 2.0).cos()),
        ]
    }

    fn angle(turned: [f32; 4]) -> f64 {
        2.0 * f64::from(turned[1]).atan2(f64::from(turned[3]))
    }

    /// A car that drives along the first axis, by how far it is and how fast
    /// at a time of the server.
    fn along(arrived: f64, place: f64, speed: f64) -> Packet {
        Packet {
            arrived,
            place: [ratio(place), 600.0, -4_900.0],
            turned: about_up(0.0),
            speed: [ratio(speed), 0.0, 0.0],
        }
    }

    /// A server that moves its traffic every `moves` milliseconds and sends it
    /// every `sends`, up to `until`, as the packets that arrive.
    fn server(moves: f64, sends: f64, until: f64, car: impl Fn(f64) -> (f64, f64)) -> Vec<Packet> {
        let mut packets = Vec::new();
        let mut sent = 1_000.0;
        while sent < until {
            let (place, speed) = car((sent / moves).floor() * moves / 1_000.0);
            // the physics takes what came by the step
            packets.push(along((sent / STEP).ceil() * STEP, place, speed));
            sent += sends;
        }
        packets
    }

    /// The car's place at each step of the physics, from a second after the
    /// first packet to the last one.
    fn shown(packets: &[Packet]) -> Vec<(f64, f64)> {
        let (mut path, mut now, mut waiting) = (Path::default(), 999.0, packets.iter().peekable());
        let mut places = Vec::new();
        while waiting.peek().is_some() {
            now += STEP;
            while let Some(packet) = waiting.next_if(|packet| packet.arrived <= now) {
                path.heard(*packet);
            }
            if now >= 2_000.0 {
                places.push((now, f64::from(path.shown(now).unwrap().place[0])));
            }
        }
        places
    }

    /// The least and the most speed on the screen over five steps, in metres
    /// a second.
    fn speeds(places: &[(f64, f64)]) -> (f64, f64) {
        let speeds = places
            .windows(6)
            .map(|steps| (steps[5].1 - steps[0].1) / (5.0 * STEP) * 1_000.0);
        speeds.fold((f64::MAX, f64::MIN), |(least, most), speed| {
            (least.min(speed), most.max(speed))
        })
    }

    #[test]
    fn a_car_goes_on_at_its_own_speed_whatever_the_server_s_beat() {
        // the server of a drive online, one that moves its traffic as it sends it, a slow one and one that sends a state twice
        for (moves, sends) in [
            (40.0, 96.0),
            (96.0, 96.0),
            (3.0, 91.0),
            (50.0, 120.0),
            (100.0, 60.0),
        ] {
            for speed in [4.0, 13.0, 36.0] {
                let packets = server(moves, sends, 12_000.0, |time| (time * speed, speed));
                let places = shown(&packets);
                let (least, most) = speeds(&places);
                assert!(
                    least > 0.94 * speed && most < 1.06 * speed,
                    "moved every {moves} and sent every {sends} at {speed}, {least} to {most}"
                );
                for (now, place) in places {
                    let behind = now - place / speed * 1_000.0;
                    // what it is behind, and half a beat for how old a packet is
                    let old = BEHIND + moves / 2.0;
                    assert!((behind - old).abs() < 45.0, "{behind} behind at {now}");
                }
            }
        }
    }

    #[test]
    fn a_car_that_stops_dead_goes_no_farther_than_it_does_there() {
        // 20 m/s, and against a wall at five seconds
        let packets = server(40.0, 96.0, 9_000.0, |time| {
            if time < 5.0 {
                (time * 20.0, 20.0)
            } else {
                (100.0, 0.0)
            }
        });
        let places = shown(&packets);
        let farthest = places
            .iter()
            .fold(0.0_f64, |most, (_, place)| most.max(*place));
        assert!(farthest < 100.6, "{farthest}");
        assert!((places.last().unwrap().1 - 100.0).abs() < 0.01);
    }

    #[test]
    fn a_car_that_brakes_and_starts_again_follows_without_a_leap() {
        // from 15 m/s to a stop within three seconds from the second one on, and off again at the seventh
        let packets = server(40.0, 96.0, 12_000.0, |time| match time {
            ..2.0 => (time * 15.0, 15.0),
            2.0..5.0 => (
                30.0 + (time - 2.0) * 15.0 - (time - 2.0).powi(2) * 2.5,
                15.0 - (time - 2.0) * 5.0,
            ),
            5.0..7.0 => (52.5, 0.0),
            _ => (52.5 + (time - 7.0).powi(2) * 1.5, (time - 7.0) * 3.0),
        });
        let places = shown(&packets);
        let (least, most) = speeds(&places);
        assert!(least > -0.05 && most < 15.8, "{least} to {most}");
        for pair in places.windows(2) {
            assert!((pair[1].1 - pair[0].1).abs() < 0.06, "{pair:?}");
        }
    }

    #[test]
    fn lost_packets_leave_a_car_at_its_speed_and_it_stands_in_the_end() {
        let mut packets = server(40.0, 96.0, 8_000.0, |time| (time * 14.0, 14.0));
        // one is lost here and there, and two in a row once
        for lost in [50, 33, 32, 20] {
            packets.remove(lost);
        }
        let (least, most) = speeds(&shown(&packets));
        assert!(least > 0.9 * 14.0 && most < 1.1 * 14.0, "{least} to {most}");

        let mut path = Path::default();
        path.heard(along(1_000.0, 0.0, 10.0));
        path.heard(along(1_100.0, 1.0, 10.0));
        let place = |now: f64| path.shown(now).unwrap().place[0];
        assert!((place(1_200.0) - 1.0).abs() < 1e-3);
        assert!((place(1_300.0) - 2.0).abs() < 1e-3);
        assert!((place(1_400.0) - 3.0).abs() < 1e-3);
        assert_eq!(place(1_500.0), place(1_400.0));
    }

    #[test]
    fn a_car_whose_speed_is_told_wrong_stays_near_its_packets() {
        // a third too slow, so each way seems to take half as long again, and twice too fast, so it seems to take half as long
        // with that it runs ahead for up to 60 ms past each packet, some 20 ms more than it is behind, and what it has not eased back of the ways before doubles to 110
        for (told, near) in [(10.0, 30.0..220.0), (30.0, -130.0..220.0)] {
            let packets = server(40.0, 96.0, 12_000.0, |time| (time * 15.0, told));
            for (now, place) in shown(&packets) {
                let behind = now - place / 15.0 * 1_000.0;
                assert!(near.contains(&behind), "{behind} at {now}");
            }
        }
    }

    #[test]
    fn packets_that_come_at_once_stay_in_their_order() {
        let mut path = Path::default();
        // told so slow that each packet stands for the latest time it may
        for (arrived, place) in [(1_000.0, 0.0), (1_100.0, 1.0), (1_200.0, 2.0)] {
            path.heard(along(arrived, place, 2.0));
        }
        // a step later and hardly further, which would be before the last
        path.heard(along(1_203.0, 2.011, 2.0));
        let times: Vec<_> = path.states.iter().map(|state| state.time).collect();
        assert_eq!(times, [1_000.0, 1_160.0, 1_260.0, 1_261.0]);
        for pair in times.windows(2) {
            assert!(pair[1] - pair[0] >= 1.0, "{times:?}");
        }
    }

    #[test]
    fn a_car_eases_over_to_where_a_new_packet_has_it() {
        let mut path = Path::default();
        path.heard(along(1_000.0, 0.0, 10.0));
        path.heard(along(1_100.0, 1.0, 10.0));
        let aside = |path: &Path, now: f64| path.shown(now).unwrap().place[2] + 4_900.0;
        // two were lost, and in the meantime it went a metre to the side
        let mut late = along(1_400.0, 4.0, 10.0);
        late.place[2] += 1.0;
        let before = path.shown(1_400.0).unwrap().place;
        path.heard(late);
        let after = path.shown(1_400.0).unwrap().place;
        assert!(
            length(difference(after, before)) < 0.01,
            "{before:?} {after:?}"
        );
        // it is past its last packet from here on, and what it is off goes by a third in each 60 ms or so
        let off = 1.0 - aside(&path, 1_550.0);
        assert!((0.2..0.26).contains(&off), "{off}");
        let ratio = (1.0 - aside(&path, 1_700.0)) / off;
        assert!((ratio - 0.368).abs() < 0.01, "{ratio}");
        assert!((aside(&path, 2_600.0) - 1.0).abs() < 0.002);
    }

    #[test]
    fn a_slow_car_goes_by_the_time_between_its_packets() {
        let mut path = Path::default();
        path.heard(along(1_000.0, 0.0, 1.0));
        // its way would say 40 ms
        assert!(!path.heard(along(1_100.0, 0.04, 1.0)));
        let place = path.shown(1_150.0).unwrap().place[0];
        assert!((place - 0.02).abs() < 1e-4, "{place}");
    }

    #[test]
    fn a_car_set_elsewhere_or_long_gone_starts_anew() {
        for (arrived, place, anew) in [
            // ten metres on, which it can have driven
            (1_300.0, 10.5, false),
            (1_100.0, 9.0, false),
            (1_100.0, 10.0, false),
            (1_100.0, 10.5, true),
            // as far as twice what it can have driven, and a little more
            (1_375.0, 15.0, false),
            (1_375.0, 15.1, true),
            // at one and the same moment
            (1_000.0, 0.5, true),
            (1_100.0, -300.0, true),
            (1_450.0, 1.0, false),
            (1_451.0, 1.0, true),
            // the physics' clock was set back
            (900.0, 1.0, true),
        ] {
            let mut path = Path::default();
            path.heard(along(1_000.0, 0.0, 20.0));
            path.heard(along(arrived, place, 20.0));
            assert_eq!(
                path.states.len(),
                if anew { 1 } else { 2 },
                "{arrived} {place}"
            );
            if anew {
                let shown = path.shown(arrived + BEHIND).unwrap();
                assert_eq!(shown.place[0], ratio(place));
            }
        }
    }

    #[test]
    fn a_car_turns_as_evenly_as_it_drives() {
        // a bend taken at half a turn in ten seconds, through the angle where a quaternion's sign flips
        let turning = std::f64::consts::PI / 10.0;
        let mut path = Path::default();
        let packets = server(40.0, 96.0, 30_000.0, |time| (time * 12.0, 12.0));
        let (mut now, mut last, mut waiting) = (999.0, None, packets.iter().peekable());
        while waiting.peek().is_some() {
            now += STEP;
            while let Some(packet) = waiting.next_if(|packet| packet.arrived <= now) {
                let time = f64::from(packet.place[0]) / 12.0;
                let half = time * turning / 2.0;
                let sign = if half.rem_euclid(std::f64::consts::TAU) < 3.0 {
                    1.0
                } else {
                    -1.0
                };
                let turned = about_up(time * turning).map(|number| number * sign);
                path.heard(Packet { turned, ..*packet });
            }
            let shown = path.shown(now).unwrap();
            assert!((length(shown.turned) - 1.0).abs() < 1e-5);
            let place = f64::from(shown.place[0]) / 12.0;
            if now > 2_000.0 {
                let off = (angle(shown.turned) - place * turning).rem_euclid(std::f64::consts::TAU);
                let off = off.min(std::f64::consts::TAU - off);
                assert!(off < 0.02, "{off} off its way at {now}");
                let on =
                    (angle(shown.turned) - last.unwrap_or(0.0)).rem_euclid(std::f64::consts::TAU);
                assert!(
                    last.is_none() || (0.0..0.003).contains(&on),
                    "{on} at {now}"
                );
                last = Some(angle(shown.turned));
            }
        }
    }

    #[test]
    fn past_its_last_packet_a_car_turns_on_for_half_a_way() {
        let mut path = Path::default();
        let turned = |arrived, angle| Packet {
            turned: about_up(angle),
            ..along(arrived, 0.0, 0.0)
        };
        path.heard(turned(1_000.0, 0.0));
        path.heard(turned(1_100.0, 0.02));
        for (now, expected) in [
            (1_150.0, 0.01),
            (1_200.0, 0.02),
            (1_240.0, 0.028),
            (1_250.0, 0.03),
            (1_400.0, 0.03),
        ] {
            let shown = angle(path.shown(now).unwrap().turned);
            assert!((shown - expected).abs() < 1e-4, "{shown} at {now}");
        }
        // a quaternion of nothing gives way to the one it goes to
        assert_eq!(super::turned([0.0; 4], [0.0; 4], 0.5), [0.0; 4]);
        // half a turn away both ways round are as long, and it takes the one it is told
        let half = super::turned([0.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0], 0.25);
        assert!(half[1] > 0.3, "{half:?}");
    }

    #[test]
    fn a_packet_is_uneven_where_the_car_drove_for_another_time() {
        let mut path = Path::default();
        assert!(!path.heard(along(1_000.0, 0.0, 10.0)));
        for (arrived, place, uneven) in [
            (1_096.0, 0.8, true),
            (1_192.0, 2.0, true),
            (1_288.0, 2.9, false),
            // the same state once more
            (1_384.0, 2.9, false),
        ] {
            assert_eq!(
                path.heard(along(arrived, place, 10.0)),
                uneven,
                "at {arrived}"
            );
        }
        assert_eq!(path.states.len(), 4);
        path.heard(along(1_480.0, 4.8, 10.0));
        assert_eq!(path.states.len(), 4);

        // at the very limits, of its speed, of the difference and of what is a way at all
        for (gap, place, speed, uneven, kept) in [
            (100.0, 0.1, 2.0, true, 2),
            (100.0, 0.1, 1.9, false, 2),
            (52.5, 0.5, 8.0, false, 2),
            (52.0, 0.5, 8.0, true, 2),
            (100.0, 0.01, 10.0, true, 2),
            (100.0, 0.009, 10.0, false, 1),
        ] {
            let mut path = Path::default();
            path.heard(along(1_000.0, 0.0, speed));
            let heard = path.heard(along(1_000.0 + gap, place, speed));
            assert_eq!(
                (heard, path.states.len()),
                (uneven, kept),
                "{gap} {place} {speed}"
            );
        }
    }

    #[test]
    fn a_car_without_a_packet_and_a_place_that_is_none_are_not_shown() {
        assert_eq!(Path::default().shown(1_000.0), None);
        let mut path = Path::default();
        path.heard(along(1_000.0, f64::NAN, 10.0));
        assert_eq!(path.shown(1_000.0), None);
        let mut path = Path::default();
        path.heard(along(1_000.0, 5.0, 10.0));
        assert_eq!(path.shown(f64::NAN), None);
        // the first one stands as far behind as all
        let first = path.shown(1_000.0).unwrap();
        assert!((first.place[0] - 4.0).abs() < 1e-4);
        assert_eq!(first.turned, about_up(0.0));
    }
}

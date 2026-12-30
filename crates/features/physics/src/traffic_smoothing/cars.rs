//! All traffic cars of a server, each on a way of its own, and what the log
//! says of them.

use std::collections::HashMap;

use super::path::{Packet, Path, Shown, difference, length};

/// The longest time between two looks at a car whose speed on the screen is
/// held against its own, in milliseconds. The physics' steps are 3.
const LONGEST_LOOK: f64 = 10.0;

/// The speed from which that says something, in metres a second.
const DRIVES: f32 = 5.0;

/// How far the speed on the screen may be from the car's own to count as
/// even.
const EVEN: f64 = 0.1;

/// One car.
#[derive(Debug, Default)]
struct Car {
    path: Path,
    /// When its last packet arrived.
    arrived: Option<f64>,
    /// Where it was shown last, and when.
    shown: Option<(f64, [f32; 3])>,
    /// The last look that had it.
    look: u64,
}

/// The cars there are, and the session's totals.
#[derive(Debug, Default)]
pub struct Cars {
    by_number: HashMap<u16, Car>,
    look: u64,
    came: u64,
    packets: u64,
    uneven: u64,
    /// How often a car that drives was looked at, and how often its speed on
    /// the screen was its own.
    driving: u64,
    even: u64,
}

impl Cars {
    /// The game goes over its cars once more. Those it did not have the last
    /// time are gone.
    pub fn look(&mut self) {
        let last = self.look;
        self.by_number.retain(|_, car| car.look == last);
        self.look = last.saturating_add(1);
    }

    /// Where the car with this number and this last packet is shown now, or
    /// nothing to leave it where the game has it.
    pub fn place(&mut self, number: u16, packet: Packet, now: f64) -> Option<Shown> {
        let came = &mut self.came;
        let car = self.by_number.entry(number).or_insert_with(|| {
            *came = came.saturating_add(1);
            Car::default()
        });
        car.look = self.look;
        if car.arrived != Some(packet.arrived) {
            car.arrived = Some(packet.arrived);
            self.packets = self.packets.saturating_add(1);
            if car.path.heard(packet) {
                self.uneven = self.uneven.saturating_add(1);
            }
        }
        let shown = car.path.shown(now)?;
        let own = length(packet.speed);
        if let Some((before, place)) = car.shown.replace((now, shown.place)) {
            let took = now - before;
            if own > DRIVES && took > 0.0 && took <= LONGEST_LOOK {
                let way = length(difference(shown.place, place));
                self.driving = self.driving.saturating_add(1);
                if is_even(f64::from(way) / took * 1_000.0, f64::from(own)) {
                    self.even = self.even.saturating_add(1);
                }
            }
        }
        Some(shown)
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let Cars {
            came,
            packets,
            uneven,
            driving,
            even,
            ..
        } = self;
        if *packets == 0 {
            return "no server sent any traffic".to_owned();
        }
        let line = format!(
            "a server sent {came} traffic cars in {packets} packets, and in {uneven} of them the car had driven for another time than went by"
        );
        match even.saturating_mul(100).checked_div(*driving) {
            Some(percent) => format!(
                "{line}. They drove at their own speed on the screen, to a tenth, for {percent} % of the time"
            ),
            None => line,
        }
    }
}

/// Whether a car's speed on the screen is its own.
// #[gamma::skip(reason = "no two of these numbers are a tenth apart to the last bit")]
fn is_even(shown: f64, own: f64) -> bool {
    (shown / own - 1.0).abs() <= EVEN
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packet of a car on the first axis at 10 m/s.
    fn packet(arrived: f64, place: f32) -> Packet {
        Packet {
            arrived,
            place: [place, 0.0, 0.0],
            turned: [0.0, 0.0, 0.0, 1.0],
            speed: [10.0, 0.0, 0.0],
        }
    }

    #[test]
    fn each_car_goes_its_own_way() {
        let mut cars = Cars::default();
        cars.look();
        let first = cars.place(7, packet(1_000.0, 5.0), 1_000.0).unwrap();
        let second = cars.place(9, packet(1_000.0, -5.0), 1_000.0).unwrap();
        assert_eq!((first.place[0], second.place[0]), (4.0, -6.0));
        cars.look();
        // the same packet a step later
        let first = cars.place(7, packet(1_000.0, 5.0), 1_050.0).unwrap();
        assert!((first.place[0] - 4.5).abs() < 1e-4);
        assert_eq!((cars.came, cars.packets), (2, 2));
    }

    #[test]
    fn a_car_the_game_let_go_starts_anew() {
        let mut cars = Cars::default();
        cars.look();
        cars.place(7, packet(1_000.0, 5.0), 1_000.0);
        cars.look();
        cars.look();
        assert!(cars.by_number.is_empty());
        // its number is another car's now, whose way starts here
        let shown = cars.place(7, packet(1_100.0, 6.5), 1_100.0).unwrap();
        assert_eq!(shown.place[0], 5.5);
        assert_eq!(cars.came, 2);
    }

    #[test]
    fn a_place_that_is_none_is_left_to_the_game() {
        let mut cars = Cars::default();
        assert_eq!(cars.place(7, packet(1_000.0, f32::NAN), 1_000.0), None);
        assert_eq!(cars.place(8, packet(1_000.0, 1.0), f64::NAN), None);
    }

    #[test]
    fn the_line_counts_cars_packets_and_even_steps() {
        let mut cars = Cars::default();
        assert_eq!(cars.summary(), "no server sent any traffic");
        cars.look();
        cars.place(7, packet(1_000.0, 0.0), 1_000.0);
        let line = "a server sent 1 traffic cars in 1 packets, and in 0 of them the car had driven for another time than went by";
        assert_eq!(cars.summary(), line);
        // 80 ms of way in 96, then one step on it, one of a leap in time and one that goes back
        cars.place(7, packet(1_096.0, 0.8), 1_096.0);
        for now in [1_099.0, 1_102.0, 1_105.0, 1_150.0, 1_149.0] {
            cars.place(7, packet(1_096.0, 0.8), now);
        }
        assert_eq!((cars.packets, cars.uneven), (2, 1));
        assert_eq!((cars.driving, cars.even), (3, 3));
        cars.driving = 200;
        cars.even = 197;
        assert_eq!(
            cars.summary(),
            "a server sent 1 traffic cars in 2 packets, and in 1 of them the car had driven for another time than went by. They drove at their own speed on the screen, to a tenth, for 98 % of the time"
        );
    }

    #[test]
    fn a_car_off_its_speed_and_one_that_hardly_drives_are_not_even() {
        // a car of 10 m/s that came over the last step at another speed
        for (speed, even) in [(8.8, 0), (9.2, 1), (10.8, 1), (11.2, 0)] {
            let mut cars = Cars::default();
            let now = cars.place(7, packet(1_000.0, 0.0), 1_003.0).unwrap();
            let before = now.place[0] - 0.003 * speed;
            cars.by_number.get_mut(&7).unwrap().shown = Some((1_000.0, [before, 0.0, 0.0]));
            cars.place(7, packet(1_000.0, 0.0), 1_003.0);
            assert_eq!((cars.driving, cars.even), (1, even), "{speed}");
        }
        let mut cars = Cars::default();
        let slow = Packet {
            speed: [5.0, 0.0, 0.0],
            ..packet(1_000.0, 0.0)
        };
        for now in [1_000.0, 1_003.0, 1_006.0] {
            cars.place(7, slow, now);
        }
        assert_eq!(cars.driving, 0);
    }

    #[test]
    fn two_looks_at_one_moment_or_far_apart_say_nothing_of_a_speed() {
        for (took, counted) in [(-3.0, 0), (0.0, 0), (3.0, 1), (10.0, 1), (10.1, 0)] {
            let mut cars = Cars::default();
            cars.place(7, packet(1_000.0, 0.0), 1_050.0);
            cars.place(7, packet(1_000.0, 0.0), 1_050.0 + took);
            assert_eq!((cars.driving, cars.even), (counted, counted), "{took}");
        }
    }
}

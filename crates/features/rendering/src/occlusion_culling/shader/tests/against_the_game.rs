//! Our shader held against the game's own, taken from the player's exe, on
//! random objects. They differ in the depth test alone, so with nothing
//! that may be hidden both keep the same instances, faded alike.

use std::fs;
use std::path::PathBuf;

use super::scene::{Camera, Car, Culling, Instance, Level, Object, Scene, cuboid};
use crate::occlusion_culling::shader::CULLING;

/// How the game's shader starts on 0.10.2, its length the last four bytes.
const GAME_SHADER_START: [u8; 28] = [
    0x44, 0x58, 0x42, 0x43, 0x22, 0x18, 0x7B, 0xCB, 0x49, 0x8A, 0x94, 0xAC, 0xBA, 0x33, 0xE8, 0x97,
    0x00, 0x13, 0xF0, 0x72, 0x01, 0x00, 0x00, 0x00, 0xB8, 0x60, 0x00, 0x00,
];

fn game_shader() -> Vec<u8> {
    let folder = std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
    let exe = fs::read(PathBuf::from(folder).join("AssettoCorsaEVO.exe")).unwrap();
    let at = exe
        .windows(GAME_SHADER_START.len())
        .position(|bytes| bytes == GAME_SHADER_START)
        .expect("the exe holds the culling shader of 0.10.2");
    exe[at..at + 0x60B8].to_vec()
}

/// A plain xorshift, so a failing scene comes back from its number.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }

    fn below(&mut self, limit: u32) -> u32 {
        self.roll() % limit
    }

    fn one_in(&mut self, times: u32) -> bool {
        self.below(times) == 0
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        let share = f32::from(u16::try_from(self.below(1 << 16)).unwrap()) / 65_536.0;
        low + (high - low) * share
    }

    fn point(&mut self, reach: f32) -> [f32; 3] {
        [(); 3].map(|()| self.between(-reach, reach))
    }
}

fn instance(dice: &mut Dice, around: [f32; 3]) -> Instance {
    let turn = [(); 4].map(|()| dice.between(-1.0, 1.0));
    let length = turn.iter().map(|v| v * v).sum::<f32>().sqrt();
    let reach = if dice.one_in(10) { 3.0 } else { 120.0 };
    let offset = dice.point(reach);
    Instance {
        at: [0, 1, 2].map(|axis| around[axis] + offset[axis]),
        turn: turn.map(|v| v / length),
        scale: if dice.one_in(20) {
            [0.0; 3]
        } else {
            [(); 3].map(|()| dice.between(0.25, 3.0))
        },
        density: u16::try_from(dice.below(1 << 16)).unwrap(),
        alpha: u8::try_from(dice.below(1 << 8)).unwrap(),
    }
}

fn object(dice: &mut Dice, around: [f32; 3]) -> Object {
    let low = dice.point(4.0);
    let size = dice.point(4.0).map(f32::abs);
    let count = 1 + dice.below(8);
    let mut from = 0.0;
    let levels = (0..count)
        .map(|level| {
            if level > 0 {
                from += dice.between(1.0, 40.0);
            }
            Level {
                from,
                fades_over: if dice.one_in(3) {
                    0.0
                } else {
                    dice.between(0.5, 6.0)
                },
                density: u16::try_from(dice.below(1 << 16)).unwrap(),
            }
        })
        .collect();
    let instances = 1 + dice.below(200);
    Object {
        bounds: cuboid(low, [0, 1, 2].map(|axis| low[axis] + size[axis])),
        drawn_to: if dice.one_in(3) {
            0.0
        } else {
            dice.between(20.0, 150.0)
        },
        fade_out_over: dice.between(0.5, 10.0),
        levels,
        may_be_hidden: false,
        facing: dice.roll() & 0x7777_7777,
        appeared_at: if dice.one_in(3) {
            dice.between(98.0, 101.0)
        } else {
            0.0
        },
        appears_over: if dice.one_in(4) {
            0.0
        } else {
            dice.between(0.5, 3.0)
        },
        gone_beside_cars: if dice.one_in(3) {
            dice.between(0.5, 5.0)
        } else {
            0.0
        },
        fades_beside_cars: if dice.one_in(3) {
            0.0
        } else {
            dice.between(0.5, 5.0)
        },
        tinted: dice.one_in(3),
        instances: (0..instances).map(|_| instance(dice, around)).collect(),
    }
}

fn scene(number: u64) -> Scene {
    let mut dice = Dice((number + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let around = dice.point(3000.0);
    let camera = |dice: &mut Dice| Camera {
        at: {
            // often right among the objects, some of them around the camera
            let reach = if dice.one_in(2) { 1.0 } else { 20.0 };
            let offset = dice.point(reach);
            [0, 1, 2].map(|axis| around[axis] + offset[axis])
        },
        degrees: dice.between(-180.0, 180.0),
        shifted_pixels: dice.between(-0.5, 0.5),
    };
    let mut scene = Scene::new(&[], (0..12).map(|_| object(&mut dice, around)).collect());
    scene.now = camera(&mut dice);
    scene.before = camera(&mut dice);
    scene.stereo = dice.one_in(3);
    scene.draw_past_near_plane = dice.one_in(3);
    scene.distance_scale = dice.between(0.5, 2.0);
    scene.noise = dice.roll();
    scene.cars = (0..dice.below(5))
        .map(|_| {
            let offset = dice.point(60.0);
            Car {
                centre: [0, 1, 2].map(|axis| around[axis] + offset[axis]),
                half: [0.9, 0.6, 2.2],
                degrees: dice.between(-180.0, 180.0),
            }
        })
        .collect();
    scene
}

#[test]
#[ignore = "needs the game's exe through ACEVO_GAME_DIR, run by hand with --ignored"]
fn keeps_and_fades_the_same_instances_as_the_game_s_own_shader() {
    let ours = Culling::new(CULLING);
    let theirs = Culling::new(&game_shader());
    let mut kept = 0;
    for number in 0..300 {
        let scene = scene(number);
        let (own, game) = (ours.run(&scene), theirs.run(&scene));
        let first = own
            .kept
            .iter()
            .zip(&game.kept)
            .position(|(own, game)| own != game);
        assert!(
            own == game,
            "scene {number}: ours keeps {} and the game's {}, first apart at {first:?}, {:?} against {:?}, counters {:?} against {:?}",
            own.kept.len(),
            game.kept.len(),
            first.map(|at| own.kept[at]),
            first.map(|at| game.kept[at]),
            own.counters,
            game.counters,
        );
        kept += own.kept.len();
    }
    assert!(
        kept > 10_000,
        "only {kept} instances were kept, too few to tell"
    );
}

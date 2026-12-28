//! What each texture on the screen has needed of late. The graphics card's
//! word on that jumps from frame to frame, since one pixel in 256 speaks for
//! all, and it is too low for a surface seen at a flat angle. So each
//! texture keeps the most it needed in its last passes, and gets more.

use std::collections::BTreeMap;

use acevo_hook::texture_order::{Asked, Sight};

use crate::rule::{STEPS, steps_needed};

/// The passes on the screen a need holds for, about eight seconds of the four
/// a second that `acevo-texture-loads` has the game make.
const PASSES: usize = 32;

/// The levels a texture gets beyond the card's word. The card goes by the
/// direction a surface is squashed in most, while the game filters along
/// that one, up to 8 times at its high setting and up to 16 at most. So
/// ground at a flat angle shows up to three levels more, and four at 16.
/// Two take most of it for a fraction of the memory of three.
const FLAT: u32 = 2;

/// The needs of every texture asked for in the last pass.
#[derive(Debug, Default)]
pub(crate) struct Needs {
    of: BTreeMap<u64, Need>,
    pass: u64,
}

impl Needs {
    pub(crate) const fn new() -> Needs {
        Needs {
            of: BTreeMap::new(),
            pass: 0,
        }
    }

    /// A pass's asks with the detail each texture needed at most of late, in
    /// place of what the card says right now.
    pub(crate) fn steady(&mut self, asks: &[Asked]) -> Vec<Asked> {
        self.pass += 1;
        let steady = asks.iter().map(|asked| self.steady_one(asked)).collect();
        let pass = self.pass;
        self.of.retain(|_, need| need.pass == pass);
        steady
    }

    fn steady_one(&mut self, asked: &Asked) -> Asked {
        let (Sight::Now { detail } | Sight::Before { detail, .. }) = asked.sight else {
            return *asked;
        };
        let steps = u8::try_from(steps_needed(asked, detail)).unwrap_or(u8::MAX);
        let pass = self.pass;
        let need = self.of.entry(asked.texture).or_insert(Need {
            steps: [steps; PASSES],
            next: 0,
            pass,
        });
        if need.pass != pass {
            need.pass = pass;
            if matches!(asked.sight, Sight::Now { .. }) {
                need.note(steps);
            }
        }
        let detail = STEPS + need.fewest().saturating_sub(FLAT);
        let sight = match asked.sight {
            Sight::Never => Sight::Never,
            Sight::Now { .. } => Sight::Now { detail },
            Sight::Before { frames, .. } => Sight::Before { detail, frames },
        };
        Asked { sight, ..*asked }
    }
}

/// The steps down from its finest level a texture needed in its last passes
/// on the screen.
#[derive(Debug)]
struct Need {
    steps: [u8; PASSES],
    /// Where the next pass goes, over the oldest.
    next: usize,
    /// The pass that last asked for the texture.
    pass: u64,
}

impl Need {
    /// Notes what one more pass on the screen needed.
    fn note(&mut self, steps: u8) {
        if let Some(oldest) = self.steps.get_mut(self.next) {
            *oldest = steps;
        }
        self.next = (self.next + 1) % PASSES;
    }

    /// The fewest steps down of all it holds, which is the most detail.
    fn fewest(&self) -> u32 {
        self.steps.iter().copied().min().map_or(0, u32::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A texture of 4096 texels with five levels, the coarsest of 256.
    const GRAVEL: Asked = Asked {
        texture: 0xA0,
        width: 4096,
        height: 4096,
        levels: 5,
        class: 6,
        sight: Sight::Never,
        level: 1,
        loaded: 0,
        rank: 25_000,
        hidden: false,
    };

    /// The card's word for needing this many texels of it.
    fn needs(texels: u32) -> u32 {
        32 - texels.ilog2()
    }

    fn now(texels: u32) -> Asked {
        Asked {
            sight: Sight::Now {
                detail: needs(texels),
            },
            ..GRAVEL
        }
    }

    /// The detail that is this many steps down from the finest level.
    fn down(steps: u32) -> Sight {
        Sight::Now { detail: 64 + steps }
    }

    /// What a pass with this ask alone makes of its sight.
    fn sight(needs: &mut Needs, asked: Asked) -> Sight {
        let steady = needs.steady(&[asked]);
        assert_eq!(steady.len(), 1);
        assert_eq!(
            Asked {
                sight: asked.sight,
                ..steady[0]
            },
            asked
        );
        steady[0].sight
    }

    #[test]
    fn a_texture_gets_two_levels_more_than_the_card_says() {
        for (texels, steps) in [(256, 2), (512, 1), (1024, 0), (2048, 0), (4096, 0)] {
            assert_eq!(sight(&mut Needs::new(), now(texels)), down(steps));
        }
        // the finer the texture, the further down the same need lies
        let coarser = Asked {
            width: 512,
            height: 1024,
            levels: 3,
            ..now(256)
        };
        assert_eq!(sight(&mut Needs::new(), coarser), down(0));
        // the card's other way to say it, in steps down
        let steps = Asked {
            sight: down(4),
            ..GRAVEL
        };
        assert_eq!(sight(&mut Needs::new(), steps), down(2));
    }

    #[test]
    fn a_need_holds_for_eight_seconds_of_passes_on_the_screen() {
        let mut needs = Needs::new();
        assert_eq!(sight(&mut needs, now(128)), down(3));
        // one look at the ground right before the car
        assert_eq!(sight(&mut needs, now(512)), down(1));
        for _ in 0..31 {
            assert_eq!(sight(&mut needs, now(128)), down(1));
        }
        assert_eq!(sight(&mut needs, now(128)), down(3));
    }

    #[test]
    fn a_pass_counts_a_texture_once_however_many_levels_it_asks_for() {
        let mut needs = Needs::new();
        sight(&mut needs, now(512));
        let levels = |texels| {
            (0..5).map(move |level| Asked {
                level,
                ..now(texels)
            })
        };
        for _ in 0..31 {
            let steady = needs.steady(&levels(128).collect::<Vec<_>>());
            assert!(steady.iter().all(|asked| asked.sight == down(1)));
            let levels: Vec<u8> = steady.iter().map(|asked| asked.level).collect();
            assert_eq!(levels, [0, 1, 2, 3, 4]);
        }
        let steady = needs.steady(&levels(128).collect::<Vec<_>>());
        assert!(steady.iter().all(|asked| asked.sight == down(3)));
    }

    #[test]
    fn a_texture_that_left_the_screen_keeps_what_it_needed_there() {
        let left = |texels, frames| Asked {
            sight: Sight::Before {
                detail: needs(texels),
                frames,
            },
            ..GRAVEL
        };
        let mut needs = Needs::new();
        sight(&mut needs, now(512));
        sight(&mut needs, now(128));
        // the card's last word was the smaller one
        for frames in (60..900).step_by(60) {
            let held = Sight::Before { detail: 65, frames };
            assert_eq!(sight(&mut needs, left(128, frames)), held);
        }
        // one nothing is known of goes by the card's word
        let held = Sight::Before {
            detail: 67,
            frames: 60,
        };
        assert_eq!(sight(&mut Needs::new(), left(128, 60)), held);
    }

    #[test]
    fn a_texture_the_card_never_reports_stays_as_it_is() {
        let mut needs = Needs::new();
        for _ in 0..3 {
            assert_eq!(sight(&mut needs, GRAVEL), Sight::Never);
        }
        assert!(needs.of.is_empty());
    }

    #[test]
    fn each_texture_has_a_need_of_its_own_until_a_pass_goes_without_it() {
        let mut needs = Needs::new();
        let other = |texels| Asked {
            texture: 0xB1,
            ..now(texels)
        };
        needs.steady(&[now(512), other(128)]);
        let sights = |steady: Vec<Asked>| -> Vec<Sight> {
            steady.into_iter().map(|asked| asked.sight).collect()
        };
        assert_eq!(
            sights(needs.steady(&[now(128), other(128)])),
            [down(1), down(3)]
        );
        // the first is not asked for and so forgotten
        assert_eq!(sights(needs.steady(&[other(256)])), [down(2)]);
        assert_eq!(needs.of.len(), 1);
        assert_eq!(
            sights(needs.steady(&[now(128), other(128)])),
            [down(3), down(2)]
        );
    }
}

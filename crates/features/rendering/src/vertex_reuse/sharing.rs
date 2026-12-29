//! Which corners of a model are alike in all the depth and the shadows can
//! see, and the list of corners that names one of them for all.

use crate::shared::model_lists::Model;

/// Where a corner's tangent lies in both of the game's kinds of corner, which
/// only the light of a pixel needs.
const TANGENT: std::ops::Range<usize> = 16..20;

/// The bytes of a corner of the outline some models have for their shadow.
pub const OUTLINE: usize = 16;

/// How many slots are tried for a corner before the model is left with its
/// own list. Half of all slots stay free, so some dozens are the most a model
/// ever needs. One whose corners all fell together would hold its loading for
/// a minute and a half without an end to it.
const MOST_TRIED: usize = 256;

/// The second list of a model, as long as its own and with the same triangles
/// in the same order. None where it would name more than nine corners for
/// each ten of the first, or where the model does not hold what it names.
///
/// A model with fewer than 13 corners for ten triangles shares them already.
/// Of 344 such ones in a captured forest and beside a field 21 would have
/// gained a tenth, for five times the work as the game loads.
pub fn share(model: &Model) -> Option<Vec<u16>> {
    let count = model.corners.len().checked_div(model.corner_bytes)?;
    if count.saturating_mul(30) < model.list.len().saturating_mul(13) {
        return None;
    }
    let mut firsts = Firsts::new(count.min(model.list.len()))?;
    // which corner stands for each, once the list has named it
    let mut stands: Vec<Option<u16>> = vec![None; count];
    let (mut named, mut kept) = (0_usize, 0_usize);
    let mut second = Vec::with_capacity(model.list.len());
    for &corner in model.list {
        let stand = stands.get_mut(usize::from(corner))?;
        let first = if let Some(first) = *stand {
            first
        } else {
            let first = firsts.first_like(model, corner)?;
            named = named.saturating_add(1);
            kept = kept.saturating_add(usize::from(first == corner));
            *stand = Some(first);
            first
        };
        second.push(first);
    }
    let gains = named != 0 && kept.saturating_mul(10) <= named.saturating_mul(9);
    gains.then_some(second)
}

/// What the depth and the shadows can see of a corner, or nothing where the
/// model does not hold it.
fn seen<'a>(model: &Model<'a>, corner: u16) -> Option<[&'a [u8]; 3]> {
    let part = |of: &'a [u8], bytes: usize| {
        let start = usize::from(corner).checked_mul(bytes)?;
        of.get(start..start.checked_add(bytes)?)
    };
    let own = part(model.corners, model.corner_bytes)?;
    let outline = if model.outline.is_empty() {
        model.outline
    } else {
        part(model.outline, OUTLINE)?
    };
    Some([own.get(..TANGENT.start)?, own.get(TANGENT.end..)?, outline])
}

/// The first corner named of each kind, found by what is seen of it. Each
/// lies at the slot its hash names or, where another kind has that, at the
/// next free one.
struct Firsts {
    slots: Vec<Option<u16>>,
}

impl Firsts {
    /// Room for this many kinds with at least as many slots left free, so
    /// there is always a free one to end at.
    fn new(kinds: usize) -> Option<Firsts> {
        let slots = kinds.checked_add(1)?.checked_mul(2)?;
        Some(Firsts {
            slots: vec![None; slots.checked_next_power_of_two()?],
        })
    }

    /// The first corner that looks like this one, which is itself where none
    /// was named before.
    fn first_like(&mut self, model: &Model, corner: u16) -> Option<u16> {
        let own = seen(model, corner)?;
        let last = self.slots.len().checked_sub(1)?;
        let mut at = usize::try_from(hash(&own) & u64::try_from(last).ok()?).ok()?;
        for _ in 0..MOST_TRIED {
            let slot = self.slots.get_mut(at)?;
            match *slot {
                None => {
                    *slot = Some(corner);
                    return Some(corner);
                }
                Some(first) if seen(model, first)? == own => return Some(first),
                Some(_) => at = at.wrapping_add(1) & last,
            }
        }
        None
    }
}

/// Spreads what is seen of a corner over 64 bits, a word at a time.
fn hash(seen: &[&[u8]; 3]) -> u64 {
    const SPREADS: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut hash = 0_u64;
    for word in seen.iter().flat_map(|part| part.as_chunks().0) {
        let word = u64::from(u32::from_le_bytes(*word));
        hash = (hash.rotate_left(5) ^ word).wrapping_mul(SPREADS);
    }
    // the upper bits are the ones the last word has reached
    hash >> 32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corner of 44 bytes, or of 60 with the bones behind it. What the
    /// numbers stand for is its place, its tangent and the rest of it.
    fn corner(bytes: usize, place: u8, tangent: u8, rest: u8) -> Vec<u8> {
        let mut corner = vec![rest; bytes];
        corner[..12].fill(place);
        corner[TANGENT].fill(tangent);
        corner
    }

    fn model<'a>(list: &'a [u16], corners: &'a [u8], corner_bytes: usize) -> Model<'a> {
        Model {
            list,
            corners,
            corner_bytes,
            outline: &[],
        }
    }

    /// A leaf of two triangles whose six corners stand in four places, each
    /// triangle with a tangent of its own.
    fn leaf(bytes: usize) -> Vec<u8> {
        [(1, 7), (2, 7), (3, 7), (3, 8), (2, 8), (4, 8)]
            .into_iter()
            .flat_map(|(place, tangent)| corner(bytes, place, tangent, 0))
            .collect()
    }

    #[test]
    fn corners_that_differ_in_the_tangent_alone_are_one() {
        for bytes in [44, 60] {
            let corners = leaf(bytes);
            let shared = share(&model(&[0, 1, 2, 3, 4, 5], &corners, bytes));
            assert_eq!(shared.unwrap(), [0, 1, 2, 2, 1, 5], "{bytes} bytes");
        }
    }

    #[test]
    fn the_first_one_the_list_names_stands_for_the_others() {
        let corners = leaf(44);
        let shared = share(&model(&[3, 4, 5, 0, 1, 2], &corners, 44));
        assert_eq!(shared.unwrap(), [3, 4, 5, 0, 4, 3]);
    }

    #[test]
    fn a_difference_in_any_other_byte_keeps_them_apart() {
        for bytes in [44, 60] {
            for at in 0..bytes {
                let mut corners = leaf(bytes);
                corners[3 * bytes + at] ^= 1;
                let shared = share(&model(&[0, 1, 2, 3, 4, 5], &corners, bytes)).unwrap();
                let third = if TANGENT.contains(&at) { 2 } else { 3 };
                assert_eq!(shared, [0, 1, 2, third, 1, 5], "byte {at} of {bytes}");
            }
        }
    }

    #[test]
    fn an_outline_of_its_own_has_to_be_the_same_too() {
        let corners = leaf(44);
        let list = [0, 1, 2, 3, 4, 5];
        for at in 0..OUTLINE {
            let mut outline = vec![0; 6 * OUTLINE];
            let with = |outline: &[u8]| {
                share(&Model {
                    outline,
                    ..model(&list, &corners, 44)
                })
            };
            assert_eq!(with(&outline).unwrap(), [0, 1, 2, 2, 1, 5]);
            outline[4 * OUTLINE + at] = 1;
            assert_eq!(with(&outline).unwrap(), [0, 1, 2, 2, 4, 5], "byte {at}");
        }
    }

    #[test]
    fn a_model_that_gains_less_than_a_tenth_has_no_second_list() {
        let gains = |corners: u8, alike: u8| {
            let all: Vec<u8> = (0..corners)
                .flat_map(|at| corner(44, at.max(alike), at, 0))
                .collect();
            let list: Vec<u16> = (0..u16::from(corners)).collect();
            share(&model(&list, &all, 44)).is_some()
        };
        // of 30 corners the first few stand in one place
        assert!(!gains(30, 0));
        assert!(!gains(30, 2));
        assert!(gains(30, 3));
    }

    #[test]
    fn a_model_whose_triangles_share_already_is_not_looked_at() {
        // a hundred triangles, and each two corners alike but for the tangent
        let list: Vec<u16> = (0..300).map(|at| at % 129).collect();
        let shares = |count: u8| {
            let corners: Vec<u8> = (0..count)
                .flat_map(|at| corner(44, at / 2, at, 0))
                .collect();
            share(&model(&list, &corners, 44)).is_some()
        };
        assert!(!shares(129));
        assert!(shares(130));
    }

    #[test]
    fn corners_no_triangle_names_do_not_count() {
        let mut corners = leaf(44);
        corners.extend((0..100).flat_map(|at| corner(44, 100 + at, 0, 0)));
        let shared = share(&model(&[0, 1, 2, 3, 4, 5], &corners, 44));
        assert_eq!(shared.unwrap(), [0, 1, 2, 2, 1, 5]);
    }

    #[test]
    fn a_model_that_does_not_hold_what_it_names_has_none() {
        let corners = leaf(44);
        let outline = [0; 6 * OUTLINE];
        let missing = [
            model(&[0, 1, 2, 3, 4, 6], &corners, 44),
            model(&[0, 1, 2, 3, 4, 5], &corners[..6 * 44 - 1], 44),
            model(&[0, 1, 2, 3, 4, 5], &corners, 0),
            model(&[0, 1, 2, 3, 4, 5], &corners, 19),
            Model {
                outline: &outline[..6 * OUTLINE - 1],
                ..model(&[0, 1, 2, 3, 4, 5], &corners, 44)
            },
            model(&[], &corners, 44),
            model(&[], &[], 44),
        ];
        for model in missing {
            assert_eq!(share(&model), None, "{} corners named", model.list.len());
        }
    }

    #[test]
    fn a_list_may_name_every_corner_sixteen_bits_can() {
        let corners: Vec<u8> = (0..=u16::MAX)
            .flat_map(|at| {
                let mut corner = vec![0; 44];
                corner[..2].copy_from_slice(&(at / 2).to_le_bytes());
                corner
            })
            .collect();
        let list: Vec<u16> = (0..=u16::MAX).collect();
        let shared = share(&model(&list, &corners, 44)).unwrap();
        assert!(shared.iter().zip(&list).all(|(&to, &from)| to == from & !1));
    }

    #[test]
    fn a_model_whose_corners_all_fall_together_is_given_up() {
        // so many kinds that want the first of 2,048 slots, each there twice but for the tangent
        let shares = |kinds: usize| {
            let own = |number: u32, tangent: u8| {
                let mut corner = corner(44, 0, tangent, 0);
                corner[..4].copy_from_slice(&number.to_le_bytes());
                corner
            };
            let wants_the_first = |number: &u32| {
                let corner = own(*number, 0);
                hash(&[&corner[..TANGENT.start], &corner[TANGENT.end..], &[]]).is_multiple_of(2_048)
            };
            // one number in 2,048 does, and a hash that never gets there has to end too
            let corners: Vec<u8> = (0..2_000_000)
                .filter(wants_the_first)
                .take(kinds)
                .flat_map(|number| [own(number, 1), own(number, 2)].concat())
                .collect();
            let count = u16::try_from(kinds * 2).unwrap();
            // for 511 corners to 1,022 there are 2,048 slots
            assert!((511..1_023).contains(&count));
            let list: Vec<u16> = (0..count).collect();
            share(&model(&list, &corners, 44)).is_some()
        };
        assert!(shares(MOST_TRIED));
        // the last kind of one more finds all of those slots taken
        assert!(!shares(MOST_TRIED + 1));
    }

    /// Corners whose hashes fall together are looked at one by one, which
    /// costs time and in the end the second list.
    #[test]
    fn the_corners_of_a_large_model_spread_over_the_slots() {
        let mut slots = vec![false; 1 << 17];
        for at in 0..=u16::MAX {
            // a leaf every 5 cm over a square, on eight heights
            let place = [at % 128, at >> 13, at >> 7 & 63].map(|step| f32::from(step) * 0.05);
            let place = place.map(f32::to_le_bytes);
            let hash = hash(&[&place.concat(), &[0xFF; 24], &[]]);
            slots[usize::try_from(hash & 0x1_FFFF).unwrap()] = true;
        }
        // by chance alone 51,600 of the 65,536 would have a slot of their own
        let taken = slots.into_iter().filter(|&taken| taken).count();
        assert!(taken > 50_000, "only {taken} slots");
    }

    /// The bytes of a corner the depth and the shadows can see.
    fn seen<'a>(model: &Model<'a>, corner: u16) -> [&'a [u8]; 3] {
        let bytes = model.corner_bytes;
        let own = &model.corners[usize::from(corner) * bytes..][..bytes];
        let outline = if model.outline.is_empty() {
            &[]
        } else {
            &model.outline[usize::from(corner) * OUTLINE..][..OUTLINE]
        };
        [&own[..TANGENT.start], &own[TANGENT.end..], outline]
    }

    #[test]
    fn every_corner_of_the_second_list_looks_like_the_first_one_s() {
        let mut seed = 1_u64;
        let mut random = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            u8::try_from((seed >> 33) % below).unwrap()
        };
        let mut with_a_list = 0;
        for round in 0..400 {
            let bytes = if random(2) == 0 { 44 } else { 60 };
            let count = 3 + u16::from(random(200));
            let corners: Vec<u8> = (0..count)
                .flat_map(|_| corner(bytes, random(12), random(9), random(2)))
                .collect();
            let outline: Vec<u8> = if random(2) == 0 {
                Vec::new()
            } else {
                (0..count).flat_map(|_| [random(2); OUTLINE]).collect()
            };
            let triangles = u16::from(random(u64::from(count))) * 3 / 4;
            let list: Vec<u16> = (0..3 * triangles)
                .map(|_| u16::from(random(200)) % count)
                .collect();
            let model = Model {
                outline: &outline,
                ..model(&list, &corners, bytes)
            };
            let Some(shared) = share(&model) else {
                continue;
            };
            with_a_list += 1;
            assert_eq!(shared.len(), list.len());
            let mut stands = std::collections::HashMap::new();
            for (&from, &to) in list.iter().zip(&shared) {
                assert_eq!(seen(&model, from), seen(&model, to), "round {round}");
                // and one that looks the same is never named by two numbers
                assert_eq!(*stands.entry(seen(&model, from)).or_insert(to), to);
            }
        }
        assert!(with_a_list > 200, "only {with_a_list} models had one");
    }
}

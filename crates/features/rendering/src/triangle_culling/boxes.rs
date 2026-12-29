//! The box around each 32 triangles of a model. The game hands a model's
//! corners to the card as they are, so a box made of them as the model loads
//! holds its triangles wherever a thing is drawn with them.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::shared::model_lists::{Around, BLOCK, Model};

/// The check looks at no model with fewer triangles.
const FEWEST_TRIANGLES: usize = 64;

/// The boxes of a model, in the order its list has its triangles. None where
/// the check never looks at it, where the card may bend it by itself, or
/// where one of its corners is not there or at no finite place.
pub fn around<Number: Copy + Into<u32>>(model: &Model<Number>) -> Option<Vec<Around>> {
    let (triangles, _) = model.list.as_chunks::<3>();
    if triangles.len() < FEWEST_TRIANGLES || !model.outline.is_empty() {
        return None;
    }
    let blocks = triangles.chunks(BLOCK);
    blocks
        .map(|block| around_corners(model, block.as_flattened()))
        .collect()
}

fn around_corners<Number: Copy + Into<u32>>(
    model: &Model<Number>,
    corners: &[Number],
) -> Option<Around> {
    let mut least = [f32::INFINITY; 3];
    let mut most = [f32::NEG_INFINITY; 3];
    for &corner in corners {
        let place = place_of(model, corner.into())?;
        for (at, (least, most)) in place.into_iter().zip(least.iter_mut().zip(&mut most)) {
            *least = least.min(at);
            *most = most.max(at);
        }
    }
    Some([least, most])
}

/// Where a corner lies in its model, which it starts with.
fn place_of<Number>(model: &Model<Number>, corner: u32) -> Option<[f32; 3]> {
    let start = usize::try_from(corner)
        .ok()?
        .checked_mul(model.corner_bytes)?;
    let end = start.checked_add(size_of::<[f32; 3]>())?;
    let (numbers, _) = model.corners.get(start..end)?.as_chunks();
    let place = <[[u8; 4]; 3]>::try_from(numbers)
        .ok()?
        .map(f32::from_le_bytes);
    place.iter().all(|at| at.is_finite()).then_some(place)
}

/// What the boxes of a session came to, which the game's threads that load
/// models add to.
#[derive(Debug, Default)]
pub struct Totals {
    /// The models that have boxes and all that were looked at.
    with: AtomicU64,
    all: AtomicU64,
    /// The bytes all boxes take right now, and the most they ever did.
    bytes: AtomicU64,
    most: AtomicU64,
    /// What making them took, in all and for one model at most.
    nanoseconds: AtomicU64,
    longest: AtomicU64,
}

impl Totals {
    /// A model was looked at for so long and got these boxes, or none.
    pub fn looked(&self, boxes: Option<&[Around]>, spent: Duration) {
        let order = Ordering::Relaxed;
        self.all.fetch_add(1, order);
        if let Some(boxes) = boxes {
            self.with.fetch_add(1, order);
            let bytes = u64::try_from(size_of_val(boxes)).unwrap_or_default();
            let now = self.bytes.fetch_add(bytes, order).saturating_add(bytes);
            self.most.fetch_max(now, order);
        }
        let spent = u64::try_from(spent.as_nanos()).unwrap_or(u64::MAX);
        self.nanoseconds.fetch_add(spent, order);
        self.longest.fetch_max(spent, order);
    }

    /// The game let go of a model with so many bytes of them.
    pub fn gone(&self, bytes: u64) {
        self.bytes.fetch_sub(bytes, Ordering::Relaxed);
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        const MB: u64 = 1024 * 1024;
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let ms = |count: &AtomicU64| Duration::from_nanos(of(count)).as_secs_f64() * 1000.0;
        format!(
            "{} of {} models got a box around each {BLOCK} triangles, in up to {} MB, making them took {:.0} ms and {:.1} ms for one at most",
            of(&self.with),
            of(&self.all),
            of(&self.most).div_ceil(MB),
            ms(&self.nanoseconds),
            ms(&self.longest),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Corners of this many bytes at these places, the rest of each filled
    /// with a number no place has.
    fn corners(places: &[[f32; 3]], bytes: usize) -> Vec<u8> {
        let one = |place: &[f32; 3]| {
            let mut corner = place.map(f32::to_le_bytes).as_flattened().to_vec();
            corner.resize(bytes, 0x7F);
            corner
        };
        places.iter().flat_map(one).collect()
    }

    fn model<'a, Number>(
        list: &'a [Number],
        corners: &'a [u8],
        corner_bytes: usize,
    ) -> Model<'a, Number> {
        Model {
            list,
            corners,
            corner_bytes,
            outline: &[],
        }
    }

    /// A row of triangles along x, each a metre wide from its own number on,
    /// two high and three deep, and the list that names their corners.
    fn row(triangles: u16) -> (Vec<[f32; 3]>, Vec<u16>) {
        let places = (0..triangles).flat_map(|number| {
            let x = f32::from(number);
            [[x, 0.0, -1.0], [x + 1.0, 2.0, 0.0], [x, 1.0, 2.0]]
        });
        (places.collect(), (0..triangles * 3).collect())
    }

    #[test]
    fn each_32_triangles_have_the_box_of_their_corners() {
        let (places, list) = row(70);
        let own = |from: f32, to: f32| [[from, 0.0, -1.0], [to, 2.0, 2.0]];
        let expected = [own(0.0, 32.0), own(32.0, 64.0), own(64.0, 70.0)];
        for bytes in [44, 60] {
            let corners = corners(&places, bytes);
            assert_eq!(around(&model(&list, &corners, bytes)).unwrap(), expected);
            // and the same where the numbers have 32 bits
            let long: Vec<u32> = list.iter().map(|&corner| corner.into()).collect();
            assert_eq!(around(&model(&long, &corners, bytes)).unwrap(), expected);
        }
    }

    #[test]
    fn a_box_goes_by_the_list_and_not_by_the_corners() {
        let (places, mut list) = row(64);
        let corners = corners(&places, 44);
        list.reverse();
        let boxes = around(&model(&list, &corners, 44)).unwrap();
        assert_eq!(boxes[0], [[32.0, 0.0, -1.0], [64.0, 2.0, 2.0]]);
        assert_eq!(boxes[1], [[0.0, 0.0, -1.0], [32.0, 2.0, 2.0]]);
        // what is behind the last whole triangle is drawn by nobody
        list.extend([0, 0]);
        assert_eq!(around(&model(&list, &corners, 44)).unwrap(), boxes);
    }

    #[test]
    fn a_list_of_32_bits_reaches_corners_past_the_65536th() {
        let mut places = vec![[0.0; 3]; 70_000];
        places.push([5.0, -6.0, 7.0]);
        let mut list = vec![0_u32; 192];
        list[191] = 70_000;
        let boxes = around(&model(&list, &corners(&places, 44), 44)).unwrap();
        assert_eq!(boxes, [[[0.0; 3]; 2], [[0.0, -6.0, 0.0], [5.0, 0.0, 7.0]]]);
    }

    #[test]
    fn a_model_the_check_never_looks_at_or_the_card_bends_has_none() {
        let (places, list) = row(64);
        let corners = corners(&places, 44);
        assert!(around(&model(&list, &corners, 44)).is_some());
        assert_eq!(around(&model(&list[..63 * 3], &corners, 44)), None);
        let bent = Model {
            outline: &[0; 16],
            ..model(&list, &corners, 44)
        };
        assert_eq!(around(&bent), None);
    }

    #[test]
    fn a_corner_that_is_not_there_or_nowhere_leaves_the_model_without() {
        let (places, mut list) = row(64);
        let whole = corners(&places, 44);
        // the last corner has its place and not the byte behind it
        let (start, _) = whole.split_at(whole.len() - 32);
        assert!(around(&model(&list, start, 44)).is_some());
        assert_eq!(around(&model(&list, &start[..start.len() - 1], 44)), None);
        for nowhere in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for at in 0..3 {
                let mut places = places.clone();
                places[100][at] = nowhere;
                let corners = corners(&places, 44);
                assert_eq!(around(&model(&list, &corners, 44)), None);
            }
        }
        list[7] = 192;
        assert_eq!(around(&model(&list, &whole, 44)), None);
    }

    #[test]
    fn the_summary_names_the_models_the_most_memory_and_the_time() {
        let totals = Totals::default();
        let boxes = vec![[[0.0; 3]; 2]; 100_000];
        totals.looked(Some(&boxes), Duration::from_millis(3));
        totals.looked(None, Duration::from_micros(500));
        totals.gone(2_400_000);
        // as many again, and never both at once
        totals.looked(Some(&boxes), Duration::from_millis(1));
        assert_eq!(
            totals.summary(),
            "2 of 3 models got a box around each 32 triangles, in up to 3 MB, making them took 4 ms and 3.0 ms for one at most"
        );
    }
}

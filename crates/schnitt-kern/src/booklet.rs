//! The pages of the booklet that shows the steps of a pattern: at which scale a step fits into the picture
//! frame, how the pieces of a step come close to each other, and where the pages lie.

use kurbo::{Point, Rect, Size, Vec2};

/// The picture frame of a page of the booklet (cm): 192.35 × 261.76 mm. Measured in the example booklet, on whose
/// pages the layout program noted the frame's box.
pub const FRAME: Size = Size::new(19.235, 26.176);
/// The scales to choose from: 1 to so many.
pub const SCALES: [u32; 4] = [2, 3, 4, 5];
/// The scale a booklet usually has.
pub const USUAL: u32 = 4;
/// What may stick out of the frame unseen (cm).
const UNSEEN: f64 = 1e-4;

/// The largest scale at which something of the size `size` (cm) fits into the frame.
pub fn scale_for(size: Size) -> Option<u32> {
    let fits = |n: &u32| {
        let there = FRAME * f64::from(*n);
        size.width <= there.width + UNSEEN && size.height <= there.height + UNSEEN
    };
    SCALES.into_iter().find(fits)
}

/// The largest scale at which all steps fit, each given with its own. None when one of them fits at none.
pub fn scale_for_all(scales: impl IntoIterator<Item = Option<u32>>) -> Option<u32> {
    scales.into_iter().try_fold(SCALES[0], |most, n| Some(most.max(n?)))
}

/// Which way boxes lie beside each other.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Across,
    Down,
}

impl Way {
    fn other(self) -> Self {
        if self == Self::Across { Self::Down } else { Self::Across }
    }

    /// Where `r` begins and ends this way.
    fn span(self, r: Rect) -> (f64, f64) {
        if self == Self::Across { (r.x0, r.x1) } else { (r.y0, r.y1) }
    }

    fn by(self, v: f64) -> Vec2 {
        if self == Self::Across { Vec2::new(v, 0.0) } else { Vec2::new(0.0, v) }
    }
}

fn around(boxes: &[Rect], ids: &[usize]) -> Rect {
    ids.iter().filter_map(|i| boxes.get(*i)).copied().reduce(|a, b| a.union(b)).unwrap_or_default()
}

/// The boxes `ids` in rows of those with no free strip between them, in their order `way`.
fn apart(boxes: &[Rect], ids: &[usize], way: Way) -> Vec<Vec<usize>> {
    let mut all: Vec<(usize, (f64, f64))> = ids.iter().filter_map(|i| Some((*i, way.span(*boxes.get(*i)?)))).collect();
    all.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    let mut out: Vec<Vec<usize>> = vec![];
    let mut end = f64::NEG_INFINITY;
    for (i, (from, to)) in all {
        match out.last_mut().filter(|_| from <= end) {
            Some(last) => last.push(i),
            None => out.push(vec![i]),
        }
        end = end.max(to);
    }
    out
}

/// Bring the boxes `ids` together. `last` says that no free strip runs between them the other way.
fn gather(boxes: &mut [Rect], ids: &[usize], gap: f64, way: Way, last: bool) {
    let groups = apart(boxes, ids, way);
    if groups.len() < 2 {
        if !last {
            gather(boxes, ids, gap, way.other(), true);
        }
        return;
    }
    let was: Vec<Rect> = groups.iter().map(|g| around(boxes, g)).collect();
    let mut there: Option<Rect> = None;
    for (n, group) in groups.iter().enumerate() {
        gather(boxes, group, gap, way.other(), true);
        let now = around(boxes, group);
        let Some(done) = there else {
            there = Some(now);
            continue;
        };
        let end = was.iter().take(n).map(|r| way.span(*r).1).fold(f64::NEG_INFINITY, f64::max);
        let free = was.get(n).map_or(0.0, |r| way.span(*r).0 - end);
        let along = way.span(done).1 + free.min(gap) - way.span(now).0;
        // Beside what is there already, not far above or below it.
        let (a, b) = (way.other().span(done), way.other().span(now));
        let off = (b.0 - a.1).max(a.0 - b.1);
        let by = way.by(along) + way.other().by(if off > gap { a.0 - b.0 } else { 0.0 });
        for i in group {
            if let Some(r) = boxes.get_mut(*i) {
                *r = *r + by;
            }
        }
        there = Some(done.union(now + by));
    }
}

/// How far each of `boxes` moves so that what lies far apart comes as near as `gap`. Nothing turns, what lies left
/// or above stays there, what is nearer already keeps its place to each other, and no box comes to lie on another.
pub fn closer(boxes: &[Rect], gap: f64) -> Vec<Vec2> {
    let mut now = boxes.to_vec();
    gather(&mut now, &(0..boxes.len()).collect::<Vec<_>>(), gap, Way::Across, false);
    now.iter().zip(boxes).map(|(a, b)| a.origin() - b.origin()).collect()
}

/// Where pages of these sizes begin: in rows from left to right, `gap` apart, together about as wide as high.
pub fn pages(sizes: &[Size], gap: f64) -> Vec<Point> {
    let area: f64 = sizes.iter().map(|s| (s.width + gap) * (s.height + gap)).sum();
    let widest = area.sqrt();
    let (mut at, mut high) = (Point::ZERO, 0.0_f64);
    let place = |s: &Size| {
        if at.x > 0.0 && at.x + s.width > widest {
            at = Point::new(0.0, at.y + high + gap);
            high = 0.0;
        }
        let here = at;
        at.x += s.width + gap;
        high = high.max(s.height);
        here
    };
    sizes.iter().map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f64 = 4.0;

    fn moved(boxes: &[Rect]) -> Vec<Rect> {
        boxes.iter().zip(closer(boxes, GAP)).map(|(r, by)| *r + by).collect()
    }

    fn at(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect::new(x, y, x + w, y + h)
    }

    fn free_of_each_other(boxes: &[Rect]) -> bool {
        boxes.iter().enumerate().all(|(i, a)| boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() <= 0.0))
    }

    #[test]
    fn a_step_fits_at_the_largest_scale_that_holds_both_its_sides() {
        assert_eq!(scale_for(FRAME * 2.0), Some(2));
        assert_eq!(scale_for(Size::new(FRAME.width * 2.0 + 0.1, 10.0)), Some(3));
        assert_eq!(scale_for(Size::new(10.0, FRAME.height * 4.0 + 0.1)), Some(5));
        assert_eq!(scale_for(FRAME * 5.1), None);
        assert_eq!(scale_for_all([Some(2), Some(4), Some(3)]), Some(4));
        assert_eq!(scale_for_all([Some(2), None]), None);
    }

    #[test]
    fn what_is_near_stays_and_what_is_far_comes_near() {
        let near = [at(0.0, 0.0, 30.0, 60.0), at(33.0, 2.0, 30.0, 60.0), at(1.0, 63.0, 20.0, 5.0)];
        assert_eq!(moved(&near), near);
        // Beside each other they keep their heights; the far gap is the usual one now.
        let far = moved(&[at(0.0, 0.0, 30.0, 60.0), at(300.0, 5.0, 30.0, 60.0)]);
        assert_eq!(far, [at(0.0, 0.0, 30.0, 60.0), at(34.0, 5.0, 30.0, 60.0)]);
        // Far away in both ways: beside each other, too, not from corner to corner.
        let both = moved(&[at(0.0, 0.0, 30.0, 60.0), at(300.0, 500.0, 30.0, 60.0)]);
        assert_eq!(both[1], at(34.0, 0.0, 30.0, 60.0));
    }

    #[test]
    fn a_far_field_of_pieces_comes_together_without_lying_on_each_other() {
        let boxes: Vec<Rect> = (0..12_u32)
            .map(|i| {
                let (x, y) = (f64::from(i % 4), f64::from(i / 4));
                at(x * 90.0 + y * 7.0, y * 130.0 + x * 11.0, 20.0 + 5.0 * x, 30.0 + 8.0 * y)
            })
            .collect();
        let now = moved(&boxes);
        assert!(free_of_each_other(&now), "{now:?}");
        let size = |all: &[Rect]| all.iter().copied().reduce(|a, b| a.union(b)).unwrap_or_default().area();
        assert!(size(&now) < size(&boxes) / 3.0, "{} {}", size(&now), size(&boxes));
        assert!(now.iter().zip(&boxes).all(|(a, b)| (a.size() - b.size()).to_vec2().hypot() < 1e-9));
    }

    #[test]
    fn pages_lie_free_of_each_other_and_not_in_one_long_row() {
        let sizes: Vec<Size> = (0..14_u32).map(|i| Size::new(60.0 + f64::from(i % 5) * 9.0, 80.0 + f64::from(i % 3) * 12.0)).collect();
        let at = pages(&sizes, 5.0);
        let boxes: Vec<Rect> = at.iter().zip(&sizes).map(|(p, s)| Rect::from_origin_size(*p, *s)).collect();
        assert!(free_of_each_other(&boxes));
        let all = boxes.iter().copied().reduce(|a, b| a.union(b)).unwrap_or_default();
        assert!(all.aspect_ratio_width() > 0.5 && all.aspect_ratio_width() < 2.0, "{all:?}");
    }
}

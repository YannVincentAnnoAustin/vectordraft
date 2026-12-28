//! The corset bodice: two panels in front and two at the back, down to the waist, with an upper edge that
//! runs on over the seams.

use kurbo::{Affine, Point, Vec2};

use super::bodice::{both, shares, take, without};
use super::curve::{along, bent, chain, closed, part, pt, solved};
use super::dirndl::reached;
use super::frame::{Bodice, NEAR, filled, ray};
use super::panels::{Ends, Panel, divided, evened, pieces, sides};
use super::{Input, Made, MadeError, Measure, Set, cm};
use crate::measure::length;
use crate::shape::{Line, backwards};

pub(super) const MEASURES: &[Measure] = &[
    cm("below", "Waist above the lower edge", 0.0, 0.0, 40.0),
    cm("waist", "Waist", 68.0, 40.0, 200.0),
    cm("waistEase", "Ease on half the waist", 0.5, 0.0, 4.0),
    cm("side", "Taken away at the side seam, front and back together", 3.0, 0.0, 6.0),
    cm("centre", "Upper edge above the bust point at the centre front", 5.0, -4.0, 12.0),
    cm("above", "Upper edge above the bust point at the seam", 9.0, 5.0, 14.0),
    cm("closer", "Taken away at the upper edge of the front seam", 1.0, 0.0, 3.0),
    cm("drop", "Upper edge below the underarm at the side", 1.0, 0.0, 6.0),
    cm("back", "Height at the centre back", 17.0, 8.0, 25.0),
    cm("round", "Seams rounded over the bust", 3.0, 0.0, 8.0),
];

/// How much higher the upper edge is at the back seam than at the centre back (cm).
const RISES: f64 = 0.75;

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let [front, back] = both(input, set.get("below"), true)?;
    let goal = 0.25 * set.get("waist") - 1.0;
    let rest = 0.5 * set.get("waist") + set.get("waistEase") - goal;
    let ([front_side], front_seam) = shares(front.half.side.x - goal, [0.5 * set.get("side")])?;
    let ([back_side], back_seam) = shares(back.half.side.x - rest, [0.5 * set.get("side")])?;
    let front = front.with_side(0.0, front_side, 0.0)?;
    let bust = front.bust()?;
    let back = without_darts(back.with_side(0.0, back_side, 0.0)?)?;

    let shut = without(&front.half, &bust)?;
    let above = set.get("above");
    // The outer edge lies nearer above the bust point.
    let closer = Affine::rotate_about(2.0 * (0.5 * set.get("closer") / above).asin(), bust.tip) * bust.second;
    let second = ray(&shut.outline, bust.tip, closer - bust.tip).ok_or(MadeError::NoRoom)?;
    let side = |b: &Bodice| Ends { top: b.under, low: b.half.side };
    let fronts = reached(goal, goal, |g| {
        let wide = (front_seam + goal - g).max(0.0);
        let seam = take(&shut, [bust.first, second], Some(bust.tip), (bust.tip.x, wide), 0.0, set.get("round"))?;
        let mut made = divided(&shut.outline, &[seam], side(&front))?;
        evened(&mut made)?;
        Ok(made)
    })?;
    let from = back.breadth()? / 3.0 + 1.5;
    let high = set.get("back");
    let backs = reached(rest, rest, |r| {
        let wide = (back_seam + rest - r).max(0.0);
        let x = from + 0.5 * wide;
        let tip = pt(x, -high);
        let top = ray(&back.half.outline, tip, Vec2::new(0.0, -1.0)).ok_or(MadeError::NoRoom)?;
        let seam = take(&back.half, [top, top], Some(tip), (x, wide), 0.0, set.get("round"))?;
        let mut made = divided(&back.half.outline, &[seam], side(&back))?;
        evened(&mut made)?;
        sides(&mut fronts.clone(), &mut made)?;
        Ok(made)
    })?;

    // The upper edge: its height on every seam, from the centre front to the centre back.
    let edge = |p: &[Panel], i: usize, left: bool| p.get(i).and_then(|p| p.edge(left)).ok_or(MadeError::NoRoom);
    let to_bust = {
        let line = edge(&fronts, 0, false)?;
        let long = length(&line);
        solved(0.0, long, |cm| bust.tip.y - along(&line, cm).y).ok_or(MadeError::NoRoom)?
    };
    let heights = [-bust.tip.y + set.get("centre"), to_bust + above, length(&edge(&fronts, 1, false)?) - set.get("drop"), high + RISES, high];
    let [a, b, c, d, e] = heights;
    let [f0, f1] = two(fronts)?;
    let [b0, b1] = two(backs)?;
    let wide = [f0.wide(a, b)?, f1.wide(b, c)?, b1.wide(d, c)?, b0.wide(e, d)?];
    let [w0, w1, w2, w3] = wide;
    // How it rises where two panels meet, so that it goes on without a corner.
    let (m1, m2, m3) = ((c - a) / (w0 + w1), (d - b) / (w1 + w2), (e - c) / (w2 + w3));
    let fronts = [f0.topped((a, b), (0.0, m1))?, f1.topped((b, c), (m1, m2))?];
    // The back is seen from its centre outwards.
    let backs = [b0.topped((e, d), (0.0, -m3))?, b1.topped((d, c), (-m3, -m2))?];
    let mut out = pieces(&fronts, &["Centre front", "Side front"], &[&[to_bust], &[0.5 * c]]);
    if let Some(m) = out.first_mut() {
        m.cutting.count = 1;
        *m = m.clone().on_fold(Point::ORIGIN, pt(0.0, -a));
    }
    out.extend(pieces(&backs, &["Centre back", "Side back"], &[&[0.5 * high], &[0.5 * c]]));
    Ok(out)
}

fn two(panels: Vec<Panel>) -> Result<[Panel; 2], MadeError> {
    panels.try_into().map_err(|_| MadeError::NoRoom)
}

/// The darts of the back lie above the upper edge, or at the waist, where they are drawn anew.
fn without_darts(mut b: Bodice) -> Result<Bodice, MadeError> {
    for m in b.half.darts() {
        b.half.outline = filled(&b.half.outline, &m).ok_or(MadeError::DartStays)?;
    }
    let first = super::frame::index(&b.half.outline, Point::ORIGIN).ok_or(MadeError::Centre)?;
    b.half.outline.start_at(first);
    Ok(b)
}

impl Panel {
    /// Both edges from their lower ends up; at the centre that is the centre itself.
    fn edges(&self) -> Option<[Line; 2]> {
        let left = match self.left {
            Some(_) => self.edge(true)?,
            None => Line::polyline([Point::ORIGIN, pt(0.0, -100.0)]),
        };
        Some([left, self.edge(false)?])
    }

    fn wide(&self, left: f64, right: f64) -> Result<f64, MadeError> {
        let [a, b] = self.edges().ok_or(MadeError::NoRoom)?;
        Ok(along(&a, left).distance(along(&b, right)))
    }

    /// The panel up to a curve between the places `left` and `right` above the waist on its edges, which
    /// rises by the `slopes` there, against square to the edge.
    fn topped(&self, (left, right): (f64, f64), slopes: (f64, f64)) -> Result<Self, MadeError> {
        let [a, b] = self.edges().ok_or(MadeError::NoRoom)?;
        if left < 2.0 || right < 2.0 || right > length(&b) + NEAR {
            return Err(MadeError::NoRoom);
        }
        let way = |l: &Line, cm: f64, slope: f64| {
            let up = (along(l, cm) - along(l, cm - 0.05)).normalize();
            let square = Vec2::new(-up.y, up.x);
            square + slope * up
        };
        let (p, q) = (along(&a, left), along(&b, right));
        let third = p.distance(q) / 3.0;
        let top = bent(p, third * way(&a, left, slopes.0), q, third * way(&b, right, slopes.1));
        let lower = self.lower().ok_or(MadeError::NoRoom)?;
        let (one, two) = (part(&a, 0.0, left), part(&b, 0.0, right));
        let outline = closed(&[one, chain(&[top]), backwards(&two), lower]);
        let new = |e: Ends, top: Point| Ends { top, ..e };
        Ok(Self { outline, left: self.left.map(|e| new(e, p)), right: new(self.right, q) })
    }
}

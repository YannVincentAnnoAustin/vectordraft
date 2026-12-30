//! Trousers for figures that are not as the block: a full or flat seat, a belly, a hollow back, bowed legs,
//! a longer or shorter rise. Seams that are sewn together and the waist stay as long as they were.

use kurbo::{Affine, Point, Vec2};

use super::legs::Pair;
use super::run::{Run, pt, unit};
use super::waist::{Dart, Waist, restored};
use super::{Leg, TrouserError, set_hem};
use crate::shape::{Line, Piece};
use crate::spread::{Opening, spread};

/// Where darts are not as deep, the opening is this much less (cm).
const LESS: f64 = 0.5;

/// A line cut across the piece above the seat, from the side over the darts' tips to the centre.
struct Across {
    /// The side, the darts, the centre.
    places: Vec<Point>,
    /// Up along the centre.
    up: Vec2,
    waist: Waist,
    below: [Run; 2],
    above: [Run; 2],
}

impl Across {
    fn of(leg: &mut Leg) -> Result<Self, TrouserError> {
        let waist = leg.parts_of_waist();
        let seat = leg.seat();
        let up = -leg.centre.out();
        // Without a dart the line runs a little above the seat.
        let c = leg.centre.at_height(seat).ok_or(TrouserError::NoRoom)?.p + 4.0 * up;
        let tip = waist.darts.last().map_or(c, |d| d.tip);
        let level = Vec2::new(-up.y, up.x);
        let hit = |r: &Run, from: Point, way: Vec2| {
            let ray = kurbo::Line::new(from - 0.5 * way, from + 100.0 * way);
            let all = r.line.iter_segments().flat_map(|s| crate::meet::hits(&s, ray)).map(|h| h.on_line);
            all.min_by(f64::total_cmp).map(|t| ray.p0 + t * (ray.p1 - ray.p0))
        };
        let first = waist.darts.first().map_or(tip, |d| d.tip);
        let z = hit(&leg.side, first, -level).ok_or(TrouserError::NoRoom)?;
        let c = hit(&leg.centre, tip, level).ok_or(TrouserError::NoRoom)?;
        let cut = |r: &Run, p: Point| r.line.nearest(p).map(|at| r.split(&at)).ok_or(TrouserError::NoRoom);
        let ((side, over_side), (over_centre, centre)) = (cut(&leg.side, z)?, cut(&leg.centre, c)?);
        let mut places = vec![side.end()];
        places.extend(waist.darts.iter().map(|d| d.tip));
        places.push(centre.start());
        Ok(Self { places, up, waist, below: [side, centre], above: [over_side, over_centre] })
    }

    /// The line as far below the waist at the side as at the centre, with a cut from each dart down to it. It lies lower for a
    /// dart that is longer.
    fn below(leg: &mut Leg, down: f64) -> Result<Self, TrouserError> {
        let waist = leg.parts_of_waist();
        let deep = |down: f64| {
            let (z, c) = (leg.side.split_along(leg.side.length() - down).0.end(), leg.centre.split_along(down).1.start());
            let along = unit(c - z);
            waist.darts.iter().map(|d| along.cross(d.tip - z)).fold(0.0, f64::max)
        };
        let down = down + deep(down);
        let down = down + deep(down);
        let ((side, over_side), (over_centre, centre)) = (leg.side.split_along(leg.side.length() - down), leg.centre.split_along(down));
        let (z, c) = (side.end(), centre.start());
        let along = unit(c - z);
        let up = Vec2::new(along.y, -along.x);
        let mut places = vec![z];
        for d in &waist.darts {
            let way = unit(d.tip - d.a.midpoint(d.b));
            let far = (z - d.tip).cross(along) / way.cross(along);
            if !(-0.1..100.0).contains(&far) {
                return Err(TrouserError::CutHigh);
            }
            places.push(d.tip + far.max(0.0) * way);
        }
        places.push(c);
        if z.y > leg.crotch().y || places.windows(2).any(|p| matches!(p, [a, b] if (*b - *a).dot(along) < 0.5)) {
            return Err(TrouserError::NoRoom);
        }
        Ok(Self { places, up, waist, below: [side, centre], above: [over_side, over_centre] })
    }

    /// The part above the line that has seam `i` of the waist.
    fn part(&self, i: usize) -> Line {
        let mut out = Run::default();
        let at = |k: usize| self.places.get(k).copied().unwrap_or_default();
        let seam = self.waist.seams.get(i).cloned().unwrap_or_default();
        let tip = |k: usize| self.waist.darts.get(k).map(|d| d.tip).filter(|p| p.distance(at(k + 1)) > 1e-6);
        if i == 0 {
            out = out.then(self.above[0].clone());
        } else {
            out = out.then(Run::straight([Some(at(i)), tip(i - 1), Some(seam.start())].into_iter().flatten(), None));
        }
        out = out.then(seam);
        if i + 1 == self.waist.seams.len() {
            out = out.then(self.above[1].clone());
        } else if let Some(p) = tip(i) {
            let end = out.end();
            out = out.then(Run::straight([end, p], None));
        }
        closed_by(out, at(i + 1))
    }
}

/// `run` made a closed line over `p`.
pub(super) fn closed_by(run: Run, p: Point) -> Line {
    let mut line = run.line;
    if line.nodes.last().is_none_or(|n| n.p.distance(p) > 1e-6) {
        line.nodes.push(crate::shape::Node::corner(p));
    }
    line.closed = true;
    line
}

/// The centre with its upper part moved up by `by` against the lower one: the gap is closed straight, and where they
/// overlap they meet halfway.
pub(super) fn mended(above: &Run, motion: Affine, below: &Run, by: f64) -> Run {
    if by >= 0.0 {
        let above = above.turned(motion);
        let gap = Run::straight([above.end(), below.start()], below.first());
        return if by < 1e-9 { above.then(below.clone()) } else { above.then(gap).then(below.clone()) };
    }
    let upper = above.split_along(above.length() + 0.5 * by).0.turned(motion);
    let lower = below.split_along(-0.5 * by).1;
    let meet = upper.end().midpoint(lower.start());
    let ends = |mut r: Run, last: bool| {
        let n = if last { r.line.nodes.last_mut() } else { r.line.nodes.first_mut() };
        if let Some(n) = n {
            *n = crate::split::moved(*n, meet);
        }
        r
    };
    ends(upper, true).then(ends(lower, false))
}

/// `run` with one curve in place of its bends and steps from 3 cm before `from` to 3 cm behind `to`.
pub(super) fn smoothed(run: &Run, from: Point, to: Point) -> Run {
    let long = run.length();
    let (a, b) = ((run.far(from) - 3.0).max(0.0), (run.far(to) + 3.0).min(long));
    if a < 0.5 || b > long - 0.5 {
        return run.clone();
    }
    let (first, last) = (run.split_along(a).0, run.split_along(b).1);
    let bridge = Run::bent(first.end(), first.into_end(), last.start(), last.out(), last.first());
    first.then(bridge).then(last)
}

/// The dart between two parts that moved: its legs stay equally long.
pub(super) fn between(d: &Dart, left: Affine, right: Affine) -> Result<Dart, TrouserError> {
    let (a, b) = (left * d.a, right * d.b);
    if b.x - a.x < 0.05 {
        return Err(TrouserError::DartGone);
    }
    let (m, square) = (a.midpoint(b), unit(Vec2::new(-(b - a).y, (b - a).x)));
    let tip = (left * d.tip).midpoint(right * d.tip);
    Ok(Dart { a, b, tip: m + (tip - m).dot(square) * square })
}

/// How a piece gets longer or shorter over the seat or the belly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Longer {
    /// By so much at the centre and up to the dart, running out to the side (less than 0: shorter).
    pub by: f64,
    /// And by so much wider at the seat, running out to the knee.
    pub wider: f64,
    /// The darts get no wider; what they would have is taken off at the side by this share, and the rest at the centre.
    pub at_side: f64,
    pub cut: Cut,
}

/// Where the piece is cut across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    /// Over the tips of the darts.
    Tips,
    /// So far below the waist, all along it. It opens by `at_dart` at the dart, and the darts keep the width they get.
    Below { down: f64, at_dart: f64 },
}

/// Cut `leg` across over the tip of its dart and open it, or lay the parts over each other.
pub fn longer(leg: &mut Leg, how: Longer) -> Result<(), TrouserError> {
    let was = leg.clone();
    let cut = match how.cut {
        Cut::Tips => Across::of(leg)?,
        Cut::Below { down, .. } => Across::below(leg, down)?,
    };
    let (wide, side) = (cut.waist.length(), leg.side.length());
    let count = cut.waist.seams.len();
    // Full at the centre and at the first dart, less at every other one, nothing at the side.
    let far = |k: usize| cut.places.first().zip(cut.places.get(k)).map_or(0.0, |(a, b)| a.distance(*b));
    let less = |k: usize| match how.cut {
        Cut::Below { at_dart, .. } => at_dart * far(k) / far(count.saturating_sub(1)).max(1.0),
        Cut::Tips => how.by.signum() * (how.by.abs() - LESS * (count.saturating_sub(1 + k)) as f64).max(0.3 * how.by.abs()),
    };
    let by = |k: usize| {
        if k == 0 {
            0.0
        } else if k == count {
            how.by
        } else {
            less(k)
        }
    };
    let at = |k: usize| cut.places.get(k).copied().unwrap_or_default();
    let motion = |i: usize| {
        let (p, q) = (at(i), at(i + 1));
        let half = (by(i + 1) - by(i)) / (2.0 * p.distance(q).max(1.0));
        Affine::translate(by(i) * cut.up) * Affine::rotate_about(-2.0 * half.clamp(-0.5, 0.5).asin(), p)
    };
    let parts: Vec<(Line, Affine)> = (0..count).map(|i| (cut.part(i), motion(i))).collect();
    let seams = cut.waist.seams.iter().enumerate().map(|(i, s)| s.turned(motion(i))).collect();
    let darts = cut.waist.darts.iter().enumerate().map(|(i, d)| between(d, motion(i), motion(i + 1))).collect::<Result<Vec<_>, _>>()?;
    leg.side = cut.below[0].clone().then(cut.above[0].turned(motion(0)));
    leg.centre = mended(&cut.above[1], motion(count - 1), &cut.below[1], how.by);
    if how.cut != Cut::Tips {
        leg.side = smoothed(&leg.side, at(0), at(0));
        leg.centre = smoothed(&leg.centre, motion(count - 1) * at(count), at(count));
    }
    leg.carry(&parts);
    let grown = |d: &[Dart]| d.iter().map(Dart::wide).sum::<f64>();
    let mut extra = if how.cut == Cut::Tips { (grown(&darts) - grown(&cut.waist.darts)).max(0.0) } else { 0.0 };
    if how.wider != 0.0 {
        extra += widened(leg, how.wider)?;
        let inseam = leg.inseam.with_length(was.inseam.length()).ok_or(TrouserError::NoRoom)?;
        set_hem(leg, leg.side.clone(), inseam);
    }
    restored(leg, &Waist { seams, darts }, extra, how.at_side, wide, side)?;
    leg.fit_lines();
    if crate::shape::crosses_itself(&leg.outline()) { Err(TrouserError::NoRoom) } else { Ok(()) }
}

/// Push the centre and the upper inner seam out by `by` at the seat, less and less down to the knee. Returns how
/// far the upper end of the centre moved.
fn widened(leg: &mut Leg, by: f64) -> Result<f64, TrouserError> {
    let (seat, knee) = (leg.seat(), leg.knee().unwrap_or(leg.hem_height()));
    let out = |p: Point| Vec2::new(by * ((knee - p.y) / (knee - seat).max(5.0)).clamp(0.0, 1.0), 0.0);
    if let Some(at) = leg.inseam.at_height(knee) {
        let (above, below) = leg.inseam.split(&at);
        leg.inseam = above.bent_by(out).then(below);
    }
    leg.centre = leg.centre.bent_by(out);
    Ok(by)
}

/// Take length out under a flat seat: cut from the dart's tip to below the crotch and from there to the side
/// and to the centre, turn both upper parts until the dart is closed by `share` (0 to 1), and lay the centre
/// `shorter` over itself.
pub fn flattened(leg: &mut Leg, share: f64, shorter: f64) -> Result<(), TrouserError> {
    let waist = leg.parts_of_waist();
    let k = (0..waist.darts.len()).max_by(|a, b| {
        let wide = |i: &usize| waist.darts.get(*i).map_or(0.0, Dart::wide);
        wide(a).total_cmp(&wide(b))
    });
    let (k, d) = k.and_then(|k| Some((k, *waist.darts.get(k)?))).ok_or(TrouserError::NoDart)?;
    let seat = leg.seat();
    let (s, c) = (leg.side.at_height(seat).ok_or(TrouserError::NoRoom)?, leg.centre.at_height(seat).ok_or(TrouserError::NoRoom)?);
    let ((side, over_side), (over_centre, centre)) = (leg.side.split(&s), leg.centre.split(&c));
    let up = -over_centre.into_end();
    let down = -shorter * up;
    // Both ends of the mouth meet where the circles around the two places cross.
    let (p, q) = (s.p, c.p + down);
    let (r1, r2) = (d.a.distance(p), d.b.distance(c.p));
    let far = p.distance(q);
    let along = (r1 * r1 - r2 * r2 + far * far) / (2.0 * far);
    let high = r1 * r1 - along * along;
    if high <= 0.0 {
        return Err(TrouserError::NoRoom);
    }
    let level = unit(q - p);
    let meet = p + along * level + high.sqrt() * Vec2::new(level.y, -level.x);
    let angle = |a: Vec2, b: Vec2| share * a.cross(b).atan2(a.dot(b));
    let left = Affine::rotate_about(angle(d.a - p, meet - p), p);
    let right = Affine::translate(down) * Affine::rotate_about(angle(d.b - c.p, meet - q), c.p);
    let low = pt(-1.5, leg.crotch().y + 4.5);
    let region = |first: Run, from: usize, to: usize, last: Option<&Run>| {
        let seams = waist.seams.get(from..to).unwrap_or(&[]);
        let mut out = first;
        for (i, seam) in seams.iter().enumerate() {
            if let Some(d) = (i > 0).then(|| waist.darts.get(from + i - 1)).flatten() {
                let end = out.end();
                out = out.then(Run::straight([end, d.tip, seam.start()], leg.dart_legs()));
            }
            out = out.then(seam.clone());
        }
        last.map_or(out.clone(), |l| out.then(l.clone()))
    };
    let count = waist.seams.len();
    let (one, two) = (region(Run::default(), 0, k + 1, None), region(Run::default(), k + 1, count, None));
    let parts = [
        (closed_by(over_side.clone().then(one.clone()).then(Run::straight([one.end(), d.tip], None)), low), left),
        (closed_by(Run::straight([d.tip, two.start()], None).then(two.clone()).then(over_centre.clone()), low), right),
    ];
    let legs = leg.dart_legs();
    let (one, two) = (one.turned(left), two.turned(right));
    leg.waist = if share > 0.999 {
        one.then(two)
    } else {
        let d = between(&d, left, right)?;
        one.then(Run::straight([d.a, d.tip, d.b], legs)).then(two)
    };
    leg.side = side.then(over_side.turned(left));
    leg.centre = mended(&over_centre, right, &centre, -shorter);
    leg.carry(&parts);
    leg.fit_lines();
    if crate::shape::crosses_itself(&leg.outline()) { Err(TrouserError::NoRoom) } else { Ok(()) }
}

/// Lower the waist by `by` at the centre, running out to the side.
pub fn sunk(leg: &mut Leg, by: f64) -> Result<(), TrouserError> {
    let waist = leg.parts_of_waist();
    let centre = leg.centre.split_along(by).1;
    let (s, c) = (leg.side.end(), leg.centre.start());
    let down = centre.start() - c;
    let share = |p: Point| ((p.x - s.x) / (c.x - s.x)).clamp(0.0, 1.0);
    let sink = |p: Point| share(p) * down;
    let seams: Vec<Run> = waist.seams.iter().map(|r| r.bent_by(sink)).collect();
    // The darts are as wide on the new waist as they were on the old one, with legs of one length.
    let dart = |d: &Dart| {
        let new = Dart { a: d.a + sink(d.a), b: d.b + sink(d.b), ..*d }.resized(d.wide());
        let long = 0.5 * (new.a.distance(d.tip) + new.b.distance(d.tip));
        Dart { a: d.tip + long * unit(new.a - d.tip), b: d.tip + long * unit(new.b - d.tip), ..*d }
    };
    let darts: Vec<Dart> = waist.darts.iter().map(dart).collect();
    let mut ends = vec![s];
    ends.extend(darts.iter().flat_map(|d| [d.a, d.b]));
    ends.push(centre.start());
    let seams = ends.chunks(2).zip(&seams).map(|(p, old)| if let [a, b] = p { old.fitted(*a, *b) } else { old.clone() }).collect();
    let legs = leg.dart_legs();
    leg.waist = Waist { seams, darts }.edge(legs);
    leg.centre = centre;
    leg.fit_lines();
    Ok(())
}

/// Room for a belly that grows: from the waist down the crease to the crotch and from there across, the
/// front is cut and opened by `by` at the waist. Its dart is given up.
pub fn opened(leg: &mut Leg, by: f64) -> Result<(), TrouserError> {
    let waist = leg.parts_of_waist();
    let mut whole = Run::default();
    for seam in waist.seams {
        if !whole.from.is_empty() {
            whole = whole.clone().then(Run::straight([whole.end(), seam.start()], leg.dart_legs()));
        }
        whole = whole.then(seam);
    }
    let top = whole.line.iter_segments().flat_map(|s| crate::meet::hits(&s, kurbo::Line::new((0.0, -500.0), (0.0, 0.0)))).next();
    let top = top.map(|h| pt(0.0, -500.0 + 500.0 * h.on_line)).and_then(|p| whole.line.nearest(p)).ok_or(TrouserError::NoRoom)?;
    let (left, right) = whole.split(&top);
    let tip = leg.crotch();
    let s = leg.side.at_height(tip.y).ok_or(TrouserError::NoRoom)?;
    let (below, above) = leg.side.split(&s);
    let turn = |p: Point, way: f64| Affine::rotate_about(way * (0.5 * by / (p.y - top.p.y)).clamp(-0.5, 0.5).asin(), p);
    let (one, two) = (turn(s.p, -1.0), turn(tip, 1.0));
    let low = pt(0.0, tip.y);
    let parts = [(closed_by(above.clone().then(left.clone()), low), one), (closed_by(right.clone().then(leg.centre.clone()), low), two)];
    let (left, right) = (left.turned(one), right.turned(two));
    let gap = Run::bent(left.end(), left.into_end(), right.start(), right.out(), left.last());
    leg.waist = left.then(gap).then(right);
    leg.side = below.then(above.turned(one));
    leg.centre = leg.centre.turned(two);
    leg.carry(&parts);
    leg.fit_lines();
    if crate::shape::crosses_itself(&leg.outline()) { Err(TrouserError::NoRoom) } else { Ok(()) }
}

impl Leg {
    /// Cut across from the side to the other edge at the height `y`, and open by `side` and `other` at the ends.
    /// The part at `hold` stays.
    fn cut_across(&mut self, y: f64, [side, other]: [f64; 2], hold: Point) -> Result<(), TrouserError> {
        let [a, b] = self.at(y).ok_or(TrouserError::NoRoom)?;
        let runs = [&self.waist, &self.centre, &self.inseam, &self.hem, &self.side];
        let counts = runs.map(|r| r.from.len());
        let role = |seg: usize| {
            counts
                .iter()
                .scan(0, |sum, c| {
                    Some({
                        *sum += c;
                        *sum
                    })
                })
                .position(|end| seg < end)
                .unwrap_or(4)
        };
        let old: Vec<Option<usize>> = runs.iter().flat_map(|r| r.from.iter().copied()).collect();
        let piece = Piece { outline: self.outline(), inner: vec![] };
        let o = Opening { start: a, end: b, at_start: side, at_end: other };
        let made = spread(&piece, &[o], Some(hold), false, 1e-3).map_err(|_| TrouserError::NoRoom)?;
        let n = made.outline.segments();
        let roles: Vec<usize> = made.from.iter().map(|s| role(*s)).collect();
        let first = (0..n).find(|i| roles.get(*i) == Some(&0) && roles.get((i + n - 1) % n) != Some(&0)).ok_or(TrouserError::NoRoom)?;
        let mut new = [(); 5].map(|()| Run::default());
        for k in 0..n {
            let i = (first + k) % n;
            let (Some(s), Some(r)) = (made.outline.segment(i), roles.get(i).and_then(|r| new.get_mut(*r))) else { continue };
            let from = made.from.get(i).and_then(|s| old.get(*s)).copied().flatten();
            *r = std::mem::take(r).then(Run::curve(s.p0, s.p1, s.p2, s.p3, from));
        }
        [self.waist, self.centre, self.inseam, self.hem, self.side] = new;
        self.side = self.side.without_gap(a, side.abs());
        self.centre = self.centre.without_gap(b, other.abs());
        self.inseam = self.inseam.without_gap(b, other.abs());
        for r in [&mut self.waist, &mut self.centre, &mut self.inseam, &mut self.hem, &mut self.side] {
            let straight = |i: usize| crate::measure::bends(&r.line, i);
            let smooth: Vec<bool> = (0..r.line.nodes.len()).map(|i| !straight(i)).collect();
            for (n, s) in r.line.nodes.iter_mut().zip(smooth) {
                n.smooth = s && n.h_in != n.p && n.h_out != n.p;
            }
        }
        self.carry(&made.parts);
        self.fit_lines();
        Ok(())
    }
}

impl Pair {
    /// Bow both pieces outwards at the height that `at` says (less than 0: inwards): the side gets longer by `by`, the inner
    /// seam as much shorter.
    pub fn bowed(mut self, by: f64, at: impl Fn(&Leg) -> f64) -> Result<Self, TrouserError> {
        for leg in [&mut self.front, &mut self.back] {
            let [side, inseam] = super::lengths(leg);
            let hold = pt(0.0, leg.crotch().y);
            leg.cut_across(at(leg), [by, -by], hold)?;
            let new = (leg.side.back().with_length(side + by), leg.inseam.with_length(inseam - by));
            let (Some(s), Some(i)) = new else { return Err(TrouserError::NoRoom) };
            set_hem(leg, s.back(), i);
        }
        Ok(self)
    }

    /// Make the rise longer by `by` (less than 0: shorter) between the darts and the crotch.
    pub fn rise(mut self, by: f64) -> Result<Self, TrouserError> {
        for leg in [&mut self.front, &mut self.back] {
            let side = leg.side.length();
            let y = leg.seat();
            leg.cut_across(y, [by, by], pt(0.0, leg.crotch().y + 5.0))?;
            let s = leg.side.back().with_length(side + by).ok_or(TrouserError::NoRoom)?;
            set_hem(leg, s.back(), leg.inseam.clone());
        }
        Ok(self)
    }
}

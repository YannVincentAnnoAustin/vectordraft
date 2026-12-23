//! How the allowances of two neighbouring seams meet at their corner.
//!
//! Both seams are looked at as *arms* that arrive at the corner: the first one as it runs, the
//! second one backwards. That makes every rule work the same for either of them.

use kurbo::{Affine, Point, Vec2};

use super::contour::crossings;
use super::edge::{Seg, WELD, all_turned, outwards, reversed};
use super::{Corner, MITRE};

/// An edge that is this near its end is at its end (as a part of the last stretch).
const AT_END: f64 = 1.0 - 1e-9;

/// An allowance edge that arrives at a corner.
#[derive(Clone)]
pub(super) struct Arm {
    /// The edge's stretches, the last one ending beside the corner.
    pub segs: Vec<Seg>,
    /// The direction the seam line arrives in.
    pub dir: Vec2,
    /// Its width at the corner.
    pub width: f64,
    /// The seam line is straight.
    pub straight: bool,
}

/// A place on an arm: the stretch and `u` on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub seg: usize,
    pub u: f64,
}

/// The way from one arm to the other: where each is left, and what lies between them.
#[derive(Clone, Debug)]
pub(super) struct Join {
    pub a: Spot,
    pub b: Spot,
    pub between: Vec<Seg>,
    pub how: How,
}

/// Whether the corner could be made as it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    AsAsked,
    SpikeCut,
    Extended,
    /// Mirrored across a seam line that is not straight.
    CurvedFold,
}

/// The corner itself.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub p: Point,
    /// The piece has less than 180° there.
    pub convex: bool,
    /// How far from the corner two edges may meet (cm).
    pub reach: f64,
}

impl Arm {
    pub fn end(&self) -> Point {
        self.segs.last().map_or(Point::ZERO, Seg::end)
    }

    fn end_dir(&self) -> Vec2 {
        self.segs.last().map_or(self.dir, Seg::end_dir)
    }

    pub fn last(&self) -> Spot {
        Spot { seg: self.segs.len().saturating_sub(1), u: 1.0 }
    }

    /// The stretches with the edge run on straight by `by` beyond its end.
    pub fn longer(&self, by: f64) -> Vec<Seg> {
        let mut out = self.segs.clone();
        out.push(Seg::line(self.end(), self.end() + by * self.end_dir()));
        out
    }

    fn at_end(&self, s: Spot) -> bool {
        s.seg >= self.segs.len() || (s.seg + 1 == self.segs.len() && s.u >= AT_END)
    }

    /// The place on the arm itself for a place on the longer one, and what was added to get there.
    pub fn left_at(&self, s: Spot, p: Point) -> (Spot, Vec<Seg>) {
        if !self.at_end(s) {
            return (s, vec![]);
        }
        let end = self.end();
        (self.last(), if end.distance(p) > WELD { vec![Seg::line(end, p)] } else { vec![] })
    }

    /// The arm up to `s`.
    pub fn until(&self, s: Spot) -> Vec<Seg> {
        let mut out: Vec<Seg> = self.segs.iter().take(s.seg).copied().collect();
        out.extend(self.segs.get(s.seg).filter(|_| s.u > 1e-12).map(|l| l.part(0.0, s.u)));
        out
    }

    pub fn turned(&self, by: Affine) -> Self {
        let flat = by * Vec2::ZERO.to_point();
        Self { segs: all_turned(&self.segs, by), dir: (by * self.dir.to_point()) - flat, ..*self }
    }

    /// Where the longer arm meets the line through `o` along `d`, no farther than `reach` from
    /// `o` and `least` or more along `d`: the first such place seen from the end of the arm.
    pub fn meets_line(&self, o: Point, d: Vec2, least: f64, reach: f64) -> Option<(Spot, Point)> {
        first_on_line(&self.longer(3.0 * reach), o, d, least, reach, true)
    }
}

/// The first place, or the last one with `backwards`, where a run of stretches meets the line
/// through `o` along `d` between `least` and `most` from `o`.
pub(super) fn first_on_line(segs: &[Seg], o: Point, d: Vec2, least: f64, most: f64, backwards: bool) -> Option<(Spot, Point)> {
    let n = segs.len();
    let order = (0..n).map(|k| if backwards { n - 1 - k } else { k });
    for i in order {
        let Some(s) = segs.get(i) else { continue };
        let mut hits = s.on_line(o, d);
        hits.retain(|(_, along)| (least - 1e-7..=most).contains(along));
        let hit = if backwards { hits.last() } else { hits.first() };
        if let Some((u, _)) = hit {
            return Some((Spot { seg: i, u: *u }, s.at(*u)));
        }
    }
    None
}

fn push_line(out: &mut Vec<Seg>, a: Point, b: Point) {
    if a.distance(b) > WELD {
        out.push(Seg::line(a, b));
    }
}

/// Make the corner between `a` and `b` as asked, or run the edges on when that is not possible.
pub(super) fn solve(kind: Corner, a: &Arm, b: &Arm, at: Place) -> Join {
    let asked = match kind {
        Corner::Extend => return extend(a, b, at),
        Corner::Blunt if at.convex => return Join { how: How::AsAsked, ..loose(a, b, at) },
        Corner::Blunt => return extend(a, b, at),
        Corner::SquareToFirst => square(a, b, at),
        Corner::SquareToSecond => square(b, a, at).map(swapped),
        Corner::Mitre => mitre(a, b, at),
        Corner::MirrorSecond => mirror(a, b, at),
        Corner::MirrorFirst => mirror(b, a, at).map(swapped),
    };
    asked.unwrap_or_else(|| {
        let plain = extend(a, b, at);
        Join { how: if plain.how == How::AsAsked { How::Extended } else { plain.how }, ..plain }
    })
}

fn swapped(j: Join) -> Join {
    Join { a: j.b, b: j.a, between: reversed(&j.between), how: j.how }
}

/// Both edges whole: a straight bevel at a corner, and through the corner at an inner one, where
/// the allowances lie on each other.
pub(super) fn loose(a: &Arm, b: &Arm, at: Place) -> Join {
    let mut between = vec![];
    if at.convex || (a.end() - at.p).cross(b.end() - at.p) > 0.0 {
        push_line(&mut between, a.end(), b.end());
    } else {
        push_line(&mut between, a.end(), at.p);
        push_line(&mut between, at.p, b.end());
    }
    Join { a: a.last(), b: b.last(), between, how: How::AsAsked }
}

/// Run both edges on until they meet.
fn extend(a: &Arm, b: &Arm, at: Place) -> Join {
    if a.end().distance(b.end()) <= WELD {
        return Join { between: vec![], ..loose(a, b, at) };
    }
    let bisector = (a.dir + b.dir).normalize();
    let Some((sa, sb, x)) = meet(a, b, at) else {
        let sharp = a.dir.dot(b.dir) > 0.0;
        return if at.convex && sharp { spike(a, b, at, bisector) } else { loose(a, b, at) };
    };
    let beyond_both = a.at_end(sa) && b.at_end(sb);
    if at.convex && beyond_both && (x - at.p).dot(bisector) > at.reach {
        return spike(a, b, at, bisector);
    }
    if !(at.convex && beyond_both) && x.distance(at.p) > at.reach {
        return loose(a, b, at);
    }
    let ((sa, mut between), (sb, back)) = (a.left_at(sa, x), b.left_at(sb, x));
    between.extend(reversed(&back));
    Join { a: sa, b: sb, between, how: How::AsAsked }
}

/// Where the two edges, run on, meet nearest to the corner.
fn meet(a: &Arm, b: &Arm, at: Place) -> Option<(Spot, Spot, Point)> {
    let (la, lb) = (a.longer(3.0 * at.reach), b.longer(3.0 * at.reach));
    let mut best: Option<(f64, Spot, Spot, Point)> = None;
    for (i, s) in la.iter().enumerate() {
        for (j, t) in lb.iter().enumerate() {
            if !s.bounds().inflate(1e-6, 1e-6).overlaps(t.bounds().inflate(1e-6, 1e-6)) {
                continue;
            }
            for (u, v) in crossings(s, t) {
                let x = s.at(u);
                let d = x.distance(at.p);
                if best.as_ref().is_none_or(|b| d < b.0 - 1e-9) {
                    best = Some((d, Spot { seg: i, u }, Spot { seg: j, u: v }, x));
                }
            }
        }
    }
    best.map(|(_, sa, sb, x)| (sa, sb, x))
}

/// Cut a long spike off square to the bisector, `reach` from the corner.
fn spike(a: &Arm, b: &Arm, at: Place, bisector: Vec2) -> Join {
    let until = |arm: &Arm| {
        let speed = arm.end_dir().dot(bisector);
        let left = at.reach - (arm.end() - at.p).dot(bisector);
        arm.end() + if speed > 1e-6 && left > 0.0 { left / speed * arm.end_dir() } else { Vec2::ZERO }
    };
    let (p, q) = (until(a), until(b));
    let mut between = vec![];
    push_line(&mut between, a.end(), p);
    push_line(&mut between, p, q);
    push_line(&mut between, q, b.end());
    Join { a: a.last(), b: b.last(), between, how: How::SpikeCut }
}

/// The end of `named`'s allowance square to it: its seam line runs on until it meets the other
/// allowance's edge, and from there the end goes square out to its own edge.
fn square(named: &Arm, other: &Arm, at: Place) -> Option<Join> {
    if !at.convex {
        return None;
    }
    let (so, y) = if other.width == 0.0 { (other.last(), at.p) } else { other.meets_line(at.p, named.dir, 0.0, at.reach)? };
    let (sn, z) = if named.width == 0.0 { (named.last(), y) } else { named.meets_line(y, outwards_of(named, at), 0.0, at.reach)? };
    let ((a, mut between), (b, back)) = (named.left_at(sn, z), other.left_at(so, y));
    push_line(&mut between, z, y);
    between.extend(reversed(&back));
    Some(Join { a, b, between, how: How::AsAsked })
}

/// The direction from the corner to the end of the arm's edge: straight outside.
fn outwards_of(arm: &Arm, at: Place) -> Vec2 {
    let out = outwards(arm.dir);
    if (arm.end() - at.p).dot(out) < 0.0 { -out } else { out }
}

/// Both allowances folded over, with a seam from the corner to where their edges cross on the piece.
/// Unfolded, that seam is a line on either allowance; the cutting line runs beside both of them.
fn mitre(a: &Arm, b: &Arm, at: Place) -> Option<Join> {
    let turn = a.dir.cross(b.dir);
    if !at.convex || a.width == 0.0 || b.width == 0.0 || turn.abs() < 0.05 {
        return None;
    }
    let (out_a, out_b) = (outwards_of(a, at), outwards_of(b, at));
    // Where the edges cross on the piece.
    let (o, q) = (at.p - a.width * out_a, at.p - b.width * out_b);
    let cross = o + (q - o).cross(b.dir) / turn * a.dir;
    let spare = MITRE.min(0.5 * a.width.min(b.width));
    // On either allowance: the seam's direction, and the line beside it on the side of the corner.
    let beside = |arm: &Arm, out: Vec2| {
        let end = Affine::reflect(at.p, arm.dir) * cross;
        let along = (end - at.p).normalize();
        let square = Vec2::new(-along.y, along.x);
        let square = if square.dot(arm.dir) < 0.0 { -square } else { square };
        // The seam lies on the allowance, not beside it.
        ((end - at.p).dot(out) > 0.0).then_some((at.p + spare * square, along))
    };
    let ((pa, da), (pb, db)) = (beside(a, out_a)?, beside(b, out_b)?);
    let (sa, x) = a.meets_line(pa, da, 0.0, 3.0 * at.reach)?;
    let (sb, y) = b.meets_line(pb, db, 0.0, 3.0 * at.reach)?;
    let parallel = da.cross(db).abs() < 1e-6;
    let middle = if parallel { None } else { Some(pa + (pb - pa).cross(db) / da.cross(db) * da) };
    let ((sa, mut between), (sb, back)) = (a.left_at(sa, x), b.left_at(sb, y));
    match middle {
        Some(m) => {
            push_line(&mut between, x, m);
            push_line(&mut between, m, y);
        }
        None => push_line(&mut between, x, y),
    }
    between.extend(reversed(&back));
    Some(Join { a: sa, b: sb, between, how: if a.straight && b.straight { How::AsAsked } else { How::CurvedFold } })
}

/// The end of `fold`'s allowance as the mirror image of the other seam's allowance edge across
/// `fold`'s seam line, so that it lies on the piece when it is folded over.
fn mirror(other: &Arm, fold: &Arm, at: Place) -> Option<Join> {
    if !at.convex || fold.width == 0.0 {
        return None;
    }
    let (so, f) = other.meets_line(at.p, fold.dir, -at.reach, at.reach)?;
    let across = Affine::reflect(at.p, fold.dir);
    let (a, mut between) = other.left_at(so, f);
    let mut image = all_turned(&other.until(a), across);
    image.extend(all_turned(&between, across));
    let mut image = reversed(&image);
    let (last, dir) = image.last().map(|s| (s.end(), s.end_dir()))?;
    image.push(Seg::line(last, last + 3.0 * at.reach * dir));
    // Along the image to where the fold's own edge is crossed first.
    let edge = fold.longer(3.0 * at.reach);
    let mut hit: Option<(Spot, Spot)> = None;
    for (i, s) in image.iter().enumerate() {
        for (j, t) in edge.iter().enumerate() {
            let new = crossings(s, t).into_iter().map(|(u, v)| (Spot { seg: i, u }, Spot { seg: j, u: v }));
            hit = new.chain(hit).min_by(|x, y| (x.0.seg, x.0.u).partial_cmp(&(y.0.seg, y.0.u)).unwrap_or(std::cmp::Ordering::Equal));
        }
        if hit.is_some() {
            break;
        }
    }
    let (si, sf) = hit?;
    let g = image.get(si.seg)?.at(si.u);
    if g.distance(at.p) > at.reach {
        return None;
    }
    between.extend(image.iter().take(si.seg));
    between.extend(image.get(si.seg).filter(|_| si.u > 1e-12).map(|s| s.part(0.0, si.u)));
    let (b, back) = fold.left_at(sf, g);
    between.extend(reversed(&back));
    Some(Join { a, b, between, how: if fold.straight { How::AsAsked } else { How::CurvedFold } })
}

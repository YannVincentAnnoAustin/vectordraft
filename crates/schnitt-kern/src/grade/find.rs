//! What each of the pieces is, and which sides of them are sewn together, found from their shapes and the
//! lengths of their seams alone.

use kurbo::Shape;

use super::anatomy::{Anatomy, Hand, at, is_straight, long};
use super::{Class, copy::Copied};
use crate::shape::Line;

/// Sides may be eased onto each other by this much, and by this share of their length.
const EASE: f64 = 0.8;
const EASED: f64 = 0.03;
/// Lengths that differ by less are the same (cm).
pub(super) const EQUAL: f64 = 0.05;
/// An armhole is at least this deep, from the highest point of the pieces (cm).
const ARMHOLE: f64 = 10.0;
/// Upper ends of sides this near to the level of the underarm are at it (cm).
const LEVEL: f64 = 4.0;

/// The side of a piece.
pub(super) type SideOf = (usize, Hand);

/// Two sides that are sewn together.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pair {
    pub a: SideOf,
    pub b: SideOf,
}

impl Pair {
    pub fn holds(&self, s: SideOf) -> bool {
        self.a == s || self.b == s
    }
}

/// How a piece hangs beside another: these points of the two are at one height.
#[derive(Clone, Debug)]
pub(super) struct Hang {
    pub piece: usize,
    pub on: usize,
    pub same: Vec<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Around {
    /// It has armholes.
    Bodice,
    /// It hangs from the waist.
    Skirt,
    /// A bodice without armholes.
    Bustier,
    /// One leg of trousers.
    Leg,
    Sleeve,
}

/// Pieces that go around the body, or around an arm, together.
#[derive(Clone, Debug)]
pub(super) struct Tube {
    pub shape: Around,
    pub pieces: Vec<usize>,
    pub pairs: Vec<Pair>,
    pub hangs: Vec<Hang>,
    /// The highest point, by piece and number.
    pub top: (usize, usize),
    /// The points at the underarm, or at the crotch.
    pub under: Vec<(SideOf, usize)>,
    /// The tube of the bodice it is sewn to at the waist.
    pub below: Option<usize>,
}

pub(super) struct Lines<'a> {
    pub lines: &'a [Line],
    pub parts: &'a [Anatomy],
}

impl Lines<'_> {
    pub fn side(&self, (i, hand): SideOf) -> f64 {
        long(&self.lines[i], &self.parts[i].segs(self.parts[i].side(hand)))
    }

    fn end(&self, (i, hand): SideOf) -> (f64, f64) {
        self.parts[i].ends(hand).map_or((0.0, 0.0), |(a, b)| (at(&self.lines[i], a).y, at(&self.lines[i], b).y))
    }

    /// Straight, and upright: a centre rather than a side.
    pub fn upright(&self, (i, hand): SideOf) -> bool {
        let (line, part) = (&self.lines[i], &self.parts[i]);
        let ends = part.ends(hand).map(|(a, b)| at(line, b) - at(line, a)).unwrap_or_default();
        ends.x.abs() < 0.003 * ends.y.abs() && is_straight(line, &part.segs(part.side(hand)))
    }

    /// The piece goes on far above both its sides, as a raglan sleeve does.
    fn rises(&self, i: usize) -> bool {
        let high = self.lines[i].to_path().bounding_box().y0;
        Hand::BOTH.iter().all(|h| self.end((i, *h)).0 - high > ARMHOLE)
    }

    /// The edge above is one smooth line that rises well over both sides, as the cap of a sleeve does.
    fn has_cap(&self, i: usize) -> bool {
        let (line, part) = (&self.lines[i], &self.parts[i]);
        let (Some(l), Some(r)) = (part.ends(Hand::Left), part.ends(Hand::Right)) else { return false };
        let inner = part.top.len().saturating_sub(1);
        if part.top.is_empty() || !part.top.iter().take(inner).all(|e| part.runs_on(line, *e)) {
            return false;
        }
        let high = line.to_path().bounding_box().y0;
        let (l, r) = (at(line, l.0), at(line, r.0));
        l.y.min(r.y) - high > 3.0_f64.max(0.12 * (r.x - l.x).abs())
    }

    /// The under part of a sleeve in two parts, whose upper part is `i`: as long at both sides, without a cap.
    fn under_part(&self, i: usize) -> Option<usize> {
        let sides = |k: usize| Hand::BOTH.map(|h| self.side((k, h)));
        let (own, wide) = (sides(i), self.sizes(i).0);
        let meets = |k: &usize| {
            let s = sides(*k);
            let off = |a: usize, b: usize| (own[0] - s[a]).abs().max((own[1] - s[b]).abs());
            *k != i
                && self.parts[*k].whole()
                && self.parts[*k].top.len() == 1
                && self.sizes(*k).0 < wide
                && !self.has_cap(*k)
                && off(0, 1).min(off(1, 0)) < 1.0
        };
        (0..self.lines.len()).find(meets)
    }

    /// A sleeve in one piece, whose two sides are sewn to each other.
    fn closes(&self, i: usize) -> bool {
        (self.side((i, Hand::Left)) - self.side((i, Hand::Right))).abs() < 1.5 && self.under_part(i).is_none()
    }

    fn sizes(&self, i: usize) -> (f64, f64) {
        let b = self.lines[i].to_path().bounding_box();
        (b.width(), b.height())
    }
}

/// What the pieces are, as far as their shapes tell; `said` is what somebody said about them.
pub(super) fn classes(l: &Lines<'_>, said: &[Option<Class>], copies: &[Option<Copied>]) -> Vec<Class> {
    let n = l.lines.len();
    let sides: Vec<Vec<f64>> = (0..n).map(|i| Hand::BOTH.map(|h| l.side((i, h))).to_vec()).collect();
    let meets = |i: usize, hand: usize| {
        (0..n).filter(|k| *k != i && l.parts[*k].whole()).any(|k| sides[k].iter().any(|s| (s - sides[i][hand]).abs() < EQUAL))
    };
    let one = |i: usize| {
        if let Some(c) = said[i] {
            return c;
        }
        let (wide, high) = l.sizes(i);
        if copies[i].is_some() || !l.parts[i].whole() {
            return Class::Follows;
        }
        if l.has_cap(i) && l.closes(i) {
            return Class::Sleeve;
        }
        // A raglan sleeve: its sides meet each other and nothing else.
        if n > 1 && l.rises(i) && l.closes(i) && (sides[i][0] - sides[i][1]).abs() < 0.3 && !meets(i, 0) && !meets(i, 1) {
            return Class::Sleeve;
        }
        let strip = high < 16.0 && wide > 1.8 * high || wide < 16.0 && high > 1.8 * wide && !meets(i, 0) && !meets(i, 1);
        if strip { Class::Follows } else { Class::Body }
    };
    let mut out: Vec<Class> = (0..n).map(one).collect();
    // A sleeve in two parts: the one with the cap, and those as long at their sides.
    let caps: Vec<usize> = (0..n).filter(|i| said[*i].is_none() && out[*i] == Class::Body && l.has_cap(*i)).collect();
    for c in caps {
        if let Some(k) = l.under_part(c) {
            out[c] = Class::Sleeve;
            out[k] = if said[k].is_none() { Class::Sleeve } else { out[k] };
        }
    }
    out
}

/// Which sides of `pieces` are sewn together. Half a garment is a row that begins and ends at its centres;
/// it closes to a ring only where the lengths leave no doubt, as with the legs of trousers.
fn pairs(l: &Lines<'_>, pieces: &[usize], whole: bool) -> Vec<Pair> {
    let all: Vec<SideOf> = pieces.iter().flat_map(|i| Hand::BOTH.map(|h| (*i, h))).collect();
    let mut found: Vec<(f64, Pair, bool)> = vec![];
    for (k, a) in all.iter().enumerate() {
        for b in all.iter().skip(k + 1).filter(|b| b.0 != a.0) {
            let (x, y) = (l.side(*a), l.side(*b));
            let off = (x - y).abs();
            if off > EASE.max(EASED * x.min(y)) {
                continue;
            }
            let ((t, u), (v, w)) = (l.end(*a), l.end(*b));
            let centres = l.upright(*a) && l.upright(*b);
            // A piece and its mirror image are not sewn together at their sides.
            let twins = !centres && (l.lines[a.0].signed_area() - l.lines[b.0].signed_area()).abs() < 0.01;
            // The inner sides of a leg end at the crotch, far below the outer ones.
            let inner = [(*a, x), (*b, y)].iter().all(|((i, h), own)| l.side((*i, h.other())) - own > ARMHOLE);
            // Both begin near the neck, as the centres do; a side begins at the underarm.
            let high = |s: &SideOf| l.end(*s).0 - l.lines[s.0].to_path().bounding_box().y0 < ARMHOLE;
            let necks = l.parts[a.0].keen && high(a) && high(b);
            let cost = off
                + if necks { 1.0 } else { 0.0 }
                + if twins { 0.5 } else { 0.0 }
                + 0.05 * ((u - t) - (w - v)).abs()
                + if centres { 1.0 } else { 0.0 }
                + if a.1 == b.1 { 0.02 } else { 0.0 };
            found.push((cost, Pair { a: *a, b: *b }, inner || off < EQUAL && !centres));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut group: Vec<usize> = (0..l.lines.len()).collect();
    let mut out: Vec<Pair> = vec![];
    for (_, p, sure) in found {
        let ring = group[p.a.0] == group[p.b.0];
        if out.iter().any(|o| o.holds(p.a) || o.holds(p.b)) || (ring && !whole && (!sure || l.parts[p.a.0].keen)) {
            continue;
        }
        let (keep, gone) = (group[p.a.0], group[p.b.0]);
        group.iter_mut().filter(|g| **g == gone).for_each(|g| *g = keep);
        out.push(p);
    }
    out
}

/// The parts of `pieces` that hang together by `pairs`.
pub(super) fn joined(pieces: &[usize], pairs: &[Pair]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    for i in pieces {
        if out.iter().any(|g| g.contains(i)) {
            continue;
        }
        let mut group = vec![*i];
        let mut k = 0;
        while k < group.len() {
            let here = group[k];
            for p in pairs.iter().filter(|p| p.a.0 == here || p.b.0 == here) {
                for m in [p.a.0, p.b.0] {
                    if !group.contains(&m) {
                        group.push(m);
                    }
                }
            }
            k += 1;
        }
        out.push(group);
    }
    out
}

/// All sleeves: each piece whose own sides meet is one, the others are put together from parts.
pub(super) fn sleeves(l: &Lines<'_>, pieces: &[usize]) -> Vec<Tube> {
    let single = |i: &usize| l.closes(*i) && (l.has_cap(*i) || l.rises(*i) || pieces.len() == 1);
    let mut out: Vec<Tube> = vec![];
    for i in pieces.iter().filter(|i| single(i)) {
        out.extend(tube(l, &[*i], vec![Pair { a: (*i, Hand::Left), b: (*i, Hand::Right) }], Some(Around::Sleeve)));
    }
    let rest: Vec<usize> = pieces.iter().copied().filter(|i| !single(i)).collect();
    let pairs = pairs(l, &rest, true);
    for group in joined(&rest, &pairs) {
        let own = pairs.iter().filter(|p| group.contains(&p.a.0)).copied().collect();
        out.extend(tube(l, &group, own, Some(Around::Sleeve)));
    }
    out
}

/// The pieces around the body: those beside each other are one tube, and a skirt below a bodice is another.
pub(super) fn body(l: &Lines<'_>, pieces: &[usize], whole: bool) -> Vec<Tube> {
    let pairs = pairs(l, pieces, whole);
    let made: Vec<Tube> = joined(pieces, &pairs)
        .into_iter()
        .filter_map(|g| {
            let own = pairs.iter().filter(|p| g.contains(&p.a.0)).copied().collect();
            tube(l, &g, own, None)
        })
        .collect();
    let (high, low): (Vec<Tube>, Vec<Tube>) = made.into_iter().partition(|t| t.shape == Around::Bodice);
    let mut out: Vec<Tube> = one_of(l, high).into_iter().chain(one_of(l, low)).collect();
    let across = |t: &Tube, hem: bool| -> f64 {
        t.pieces.iter().map(|i| long(&l.lines[*i], &l.parts[*i].segs(if hem { &l.parts[*i].hem } else { &l.parts[*i].top }))).sum()
    };
    if let [a, b] = out.as_slice() {
        let (over, under) = (across(a, true), across(b, false));
        // Beside a bodice, what is no skirt sewn to it is worn over the same body.
        if a.shape == Around::Bodice && (over - under).abs() < 0.12 * over {
            out[1].below = Some(0);
            if out[1].shape == Around::Bustier {
                out[1].shape = Around::Skirt;
            }
        }
    }
    out
}

/// Tubes that lie beside each other without a seam found between them are one all the same.
fn one_of(l: &Lines<'_>, all: Vec<Tube>) -> Option<Tube> {
    if all.len() < 2 {
        return all.into_iter().next();
    }
    let shape = all.first().map(|t| t.shape);
    let pieces: Vec<usize> = all.iter().flat_map(|t| t.pieces.iter().copied()).collect();
    tube(l, &pieces, all.into_iter().flat_map(|t| t.pairs).collect(), shape)
}

/// How far each piece hangs below where it lies, so that sides that are sewn together are at one height.
pub(super) fn heights(hangs: &[Hang], lines: &[Line]) -> Vec<f64> {
    let mut out = vec![0.0; lines.len()];
    for h in hangs {
        let of = |(own, other): &(usize, usize)| at(&lines[h.on], *other).y + out[h.on] - at(&lines[h.piece], *own).y;
        out[h.piece] = h.same.iter().map(of).sum::<f64>() / h.same.len().max(1) as f64;
    }
    out
}

fn tube(l: &Lines<'_>, pieces: &[usize], pairs: Vec<Pair>, shape: Option<Around>) -> Option<Tube> {
    let first = *pieces.first()?;
    let high = |i: usize| (0..l.lines[i].nodes.len()).min_by(|a, b| at(&l.lines[i], *a).y.total_cmp(&at(&l.lines[i], *b).y)).unwrap_or(0);
    let mut hangs: Vec<Hang> = vec![];
    let mut done = vec![first];
    while done.len() < pieces.len() {
        let next = pairs.iter().find_map(|p| match (done.contains(&p.a.0), done.contains(&p.b.0)) {
            (true, false) => Some((p.b, p.a)),
            (false, true) => Some((p.a, p.b)),
            _ => None,
        });
        let hang = match next {
            Some((own, other)) => {
                let (a, b) = (l.parts[own.0].ends(own.1)?, l.parts[other.0].ends(other.1)?);
                Hang { piece: own.0, on: other.0, same: vec![(a.0, b.0), (a.1, b.1)] }
            }
            None => {
                let i = *pieces.iter().find(|i| !done.contains(i))?;
                Hang { piece: i, on: first, same: vec![(high(i), high(first))] }
            }
        };
        done.push(hang.piece);
        hangs.push(hang);
    }
    let off = heights(&hangs, l.lines);
    let places = || pieces.iter().flat_map(|i| (0..l.lines[*i].nodes.len()).map(move |k| (*i, k)));
    let y = |p: &(usize, usize)| at(&l.lines[p.0], p.1).y + off[p.0];
    let top = places().min_by(|a, b| y(a).total_cmp(&y(b)))?;
    let low = places().max_by(|a, b| y(a).total_cmp(&y(b)))?;
    // The upper ends of the sides; what is sewn to nothing is a centre, unless nothing is known.
    let ends: Vec<(SideOf, usize)> =
        pieces.iter().flat_map(|i| Hand::BOTH.map(|h| (*i, h))).filter_map(|s| Some((s, l.parts[s.0].ends(s.1)?.0))).collect();
    let sewn: Vec<_> = ends.iter().filter(|(s, _)| pairs.iter().any(|p| p.holds(*s))).copied().collect();
    let known = if sewn.is_empty() { &ends } else { &sewn };
    let level = known.iter().map(|(s, k)| y(&(s.0, *k))).fold(f64::MIN, f64::max);
    let mut under: Vec<_> = known.iter().filter(|(s, k)| (y(&(s.0, *k)) - level).abs() < LEVEL).copied().collect();
    let deep = level - y(&top) > ARMHOLE;
    let shape = shape.unwrap_or_else(|| {
        // Each part of a leg has one side that goes up to the waist and one that ends at the crotch.
        let leg = |i: &usize| {
            let own: Vec<f64> = sewn.iter().filter(|(s, _)| s.0 == *i && !l.upright(*s)).map(|(s, k)| y(&(s.0, *k))).collect();
            matches!(own.as_slice(), [a, b] if (a.max(*b) - level).abs() < LEVEL && a.min(*b) - y(&top) < 6.0)
        };
        if deep && pieces.len().is_multiple_of(2) && pieces.iter().all(leg) {
            Around::Leg
        } else if deep {
            Around::Bodice
        } else {
            let wide = |down: f64| pieces.iter().map(|i| width(l, *i, y(&top) + down - off[*i])).sum::<f64>();
            let tall = y(&low) - y(&top);
            if wide(level - y(&top)) < wide((level - y(&top) + 16.0).min(0.9 * tall)) + 0.5 { Around::Skirt } else { Around::Bustier }
        }
    });
    if matches!(shape, Around::Skirt | Around::Bustier) {
        under.clear();
    }
    if shape == Around::Sleeve {
        under = ends;
    }
    Some(Tube { shape, pieces: pieces.to_vec(), pairs, hangs, top, under, below: None })
}

/// How wide the piece `i` is at its own height `y`.
pub(super) fn width(l: &Lines<'_>, i: usize, y: f64) -> f64 {
    (l.parts[i].x_at(&l.lines[i], Hand::Right, y) - l.parts[i].x_at(&l.lines[i], Hand::Left, y)).max(0.0)
}

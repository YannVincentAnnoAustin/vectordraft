//! The plan of a model: what each piece is and what it is sewn to. It is made once, from the pieces as they
//! were drawn, and holds for all sizes.

use super::anatomy::{Anatomy, Hand, at, long, matched};
use super::copy::{Copied, copies};
use super::find::{Around, EQUAL, Lines, Tube, body, classes, heights, sleeves, width};
use super::follow::{Strip, Yoke, strips, yokes};
use super::roles::{On, Roles, roles, total};
use super::{Class, GradeError};
use crate::shape::Line;

/// From the waist down to the hip (cm).
const HIP: f64 = 20.0;
/// From the underarm down to the waist, where the pieces don't show it (cm).
const WAIST: f64 = 20.0;

/// What must stay as long as something else: stretches of pieces, each so many times, that keep their difference.
pub(super) type Sewn = Vec<(f64, usize, Vec<usize>)>;

pub(super) struct Plan {
    /// The outlines as they were drawn. What a line is like is told from them for all sizes.
    pub drawn: Vec<Line>,
    pub parts: Vec<Anatomy>,
    pub classes: Vec<Class>,
    /// The tubes around the body, and the sleeves after them.
    pub tubes: Vec<Tube>,
    /// How many of them are around the body.
    pub around: usize,
    pub roles: Roles,
    /// What share of a neck's growth the necks found get.
    pub neck: f64,
    pub yokes: Vec<Yoke>,
    pub copies: Vec<Option<Copied>>,
    pub strips: Vec<Strip>,
    /// For each tube the heights of its waist and its hip.
    pub levels: Vec<[f64; 2]>,
    /// The tube goes on well below the waist.
    pub longer: Vec<bool>,
    /// The share across each piece that stays where it is: 0 its left side, 1 its right one.
    pub still: Vec<f64>,
    /// For each sleeve the seams of the armhole that its own go into, piece by piece or all together.
    pub caps: Vec<Vec<Sewn>>,
    pub whole: bool,
}

impl Plan {
    pub fn of(lines: &[Line], said: &[Option<Class>], whole: bool, keen: bool) -> Result<Self, GradeError> {
        let mut parts: Vec<Anatomy> = lines.iter().map(|l| Anatomy::found(l, keen)).collect();
        matched(lines, &mut parts, EQUAL);
        let copies = copies(lines, &parts, said);
        let l = Lines { lines, parts: &parts };
        let mut classes = classes(&l, said, &copies);
        let yokes = yokes(&l, &classes, said, &copies);
        yokes.iter().for_each(|y| classes[y.piece] = Class::Follows);
        let of = |c: Class| (0..lines.len()).filter(|i| classes[*i] == c && parts[*i].whole()).collect::<Vec<_>>();
        let mut tubes = body(&l, &of(Class::Body), whole);
        let around = tubes.len();
        tubes.extend(sleeves(&l, &of(Class::Sleeve)));
        if tubes.is_empty() {
            return Err(GradeError::NoBody);
        }
        let taken: Vec<(usize, usize)> = yokes.iter().map(|y| (y.on.0, y.edge)).collect();
        let roles = tubes.iter().find(|t| t.shape == Around::Bodice).map(|t| roles(&l, t, &taken)).unwrap_or_default();
        let levels: Vec<[f64; 2]> = tubes.iter().map(|t| levels(&l, t)).collect();
        let longer = tubes.iter().zip(&levels).map(|(t, v)| low(lines, t) > v[0] + 3.0).collect();
        let still = (0..lines.len()).map(|i| tubes.iter().find(|t| t.pieces.contains(&i)).map_or(0.5, |t| still(&l, t, i))).collect();
        let caps: Vec<Vec<Sewn>> =
            tubes.iter().map(|t| if t.shape == Around::Sleeve { caps(&l, t, &roles, &yokes, whole) } else { vec![] }).collect();
        // What of a raglan sleeve goes into no armhole is part of the neck.
        let own = |t: usize| caps[t].iter().flatten().map(|(_, i, s)| (*i, s.clone())).collect::<Vec<On>>();
        let mut necks = roles.necks.clone();
        for t in (around..tubes.len()).filter(|t| !caps[*t].is_empty()) {
            let tops = tubes[t].pieces.iter().flat_map(|i| parts[*i].top.iter().map(|e| (*i, parts[*i].edges[*e].segs.clone())));
            necks.extend(tops.filter(|o| !own(t).contains(o)));
        }
        let left: Vec<usize> = (0..lines.len())
            .filter(|i| copies[*i].is_none() && !yokes.iter().any(|y| y.piece == *i) && !tubes.iter().any(|t| t.pieces.contains(i)))
            .collect();
        let strips = strips(&l, &left, &tubes, &Roles { necks, ..roles.clone() }, &yokes, whole);
        let neck = if roles.necked > 1 { 1.0 } else { 0.45 };
        Ok(Self { drawn: lines.to_vec(), classes, tubes, around, roles, neck, yokes, strips, levels, longer, still, caps, whole, copies, parts })
    }

    /// The points at the underarm on piece `i` of `t`.
    pub fn under_of(&self, t: &Tube, i: usize) -> Vec<usize> {
        t.under.iter().filter(|((p, _), _)| *p == i).map(|(_, k)| *k).collect()
    }

    /// The height of the underarm on each piece.
    pub fn underarms(&self, lines: &[Line]) -> Vec<f64> {
        let mut out = vec![0.0; lines.len()];
        for t in self.tubes.iter().filter(|t| !t.under.is_empty()) {
            let off = heights(&t.hangs, lines);
            let level = under(lines, t);
            t.pieces.iter().for_each(|i| out[*i] = level - off[*i]);
        }
        out
    }

    pub fn tube_of(&self, i: usize) -> Option<usize> {
        self.tubes.iter().position(|t| t.pieces.contains(&i))
    }

    /// Everything that is sewn together, by the seams found.
    pub fn sewn(&self) -> Vec<Sewn> {
        let mut out: Vec<Sewn> = self.tubes.iter().flat_map(|t| t.pairs.iter().map(|p| self.sides(p))).collect();
        out.extend(self.caps.iter().flatten().cloned());
        out.extend(self.stacked());
        if let [(1, a), (1, b)] = self.roles.shoulders.as_slice() {
            out.push(a.iter().map(|(i, s)| (1.0, *i, s.clone())).chain(b.iter().map(|(i, s)| (-1.0, *i, s.clone()))).collect());
        }
        for y in &self.yokes {
            out.push(vec![(1.0, y.piece, y.main.clone()), (-1.0, y.on.0, y.on.1.clone())]);
        }
        out.extend(self.strips.iter().map(Self::strip));
        for (i, c) in self.copies.iter().enumerate() {
            out.extend(c.iter().flat_map(|c| c.same.iter().map(move |(a, b)| vec![(1.0, i, a.clone()), (-1.0, c.on, b.clone())])));
        }
        out
    }

    pub fn strip(s: &Strip) -> Sewn {
        std::iter::once((1.0, s.piece, s.main.clone())).chain(s.on.iter().map(|(k, i, on)| (-k, *i, on.clone()))).collect()
    }

    /// The two sides of a pair.
    pub fn sides(&self, p: &super::find::Pair) -> Sewn {
        let of = |s: (usize, Hand)| self.parts[s.0].segs(self.parts[s.0].side(s.1));
        vec![(1.0, p.a.0, of(p.a)), (-1.0, p.b.0, of(p.b))]
    }

    /// The waist seam between a bodice and the skirt sewn to it.
    pub fn stacked(&self) -> Option<Sewn> {
        let skirt = self.tubes.iter().find(|t| t.below.is_some())?;
        let bodice = self.tubes.get(skirt.below?)?;
        let hems = bodice.pieces.iter().map(|i| (1.0, *i, self.parts[*i].segs(&self.parts[*i].hem)));
        Some(hems.chain(skirt.pieces.iter().map(|i| (-1.0, *i, self.parts[*i].segs(&self.parts[*i].top)))).collect())
    }
}

/// The heights of all points of a tube.
fn all_heights(lines: &[Line], t: &Tube) -> Vec<f64> {
    let off = heights(&t.hangs, lines);
    t.pieces.iter().flat_map(|i| lines[*i].nodes.iter().map(|n| n.p.y + off[*i]).collect::<Vec<_>>()).collect()
}

/// The height of the lowest point of a tube.
pub(super) fn low(lines: &[Line], t: &Tube) -> f64 {
    all_heights(lines, t).into_iter().fold(f64::MIN, f64::max)
}

/// And of the highest.
pub(super) fn top(lines: &[Line], t: &Tube) -> f64 {
    all_heights(lines, t).into_iter().fold(f64::MAX, f64::min)
}

/// The height of the underarm, or of the crotch.
pub(super) fn under(lines: &[Line], t: &Tube) -> f64 {
    let off = heights(&t.hangs, lines);
    t.under.iter().map(|((i, _), k)| at(&lines[*i], *k).y + off[*i]).sum::<f64>() / t.under.len().max(1) as f64
}

/// What stays where it is: a centre, or else a side that is not sewn.
fn still(l: &Lines<'_>, t: &Tube, i: usize) -> f64 {
    let sewn = |h: Hand| t.pairs.iter().any(|p| p.holds((i, h)));
    let side = |h: Hand| if t.pairs.is_empty() { t.under.iter().any(|(s, _)| *s == (i, h)) } else { sewn(h) };
    let centre = Hand::BOTH.map(|h| l.upright((i, h)));
    match (t.shape, side(Hand::Left), side(Hand::Right)) {
        (Around::Sleeve, ..) => 0.5,
        _ if centre[0] != centre[1] => {
            if centre[1] {
                1.0
            } else {
                0.0
            }
        }
        (_, true, false) => 1.0,
        (_, false, true) => 0.0,
        _ => 0.5,
    }
}

/// The heights of waist and hip. The waist is where the pieces are narrowest together, or else where it
/// usually is.
fn levels(l: &Lines<'_>, t: &Tube) -> [f64; 2] {
    let (top, low) = (top(l.lines, t), low(l.lines, t));
    let from = match t.shape {
        Around::Skirt | Around::Sleeve => return [top, top + HIP],
        Around::Leg => return [top, top + 0.75 * (under(l.lines, t) - top)],
        Around::Bodice => under(l.lines, t),
        Around::Bustier => top,
    };
    let off = heights(&t.hangs, l.lines);
    let wide = |y: f64| t.pieces.iter().map(|i| width(l, *i, y - off[*i])).sum::<f64>();
    let count = (((from + 28.0).min(low) - from - 8.0) / 0.5).floor().max(0.0) as usize;
    let places: Vec<f64> = (0..=count).map(|k| from + 8.0 + 0.5 * k as f64).collect();
    let narrow = places.iter().copied().min_by(|a, b| wide(*a).total_cmp(&wide(*b))).unwrap_or(from + WAIST);
    let after = wide((narrow + 10.0).min(low - 0.01));
    let waist = if low - narrow > 3.0 && narrow > from + 9.0 && wide(narrow) < wide(from) - 0.5 && after > wide(narrow) + 0.5 {
        let (mut a, mut b) = (narrow - 0.5, narrow + 0.5);
        for _ in 0..40 {
            let (p, q) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if wide(p) < wide(q) { b = q } else { a = p }
        }
        0.5 * (a + b)
    } else if (12.0..WAIST + 6.0).contains(&(low - from)) {
        low
    } else {
        from + WAIST
    };
    [waist, waist + HIP]
}

/// What the cap of a sleeve is sewn to. Seams that find one as long are pairs of their own, as with a raglan
/// sleeve; else the whole cap goes into the whole armhole.
fn caps(l: &Lines<'_>, t: &Tube, roles: &Roles, yokes: &[Yoke], whole: bool) -> Vec<Sewn> {
    let holes: Vec<On> = roles.armholes.iter().cloned().chain(yokes.iter().filter_map(|y| Some((y.piece, y.armhole.clone()?)))).collect();
    let tops: Vec<On> = t.pieces.iter().flat_map(|i| l.parts[*i].top.iter().map(move |e| (*i, l.parts[*i].edges[*e].segs.clone()))).collect();
    if holes.is_empty() {
        return vec![];
    }
    let of = |(i, s): &On| long(&l.lines[*i], s);
    let mut free = tops.clone();
    let mut out: Vec<Sewn> = vec![];
    for h in &holes {
        if let Some(k) = free.iter().position(|f| (of(f) - of(h)).abs() < EQUAL) {
            let f = free.remove(k);
            out.push(vec![(1.0, f.0, f.1), (-1.0, h.0, h.1.clone())]);
        }
    }
    let sides = if whole { 2 } else { 1 };
    if out.len() * sides >= holes.len() && !out.is_empty() {
        return out;
    }
    let share = 1.0 / sides as f64;
    let (cap, hole) = (total(l, &tops), share * total(l, &holes));
    if !(0.85..1.5).contains(&(cap / hole)) {
        return vec![];
    }
    vec![tops.into_iter().map(|(i, s)| (1.0, i, s)).chain(holes.into_iter().map(|(i, s)| (-share, i, s))).collect()]
}

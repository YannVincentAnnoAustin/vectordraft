//! Moving the points of outlines so that seams get the lengths they must have.
//!
//! Every corner has a rule for where it goes. The line between two corners goes along as a whole: it is
//! stretched along its chord, so that it stays as smooth as it was. What is then still missing to the
//! lengths is spread over the corners and the depths of the curves, as little as possible in all.

use kurbo::common::GAUSS_LEGENDRE_COEFFS_16;
use kurbo::{CubicBez, ParamCurveArclen, Point, Vec2};

use super::anatomy::{at, cross, sag};
use crate::measure::{bends, seams};
use crate::shape::{Line, Node};

const ACCURACY: f64 = 1e-11;
/// Lengths are reached to this (cm).
const REACHED: f64 = 1e-10;
/// A flatter line than this has no depth that could change (cm).
const FLAT: f64 = 0.05;

/// Where a point goes: a fixed part, and shares in the unknowns.
#[derive(Clone, Debug, Default)]
struct Goes {
    by: Vec2,
    with: Vec<(usize, Vec2)>,
}

impl Goes {
    fn add(&mut self, other: &Self, share: f64) {
        self.by += other.by * share;
        self.with.extend(other.with.iter().map(|(u, v)| (*u, *v * share)));
    }

    fn at(&self, z: &[f64]) -> Vec2 {
        self.with.iter().fold(self.by, |sum, (u, v)| sum + *v * z.get(*u).copied().unwrap_or(0.0))
    }
}

/// Rows that change less than this with all that may move can't be met.
const WEAK: f64 = 2e-3;

/// How the points of one outline may move.
pub(super) struct Rules {
    /// Where each point goes by the rule. Points between corners only count where [`Rules::own`] says so.
    pub by: Vec<Vec2>,
    /// How easily each corner leaves its place, across and down.
    pub ease: Vec<Vec2>,
    /// The seams, by the number of the point they start at, whose points between the corners follow the rule.
    pub own: Vec<usize>,
    /// How easily the depth of a seam changes, by the number of the point it starts at.
    pub depth: Vec<(usize, f64)>,
    /// Two corners that stay as far from each other.
    pub tied: Vec<(usize, usize)>,
}

/// An outline on its way.
pub(super) struct Moving {
    pub piece: usize,
    old: Line,
    /// For each point where it goes, and its handles.
    goes: Vec<[Goes; 3]>,
}

/// A stretch between two corners.
struct Stretch {
    from: usize,
    to: usize,
    a: Point,
    chord: Vec2,
    square: Vec2,
    sag: f64,
    depth: Option<usize>,
}

impl Stretch {
    fn share(&self, v: Vec2) -> f64 {
        let l = self.chord.hypot2();
        if l < 1e-9 { 0.0 } else { v.dot(self.chord) / l }
    }

    /// How a vector on the stretch changes.
    fn vector(&self, v: Vec2, ends: [&Goes; 2]) -> Goes {
        let s = self.share(v);
        let mut out = Goes::default();
        out.add(ends[0], -s);
        out.add(ends[1], s);
        if let Some(u) = self.depth {
            out.with.push((u, self.square * (v.dot(self.square) / self.sag)));
        }
        out
    }

    fn point(&self, p: Point, ends: [&Goes; 2]) -> Goes {
        let mut out = self.vector(p - self.a, ends);
        out.add(ends[0], 1.0);
        out
    }
}

/// The unknowns, each with how easily it changes.
#[derive(Default)]
pub(super) struct Unknowns(Vec<f64>);

impl Unknowns {
    fn add(&mut self, ease: f64) -> usize {
        self.0.push(ease);
        self.0.len() - 1
    }
}

impl Moving {
    /// `drawn` is the outline as it was first: it says for all sizes what is a corner and what is flat.
    pub fn new(piece: usize, line: &Line, drawn: &Line, rules: &Rules, unknowns: &mut Unknowns) -> Self {
        let n = line.nodes.len();
        let rule = |i: usize| rules.by.get(i % n.max(1)).copied().unwrap_or_default();
        let all = seams(drawn);
        let mut corners: Vec<Goes> = vec![Goes::default(); n];
        for s in &all {
            let ease = rules.ease.get(s.from).copied().unwrap_or_default();
            let with = vec![(unknowns.add(ease.x), Vec2::new(1.0, 0.0)), (unknowns.add(ease.y), Vec2::new(0.0, 1.0))];
            if let Some(c) = corners.get_mut(s.from) {
                *c = Goes { by: rule(s.from), with };
            }
        }
        for (a, b) in &rules.tied {
            if let Some(with) = corners.get(*a).map(|g| g.with.clone())
                && let Some(c) = corners.get_mut(*b)
            {
                c.with = with;
            }
        }
        let count = |s: &crate::measure::Seam| if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
        let stretches: Vec<Stretch> = all
            .iter()
            .map(|s| {
                let a = at(line, s.from);
                let chord = at(line, s.to) - a;
                let square = if chord.hypot() < 1e-6 { Vec2::ZERO } else { chord.normalize().turn_90() };
                let segs: Vec<usize> = (0..count(s)).map(|k| (s.from + k) % n).collect();
                let sag = sag(line, &segs);
                let ease = rules
                    .depth
                    .iter()
                    .find(|(f, _)| *f == s.from)
                    .map(|(_, e)| *e)
                    .filter(|_| self::sag(drawn, &segs) > FLAT && sag > 1e-6 && square != Vec2::ZERO);
                Stretch { from: s.from, to: s.to, a, chord, square, sag, depth: ease.map(|e| unknowns.add(e)) }
            })
            .collect();
        let mut goes: Vec<[Goes; 3]> = corners.iter().map(|c| [c.clone(), c.clone(), c.clone()]).collect();
        for (k, st) in stretches.iter().enumerate() {
            let ends = [&corners[st.from], &corners[st.to]];
            for i in (1..all.get(k).map_or(0, count)).map(|j| (st.from + j) % n) {
                let Some(node) = line.nodes.get(i) else { continue };
                let mut own = Vec2::ZERO;
                if rules.own.contains(&st.from) {
                    let s = st.share(node.p - st.a);
                    own = rule(i) - rule(st.from) * (1.0 - s) - rule(st.to) * s;
                }
                let one = |p: Point| {
                    let mut g = st.point(p, ends);
                    g.by += own;
                    g
                };
                goes[i] = [one(node.p), one(node.h_in), one(node.h_out)];
            }
            // The handles at its start: the seam before, and this one.
            let before = &stretches[(k + stretches.len() - 1) % stretches.len()];
            let Some(node) = line.nodes.get(st.from) else { continue };
            let sides = [(before, node.h_in), (st, node.h_out)];
            let turned = |s: &Stretch, h: Point| s.vector(h - node.p, [&corners[s.from], &corners[s.to]]);
            let on = !bends(drawn, st.from);
            for (side, (own, h)) in sides.iter().enumerate() {
                let mut g = corners[st.from].clone();
                if on {
                    // Both handles turn alike, so that the line stays smooth here.
                    sides.iter().for_each(|(s, _)| g.add(&turned(s, *h), 0.5));
                } else {
                    g.add(&turned(own, *h), 1.0);
                }
                goes[st.from][side + 1] = g;
            }
        }
        Self { piece, old: line.clone(), goes }
    }

    fn line(&self, z: &[f64]) -> Line {
        let one = |(n, [p, a, b]): (&Node, &[Goes; 3])| {
            let to = n.p + p.at(z);
            let handle = |h: Point, g: &Goes| if h == n.p { to } else { h + g.at(z) };
            Node { p: to, h_in: handle(n.h_in, a), h_out: handle(n.h_out, b), ..*n }
        };
        Line { nodes: self.old.nodes.iter().zip(&self.goes).map(one).collect(), closed: self.old.closed }
    }

    /// Add to `row` how the length of segment `seg` of `now` changes with the unknowns, `share` times.
    fn slope(&self, now: &Line, seg: usize, share: f64, row: &mut [f64]) {
        let Some(c) = now.segment(seg) else { return };
        for (goes, d) in self.ends(&c, seg).iter().zip(slopes(&c)) {
            for (u, v) in &goes.with {
                if let Some(r) = row.get_mut(*u) {
                    *r += share * d.dot(*v);
                }
            }
        }
    }

    /// Where the four points of segment `seg` go, which is `c` now.
    fn ends(&self, c: &CubicBez, seg: usize) -> [Goes; 4] {
        let of = |at: Point, own: Point, node: usize, handle: usize| {
            self.goes.get(node % self.goes.len().max(1)).map(|g| if at == own { g[0].clone() } else { g[handle].clone() }).unwrap_or_default()
        };
        [of(c.p0, c.p0, seg, 0), of(c.p1, c.p0, seg, 2), of(c.p2, c.p3, seg + 1, 1), of(c.p3, c.p3, seg + 1, 0)]
    }
}

/// How the length of a curve changes when its four points move.
fn slopes(c: &CubicBez) -> [Vec2; 4] {
    let mut out = [Vec2::ZERO; 4];
    if c.p1 == c.p0 && c.p2 == c.p3 {
        let way = c.p3 - c.p0;
        if way.hypot() > 0.0 {
            (out[0], out[3]) = (-way.normalize(), way.normalize());
        }
        return out;
    }
    for (w, x) in GAUSS_LEGENDRE_COEFFS_16 {
        let (w, t) = (0.5 * w, 0.5 * (x + 1.0));
        let u = 1.0 - t;
        let (a, b, d) = (3.0 * u * u, 6.0 * u * t, 3.0 * t * t);
        let speed = (c.p1 - c.p0) * a + (c.p2 - c.p1) * b + (c.p3 - c.p2) * d;
        if speed.hypot() < 1e-12 {
            continue;
        }
        let way = speed.normalize() * w;
        for (o, share) in out.iter_mut().zip([-a, a - b, b - d, d]) {
            *o += way * share;
        }
    }
    out
}

/// What must come true.
#[derive(Clone, Debug)]
pub(super) enum Row {
    /// These stretches of pieces, each so many times, grow by so much together (cm).
    Length(Vec<(f64, usize, Vec<usize>)>, f64),
    /// The lower points of a piece get so much farther below the upper one (cm).
    Reach { piece: usize, top: usize, low: Vec<usize>, by: f64 },
    /// The pieces together get wider by so much, each from its left side to its right one.
    Wide(Vec<Level>, f64),
}

/// Where a piece is measured across.
#[derive(Clone, Debug)]
pub(super) struct Level {
    pub piece: usize,
    /// The left and the right side.
    pub sides: [Vec<usize>; 2],
    /// The height before and after.
    pub from: f64,
    pub to: f64,
    /// A point that the height is taken from instead.
    pub at: Vec<usize>,
}

impl Level {
    fn height(&self, line: &Line, y: f64) -> f64 {
        if self.at.is_empty() { y } else { self.at.iter().map(|k| at(line, *k).y).sum::<f64>() / self.at.len() as f64 }
    }

    fn wide(&self, line: &Line, y: f64) -> f64 {
        let y = self.height(line, y);
        let x = |k: usize| cross(line, &self.sides[k], y).map_or(0.0, |c| c.x);
        x(1) - x(0)
    }

    fn slope(&self, m: &Moving, now: &Line, row: &mut [f64]) {
        let y = self.height(now, self.to);
        for (side, sign) in self.sides.iter().zip([-1.0, 1.0]) {
            let Some(c) = cross(now, side, y) else { continue };
            let Some(s) = now.segment(c.seg) else { continue };
            let (t, u) = (c.t, 1.0 - c.t);
            let straight = s.p1 == s.p0 && s.p2 == s.p3;
            let shares = if straight { [u, 0.0, 0.0, t] } else { [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t] };
            let way = if straight { s.p3 - s.p0 } else { (s.p1 - s.p0) * (u * u) + (s.p2 - s.p1) * (2.0 * u * t) + (s.p3 - s.p2) * (t * t) };
            let lean = if c.end || way.y.abs() < 1e-6 { 0.0 } else { way.x / way.y };
            let mut add = |g: &Goes, share: Vec2| g.with.iter().for_each(|(u, v)| row[*u] += share.dot(*v));
            for (goes, share) in m.ends(&s, c.seg).iter().zip(shares) {
                add(goes, Vec2::new(1.0, -lean) * (share * sign));
            }
            for k in &self.at {
                if let Some(g) = m.goes.get(*k) {
                    add(&g[0], Vec2::new(0.0, lean * sign / self.at.len() as f64));
                }
            }
        }
    }
}

fn exact(line: &Line, segs: &[usize]) -> f64 {
    segs.iter().filter_map(|s| line.segment(*s)).map(|c| if c.p1 == c.p0 && c.p2 == c.p3 { c.p0.distance(c.p3) } else { c.arclen(ACCURACY) }).sum()
}

/// How much more `terms` make on the lines `new` than on `old`.
pub(super) fn growth(terms: &[(f64, usize, Vec<usize>)], old: &[Line], new: &[Line]) -> f64 {
    let one = |(k, piece, segs): &(f64, usize, Vec<usize>)| Some(k * (exact(new.get(*piece)?, segs) - exact(old.get(*piece)?, segs)));
    terms.iter().filter_map(one).sum()
}

impl Row {
    fn missing(&self, old: &[Line], new: &[Line]) -> f64 {
        match self {
            Self::Length(terms, by) => by - growth(terms, old, new),
            Self::Reach { piece, top, low, by } => {
                let apart = |all: &[Line]| {
                    all.get(*piece).map_or(0.0, |l| low.iter().map(|k| at(l, *k).y).sum::<f64>() / low.len().max(1) as f64 - at(l, *top).y)
                };
                by - (apart(new) - apart(old))
            }
            Self::Wide(all, by) => {
                let one = |l: &Level| Some(l.wide(new.get(l.piece)?, l.to) - l.wide(old.get(l.piece)?, l.from));
                by - all.iter().filter_map(one).sum::<f64>()
            }
        }
    }

    fn slope(&self, moving: &[Moving], new: &[Line], count: usize) -> Vec<f64> {
        let mut row = vec![0.0; count];
        let find = |piece: usize| moving.iter().find(|m| m.piece == piece).zip(new.get(piece));
        match self {
            Self::Length(terms, _) => {
                for (k, piece, segs) in terms {
                    if let Some((m, now)) = find(*piece) {
                        segs.iter().for_each(|s| m.slope(now, *s, *k, &mut row));
                    }
                }
            }
            Self::Wide(all, _) => {
                for l in all {
                    if let Some((m, now)) = find(l.piece) {
                        l.slope(m, now, &mut row);
                    }
                }
            }
            Self::Reach { piece, top, low, .. } => {
                if let Some((m, _)) = find(*piece) {
                    let share = 1.0 / low.len().max(1) as f64;
                    for (i, k) in std::iter::once((*top, -1.0)).chain(low.iter().map(|k| (*k, share))) {
                        for (u, v) in m.goes.get(i).iter().flat_map(|g| &g[0].with) {
                            row[*u] += k * v.y;
                        }
                    }
                }
            }
        }
        row
    }
}

/// Move the outlines of `moving` in `new`, so that `rows` come true as far as they can. `old` is how all were.
pub(super) fn settle(moving: &[Moving], unknowns: &Unknowns, rows: &[Row], old: &[Line], new: &mut [Line]) {
    let ease = &unknowns.0;
    let mut z = vec![0.0; ease.len()];
    let put = |z: &[f64], new: &mut [Line]| {
        for m in moving {
            if let Some(l) = new.get_mut(m.piece) {
                *l = m.line(z);
            }
        }
    };
    put(&z, new);
    for _ in 0..25 {
        let mut missing: Vec<f64> = rows.iter().map(|r| r.missing(old, new)).collect();
        if missing.iter().all(|m| m.abs() < REACHED) {
            break;
        }
        let slopes: Vec<Vec<f64>> = rows.iter().map(|r| r.slope(moving, new, ease.len())).collect();
        let product = |a: &[f64], b: &[f64]| a.iter().zip(b).zip(ease).map(|((a, b), e)| a * b * e).sum::<f64>();
        let mut matrix: Vec<Vec<f64>> = slopes.iter().map(|a| slopes.iter().map(|b| product(a, b)).collect()).collect();
        // What only large shifts could mend is left as it is, and told.
        for i in (0..rows.len()).filter(|i| matrix[*i][*i] < WEAK).collect::<Vec<_>>() {
            matrix[i].iter_mut().for_each(|v| *v = 0.0);
            matrix.iter_mut().for_each(|r| r[i] = 0.0);
            (matrix[i][i], missing[i]) = (1.0, 0.0);
        }
        // Rows that say the same twice don't disturb each other with this.
        let most = matrix.iter().enumerate().map(|(i, r)| r[i]).fold(0.0, f64::max);
        matrix.iter_mut().enumerate().for_each(|(i, r)| r[i] += 1e-8 * most + 1e-12);
        let k = eliminated(matrix, missing);
        let mut moved = 0.0_f64;
        for (u, (z, e)) in z.iter_mut().zip(ease).enumerate() {
            let by = e * slopes.iter().zip(&k).map(|(row, k)| row[u] * k).sum::<f64>();
            *z += by;
            moved = moved.max(by.abs());
        }
        put(&z, new);
        if moved < 1e-12 || !moved.is_finite() {
            break;
        }
    }
}

/// The solution of a set of linear equations.
fn eliminated(mut m: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        let best = (i..n).max_by(|a, c| m[*a][i].abs().total_cmp(&m[*c][i].abs())).unwrap_or(i);
        m.swap(i, best);
        b.swap(i, best);
        if m[i][i].abs() < 1e-300 {
            continue;
        }
        let (row, value) = (m[i].clone(), b[i]);
        for k in i + 1..n {
            let by = m[k][i] / row[i];
            m[k].iter_mut().zip(&row).for_each(|(x, r)| *x -= by * r);
            b[k] -= by * value;
        }
    }
    let mut out = vec![0.0; n];
    for i in (0..n).rev() {
        let sum: f64 = (i + 1..n).map(|k| m[i][k] * out[k]).sum();
        out[i] = if m[i][i].abs() < 1e-300 { 0.0 } else { (b[i] - sum) / m[i][i] };
    }
    out
}

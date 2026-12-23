//! The outer boundary of a covered area: crossings, and walking around them.

use kurbo::common::solve_quadratic;
use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveArclen, ParamCurveDeriv, Point, Rect, Shape, Vec2};

use super::edge::Seg;

/// Points nearer than this are one crossing (cm).
const SAME: f64 = 1e-6;
/// How far beside a line it is looked whether the area is covered (cm).
const BESIDE: f64 = 2e-6;
/// A curve bent less than this is crossed like a straight line, and the crossing then worked out.
const NEARLY_FLAT: f64 = 1e-3;
/// The most steps the search for the crossings of two curves takes.
const STEPS: usize = 20_000;
/// Parts of curves smaller than this that still don't cross are taken to touch (cm).
const SMALLEST: f64 = 1e-4;
/// When a walk along the boundary finds no way on, it takes one that starts no farther away (cm).
const JUMP: f64 = 1e-3;
/// A gap in the covered area smaller than this is not worth a word (cm²).
const TINY_HOLE: f64 = 0.01;
/// The widest mouth of a slit (cm), and the most stretches around one.
const SLIT: f64 = 0.15;
const SLIT_PARTS: usize = 5;

/// A stretch of a boundary that only rises or only falls.
struct Rise {
    seg: Seg,
    bounds: Rect,
}

impl Rise {
    /// How a ray from `p` to the right crosses the stretch: 1 where it rises, -1 where it falls.
    fn crossed(&self, p: Point) -> i32 {
        let (a, b) = (self.seg.start(), self.seg.end());
        let way = if a.y <= p.y && p.y < b.y {
            1
        } else if b.y <= p.y && p.y < a.y {
            -1
        } else {
            return 0;
        };
        if p.x < self.bounds.x0 {
            return way;
        }
        if p.x > self.bounds.x1 {
            return 0;
        }
        let x = if self.seg.is_line() {
            a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
        } else {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..52 {
                let m = 0.5 * (low + high);
                if (self.seg.at(m).y > p.y) == (way > 0) { high = m } else { low = m }
            }
            self.seg.at(0.5 * (low + high)).x
        };
        if p.x < x { way } else { 0 }
    }
}

/// An area inside a closed run of stretches.
struct Area {
    bounds: Rect,
    rises: Vec<Rise>,
}

impl Area {
    /// Gaps between the stretches are closed straight.
    fn new(segs: &[Seg]) -> Self {
        let mut round: Vec<Seg> = vec![];
        for s in segs {
            round.extend(round.last().map(|l| Seg::line(l.end(), s.start())));
            round.push(*s);
        }
        round.extend(round.last().zip(round.first()).map(|(l, f)| Seg::line(l.end(), f.start())));
        let rises: Vec<Rise> = round.iter().flat_map(rises).collect();
        let bounds = rises.iter().map(|r| r.bounds).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        Self { bounds, rises }
    }

    fn size(&self) -> f64 {
        area(&self.rises.iter().map(|r| r.seg).collect::<Vec<_>>())
    }

    /// How often the boundary runs around `p`: positive from x to y.
    fn winding(&self, p: Point) -> i32 {
        let r = &self.bounds;
        let near = r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1;
        if near { self.rises.iter().map(|r| r.crossed(p)).sum() } else { 0 }
    }
}

/// What counts as covered besides the piece.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Any strip together with its two corners.
    Each,
    /// All strips and corners added up. Where a curve is tighter than its width its strip is turned
    /// inside out beyond the centre of the curve, and may take away there what another strip
    /// covers. But the boundary always runs along the lines it is looked for on.
    Sum,
}

/// The covered area: the piece, the strips beside its seams, and the corners between them.
pub(super) struct Cover {
    piece: Area,
    strips: Vec<Area>,
    corners: Vec<Area>,
}

impl Cover {
    pub fn new(piece: &[Seg]) -> Self {
        Self { piece: Area::new(piece), strips: vec![], corners: vec![] }
    }

    /// Add a strip and the corner between it and the next one. A corner runs from x to y around
    /// what it adds to the two strips, and the other way round what it takes away from them.
    pub fn add(&mut self, strip: &[Seg], corner: &[Seg]) {
        self.strips.push(Area::new(strip));
        self.corners.push(Area::new(corner));
    }

    fn covers(&self, p: Point, by: Rule) -> bool {
        if self.piece.winding(p) != 0 {
            return true;
        }
        let corners: Vec<i32> = self.corners.iter().map(|c| c.winding(p)).collect();
        if by == Rule::Sum {
            return self.strips.iter().map(|s| s.winding(p)).chain(corners).sum::<i32>() > 0;
        }
        let before = corners.iter().cycle().skip(corners.len().saturating_sub(1));
        self.strips.iter().zip(&corners).zip(before).any(|((s, after), before)| s.winding(p).max(0) + before + after > 0)
    }
}

/// A stretch divided where it turns from rising to falling.
fn rises(seg: &Seg) -> Vec<Rise> {
    let mut at = vec![0.0];
    if !seg.is_line() {
        let d = seg.c.deriv();
        let turns = solve_quadratic(d.p0.y, 2.0 * (d.p1.y - d.p0.y), d.p2.y - 2.0 * d.p1.y + d.p0.y);
        at.extend(turns.into_iter().filter(|t| *t > 0.0 && *t < 1.0));
        at.sort_by(f64::total_cmp);
    }
    at.push(1.0);
    let part = |w: &[f64]| if let &[a, b] = w { Some(seg.part(a, b)) } else { None };
    at.windows(2).filter_map(part).map(|seg| Rise { seg, bounds: seg.bounds() }).collect()
}

/// A piece of the boundary between two crossings, the covered area to its left.
struct Arc {
    seg: Seg,
    from: usize,
    to: usize,
    used: bool,
}

pub(super) struct Contour {
    pub segs: Vec<Seg>,
    /// The areas not covered inside of it: a place in each.
    pub holes: Vec<Point>,
}

/// The outer boundary of `cover`, which runs along parts of `lines`.
pub(super) fn outer(lines: &[Seg], cover: &Cover) -> Option<Contour> {
    let parts = divided(lines);
    let least = cover.piece.size() * (1.0 - 1e-6);
    [Rule::Each, Rule::Sum].into_iter().find_map(|by| outermost(&parts, cover, by, least))
}

/// The same by one rule, when it surrounds an area of `least` or more.
fn outermost(parts: &[Seg], cover: &Cover, by: Rule, least: f64) -> Option<Contour> {
    let mut vertices: Vec<Point> = vec![];
    let mut arcs: Vec<Arc> = vec![];
    for seg in parts.iter().copied() {
        let (from, to) = (vertex(&mut vertices, seg.start()), vertex(&mut vertices, seg.end()));
        if from == to && seg.c.arclen(1e-6) < 4.0 * SAME {
            continue;
        }
        let Some((left, right)) = sides(&seg, cover, by) else { continue };
        if left == right {
            continue;
        }
        let (seg, from, to) = if left { (seg, from, to) } else { (seg.reversed(), to, from) };
        let middle = seg.at(0.5);
        if !arcs.iter().any(|a| a.from == from && a.to == to && a.seg.at(0.5).distance(middle) < 10.0 * SAME) {
            arcs.push(Arc { seg, from, to, used: false });
        }
    }
    let mut best: Option<(f64, Vec<Seg>)> = None;
    let mut holes = vec![];
    while let Some(first) = arcs.iter().position(|a| !a.used) {
        let Some(round) = walk(&mut arcs, &vertices, first) else { continue };
        let area = area(&round);
        if area < -TINY_HOLE {
            holes.extend(round.first().map(|s| s.at(0.5)));
        }
        if area > best.as_ref().map_or(0.0, |b| b.0) {
            best = Some((area, round));
        }
    }
    best.filter(|(area, _)| *area >= least).map(|(_, segs)| Contour { segs, holes })
}

fn area(segs: &[Seg]) -> f64 {
    let mut path = BezPath::new();
    path.extend(segs.first().map(|s| kurbo::PathEl::MoveTo(s.start())));
    segs.iter().for_each(|s| path.curve_to(s.c.p1, s.c.p2, s.c.p3));
    path.close_path();
    path.area()
}

/// Bridge slits: deep notches with hardly any mouth, which nobody could cut. They are left where the
/// two sides of a very tight curve end before they meet.
pub(super) fn without_slits(mut segs: Vec<Seg>) -> Vec<Seg> {
    let mut i = 0;
    while i < segs.len() && segs.len() > SLIT_PARTS + 2 {
        // Look at each point in turn as the first one of the line.
        segs.rotate_left(1);
        i += 1;
        let Some(count) = (2..=SLIT_PARTS).rev().find(|n| is_slit(&segs, *n)) else { continue };
        let (Some(from), Some(to)) = (segs.first().map(Seg::start), segs.get(count - 1).map(Seg::end)) else { continue };
        segs.splice(..count, [Seg::line(from, to)]);
        i = 0;
    }
    segs
}

/// Do the first `count` stretches run into a slit and out again?
fn is_slit(segs: &[Seg], count: usize) -> bool {
    let (Some(notch), Some(rest)) = (segs.get(..count), segs.get(count..)) else { return false };
    let (Some(from), Some(to)) = (notch.first().map(Seg::start), notch.last().map(Seg::end)) else { return false };
    let mouth = from.distance(to);
    if !(SAME..SLIT).contains(&mouth) || notch.iter().map(|s| s.c.arclen(1e-3)).sum::<f64>() < 4.0 * mouth || area(notch) > 0.0 {
        return false;
    }
    let bridge = Seg::line(from, to);
    let inner = |p: Point| p.distance(from) > 10.0 * SAME && p.distance(to) > 10.0 * SAME;
    rest.iter().chain(notch).all(|s| !crossings(&bridge, s).iter().any(|(u, _)| inner(bridge.at(*u))))
}

fn vertex(all: &mut Vec<Point>, p: Point) -> usize {
    if let Some(i) = all.iter().position(|q| q.distance(p) < SAME) {
        return i;
    }
    all.push(p);
    all.len() - 1
}

/// Whether the area to the left and to the right of a stretch is covered.
fn sides(seg: &Seg, cover: &Cover, by: Rule) -> Option<(bool, bool)> {
    let u = 0.5;
    let dir = if seg.is_line() { seg.start_dir() } else { seg.c.deriv().eval(u).to_vec2() };
    if dir.hypot() < 1e-12 {
        return None;
    }
    let left = BESIDE * Vec2::new(-dir.y, dir.x) / dir.hypot();
    let p = seg.at(u);
    Some((cover.covers(p + left, by), cover.covers(p - left, by)))
}

/// Follow the boundary from arc `first` until it is closed, always keeping outermost.
fn walk(arcs: &mut [Arc], vertices: &[Point], first: usize) -> Option<Vec<Seg>> {
    let mut out = vec![];
    let mut now = first;
    let start = arcs.get(first)?.from;
    loop {
        let arc = arcs.get_mut(now)?;
        arc.used = true;
        out.push(arc.seg);
        let (at, dir) = (arc.to, leaving(&arc.seg.reversed()));
        if at == start {
            return Some(out);
        }
        // Rightmost first: the smallest turn from the way back, against the sense of the walk.
        let turn = |a: &Arc| {
            let v = leaving(&a.seg);
            dir.cross(v).atan2(dir.dot(v)).rem_euclid(std::f64::consts::TAU)
        };
        let on = |i: &usize| arcs.get(*i).is_some_and(|a| !a.used && a.from == at);
        let best = (0..arcs.len()).filter(on).min_by(|a, b| {
            let of = |i: usize| arcs.get(i).map_or(f64::MAX, turn);
            of(*a).total_cmp(&of(*b))
        });
        now = match best {
            Some(i) => i,
            None => {
                let here = *vertices.get(at)?;
                let far = |v: usize| vertices.get(v).map_or(f64::MAX, |p| p.distance(here));
                if far(start) < JUMP {
                    return Some(out);
                }
                let free = arcs.iter().enumerate().filter(|(_, a)| !a.used && far(a.from) < JUMP);
                free.min_by(|a, b| far(a.1.from).total_cmp(&far(b.1.from))).map(|(i, _)| i)?
            }
        };
    }
}

/// The direction a stretch leaves in, a little way along so that touching curves can be told apart.
fn leaving(seg: &Seg) -> Vec2 {
    let len = seg.start().distance(seg.end()).max(1e-9);
    seg.at((1e-3 / len).clamp(1e-6, 0.05)) - seg.start()
}

/// The stretches divided wherever two of them meet.
fn divided(lines: &[Seg]) -> Vec<Seg> {
    let boxes: Vec<Rect> = lines.iter().map(|s| s.bounds().inflate(SAME, SAME)).collect();
    let mut at: Vec<Vec<f64>> = vec![vec![]; lines.len()];
    for (i, (a, ra)) in lines.iter().zip(&boxes).enumerate() {
        for (j, (b, rb)) in lines.iter().zip(&boxes).enumerate().skip(i + 1) {
            if !ra.overlaps(*rb) {
                continue;
            }
            for (u, v) in crossings(a, b) {
                at.get_mut(i).into_iter().for_each(|l| l.push(u));
                at.get_mut(j).into_iter().for_each(|l| l.push(v));
            }
        }
    }
    let mut out = vec![];
    for (seg, mut us) in lines.iter().zip(at) {
        us.sort_by(f64::total_cmp);
        let mut from = 0.0;
        for u in us.into_iter().chain([1.0]) {
            let p = seg.at(u);
            let at_end = u < 1.0 && p.distance(seg.end()) < SAME && u > 0.5;
            if (u - from) < 1e-12 || at_end || (u < 1.0 && p.distance(seg.at(from)) < SAME && (u - from) < 0.5) {
                continue;
            }
            out.push(seg.part(from, u));
            from = u;
        }
    }
    out
}

/// Where two stretches meet: `u` on each.
pub(super) fn crossings(a: &Seg, b: &Seg) -> Vec<(f64, f64)> {
    match (a.is_line(), b.is_line()) {
        (true, true) => line_line(a, b),
        (true, false) => line_curve(a, b),
        (false, true) => line_curve(b, a).into_iter().map(|(u, v)| (v, u)).collect(),
        (false, false) => curve_curve(&a.c, &b.c),
    }
}

/// `u` of a place at `along` on a straight stretch of length `len`, when it is on it.
fn on(along: f64, len: f64) -> Option<f64> {
    (along > -SAME && along < len + SAME).then(|| (along / len).clamp(0.0, 1.0))
}

fn line_line(a: &Seg, b: &Seg) -> Vec<(f64, f64)> {
    let (v, w) = (a.end() - a.start(), b.end() - b.start());
    let (la, lb) = (v.hypot(), w.hypot());
    if la < 1e-12 || lb < 1e-12 {
        return vec![];
    }
    let (v, w) = (v / la, w / lb);
    let sine = v.cross(w);
    let between = b.start() - a.start();
    if sine.abs() > 1e-9 {
        let hit = on(between.cross(w) / sine, la).zip(on(between.cross(v) / sine, lb));
        return hit.into_iter().collect();
    }
    if between.cross(v).abs() > SAME {
        return vec![];
    }
    // On the same line: they meet where one begins or ends on the other.
    let of_a = |p: Point| on((p - a.start()).dot(v), la);
    let of_b = |p: Point| on((p - b.start()).dot(w), lb);
    let ends = [(Some(0.0), of_b(a.start())), (Some(1.0), of_b(a.end())), (of_a(b.start()), Some(0.0)), (of_a(b.end()), Some(1.0))];
    ends.into_iter().filter_map(|(u, v)| u.zip(v)).collect()
}

fn line_curve(line: &Seg, curve: &Seg) -> Vec<(f64, f64)> {
    let v = line.end() - line.start();
    let len = v.hypot();
    if len < 1e-12 {
        return vec![];
    }
    let hits = curve.on_line(line.start(), v / len);
    hits.into_iter().filter_map(|(u, along)| on(along, len).map(|l| (l, u))).collect()
}

#[derive(Clone, Copy)]
struct Part {
    c: CubicBez,
    from: f64,
    to: f64,
}

impl Part {
    fn halves(&self) -> [Part; 2] {
        let (a, b) = self.c.subdivide();
        let m = 0.5 * (self.from + self.to);
        [Part { c: a, from: self.from, to: m }, Part { c: b, from: m, to: self.to }]
    }

    fn bounds(&self) -> Rect {
        Seg::new(self.c).bounds().inflate(SAME, SAME)
    }

    fn size(&self) -> f64 {
        self.c.p0.distance(self.c.p3)
    }

    /// How far it bends off its chord, and how unevenly it runs along it.
    fn bent(&self) -> f64 {
        let c = &self.c;
        (c.p1 - c.p0.lerp(c.p3, 1.0 / 3.0)).hypot().max((c.p2 - c.p0.lerp(c.p3, 2.0 / 3.0)).hypot())
    }
}

/// The crossings of two curves: halve both until they are nearly straight, then close in.
fn curve_curve(a: &CubicBez, b: &CubicBez) -> Vec<(f64, f64)> {
    let mut found: Vec<(f64, f64)> = vec![];
    let mut open = vec![(Part { c: *a, from: 0.0, to: 1.0 }, Part { c: *b, from: 0.0, to: 1.0 })];
    let mut steps = 0;
    while let Some((p, q)) = open.pop() {
        steps += 1;
        if steps > STEPS {
            break;
        }
        if !p.bounds().overlaps(q.bounds()) {
            continue;
        }
        let (bp, bq) = (p.bent(), q.bent());
        if bp < NEARLY_FLAT && bq < NEARLY_FLAT {
            if let Some((u, v)) = close_in(a, b, (p.from, p.to), (q.from, q.to)) {
                if !found.iter().any(|(x, y)| (x - u).abs() < 1e-7 && (y - v).abs() < 1e-7) {
                    found.push((u, v));
                }
                continue;
            }
            // Curves that run almost along each other: look closer before giving up.
            if p.size().max(q.size()) < SMALLEST {
                continue;
            }
        }
        if p.size() + 10.0 * bp >= q.size() + 10.0 * bq {
            open.extend(p.halves().map(|h| (h, q)));
        } else {
            open.extend(q.halves().map(|h| (p, h)));
        }
    }
    found
}

/// Newton's method from the middle of two nearly straight parts.
fn close_in(a: &CubicBez, b: &CubicBez, ra: (f64, f64), rb: (f64, f64)) -> Option<(f64, f64)> {
    let (da, db) = (a.deriv(), b.deriv());
    let (mut u, mut v) = (0.5 * (ra.0 + ra.1), 0.5 * (rb.0 + rb.1));
    for _ in 0..12 {
        let gap = b.eval(v) - a.eval(u);
        let (x, y) = (da.eval(u).to_vec2(), db.eval(v).to_vec2());
        let det = x.cross(y);
        if det.abs() < 1e-12 {
            return None;
        }
        let (du, dv) = (gap.cross(y) / det, gap.cross(x) / det);
        u += du;
        v += dv;
        if du.abs() + dv.abs() < 1e-14 {
            break;
        }
    }
    // A crossing just outside these parts is found from the parts next to them.
    let (ma, mb) = (0.5 * (ra.1 - ra.0) + 1e-7, 0.5 * (rb.1 - rb.0) + 1e-7);
    let inside = (ra.0 - ma..=ra.1 + ma).contains(&u) && (rb.0 - mb..=rb.1 + mb).contains(&v);
    let on = (-1e-7..=1.0 + 1e-7).contains(&u) && (-1e-7..=1.0 + 1e-7).contains(&v);
    let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    (inside && on && a.eval(u).distance(b.eval(v)) < SAME).then_some((u, v))
}

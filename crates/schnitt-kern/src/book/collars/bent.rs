//! A front whose centre bends, as those for men do at the chest and at the waist. Collars, lapels and the band along
//! the front edge are drawn on a straight centre; here it is laid straight for them, and what they made of the front
//! edge is bent back.

use kurbo::{Affine, Point, Vec2};

use super::super::clicks::{seam_of, within};
use super::Work;
use super::more::common::{Res, from_shoulder};
use crate::book::{Drawn, Input, Look, Outcome};
use crate::collar::CollarError;
use crate::lapel::LapelError;
use crate::measure::{Seam, seams};
use crate::shape::{Line, Node, STRAIGHT, bend};

/// What lies no farther than this from the centre goes along with the edge, and what is this much farther stays (cm).
const NEAR: f64 = 1.5;
const FADE: f64 = 4.5;
/// A hem may rise or fall by this much from the centre to the edge (cm).
const HEM: f64 = 4.0;

/// Is it only the bend that `error` tells of?
pub fn is_told(error: &str) -> bool {
    error == CollarError::NotStraight.to_string() || error == LapelError::NotStraight.to_string()
}

struct Bent {
    piece: usize,
    /// From the page to the front with its centre at x = 0, running down from the neck.
    to: Affine,
    /// How far the centre is off that at each height, from the place on where the edge begins.
    off: Vec<(f64, f64)>,
    /// For each segment of the outline with the straight centre the one of the piece.
    old: Vec<usize>,
    /// The way of the piece's grain: down along the centre at the hem.
    grain: Vec2,
    /// What lies no farther than this from the centre goes along with it (cm).
    near: f64,
}

/// The centre that is laid straight.
struct Centre {
    seam: Seam,
    /// The outline runs from the neck down along it.
    down: bool,
    /// A place on the piece beside its upper end.
    aside: Point,
    /// The bends begin this far down.
    level: f64,
    near: f64,
}

/// Where the front edge of this collar begins below the neck; above that the lapel or the neck takes its place.
fn begins(w: &Work<'_>) -> f64 {
    let key = if matches!(w.kind.key, "standingLapel" | "notchedEdge") { "level" } else { "begin" };
    let begin = w.get(key);
    if begin > 0.0 { begin + w.get("lowerFront") } else { 0.0 }
}

impl Bent {
    /// The input with the centre laid straight that lies before the neck that was clicked first.
    fn beside_neck(w: &Work<'_>) -> Option<(Self, Input)> {
        let (_, given, neck) = w.seam(0)?;
        let down = from_shoulder(given, &neck);
        let seam = seams(&given.piece.outline).into_iter().find(|s| if down { s.from == neck.to } else { s.to == neck.from })?;
        let aside = if down { neck.start } else { neck.end };
        Self::of(w, &Centre { seam, down, aside, level: begins(w), near: NEAR })
    }

    /// The input with the centre laid straight that was clicked first; `near` goes along with it.
    fn clicked(w: &Work<'_>, near: f64) -> Option<(Self, Input)> {
        let (_, given, seam) = w.seam(0)?;
        let down = (seam.start.y <= seam.end.y) != w.on("other");
        let all = seams(&given.piece.outline);
        let beside = all.iter().find(|s| if down { s.to == seam.from } else { s.from == seam.to })?;
        let aside = if down { beside.start } else { beside.end };
        Self::of(w, &Centre { seam, down, aside, level: 0.0, near: near.max(NEAR) })
    }

    /// The input with this centre laid straight.
    fn of(w: &Work<'_>, own: &Centre) -> Option<(Self, Input)> {
        let (taken, given) = w.taken(0)?;
        let Centre { seam: centre, down, aside, level, near } = own;
        let (level, down) = (*level, *down);
        let old = &given.piece.outline;
        let n = old.nodes.len();
        let all = seams(old);
        // Its points from the neck down.
        let count = if centre.to > centre.from { centre.to - centre.from } else { centre.to + n - centre.from };
        let segments = |k: usize| old.segment((centre.from + k) % n);
        if count < 2 || !(0..count).all(|k| segments(k).is_some_and(|c| bend(&c) <= STRAIGHT)) {
            return None;
        }
        let mut on: Vec<usize> = (0..=count).map(|k| (centre.from + k) % n).collect();
        if !down {
            on.reverse();
        }
        let points: Vec<Point> = on.iter().filter_map(|i| old.nodes.get(*i)).map(|n| n.p).collect();
        let (top, low) = (*points.first()?, *points.last()?);
        let at_level = points.windows(2).find_map(|p| if let [a, b] = p { crossing(top, level, *a, *b) } else { None });
        let through = if level > 0.0 { at_level.unwrap_or(low) } else { *points.get(1)? };
        let down = (through - top).normalize();
        let across = Vec2::new(down.y, -down.x);
        let across = if across.dot(*aside - top) < 0.0 { -across } else { across };
        let to = Affine::new([across.x, across.y, down.x, down.y, top.x, top.y]).inverse();
        let mut off = vec![(level, 0.0)];
        off.extend(points.iter().map(|p| to * *p).filter(|p| p.y > level + 1e-6).map(|p| (p.y, p.x)));

        let above = points.iter().rev().nth(1)?;
        let grain = given.up.map_or(low - *above, |up| -up).normalize();
        let foot = to.inverse() * Point::new(0.0, (to * low).y);
        let inner = on.get(1..count)?;
        let last = *on.last()?;
        let mut nodes = vec![];
        for (i, node) in old.nodes.iter().enumerate().filter(|(i, _)| !inner.contains(i)) {
            let by = if i == last { foot - low } else { Vec2::ZERO };
            nodes.push(Node { p: node.p + by, h_in: node.h_in + by, h_out: node.h_out + by, ..*node });
        }
        let kept: Vec<usize> = (0..n).filter(|i| !inner.contains(i)).collect();
        let outline = Line { nodes, closed: true };
        // Every seam must still be found by its number.
        if seams(&outline).len() != all.len() {
            return None;
        }
        let mut input = w.input.clone();
        input.pieces.get_mut(taken.piece)?.piece.outline = outline;
        let straight = input.pieces.get(taken.piece)?;
        let same = |a: Point, b: Point| a.distance(b) < 1e-6 || a.distance(low) < 1e-6 && b.distance(foot) < 1e-6;
        let ends = |t: &crate::book::Taken| Some((seam_of(t, given)?, seam_of(t, straight)?));
        let found = |t: &crate::book::Taken| t.piece != taken.piece || ends(t).is_some_and(|(a, b)| same(a.start, b.start) && same(a.end, b.end));
        w.input.taken.iter().flatten().all(found).then_some((Self { piece: taken.piece, to, off, old: kept, grain, near: *near }, input))
    }

    /// How far the centre is off at the height `y`.
    fn at(&self, y: f64) -> f64 {
        let between = |p: &[(f64, f64)]| match p {
            [(a, x), (b, z)] if (*a..=*b).contains(&y) && b > a => Some(x + (z - x) * (y - a) / (b - a)),
            _ => None,
        };
        let last = self.off.last().filter(|l| y > l.0).map(|l| l.1);
        last.or_else(|| self.off.windows(2).find_map(between)).unwrap_or(0.0)
    }

    /// Where `p` goes.
    fn by(&self, p: Point) -> Vec2 {
        let q = self.to * p;
        let share = ((self.near + FADE - q.x) / FADE).clamp(0.0, 1.0);
        let on = self.to.inverse();
        on * Point::new(share * self.at(q.y), 0.0) - on * Point::ZERO
    }

    fn point(&self, p: Point) -> Point {
        p + self.by(p)
    }

    /// Does this straight stretch run along the edge or the centre, below the place where they begin to bend off?
    fn along(&self, a: Point, b: Point) -> bool {
        let (a, b) = (self.to * a, self.to * b);
        let level = self.off.first().map_or(0.0, |o| o.0);
        a.x < self.near && b.x < self.near && a.y.max(b.y) > level + 0.5 && (a.x - b.x).abs() < 0.05 * (a.y - b.y).abs()
    }

    /// `line` bent back, and for each of its segments what `from` has for it.
    fn line<T: Clone>(&self, line: &Line, from: &[T]) -> (Line, Vec<T>) {
        let mut whole = line.clone();
        let mut from = from.to_vec();
        let mut i = 0;
        while i < whole.segments() {
            if let Some(c) = whole.segment(i).filter(|c| bend(c) <= STRAIGHT && self.along(c.p0, c.p3)) {
                let (a, b) = (self.to * c.p0, self.to * c.p3);
                let share = |y: f64| (y - a.y) / (b.y - a.y);
                let next = self.off.iter().map(|o| share(o.0)).filter(|t| (0.001..0.999).contains(t)).min_by(f64::total_cmp);
                if let Some(t) = next {
                    let p = c.p0.lerp(c.p3, t);
                    whole.nodes.insert(i + 1, Node::corner(p));
                    whole.nodes.iter_mut().skip(i).take(1).for_each(|n| n.h_out = n.p);
                    let after = (i + 2) % whole.nodes.len();
                    whole.nodes.iter_mut().skip(after).take(1).for_each(|n| n.h_in = n.p);
                    if let Some(own) = from.get(i).cloned() {
                        from.insert(i + 1, own);
                    }
                }
            }
            i += 1;
        }
        for n in &mut whole.nodes {
            let by = self.by(n.p);
            (n.p, n.h_in, n.h_out) = (n.p + by, n.h_in + by, n.h_out + by);
        }
        (whole, from)
    }

    /// Does this outline have the front edge down to the hem?
    fn has_edge(&self, line: &Line) -> bool {
        let hem = self.off.last().map_or(0.0, |o| o.0);
        let down = |c: kurbo::CubicBez| ((self.to * c.p0).y.max((self.to * c.p3).y) - hem).abs() < HEM;
        line.iter_segments().any(|c| bend(&c) <= STRAIGHT && self.along(c.p0, c.p3) && down(c))
    }

    fn drawn(&self, lines: &mut [Drawn], own: &[Line]) {
        // What the piece had stays as it was.
        let is_own = |l: &Line| own.iter().any(|o| l.nodes.iter().all(|n| o.nearest(n.p).is_some_and(|q| q.distance < 0.001)));
        for d in lines.iter_mut().filter(|d| !is_own(&d.line)) {
            d.line = self.line::<()>(&d.line, &[]).0;
        }
    }

    fn back(&self, mut out: Outcome, own: &[Line]) -> Res<Outcome> {
        let mapped = |i: &Option<usize>| i.and_then(|i| self.old.get(i).copied());
        let folds = |lines: &[Drawn]| {
            let along = |d: &Drawn| d.look == Look::Fold && d.line.iter_segments().any(|c| bend(&c) <= STRAIGHT && self.along(c.p0, c.p3));
            lines.iter().any(along)
        };
        for c in out.changes.iter_mut().filter(|c| c.piece == self.piece) {
            if folds(&c.lines) {
                return Err("The centre front of this piece bends, and cloth cannot be folded there: choose a facing of its own".into());
            }
            if let Some(line) = &c.outline {
                let from: Vec<_> = c.segments.iter().map(mapped).collect();
                let (line, from) = self.line(line, &from);
                (c.outline, c.segments) = (Some(line), from);
            }
            self.drawn(&mut c.lines, own);
            c.notches.iter_mut().for_each(|p| *p = self.point(*p));
        }
        for p in &mut out.parts {
            let bends = self.has_edge(&p.outline);
            let from: Vec<_> = match &p.from {
                Some((piece, from)) if *piece == self.piece => from.iter().map(mapped).collect(),
                Some((_, from)) => from.clone(),
                None => vec![],
            };
            if bends {
                let (line, from) = self.line(&p.outline, &from);
                p.outline = line;
                self.drawn(&mut p.lines, own);
                p.notches.iter_mut().for_each(|p| *p = self.point(*p));
                p.grain = Some((within(&p.outline), self.grain));
                p.from = p.from.take().map(|(piece, _)| (piece, from));
            } else {
                p.from = p.from.take().map(|(piece, _)| (piece, from));
            }
        }
        out.shown.iter_mut().for_each(|l| *l = self.line::<()>(l, &[]).0);
        Ok(out)
    }
}

/// Where the straight line from `a` to `b` is `far` from `top`.
fn crossing(top: Point, far: f64, a: Point, b: Point) -> Option<Point> {
    let (v, w) = (b - a, a - top);
    let (p, q) = (w.dot(v) / v.hypot2(), (w.hypot2() - far * far) / v.hypot2());
    let t = -p + (p * p - q).max(0.0).sqrt();
    (a.distance(top) <= far && b.distance(top) >= far && t.is_finite()).then(|| a.lerp(b, t.clamp(0.0, 1.0)))
}

/// What `made` makes of the front with a straight centre, bent back. None when its centre is no line that only bends.
pub fn run(w: &Work<'_>, made: impl Fn(&Work<'_>) -> Res<Outcome>) -> Option<Res<Outcome>> {
    bent_back(w, Bent::beside_neck(w)?, made)
}

/// As [`run`], for what is made along the centre itself, which was clicked first, up to `near` from it.
pub fn along(w: &Work<'_>, near: f64, made: impl Fn(&Work<'_>) -> Res<Outcome>) -> Option<Res<Outcome>> {
    bent_back(w, Bent::clicked(w, near)?, made)
}

fn bent_back(w: &Work<'_>, (bent, input): (Bent, Input), made: impl Fn(&Work<'_>) -> Res<Outcome>) -> Option<Res<Outcome>> {
    let own = w.input.pieces.get(bent.piece).map(|g| g.piece.inner.clone()).unwrap_or_default();
    Some(made(&Work { kind: w.kind, values: w.values, input: &input }).and_then(|out| bent.back(out, &own)))
}

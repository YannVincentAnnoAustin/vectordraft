//! A set-in sleeve in one piece while it is changed: its edge in four parts, and how everything on it moved.

use kurbo::{Affine, Point, Vec2};

use super::found::{SleeveAt, whole_cap};
use super::laid::sewn;
use super::walk::{CURVE, Edge, SIDE, Shifted, along, bulge, from_end, origins};
use crate::book::{Change, Given, Inner, NO_ROOM, Outcome, Unit};
use crate::cut::{Amount, divide_at};
use crate::lay_on::run::{at, between, chain, close, cut, end, long, start, straight};
use crate::lay_on::{Edges, WholeSleeve};
use crate::measure::directions;
use crate::points::ON_LINE;
use crate::shape::{Line, Node, Piece, backwards, crosses_itself, inside};
use crate::split::meetings;
use crate::spread::{Opening, spread};

/// The parts of a sleeve's edge, each going on where the one before ends.
#[derive(Clone, Debug)]
pub struct Runs {
    /// From the front underarm over the top to the back one.
    pub cap: Line,
    /// Down the back seam, along the hem to the front, and up the front seam.
    pub back: Line,
    pub hem: Line,
    pub front: Line,
}

impl Runs {
    pub fn outline(&self) -> Line {
        close(&[&self.cap, &self.back, &self.hem, &self.front])
    }

    fn all(&self) -> [&Line; 4] {
        [&self.cap, &self.back, &self.hem, &self.front]
    }
}

#[derive(Clone)]
pub struct Arm {
    number: usize,
    was: Line,
    old: Runs,
    pub now: Runs,
    pub inner: Vec<Inner>,
    pub top: Point,
    pub notches: [Point; 2],
    /// The place at the hem below the top.
    pub middle: Point,
    /// Up along the sleeve, where the line between the underarms does not tell it.
    up: Option<Vec2>,
    /// The parts of the edge as they were, and how each moved.
    moved: Vec<(Line, Affine)>,
    /// The piece as [`Arm::whole`] shows it.
    drawn: Piece,
}

/// The edge between its four corners, front underarm first.
fn runs(outline: &Line, corners: [Point; 4]) -> Option<Runs> {
    let of = |line: &Line| {
        let n = line.nodes.len();
        let near = |p: Point| (0..n).min_by(|a, b| line.nodes[*a].p.distance(p).total_cmp(&line.nodes[*b].p.distance(p)));
        let [a, b, c, d] = corners.map(near);
        let (a, b, c, d) = (a?, b?, c?, d?);
        let step = |i: usize| (i + n - a) % n;
        (0 < step(b) && step(b) < step(c) && step(c) < step(d)).then(|| Runs {
            cap: between(line, a, b),
            back: between(line, b, c),
            hem: between(line, c, d),
            front: between(line, d, a),
        })
    };
    of(outline).or_else(|| of(&backwards(outline)))
}

/// The tip of a dart within an open line.
pub fn dart_in(run: &Line) -> Option<usize> {
    (1..run.nodes.len().saturating_sub(1)).find(|i| matches!(directions(run, *i), (Some(a), Some(b)) if a.dot(b) < -0.35))
}

impl Arm {
    pub fn of(s: &SleeveAt) -> Result<Self, String> {
        let w = s.whole().ok_or("This works on a sleeve in one piece, not on one that is divided along the upper arm")?;
        let runs = runs(&w.piece.outline, [w.underarms[0], w.underarms[1], w.hems[1], w.hems[0]]).ok_or(NO_ROOM)?;
        let inner = w.piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.clone(), from, divided: false }).collect();
        let cap = whole_cap(s);
        let middle = s.middle.or_else(|| at(&runs.hem, crate::lay_on::hem_middle(&runs.hem))).unwrap_or(w.top);
        let now = Runs { cap, ..runs };
        Ok(Self {
            number: s.pieces[0],
            was: w.piece.outline.clone(),
            old: now.clone(),
            now,
            inner,
            top: w.top,
            notches: w.notches,
            middle,
            up: None,
            moved: vec![],
            drawn: Piece::default(),
        }
        .shown())
    }

    /// The part under the arm of a sleeve with two seams, from a click on the curve that is sewn into the armhole.
    pub fn under(number: usize, given: &Given, seam: usize) -> Result<Self, String> {
        Self::panel(number, given, seam, false).ok_or_else(|| "Click the hollow curve of the under sleeve, which is sewn into the armhole".into())
    }

    /// The side panel of a jacket is read like an under sleeve: its armhole is the hollow curve.
    pub fn panel(number: usize, given: &Given, seam: usize, swapped: bool) -> Option<Self> {
        Self::part(number, given, seam, true, swapped)
    }

    /// The upper part of such a sleeve, from its cap.
    pub fn over(number: usize, given: &Given, seam: usize, swapped: bool) -> Result<Self, String> {
        Self::part(number, given, seam, false, swapped).ok_or_else(|| "Click the cap of the upper sleeve".into())
    }

    /// One of the two parts, from its curve. Its back seam is the longer one.
    fn part(number: usize, given: &Given, seam: usize, hollow: bool, swapped: bool) -> Option<Self> {
        // The corner between the cap and the front seam can be a flat one.
        [CURVE, 18.0].into_iter().find_map(|most| Self::part_at(number, given, (seam, most), hollow, swapped))
    }

    fn part_at(number: usize, given: &Given, (seam, most): (usize, f64), hollow: bool, swapped: bool) -> Option<Self> {
        let outline = &given.piece.outline;
        let e = Edge::of(outline);
        let curve = (seam < e.at.all.len()).then(|| e.whole(seam, most))?;
        let round = bulge(&e.run(curve), outline);
        let fits = if hollow { round < -0.3 } else { round > 1.0 };
        if e.at.all.len() < 4 || curve.seams().count() + 3 > e.at.all.len() || !fits || !e.darts(curve).is_empty() {
            return None;
        }
        let sides = [false, true].map(|after| e.towards(curve.beside(after), SIDE, &[after]));
        if sides[0] == sides[1] || sides.iter().any(|s| s.has(curve.first)) {
            return None;
        }
        let cap = e.run(curve);
        let ends = [from_end(e.run(sides[0]), start(&cap)), from_end(e.run(sides[1]), end(&cap))];
        // They run beside each other, down to the hem.
        let ways = ends.each_ref().map(|l| (end(l) - start(l)).normalize());
        if ways[0].dot(ways[1]) < 0.7 {
            return None;
        }
        let up = -(ways[0] + ways[1]).normalize();
        let (f, b) = if (e.long(sides[0]) > e.long(sides[1])) == swapped { (0, 1) } else { (1, 0) };
        let corners = [start(&ends[f]), start(&ends[b]), end(&ends[b]), end(&ends[f])];
        let now = runs(outline, corners)?;
        let whole = long(&now.cap);
        let middle = at(&now.hem, 0.5 * long(&now.hem))?;
        let height = |cm: &f64| at(&now.cap, *cm).map_or(f64::NEG_INFINITY, |p| (p - middle).dot(up));
        let known: Vec<f64> = given.notches.iter().filter_map(|p| along(&now.cap, *p)).collect();
        let near = |lo: f64, hi: f64, wish: f64| {
            let on = known.iter().copied().filter(|cm| (lo * whole..=hi * whole).contains(cm));
            on.min_by(|p, q| (p - wish).abs().total_cmp(&(q - wish).abs())).unwrap_or(wish)
        };
        let (top, marks) = if hollow {
            (corners[0].midpoint(corners[1]) + up, [near(0.0, 0.4, 0.3 * whole), near(0.6, 1.0, whole)])
        } else {
            let highest = (0..=200).map(|k| whole * f64::from(k) / 200.0).max_by(|p, q| height(p).total_cmp(&height(q)))?;
            let on = known.iter().copied().filter(|cm| (cm - highest).abs() < 3.0);
            let top = on.min_by(|p, q| (p - highest).abs().total_cmp(&(q - highest).abs())).unwrap_or(highest);
            (at(&now.cap, top)?, [near(0.03, 0.4, 0.12 * whole), near(0.7, 1.0, whole)])
        };
        // The middle of the hem lies straight below the top.
        let below = crate::lay_on::run::hit(&now.hem, top, -up).and_then(|cm| at(&now.hem, cm)).filter(|_| !hollow);
        let notches = [at(&now.cap, marks[0])?, at(&now.cap, marks[1])?];
        let inner = given.piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.clone(), from, divided: false }).collect();
        let (was, old, middle) = (outline.clone(), now.clone(), below.unwrap_or(middle));
        Some(Self { number, was, old, now, inner, top, notches, middle, up: Some(up), moved: vec![], drawn: Piece::default() }.shown())
    }

    pub fn piece(&self) -> Piece {
        Piece { outline: self.now.outline(), inner: self.inner.iter().map(|i| i.line.clone()).collect() }
    }

    pub fn whole(&self) -> WholeSleeve<'_> {
        WholeSleeve {
            piece: &self.drawn,
            top: self.top,
            notches: self.notches,
            underarms: [start(&self.now.cap), end(&self.now.cap)],
            hems: [start(&self.now.front), end(&self.now.back)],
            middle: Some(self.middle),
        }
    }

    pub fn cap_length(&self) -> f64 {
        long(&self.now.cap)
    }

    /// Square to [`Self::up`], from the front to the back.
    pub fn to_back(&self) -> Vec2 {
        let up = self.up();
        let v = Vec2::new(-up.y, up.x);
        if v.dot(end(&self.now.cap) - start(&self.now.cap)) < 0.0 { -v } else { v }
    }

    /// The sleeve, when it is not only a part of one with two seams.
    pub fn in_one(self) -> Result<Self, String> {
        if self.is_part() { Err("Use a sleeve in one piece for this".into()) } else { Ok(self) }
    }

    /// Is it only the upper or the under part of a sleeve?
    pub fn is_part(&self) -> bool {
        self.up.is_some()
    }

    /// Away from the hem, square to the line between the underarms.
    pub fn up(&self) -> Vec2 {
        if let Some(up) = self.up {
            return up;
        }
        let v = (end(&self.now.cap) - start(&self.now.cap)).normalize();
        let up = Vec2::new(-v.y, v.x);
        if up.dot(self.top - start(&self.now.cap)) < 0.0 { -up } else { up }
    }

    fn corners(&self) -> [Point; 4] {
        [start(&self.now.cap), end(&self.now.cap), end(&self.now.back), start(&self.now.front)]
    }

    /// Go on with another outline: `by` tells how a place of the old edge moved.
    fn go_on(&mut self, outline: &Line, inner: Vec<(Line, usize, bool)>, by: impl Fn(Point) -> Point) -> Result<(), String> {
        self.now = runs(outline, self.corners().map(&by)).ok_or(NO_ROOM)?;
        self.notches = self.notches.map(&by);
        self.middle = by(self.middle);
        self.top = by(self.top);
        let old = std::mem::take(&mut self.inner);
        let one = |(line, i, divided): (Line, usize, bool)| old.get(i).map(|o| Inner { line, from: o.from, divided: divided || o.divided });
        self.inner = inner.into_iter().filter_map(one).collect();
        Ok(())
    }

    /// Open the sleeve along lines from the cap to the hem, each with its amounts there.
    pub fn open(&mut self, lines: &[Opening]) -> Result<(), String> {
        let made = spread(&self.piece(), lines, None, true, ON_LINE).map_err(|e| e.to_string())?;
        let motion = |p: Point| {
            let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
            made.parts.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))).map_or(p, |(_, by)| *by * p)
        };
        let was = self.across();
        self.note(&made.parts);
        let inner = made.inner.iter().map(|i| (i.line.clone(), i.from, i.divided)).collect();
        self.go_on(&made.outline, inner, motion)?;
        self.level(was);
        Ok(())
    }

    /// The sleeve taken apart: each region of it, as it was, goes its own way. `now` is the new edge.
    pub fn parted(&mut self, parts: Vec<(Line, Affine)>, now: Runs) {
        let regions: Vec<_> = parts.iter().map(|(l, by)| (l.to_path(), by)).collect();
        let far = |l: &Line, p: Point| if inside(&l.to_path(), p) { 0.0 } else { l.nearest(p).map_or(f64::INFINITY, |n| n.distance) };
        let motion = |p: Point| parts.iter().min_by(|a, b| far(&a.0, p).total_cmp(&far(&b.0, p))).map_or(Affine::IDENTITY, |(_, by)| *by);
        let mut inner = vec![];
        for i in &self.inner {
            let at: Vec<Point> = parts.iter().flat_map(|(l, _)| meetings(&i.line, l)).collect();
            let pieces = divide_at(&i.line, &at);
            let divided = i.divided || pieces.len() > 1;
            for line in pieces {
                let Some(middle) = at_middle(&line) else { continue };
                let by = regions.iter().find(|(r, _)| inside(r, middle)).map_or_else(|| motion(middle), |(_, by)| **by);
                inner.push(Inner { line: line.turned(by), from: i.from, divided });
            }
        }
        self.inner = inner;
        self.notches = self.notches.map(|p| motion(p) * p);
        self.note(&parts);
        self.now = now;
        self.redraw();
    }

    /// From the front underarm to the back one.
    pub fn across(&self) -> Vec2 {
        if self.is_part() {
            // The seams of a part hang from corners of unequal height.
            let way = |a: Point, b: Point| (b - a).normalize();
            let Runs { back, front, .. } = &self.now;
            return way(start(back), end(back)) + way(end(front), start(front));
        }
        end(&self.now.cap) - start(&self.now.cap)
    }

    /// Turn all of it until [`Self::across`] is as it was: then both sides gave way alike, and the sleeve
    /// hangs as before.
    pub fn level(&mut self, was: Vec2) {
        let now = self.across();
        let by = Affine::rotate_about(now.cross(was).atan2(now.dot(was)), self.top);
        let Runs { cap, back, hem, front } = &self.now;
        self.now = Runs { cap: cap.turned(by), back: back.turned(by), hem: hem.turned(by), front: front.turned(by) };
        self.notches = self.notches.map(|p| by * p);
        self.middle = by * self.middle;
        self.inner.iter_mut().for_each(|i| i.line = i.line.turned(by));
        self.moved.iter_mut().for_each(|(_, m)| *m = by * *m);
    }

    fn note(&mut self, parts: &[(Line, Affine)]) {
        // What was moved before goes on from there: only the first division is told exactly.
        if self.moved.is_empty() {
            self.moved = parts.to_vec();
        }
    }

    /// Turn the dart whose tip is `tip` to the place `to` of the edge, by `amount` of it. Returns how far it
    /// is open there. The front of the sleeve stays.
    pub fn turn_dart(&mut self, tip: Point, to: Point, amount: Amount) -> Result<f64, String> {
        let s = Shifted::of(&self.piece(), tip, to, start(&self.now.front), amount).ok_or("The dart cannot be turned from here")?;
        let inner = s.turned().inner.iter().filter_map(|i| i.from.map(|f| (i.line.clone(), f, i.divided))).collect();
        self.note(&s.parts());
        let outline = s.piece.outline.clone();
        self.go_on(&outline, inner, |p| s.moved(p))?;
        Ok(s.opening())
    }

    /// The tip of the elbow dart, whether it is open at the hem or in a seam.
    pub fn dart(&self) -> Option<Point> {
        [&self.now.hem, &self.now.back, &self.now.front].into_iter().find_map(|r| dart_in(r).and_then(|i| r.nodes.get(i)).map(|n| n.p))
    }

    /// Put cloth into the dart that is open in the cap or in the hem: its tip falls away.
    pub fn fill(run: &mut Line) -> bool {
        let tip = dart_in(run);
        tip.is_some_and(|i| {
            run.nodes.remove(i);
            true
        })
    }

    /// Opened at the cap by `cm`, half of it between each notch and the top, for a wider armhole.
    pub fn loosen(&mut self, cm: f64) -> Result<(), String> {
        let hem = &self.now.hem;
        let whole = long(hem);
        let low = |t: f64| at(hem, t * whole);
        let on = |p: Point, t: f64| {
            let (a, b) = (along(&self.now.cap, p)?, along(&self.now.cap, self.top)?);
            at(&self.now.cap, a + t * (b - a))
        };
        let line = |p: Point, t: f64| Some(Opening { start: on(p, 0.5)?, end: low(t)?, at_start: 0.5 * cm, at_end: 0.0 });
        let lines = [line(self.notches[0], 0.75), line(self.notches[1], 0.25)].into_iter().flatten().collect::<Vec<_>>();
        self.open(&lines)?;
        self.redraw();
        Ok(())
    }

    /// The parts that [`crate::lay_on::reshape`] made of the sleeve.
    pub fn take(&mut self, e: &Edges) {
        if let [hem_f, front, low_f, cap_f, cap_b, low_b, back, hem_b] = e.0.as_slice() {
            self.notches = [end(low_f), start(low_b)];
            self.now = Runs { cap: chain(&[low_f, cap_f, cap_b, low_b]), back: back.clone(), hem: chain(&[hem_b, hem_f]), front: front.clone() };
        }
        self.redraw();
    }

    fn redraw(&mut self) {
        self.drawn = self.piece();
    }

    fn shown(mut self) -> Self {
        self.redraw();
        self
    }

    pub fn sound(&self) -> Result<(), String> {
        if crosses_itself(&self.now.outline()) { Err(NO_ROOM.into()) } else { Ok(()) }
    }

    /// How long both seams are.
    pub fn seams_said(&self, out: &mut Outcome) {
        out.say("Sleeve seam, front edge", sewn(&self.now.front), Unit::Cm);
        out.say("Sleeve seam, back edge", sewn(&self.now.back), Unit::Cm);
    }

    /// For each segment of `outline`, which lies on the edge as it is now, the one it comes from.
    pub fn origins(&self, outline: &Line) -> Vec<Option<usize>> {
        let pairs: Vec<(&Line, &Line)> = self.now.all().into_iter().zip(self.old.all()).collect();
        origins(outline, &self.was, &pairs)
    }

    pub fn number(&self) -> usize {
        self.number
    }

    pub fn change(&self) -> Change {
        let outline = self.now.outline().without_doubles();
        let segments = self.origins(&outline);
        let moved = self.moved.iter().map(|(l, by)| (l.turned(*by), *by)).collect();
        Change { piece: self.number, segments, outline: Some(outline), inner: Some(self.inner.clone()), moved, ..Change::default() }
    }

    /// The hem drawn anew: square to both seams, and `drop` lower in its middle.
    pub fn new_hem(&mut self, drop: f64) {
        let hem = &self.now.hem;
        let (a, b) = (start(hem), end(hem));
        let square = |run: &Line, last: bool| {
            let (into, out) = directions(run, if last { run.nodes.len().saturating_sub(1) } else { 0 });
            if last { into } else { out.map(|v| -v) }.unwrap_or(-self.up())
        };
        // Out of the sleeve at either end.
        let (da, db) = (square(&self.now.back, true), square(&self.now.front, false));
        let chord = (b - a).normalize();
        let across = |d: Vec2| {
            let v = Vec2::new(-d.y, d.x);
            let v = if v.dot(chord) < 0.0 { -v } else { v };
            // No steeper than halfway to the seam.
            (v + chord * 0.15).normalize()
        };
        let middle = at(hem, 0.5 * long(hem)).unwrap_or(a.midpoint(b));
        let (ta, tb) = (across(da), across(db));
        let whole = crate::lay_on::run::curve(a, ta, b, tb);
        let arc = at(&whole, 0.5 * long(&whole)).unwrap_or(middle);
        if drop.abs() < 1e-9 {
            self.now.hem = whole;
            return;
        }
        let low = arc - self.up() * drop;
        let along = chord;
        let first = crate::lay_on::run::curve(a, ta, low, along);
        let last = crate::lay_on::run::curve(low, along, b, tb);
        self.now.hem = chain(&[&first, &last]);
    }

    /// The cap drawn anew between the notches, over a top that lies `raise` above the middle of what is there.
    pub fn new_cap(&mut self, raise: f64) -> Result<(), String> {
        let up = self.up();
        let cap = &self.now.cap;
        let (a, b) = (along(cap, self.notches[0]).ok_or(NO_ROOM)?, along(cap, self.notches[1]).ok_or(NO_ROOM)?);
        let [low_f, rest] = cut(cap, a).ok_or(NO_ROOM)?;
        let [_, low_b] = cut(&rest, b - a).ok_or(NO_ROOM)?;
        let height = |p: Point| (p - start(cap)).dot(up);
        let highest =
            (0..=60).filter_map(|k| at(cap, a + (b - a) * f64::from(k) / 60.0)).max_by(|p, q| height(*p).total_cmp(&height(*q))).ok_or(NO_ROOM)?;
        let half = at(cap, 0.5 * (a + b)).ok_or(NO_ROOM)?;
        let top = half + up * (height(highest) - height(half) + raise);
        let flat = Vec2::new(up.y, -up.x);
        let flat = if flat.dot(end(cap) - start(cap)) < 0.0 { -flat } else { flat };
        let into = crate::lay_on::run::arrives(&low_f);
        let out = crate::lay_on::run::leaves(&low_b);
        let first = eased(end(&low_f), into, top, flat);
        let last = backwards(&eased(start(&low_b), -out, top, -flat));
        self.now.cap = chain(&[&low_f, &first, &last, &low_b]);
        self.top = top;
        Ok(())
    }

    /// The kinks that opening left in the cap smoothed, and the cap as long as it was.
    pub fn smooth_cap(&mut self, length: f64) {
        let was = self.now.cap.clone();
        let n = was.nodes.len();
        let bent: Vec<(usize, Vec2)> = (1..n.saturating_sub(1))
            .filter_map(|i| match directions(&was, i) {
                (Some(a), Some(b)) if (0.005..0.9).contains(&a.cross(b).abs()) && a.dot(b) > 0.0 => Some((i, (a + b).normalize())),
                _ => None,
            })
            .collect();
        let with = |k: f64| {
            let mut l = was.clone();
            for (i, v) in &bent {
                let Some(before) = i.checked_sub(1).and_then(|j| was.nodes.get(j)) else { continue };
                let after = was.nodes.get(i + 1).copied().unwrap_or(*before);
                if let Some(node) = l.nodes.get_mut(*i) {
                    let handle = |q: Point, h: Point| if h == node.p { q.distance(node.p) / 3.0 } else { h.distance(node.p) };
                    let (a, b) = (handle(before.p, node.h_in), handle(after.p, node.h_out));
                    *node = Node { smooth: true, h_in: node.p - *v * (a * k), h_out: node.p + *v * (b * k), ..*node };
                }
            }
            l
        };
        let line = with(1.0);
        // What little that changed is made good by the height of the cap.
        let (up, a) = (self.up(), start(&line));
        let across = Vec2::new(-up.y, up.x);
        let frame = Affine::new([across.x, across.y, up.x, up.y, 0.0, 0.0]);
        let by =
            |k: f64| Affine::translate(a.to_vec2()) * frame * Affine::scale_non_uniform(1.0, k) * frame.inverse() * Affine::translate(-a.to_vec2());
        let off = |k: f64| Some(long(&line.turned(by(k))) - length);
        let k = crate::lay_on::run::solve(off, 1.0, 0.02, [0.5, 1.5]).unwrap_or(1.0);
        self.notches = self.notches.map(|p| by(k) * p);
        self.top = by(k) * self.top;
        self.now.cap = line.turned(by(k));
    }

    /// The straight line from the top to the hem.
    pub fn upper(&self) -> Line {
        straight(self.top, self.middle)
    }
}

fn at_middle(line: &Line) -> Option<Point> {
    at(line, 0.5 * long(line))
}

/// A curve from `a` in direction `out` to `b`, arriving in direction `into`, full like a cap.
pub fn eased(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let v = b - a;
    let across = out.cross(into);
    // Where the two directions meet.
    let (s, t) = (v.cross(into) / across, out.cross(v) / across);
    if across.abs() > 0.1 && s > 0.0 && t > 0.0 && s < 3.0 * v.hypot() && t < 3.0 * v.hypot() {
        return Line { nodes: vec![Node::new(a, a, a + out * (0.58 * s)), Node::new(b, b - into * (0.58 * t), b)], closed: false };
    }
    let third = v.hypot() / 3.0;
    Line { nodes: vec![Node::new(a, a, a + out * third), Node::new(b, b - into * third, b)], closed: false }
}

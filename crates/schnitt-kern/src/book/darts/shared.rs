//! What the functions for darts have in common: the dart that was clicked, closing darts so that a line
//! runs free of the opening, and what of the old piece the new outlines and lines are.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::super::clicks::within;
use super::super::{Drawn, Given, Inner, Look, Part, Work};
use crate::closed::{Closed, OpenDart, Shut, cut_out, open_darts};
use crate::cut::divide_at;
use crate::measure::{length, seam_line, seams, segment_length};
use crate::shape::{Line, Piece, inside};
use crate::split::{crossings, darts, meetings};

pub type Res<T> = Result<T, String>;

/// A drawn line may stop this short of the edge (cm).
pub const REACH: f64 = 0.5;
/// A click this near to a dart means it (cm).
const AT_DART: f64 = 1.5;
/// Darts whose tips are nearer than this end at the same point (cm).
pub const ONE_TIP: f64 = 0.02;
/// A segment lies on an old one when it is no farther from it than this (cm).
const ON: f64 = 0.005;

pub fn said(e: impl ToString) -> String {
    e.to_string()
}

/// A piece that was clicked, with the darts that are drawn on it from the edge cut out of its outline.
pub struct Base<'a> {
    /// Its number in the input.
    pub index: usize,
    pub given: &'a Given,
    pub piece: Piece,
    /// Lines on it that were clicked: they become an edge or a seam and are no lines on it any more.
    own: Vec<usize>,
}

impl<'a> Base<'a> {
    pub fn new(w: &Work<'a>, index: usize, clicked: &[Line]) -> Res<Self> {
        let given = w.input.pieces.get(index).ok_or(super::super::NO_ROOM)?;
        let mut piece = given.piece.clone();
        for d in darts(&piece).iter().filter(|d| d.other.is_none()) {
            // One that can't be cut out stays a drawing.
            piece = cut_out(&piece, d).unwrap_or(piece);
        }
        let same = |a: &Line, b: &Line| a.nodes.len() == b.nodes.len() && a.nodes.iter().zip(&b.nodes).all(|(x, y)| x.p.distance(y.p) < 1e-3);
        let own: Vec<usize> = given.piece.inner.iter().enumerate().filter(|(_, l)| clicked.iter().any(|c| same(c, l))).map(|(i, _)| i).collect();
        piece.inner.retain(|l| !clicked.iter().any(|c| same(c, l)));
        Ok(Self { index, given, piece, own })
    }

    /// The lines on the piece once its outline is `new` and nothing on it moved. What was cut off falls away.
    pub fn inner(&self, new: &Line) -> Vec<Inner> {
        let (was, is) = (self.given.piece.outline.to_path(), new.to_path());
        let mut out = vec![];
        for (from, line) in self.given.piece.inner.iter().enumerate().filter(|(i, _)| !self.own.contains(i)) {
            let parts = divide_at(line, &meetings(line, new));
            let gone = |l: &Line| {
                let looks = looks(l);
                let off = |p: &&Point| inside(&was, **p) && (!inside(&is, **p) || new.nearest(**p).is_some_and(|n| n.distance < ON));
                2 * looks.iter().filter(off).count() > looks.len()
            };
            let kept: Vec<Line> = parts.iter().filter(|l| !gone(l)).cloned().collect();
            if kept.len() == parts.len() {
                out.push(Inner { line: line.clone(), from, divided: false });
            } else {
                out.extend(kept.into_iter().map(|line| Inner { line, from, divided: true }));
            }
        }
        out
    }

    /// The lines of the piece that lie on a new part with this outline, where nothing moved.
    pub fn lines_on(&self, new: &Line) -> Vec<Drawn> {
        let all = self.given.piece.inner.iter().enumerate().filter(|(i, _)| !self.own.contains(i));
        all.flat_map(|(_, l)| on_cloth(l, new)).map(kept).collect()
    }

    /// The new part `name` with the outline `outline`. `back` takes a place of it to where it can have been on
    /// the old piece.
    pub fn part(&self, name: impl Into<String>, outline: Line, lines: Vec<Drawn>, back: &dyn Fn(Point) -> Vec<Point>) -> Part {
        let mut part = Part::new(name, outline).upright();
        part.from = Some((self.index, origins(&part.outline, &self.given.piece.outline, back)));
        part.lines = lines;
        part.count = 0;
        // A notch lies where its place on the old edge is now.
        let segments: Vec<_> = part.outline.iter_segments().filter(|_| !self.given.notches.is_empty()).collect();
        for s in segments {
            for k in 0..=200 {
                let p = s.eval(f64::from(k) / 200.0);
                for was in back(p) {
                    let near = self.given.notches.iter().find(|n| n.distance(was) < 0.1);
                    if let Some(n) = near.filter(|_| self.given.piece.outline.nearest(was).is_some_and(|q| q.distance < ON)) {
                        let q = part.outline.nearest(p + (*n - was)).map_or(p, |q| q.p);
                        if part.notches.iter().all(|m| m.distance(q) > 0.15) {
                            part.notches.push(q);
                        }
                    }
                }
            }
        }
        part
    }
}

/// A line of the old piece on a new part.
pub fn kept(line: Line) -> Drawn {
    Drawn { line, name: "Hilfslinie", look: Look::Plain }
}

/// Places along every segment of a line.
fn looks(line: &Line) -> Vec<Point> {
    line.iter_segments().flat_map(|s| (1..8).map(move |k| s.eval(f64::from(k) / 8.0))).collect()
}

/// The parts of `line` that lie on the cloth within `outline`, not on its edge.
pub fn on_cloth(line: &Line, outline: &Line) -> Vec<Line> {
    let area = outline.to_path();
    let lies = |l: &Line| {
        let looks = looks(l);
        let on = |p: &&Point| inside(&area, **p) && outline.nearest(**p).is_some_and(|n| n.distance > ON);
        2 * looks.iter().filter(on).count() > looks.len()
    };
    divide_at(line, &meetings(line, outline)).into_iter().filter(lies).collect()
}

/// For each segment of `new` the one of `old` it lies on, where `back` takes it.
pub fn origins(new: &Line, old: &Line, back: &dyn Fn(Point) -> Vec<Point>) -> Vec<Option<usize>> {
    let one = |i: usize| {
        let s = new.segment(i)?;
        let looks: Vec<Vec<Point>> = [0.3, 0.5, 0.7].iter().map(|t| back(s.eval(*t))).collect();
        let ways = looks.iter().map(Vec::len).min().unwrap_or(0);
        (0..ways).find_map(|k| {
            let on: Vec<usize> = looks.iter().filter_map(|l| old.nearest(*l.get(k)?)).filter(|n| n.distance < ON).map(|n| n.seg).collect();
            (on.len() == looks.len()).then(|| on.get(1).copied()).flatten()
        })
    };
    (0..new.segments()).map(one).collect()
}

/// Nothing moved.
pub fn stays(p: Point) -> Vec<Point> {
    vec![p]
}

/// As [`origins`], but a segment that lies on no old one takes the place of the nearest that is gone.
pub fn replaced_segments(new: &Line, old: &Line) -> Vec<Option<usize>> {
    let mut out = origins(new, old, &stays);
    let tips = open_darts(old).into_iter().chain(open_darts(new)).map(|d| d.tip).collect::<Vec<_>>();
    let leg = |line: &Line, i: usize| line.segment(i).is_some_and(|s| tips.iter().any(|t| t.distance(s.p0) < ONE_TIP || t.distance(s.p3) < ONE_TIP));
    let gone: Vec<usize> = (0..old.segments()).filter(|i| !leg(old, *i) && !out.contains(&Some(*i))).collect();
    let far = |s: usize, p: Point| {
        old.segment(s).map_or(f64::INFINITY, |c| (0..=16).map(|k| c.eval(f64::from(k) / 16.0).distance(p)).fold(f64::INFINITY, f64::min))
    };
    for (i, o) in out.iter_mut().enumerate().filter(|(i, o)| o.is_none() && !leg(new, *i)) {
        let middle = new.segment(i).map_or(Point::ZERO, |s| s.eval(0.5));
        *o = gone.iter().copied().min_by(|a, b| far(*a, middle).total_cmp(&far(*b, middle)));
    }
    out
}

/// The dart of the piece that a click at `at` means.
pub fn dart_near(piece: &Piece, at: Point) -> Res<OpenDart> {
    let far = |d: &OpenDart| {
        let legs = Line::polyline([d.ends[0], d.tip, d.ends[1]]);
        let on = legs.nearest(at).map_or(f64::INFINITY, |n| n.distance);
        // At a tip that several darts have, the one in the middle of whose mouth it is nearer to.
        on.min(d.ends[0].midpoint(d.ends[1]).distance(at)) + 1e-6 * d.ends[0].midpoint(d.ends[1]).distance(at)
    };
    let all = open_darts(&piece.outline).into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    all.filter(|d| far(d) < AT_DART).ok_or_else(|| "There is no open dart at this place".into())
}

/// The points where darts end, each once.
pub fn tips(darts: &[OpenDart]) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    for d in darts {
        if out.iter().all(|t| t.distance(d.tip) >= ONE_TIP) {
            out.push(d.tip);
        }
    }
    out
}

/// Darts closed for drawing, and how to do it again.
pub struct Closing {
    piece: Piece,
    shuts: Vec<Shut>,
    hold: Option<Point>,
    pub closed: Closed,
}

impl Closing {
    /// Close `darts`. `to` is where the piece opens meanwhile, for the darts at the tip nearest to it.
    pub fn plan(piece: &Piece, darts: &[OpenDart], to: Option<Point>) -> Res<Self> {
        let nearest = to.and_then(|p| tips(darts).into_iter().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))));
        let shut = |d: &OpenDart| Shut { dart: *d, to: to.filter(|_| nearest.is_some_and(|t| t.distance(d.tip) < ONE_TIP)) };
        Self::of(piece, darts.iter().map(shut).collect())
    }

    fn of(piece: &Piece, shuts: Vec<Shut>) -> Res<Self> {
        let darts: Vec<OpenDart> = shuts.iter().map(|s| s.dart).collect();
        // Of a whole front the middle stays, otherwise the part at the centre: it hangs straight down as before.
        let hold = match tips(&darts).as_slice() {
            [a, b, ..] => Some(a.midpoint(*b)).filter(|p| inside(&piece.outline.to_path(), *p)),
            _ => centre(&piece.outline).map(|(p, _)| p),
        };
        let closed = Closed::plan(piece, &shuts, hold).map_err(said)?;
        Ok(Self { piece: piece.clone(), shuts, hold, closed })
    }

    /// Close `darts` so that the piece opens beside all of `lines`, which are drawn on the open piece.
    pub fn beside(piece: &Piece, darts: &[OpenDart], lines: &[Line]) -> Res<Self> {
        let clear = |tip: Point, p: Point| lines.iter().all(|l| crossings(l, &Line::polyline([tip, p])).is_empty());
        let mut shuts = vec![];
        let hold = centre(&piece.outline).map(|(p, _)| p);
        for tip in tips(darts) {
            let own: Vec<OpenDart> = darts.iter().filter(|d| d.tip.distance(tip) < ONE_TIP).copied().collect();
            let opens = |to: Option<Point>| {
                let all = own.iter().map(|d| Shut { dart: *d, to }).collect::<Vec<_>>();
                let c = Closed::plan(piece, &all, hold).ok()?;
                let there = c.to_closed(tip);
                let ends = open_darts(&c.piece.outline).into_iter().filter(|d| d.tip.distance(there) < ONE_TIP).flat_map(|d| d.ends);
                ends.filter_map(|e| c.to_open(e)).all(|e| clear(tip, e)).then_some(all)
            };
            let places = piece.outline.iter_segments().flat_map(|s| [0.5, 0.25, 0.75].map(|t| s.eval(t)));
            let on_leg = |p: &Point| own.iter().any(|d| Line::polyline([d.ends[0], d.tip, d.ends[1]]).nearest(*p).is_some_and(|n| n.distance < 0.1));
            let places: Vec<Point> = places.filter(|p| !on_leg(p) && clear(tip, *p)).collect();
            let found = std::iter::once(None).chain(places.into_iter().map(Some)).find_map(opens);
            shuts.extend(found.ok_or("The piece can't be opened beside this line. Close the darts first and draw the line then")?);
        }
        Self::of(piece, shuts)
    }

    pub fn darts(&self) -> impl Iterator<Item = &OpenDart> {
        self.shuts.iter().map(|s| &s.dart)
    }

    /// `outline`, a part of the closed piece, with those darts open again whose tip it still has. Returns
    /// how many stay closed on it.
    pub fn open(&self, outline: &Line) -> Res<(Line, usize)> {
        let area = outline.to_path();
        let has = |s: &Shut| {
            let tip = self.closed.to_closed(s.dart.tip);
            inside(&area, tip) || outline.nearest(tip).is_some_and(|n| n.distance < 1e-3)
        };
        let (mut order, there): (Vec<Shut>, Vec<Shut>) = self.shuts.iter().partition(|s| !has(s));
        let (gone, count) = (order.len(), there.len());
        if gone == 0 {
            return self.closed.open(outline, &[]).map(|o| (o.piece.outline, 0)).map_err(said);
        }
        if count == 0 {
            // It may lie wholly on one part, and goes back there.
            return Ok(self.closed.open(outline, &[]).map_or_else(|_| (outline.clone(), gone), |o| (o.piece.outline, 0)));
        }
        order.extend(there);
        let again = Closed::plan(&self.piece, &order, self.hold).map_err(said)?;
        let same = |p: &crate::shape::Node| self.closed.piece.outline.nodes.iter().any(|q| q.p.distance(p.p) < 1e-6);
        if !again.piece.outline.nodes.iter().all(same) {
            return Err("The line runs where the piece is open meanwhile".into());
        }
        Ok((again.open_last(outline, count).map_err(said)?, gone))
    }
}

/// The length of what of `line` lies on `seam`, where `there` takes it (cm).
pub fn length_on(line: &Line, seam: &Line, there: &dyn Fn(Point) -> Vec<Point>) -> f64 {
    let on = |p: Point| there(p).into_iter().any(|q| seam.nearest(q).is_some_and(|n| n.distance < 1e-3));
    let lies = |i: &usize| line.segment(*i).is_some_and(|s| [0.2, 0.5, 0.8].iter().all(|t| on(s.eval(*t))));
    (0..line.segments()).filter(lies).map(|i| segment_length(line, i)).sum()
}

/// What two or more parts of a piece are called, by how they lie.
pub fn names(parts: &[Line]) -> Vec<String> {
    let [a, b] = parts else { return (1..=parts.len()).map(|i| format!("Teil {i}")).collect() };
    let v: Vec2 = middle(b) - middle(a);
    let two = if v.y.abs() >= v.x.abs() {
        if v.y > 0.0 { ["Teil oben", "Teil unten"] } else { ["Teil unten", "Teil oben"] }
    } else if v.x > 0.0 {
        ["Teil links", "Teil rechts"]
    } else {
        ["Teil rechts", "Teil links"]
    };
    two.map(str::to_owned).to_vec()
}

/// The middle of an area.
pub fn middle(outline: &Line) -> Point {
    let nodes = outline.iter_segments().flat_map(|s| [s.p0, s.eval(0.5)]).collect::<Vec<_>>();
    let n = nodes.len();
    let (mut sum, mut all) = (Vec2::ZERO, 0.0);
    for (i, p) in nodes.iter().enumerate() {
        let Some(q) = nodes.get((i + 1) % n.max(1)) else { continue };
        let c = p.to_vec2().cross(q.to_vec2());
        sum += (p.to_vec2() + q.to_vec2()) * c;
        all += c;
    }
    if all.abs() < 1e-9 { within(outline) } else { (sum / (3.0 * all)).to_point() }
}

/// A place just within the middle of the longest straight seam, which is the centre as a rule, and the
/// direction of that seam, down the page.
pub fn centre(outline: &Line) -> Option<(Point, Vec2)> {
    let all = seams(outline);
    let straight = |s: &&crate::measure::Seam| length(&seam_line(outline, s)) - s.start.distance(s.end) < 0.01;
    let tips: Vec<Point> = open_darts(outline).into_iter().map(|d| d.tip).collect();
    let leg = |s: &&crate::measure::Seam| tips.iter().any(|t| t.distance(s.start) < ONE_TIP || t.distance(s.end) < ONE_TIP);
    let s = all.iter().filter(straight).filter(|s| !leg(s)).max_by(|a, b| a.length.total_cmp(&b.length))?;
    let v = (s.end - s.start).normalize();
    let area = outline.to_path();
    let side = Vec2::new(-v.y, v.x) * 0.05;
    let p = [side, -side].map(|n| s.start.midpoint(s.end) + n).into_iter().find(|p| inside(&area, *p))?;
    Some((p, if v.y < 0.0 { -v } else { v }))
}

/// A turn about `tip` for every sum of the angles of `darts`, either way, and none.
pub fn turns(tip: Point, darts: &[OpenDart]) -> Vec<Affine> {
    let mut sums = vec![0.0];
    for d in darts {
        let more: Vec<f64> = sums.iter().map(|s| s + d.angle).collect();
        sums.extend(more);
    }
    let both = sums.iter().skip(1).flat_map(|a| [*a, -a]);
    std::iter::once(0.0).chain(both).map(|a| Affine::rotate_about(a, tip)).collect()
}

/// `line` cut off or led on so that it runs from the edge of `outline` to its last point, which is a tip.
pub fn from_edge(outline: &Line, line: &Line) -> Option<Line> {
    let tip = line.nodes.last()?.p;
    let at: Vec<Point> = crossings(line, outline).into_iter().filter(|p| p.distance(tip) > 0.05).collect();
    let last = divide_at(line, &at).into_iter().last()?;
    let start = last.nodes.first()?.p;
    outline.nearest(start).is_some_and(|n| n.distance <= REACH).then_some(last)
}

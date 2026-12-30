//! A pattern piece as it hangs, known by the armhole or the cap that was clicked: its edge in parts, cut into
//! regions that move, and put together again.
//!
//! All of it is worked out on one drawing: up is up, the armhole lies on the right of a front or back, the back
//! edge on the right of a side panel or sleeve, and the outline runs from x to y.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::book::arms::walk::{CURVE, Edge, SIDE, Stretch, bulge};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res, middle};
use crate::book::shape::torso::{moved_on, restored};
use crate::book::{Change, NO_ROOM, Work};
use crate::bridge::{Bit, Join, outline};
use crate::flat::divided;
use crate::lay_on::run::{arrives, at, between, chain, close, cut, end, far_along, leaves, long, pulled, pulled_at_start, right, start, straight};
use crate::measure::is_corner;
use crate::shape::{Line, SAME, backwards, inside};

/// The parts of the edge of a front or back, in their order.
pub const SHOULDER: usize = 0;
pub const HOLE: usize = 1;
pub const SIDEWAY: usize = 2;
pub const HEM: usize = 3;
pub const FRONT: usize = 4;
pub const NECK: usize = 5;
/// The parts of a side panel or half a sleeve: its curve, down the back seam, the hem, up the front seam.
pub const CURVED: usize = 0;
pub const BACK_SEAM: usize = 1;
pub const LOWER: usize = 2;
pub const FRONT_SEAM: usize = 3;

/// The edge is evened out this far on either side of a cut (cm).
const REACH: f64 = 5.0;
/// A kink of less than this (the sine) is left where the edge was not opened.
const KINK: f64 = 0.045;
/// How deep the band along an edge is whose notches move with it (cm).
const BAND: f64 = 1.5;

/// An armhole or a cap ends above this part of the height of its piece.
const DEEP: f64 = 0.55;

/// A region as it was, and how it moves.
pub type Moves = Vec<(Line, Affine)>;

/// A dart that stays open where the edge was cut `at` this place: it is `leg` long and its tip was at `tip`.
pub struct Open {
    pub at: Point,
    pub tip: Point,
    pub leg: f64,
}

pub struct Form<'a> {
    base: Base<'a>,
    /// From the page to the common drawing.
    pub to: Affine,
    turned: bool,
    pub runs: Vec<Line>,
    moves: Moves,
    bands: Moves,
}

struct Seen<'a> {
    base: Base<'a>,
    line: Line,
    to: Affine,
    turned: bool,
    place: Point,
}

const NOT_HOLE: &str = "Click the armhole, the hollow edge where the sleeve is sewn in, and check which way is up on the piece";

/// The clicked piece with its edge upright, and the middle of the seam that was clicked. `out` is square to up: it says
/// which side goes to the right.
fn seen<'a>(w: &Work<'a>, i: usize, out: impl Fn(&Line, Point, Vec2) -> Option<bool>) -> Res<Seen<'a>> {
    let (t, given) = w.taken(i).ok_or(NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let place = seam_of(t, given).map_or(t.at, |s| crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length));
    let down = -given.up.map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
    let across = Vec2::new(down.y, -down.x);
    let across = if out(&base.piece.outline, place, across).ok_or(NOT_HOLE)? { across } else { -across };
    let o = place.to_vec2();
    let to = Affine::new([across.x, down.x, across.y, down.y, -across.dot(o), -down.dot(o)]);
    let line = base.piece.outline.turned(to);
    let turned = line.signed_area() < 0.0;
    let line = if turned { backwards(&line) } else { line };
    Ok(Seen { base, line, to, turned, place: to * place })
}

impl<'a> Form<'a> {
    /// The front or back whose armhole was clicked for the ask `i`.
    pub fn body(w: &Work<'a>, i: usize) -> Res<Self> {
        let side = |l: &Line, p: Point, across: Vec2| Some((middle(l) - p).dot(across) < 0.0);
        let s = seen(w, i, side)?;
        let e = Edge::of(&s.line);
        let clicked = e.at(s.place).ok_or(NOT_HOLE)?;
        let hole = curve(&e, clicked, Vec2::new(0.0, 1.0));
        let run = e.run(hole);
        // A curve that is hollow on the whole runs down from the shoulder.
        if hole.seams().count() + 2 > e.at.all.len() || bulge(&run, &s.line) > 0.05 || end(&run).y < start(&run).y + 3.0 {
            return Err(NOT_HOLE.into());
        }
        let shoulder = e.whole(hole.beside(false), SIDE);
        let neck = curve(&e, shoulder.beside(false), Vec2::new(0.0, 1.0));
        let node = |i: usize, last: bool| e.at.all.get(i).map_or(0, |s| if last { s.to } else { s.from });
        let corner = |x: f64| {
            let far = |i: &usize| s.line.nodes.get(*i).map_or(f64::NEG_INFINITY, |n| n.p.y + x * n.p.x);
            (0..s.line.nodes.len()).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
        };
        let marks = [node(shoulder.first, false), node(hole.first, false), node(hole.last, true), corner(1.0), corner(-1.0), node(neck.first, false)];
        Self::parted(s, &marks)
    }

    /// The side panel, or the upper or under part of a sleeve, whose curve was clicked. Its back end lies higher.
    pub fn half(w: &Work<'a>, i: usize, hollow: bool) -> Res<Self> {
        const NONE: &str = "Click the curve at the top of the side panel or of the sleeve part";
        let side = |l: &Line, p: Point, across: Vec2| {
            let e = Edge::of(l);
            let down = Vec2::new(-across.y, across.x);
            let whole = curve(&e, e.at(p)?, down);
            let run = e.run(whole);
            let (a, b) = (start(&run), end(&run));
            // The back end is the higher one. At the same height it is the end of the longer seam.
            let high = (a - b).dot(down);
            let high = if high.abs() > 0.5 { high } else { neighbours(&e, whole) };
            Some((b - a).dot(across) * high > 0.0)
        };
        let s = seen(w, i, side).map_err(|_| NONE)?;
        let e = Edge::of(&s.line);
        let curve = curve(&e, e.at(s.place).ok_or(NONE)?, Vec2::new(0.0, 1.0));
        let round = bulge(&e.run(curve), &s.line);
        if curve.seams().count() + 3 > e.at.all.len() || (hollow && round > -0.1) || (!hollow && round < 0.5) {
            return Err(NONE.into());
        }
        let run = e.run(curve);
        if end(&run).x < start(&run).x + 1.0 {
            return Err(NONE.into());
        }
        let (back, front) = (e.whole(curve.beside(true), SIDE), e.whole(curve.beside(false), SIDE));
        let node = |i: usize, last: bool| e.at.all.get(i).map_or(0, |s| if last { s.to } else { s.from });
        Self::parted(s, &[node(curve.first, false), node(curve.last, true), node(back.last, true), node(front.first, false)]).map_err(|_| NONE.into())
    }

    fn parted(s: Seen<'a>, marks: &[usize]) -> Res<Self> {
        let n = s.line.nodes.len();
        let next = |i: usize| marks.get((i + 1) % marks.len()).copied().unwrap_or(0);
        let steps: usize = marks.iter().enumerate().map(|(i, m)| (next(i) + n - m) % n).sum();
        if steps != n {
            return Err(NOT_HOLE.into());
        }
        let runs = marks.iter().enumerate().map(|(i, m)| between(&s.line, *m, next(i))).collect();
        Ok(Self { base: s.base, to: s.to, turned: s.turned, runs, moves: vec![], bands: vec![] })
    }

    pub fn number(&self) -> usize {
        self.base.index
    }

    /// Which part of the edge the sleeve is sewn to, or is the cap.
    pub fn hole(&self) -> usize {
        if self.runs.len() == 4 { CURVED } else { HOLE }
    }

    pub fn run(&self, i: usize) -> Line {
        self.runs.get(i).cloned().unwrap_or_default()
    }

    pub fn begin(&self, i: usize) -> Point {
        self.runs.get(i).map_or(Point::ZERO, start)
    }

    pub fn finish(&self, i: usize) -> Point {
        self.runs.get(i).map_or(Point::ZERO, end)
    }

    pub fn long(&self, i: usize) -> f64 {
        self.runs.get(i).map_or(0.0, long)
    }

    /// The same with the darts in it closed.
    pub fn bare(&self, i: usize) -> f64 {
        crate::book::shape::torso::bare(&self.line(), &self.run(i))
    }

    /// The shoulder is drawn anew: that can't be with a dart in it.
    pub fn plain_shoulder(&self) -> Res<()> {
        if (self.bare(SHOULDER) - self.long(SHOULDER)).abs() > 1e-6 {
            return Err("There is an open dart in the shoulder: turn it to another place first".into());
        }
        Ok(())
    }

    /// Put a new line in place of a part of the edge. Its neighbours go along with its ends, each as a whole.
    pub fn set(&mut self, i: usize, line: Line) {
        let n = self.runs.len().max(1);
        let (from, to) = (start(&line) - self.begin(i), end(&line) - self.finish(i));
        if let Some(before) = self.runs.get_mut((i + n - 1) % n).filter(|_| from.hypot() > SAME) {
            *before = shifted(before, from, true);
        }
        if let Some(after) = self.runs.get_mut((i + 1) % n).filter(|_| to.hypot() > SAME) {
            *after = shifted(after, to, false);
        }
        self.put(i, line);
    }

    /// The same without its neighbours: they get their new ends on their own.
    pub fn put(&mut self, i: usize, line: Line) {
        if let Some(r) = self.runs.get_mut(i) {
            *r = line;
        }
    }

    pub fn line(&self) -> Line {
        close(&self.runs.iter().filter(|r| r.nodes.len() > 1).collect::<Vec<_>>())
    }

    /// The highest place of the notches on a part of the edge that `fits` its height.
    pub fn notch(&self, i: usize, near: f64) -> Option<Point> {
        let run = self.run(i);
        let on = self.base.given.notches.iter().map(|p| self.to * *p).filter(|p| run.nearest(*p).is_some_and(|n| n.distance < 0.3));
        on.min_by(|a, b| (a.y - near).abs().total_cmp(&(b.y - near).abs()))
    }

    /// The height of the waist: at the notch there, else where the seam comes in most, else as far down as it usually is.
    pub fn waist(&self, i: usize, under: f64) -> f64 {
        let near = under + 19.0;
        let run = self.run(i);
        let run = if start(&run).y > end(&run).y { backwards(&run) } else { run };
        let notch = self.notch(i, near).filter(|p| (p.y - near).abs() < 8.0).map(|p| p.y);
        let drawn = || crate::book::shape::torso::waist_of(&run).map(|p| p.y).filter(|y| (y - near).abs() < 9.0);
        notch.or_else(drawn).unwrap_or(near).min(end(&run).y - 1.0)
    }

    /// The tip of the dart drawn or open in the piece between these heights.
    pub fn dart(&self, from: f64, to: f64) -> Option<Point> {
        let of = &self.base.given.piece;
        let drawn = crate::split::darts(of).into_iter().map(|d| d.tip);
        let open = crate::closed::open_darts(&of.outline).into_iter().map(|d| d.tip);
        // A closed shape with two points above each other is a dart at the waist.
        let shapes = of.inner.iter().filter(|l| l.closed).filter_map(|l| l.nodes.iter().map(|n| self.to * n.p).min_by(|a, b| a.y.total_cmp(&b.y)));
        let all = drawn.chain(open).map(|p| self.to * p).chain(shapes);
        all.filter(|p| (from..to).contains(&p.y)).min_by(|a, b| a.y.total_cmp(&b.y))
    }

    /// Cut the piece into `moves` and let each go its way. Edges that were cut run on evenly, but for the darts in `open`.
    pub fn slice(&mut self, moves: Moves, open: &[Open]) -> Res<()> {
        let mut line = self.line();
        for p in moves.iter().flat_map(|(l, _)| &l.nodes) {
            if let Some(on) = line.nearest(p.p).filter(|n| n.distance < 1e-3) {
                line.insert(on.seg, on.t);
            }
        }
        let n = line.nodes.len();
        let marks: Vec<usize> = self.runs.iter().map(|r| nearest(&line, start(r))).collect();
        let areas: Vec<_> = moves.iter().map(|(l, _)| l.to_path()).collect();
        let home = |i: usize| {
            let s = line.segment(i)?;
            let m = s.eval(0.5) + right(s.eval(0.51) - s.eval(0.49)) * 0.01;
            let far = |k: &usize| moves.get(*k).and_then(|(l, _)| l.nearest(m)).map_or(f64::INFINITY, |n| n.distance);
            areas.iter().position(|a| inside(a, m)).or_else(|| (0..moves.len()).min_by(|a, b| far(a).total_cmp(&far(b))))
        };
        let homes: Vec<usize> = (0..n).map(|i| home(i).unwrap_or(0)).collect();
        let by = |i: usize| homes.get(i % n).and_then(|h| moves.get(*h)).map_or(Affine::IDENTITY, |m| m.1);
        let places: Vec<Point> = marks.iter().map(|m| by(*m) * at_node(&line, *m)).collect();
        let borders: Vec<usize> = (0..n).filter(|i| homes.get(*i) != homes.get((i + n - 1) % n)).collect();
        let mut bits: Vec<Bit> = vec![];
        for (k, a) in borders.iter().enumerate() {
            let b = borders.get((k + 1) % borders.len()).copied().unwrap_or(0);
            let now = between(&line, *a, b).turned(by(*a));
            let p = at_node(&line, b);
            let next = by(b);
            let q = next * p;
            if let Some(d) = open.iter().find(|d| d.at.distance(p) < 1e-3) {
                let from = end(&now);
                let tip = (by(*a) * d.tip).midpoint(next * d.tip);
                bits.push(Bit::new(now, Join::On));
                bits.push(Bit::new(dart(from, tip, q, d.leg)?, Join::On));
                continue;
            }
            let on = between(&line, b, (b + 1) % n).turned(next);
            let still = end(&now).distance(q) < 1e-6 && arrives(&now).cross(leaves(&on)).abs() < KINK;
            bits.push(Bit::new(now, if is_corner(&line, b) || still { Join::On } else { Join::Even }));
        }
        let made = if bits.is_empty() { line.turned(by(0)) } else { outline(&bits, REACH) };
        let marks: Vec<usize> = places.iter().map(|p| nearest(&made, *p)).collect();
        let count = made.nodes.len();
        let steps: usize = marks.iter().zip(marks.iter().cycle().skip(1)).map(|(a, b)| (b + count - a) % count).sum();
        if steps != count {
            return Err(NO_ROOM.into());
        }
        self.runs = marks.iter().zip(marks.iter().cycle().skip(1)).map(|(a, b)| between(&made, *a, *b)).collect();
        self.moves = moves;
        Ok(())
    }

    /// The notches on a stretch of the edge as it was go along with it, `by` so much.
    pub fn along(&mut self, was: &Line, by: Affine) {
        let inward = |l: &Line| {
            let whole = long(l);
            (0..=8).filter_map(|k| at(l, whole * f64::from(k) / 8.0)).collect::<Vec<_>>()
        };
        let all = inward(was);
        let side = |p: &Point| {
            let cm = far_along(was, *p);
            let v = at(was, (cm + 0.1).min(long(was))).zip(at(was, (cm - 0.1).max(0.0))).map_or(Vec2::ZERO, |(a, b)| a - b);
            right(v) * BAND
        };
        let (out, back): (Vec<Point>, Vec<Point>) = all.iter().map(|p| (*p - side(p) * 0.3, *p + side(p))).unzip();
        self.bands.push((Line::polygon(out.into_iter().chain(back.into_iter().rev())), by));
    }

    pub fn change(&self) -> Change {
        let page = |l: &Line| {
            let line = l.turned(self.to.inverse());
            if self.turned { backwards(&line) } else { line }
        };
        let old = &self.base.given.piece.outline;
        let made = restored(page(&self.line().without_doubles()), old);
        let whole = || vec![(self.base.piece.outline.clone(), Affine::IDENTITY)];
        let home = |(l, m): &(Line, Affine)| (l.turned(self.to.inverse()), self.to.inverse() * *m * self.to);
        let moves: Moves = if self.moves.is_empty() { whole() } else { self.moves.iter().map(home).collect() };
        let mut out = moved_on(&self.base, made, &moves);
        out.moved.extend(self.bands.iter().map(home).map(|(l, m)| (l.turned(m), m)));
        out
    }
}

/// The armhole, the neck or the cap that seam `i` belongs to. A side seam may go on from it almost without a corner: what ends far
/// down belongs to that.
pub fn curve(e: &Edge<'_>, i: usize, down: Vec2) -> Stretch {
    let low = |i: usize| at_node(e.line, i).to_vec2().dot(down);
    let all = 0..e.line.nodes.len();
    let (top, foot) = all.map(low).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
    e.whole_while(i, CURVE, |s| low(s.from).max(low(s.to)) < top + DEEP * (foot - top))
}

/// Which seam beside a curve is the longer one: more than 0 for the one after it.
fn neighbours(e: &Edge<'_>, curve: Stretch) -> f64 {
    e.long(e.whole(curve.beside(true), SIDE)) - e.long(e.whole(curve.beside(false), SIDE))
}

fn at_node(line: &Line, i: usize) -> Point {
    line.nodes.get(i % line.nodes.len().max(1)).map_or(Point::ZERO, |n| n.p)
}

fn nearest(line: &Line, p: Point) -> usize {
    let far = |i: &usize| at_node(line, *i).distance(p);
    (0..line.nodes.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
}

/// A dart from `a` to `b` with legs of one length, its tip on the side of `tip`.
fn dart(a: Point, tip: Point, b: Point, leg: f64) -> Res<Line> {
    let half = 0.5 * a.distance(b);
    let m = a.midpoint(b);
    let n = right(b - a);
    let n = if n.dot(tip - m) < 0.0 { -n } else { n };
    if leg <= half + 0.2 || !n.is_finite() {
        return Err("The dart is too short for what opens".into());
    }
    Ok(Line::polyline([a, m + n * (leg * leg - half * half).sqrt(), b]))
}

/// A line whose one end moves by `by`; a line that is only a point moves whole.
pub fn shifted(line: &Line, by: Vec2, last: bool) -> Line {
    if line.nodes.len() < 2 {
        return line.turned(Affine::translate(by));
    }
    if last { pulled(line, by) } else { pulled_at_start(line, by) }
}

/// The region divided by the straight line through `a` and `b`, no farther than its ends, the part with the smaller `key` first.
pub fn halves(region: &Line, a: Point, b: Point, key: impl Fn(Point) -> f64) -> Res<[Line; 2]> {
    let mut parts = divided(region.clone(), &straight(a, b));
    parts.sort_by(|p, q| key(middle(p)).total_cmp(&key(middle(q))));
    <[Line; 2]>::try_from(parts).map_err(|_| "The piece can't be cut across there. Check that you clicked the right piece".into())
}

/// How wide `region` is at the height `y`, without what lies in open darts.
pub fn wide(region: &Line, y: f64) -> f64 {
    stretches(region, y).iter().map(|[a, b]| a.distance(*b)).sum()
}

/// The widest stretch of `region` at the height `y`, from left to right.
pub fn level(region: &Line, y: f64) -> Res<[Point; 2]> {
    stretches(region, y).into_iter().max_by(|p, q| p[0].distance(p[1]).total_cmp(&q[0].distance(q[1]))).ok_or_else(|| NO_ROOM.into())
}

fn stretches(region: &Line, y: f64) -> Vec<[Point; 2]> {
    let ray = Line::polyline([(-1e3, y), (1e3, y)]);
    let mut hits = crate::split::crossings(region, &ray);
    hits.sort_by(|a, b| a.x.total_cmp(&b.x));
    let area = region.to_path();
    hits.windows(2).filter_map(|p| if let [a, b] = p { Some([*a, *b]) } else { None }).filter(|[a, b]| inside(&area, a.midpoint(*b))).collect()
}

/// The region above the height `y` and the one below it, and the ends of the cut from left to right.
pub fn across(region: &Line, y: f64) -> Res<([Line; 2], [Point; 2])> {
    let ends = level(region, y)?;
    Ok((halves(region, ends[0], ends[1], |p| p.y)?, ends))
}

/// The parts of the region above and below the height `y`, though a dart may divide them; and the ends of the cut.
pub fn all_across(region: &Line, y: f64) -> Res<(Vec<Line>, [Point; 2])> {
    let (mut open, mut done, mut ends) = (vec![region.clone()], vec![], vec![]);
    while let Some(part) = open.pop() {
        let beyond = |up: f64| part.nodes.iter().any(|n| (n.p.y - y) * up > 0.01);
        match level(&part, y).ok().filter(|_| beyond(1.0) && beyond(-1.0) && ends.len() < 12) {
            Some([a, b]) => {
                open.extend(halves(&part, a, b, |p| p.y)?);
                ends.extend([a, b]);
            }
            _ => done.push(part),
        }
    }
    ends.sort_by(|a, b| a.x.total_cmp(&b.x));
    let (Some(a), Some(b)) = (ends.first(), ends.last()) else { return Err(NO_ROOM.into()) };
    Ok((done, [*a, *b]))
}

/// The motion that takes `p` up by `high` and turns so that `q` goes up by `low`. `p` lies to the left of `q`.
pub fn tilt(p: Point, high: f64, q: Point, low: f64) -> Affine {
    let v = q - p;
    let far = v.hypot().max(1.0);
    let sine = |y: f64| (y / far).clamp(-1.0, 1.0).asin();
    Affine::translate((0.0, -high)) * Affine::rotate_about(sine(v.y + high - low) - sine(v.y), p)
}

/// The darts that are open in `run`, a part of the edge `line`: both ends of the mouth and the tip.
pub fn open_in(line: &Line, run: &Line) -> Vec<[Point; 3]> {
    let on = |p: Point| run.nearest(p).filter(|n| n.distance < 0.02).map(|_| far_along(run, p));
    let ends = |d: &crate::closed::OpenDart| {
        let (a, b, _) = (on(d.ends[0])?, on(d.ends[1])?, on(d.tip)?);
        let (a, b) = whole_dart(run, a.min(b), a.max(b));
        Some([at(run, a)?, at(run, b)?, d.tip])
    };
    crate::closed::open_darts(line).iter().filter_map(ends).collect()
}

/// `hem` with its ends moved: the `darts` that are open in it turn about their tips and stay as they are, what lies
/// between them moves by its share.
pub fn hem_moved(hem: &Line, darts: &[[Point; 3]], first: Vec2, last: Vec2) -> Res<Line> {
    let whole = long(hem);
    let mut darts: Vec<(f64, f64, Point)> = darts.iter().map(|[a, b, tip]| (far_along(hem, *a), far_along(hem, *b), *tip)).collect();
    darts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts: Vec<Line> = vec![];
    let (mut rest, mut from, mut by) = (hem.clone(), 0.0, first);
    for (a, b, tip) in darts {
        let [before, after] = cut(&rest, a - from).ok_or(NO_ROOM)?;
        let [legs, after] = cut(&after, b - a).ok_or(NO_ROOM)?;
        let (legs, more) = alike(legs, tip);
        let after = shifted(&after, more, false);
        let (p, q) = (start(&legs), end(&legs));
        let share = a / whole;
        let middle = p.midpoint(q);
        let to = middle + first * (1.0 - share) + last * share;
        let turn = Affine::rotate_about((middle - tip).cross(to - tip).atan2((middle - tip).dot(to - tip)), tip);
        parts.push(shifted(&shifted(&before, by, false), turn * p - p, true));
        parts.push(legs.turned(turn));
        (rest, from, by) = (after, b, turn * q - q);
    }
    parts.push(shifted(&shifted(&rest, by, false), last, true));
    Ok(chain(&parts.iter().collect::<Vec<_>>()))
}

/// The legs of a dart, the second one as the mirror of the first if a cut across left it a little longer or shorter; and
/// how that moved its end.
fn alike(legs: Line, tip: Point) -> (Line, Vec2) {
    let whole = long(&legs);
    let Some([first, second]) = cut(&legs, far_along(&legs, tip)) else { return (legs, Vec2::ZERO) };
    let (p, q) = (start(&first), end(&second));
    let off = long(&first) - long(&second);
    if !(1e-4..0.3).contains(&off.abs()) {
        return (legs, Vec2::ZERO);
    }
    let (v, w) = (p - tip, q - tip);
    let half = (0.5 * p.distance(q) / v.hypot().max(0.01 * whole)).clamp(0.0, 1.0).asin();
    let axis = Affine::rotate(if v.cross(w) > 0.0 { half } else { -half }) * v.to_point();
    let mirror = Affine::reflect(tip, axis.to_vec2());
    let made = chain(&[&first, &backwards(&first.turned(mirror))]);
    let by = end(&made) - q;
    (made, by)
}

/// The dart in `hem` between these places with what its legs run on in below a bend, as long as both are alike.
fn whole_dart(hem: &Line, mut a: f64, mut b: f64) -> (f64, f64) {
    let marks: Vec<f64> = hem.nodes.iter().map(|n| far_along(hem, n.p)).collect();
    let mouth = |a: f64, b: f64| at(hem, a).zip(at(hem, b)).map_or(0.0, |(p, q)| p.distance(q));
    loop {
        let up = marks.iter().copied().filter(|m| *m < a - 0.05).fold(f64::NAN, f64::max);
        let on = marks.iter().copied().filter(|m| *m > b + 0.05).fold(f64::NAN, f64::min);
        if !((a - up - on + b).abs() < 0.05 && mouth(up, on) < 1.6 * mouth(a, b)) {
            return (a, b);
        }
        (a, b) = (up, on);
    }
}

/// The line with its part beyond the height `y` moved by `by`, and what is before it led there evenly.
pub fn eased_to(line: &Line, y: f64, by: Vec2, last: bool) -> Res<Line> {
    let p = crate::book::shape::torso::level(line, y).ok_or(NO_ROOM)?;
    let [a, b] = cut(line, far_along(line, p)).ok_or(NO_ROOM)?;
    let t = Affine::translate(by);
    Ok(if last { chain(&[&shifted(&a, by, true), &b.turned(t)]) } else { chain(&[&a.turned(t), &shifted(&b, by, false)]) })
}

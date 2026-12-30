//! Half a front or back as somebody sees it: neck, shoulder, armhole, side, hem and centre, whichever way it
//! lies and however it was drawn. All of it is worked out on the same drawing: the centre on the left, upright,
//! the outline running from the top of the centre over the neck to the shoulder.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::book::arms::walk::{CURVE, Edge, SIDE, Stretch, bulge};
use crate::book::darts::shared::{Base, Res, on_cloth, replaced_segments, said};
use crate::book::{Change, Given, Inner, NO_ROOM, Taken, Work};
use crate::closed::{OpenDart, open_darts};
use crate::cut::divide_at;
use crate::lay_on::run::{between, end, far_along, long, start};
use crate::shape::{Line, SAME, backwards, inside};
use crate::split::meetings;

/// The parts of the outline, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Neck,
    Shoulder,
    Armhole,
    Side,
    Hem,
    Centre,
}

const ROLES: [Role; 6] = [Role::Neck, Role::Shoulder, Role::Armhole, Role::Side, Role::Hem, Role::Centre];

const HALF: &str = "Use half a front or back, from the centre to the side, with a neck, a shoulder, an armhole, a side seam and a hem";
pub const NO_WAIST: &str = "This side seam has no waist: click the place on it where the waist is";
/// A side that comes in by less than this has no waist (cm).
const WAISTED: f64 = 0.4;
/// The grain says which way is up when the centre is no farther from it than this (radians).
const UPRIGHT: f64 = 0.35;
/// The same for the page.
const LEVEL: f64 = 0.09;

pub struct Torso<'a> {
    pub base: Base<'a>,
    /// The outline on the common drawing, from the top of the centre on.
    pub line: Line,
    /// The points where the parts begin.
    ends: [usize; 6],
    /// From the page to the common drawing.
    pub to: Affine,
    turned: bool,
}

/// The six parts beginning with the armhole, going on to the side.
fn parts(e: &Edge<'_>, armhole: usize, after: bool) -> Option<[Stretch; 6]> {
    let mut all = vec![e.whole(armhole, CURVE)];
    for most in [SIDE, CURVE, SIDE, CURVE, CURVE] {
        let next = e.whole(all.last()?.beside(after), most);
        if all.iter().any(|s| s.has(next.first)) {
            return None;
        }
        all.push(next);
    }
    // All around, and nothing left over.
    let whole = all.last()?.beside(after) == if after { all.first()?.first } else { all.first()?.last };
    <[Stretch; 6]>::try_from(all).ok().filter(|_| whole)
}

impl<'a> Torso<'a> {
    /// The piece that was clicked for ask `i`. With `role` the click was on that part of it.
    pub fn of(w: &Work<'a>, i: usize, role: Option<Role>) -> Res<Self> {
        let (t, given) = w.taken(i).ok_or(NO_ROOM)?;
        Self::at(w, t, given, role)
    }

    pub fn at(w: &Work<'a>, t: &Taken, given: &Given, role: Option<Role>) -> Res<Self> {
        let base = Base::new(w, t.piece, &[])?;
        // The middle of the clicked seam tells more than a click near its end.
        let place = crate::book::clicks::seam_of(t, given).map_or(t.at, |s| crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length));
        Self::read(base, role.map(|r| (r, place)))
    }

    /// The piece of a click that tells nothing but the piece.
    pub fn at_page(w: &Work<'a>, t: &Taken) -> Res<Self> {
        Self::read(Base::new(w, t.piece, &[])?, None)
    }

    /// The same for an outline that `base` has once some of its darts are closed.
    pub fn read(base: Base<'a>, hint: Option<(Role, Point)>) -> Res<Self> {
        let outline = base.piece.outline.clone();
        let up = base.given.up;
        let (line, ends, to, turned) = read(&outline, up, hint)?;
        Ok(Self { base, line, ends, to, turned })
    }

    /// The same from parts that were found in another way.
    pub fn found(base: Base<'a>, (line, ends, to, turned): Read) -> Self {
        Self { base, line, ends, to, turned }
    }

    /// The same piece with these parts for its outline.
    #[must_use]
    pub fn remade(mut self, runs: &[Line; 6]) -> Self {
        self.line = crate::lay_on::run::close(&runs.iter().collect::<Vec<_>>());
        let mut at = 0;
        for (e, run) in self.ends.iter_mut().zip(runs) {
            *e = at;
            at += run.nodes.len().saturating_sub(1);
        }
        self
    }

    fn index(role: Role) -> usize {
        ROLES.iter().position(|r| *r == role).unwrap_or(0)
    }

    /// One part as an open line, with the darts in it.
    pub fn run(&self, role: Role) -> Line {
        let i = Self::index(role);
        let at = |i: usize| self.ends.get(i % 6).copied().unwrap_or(0);
        between(&self.line, at(i), at(i + 1))
    }

    /// Where a part begins.
    pub fn begin(&self, role: Role) -> Point {
        start(&self.run(role))
    }

    /// The length of a part without its darts.
    pub fn bare(&self, role: Role) -> f64 {
        bare(&self.line, &self.run(role))
    }

    /// The darts whose mouths lie in this part.
    pub fn darts(&self, role: Role) -> Vec<OpenDart> {
        let run = self.run(role);
        let on = |d: &OpenDart| {
            d.ends.iter().all(|e| run.nearest(*e).is_some_and(|n| n.distance < 0.02)) && run.nodes.iter().any(|n| n.p.distance(d.tip) < 0.02)
        };
        open_darts(&self.line).into_iter().filter(on).collect()
    }

    /// The height of the waist on the common drawing: at the place `clicked` on the side, or where it comes in most.
    pub fn waist(&self, clicked: Option<Point>) -> Res<Point> {
        let side = self.run(Role::Side);
        if let Some(p) = clicked {
            let on = side.nearest(self.to * p).filter(|n| n.distance < 3.0).ok_or("Click the waist on the side seam of the same piece")?;
            return Ok(on.p);
        }
        waist_of(&side).ok_or_else(|| NO_WAIST.into())
    }

    /// How wide the piece is at the height of `p`, from the centre on; and where the centre is there.
    pub fn width(&self, p: Point) -> Res<(Point, f64)> {
        let centre = level(&self.run(Role::Centre), p.y).ok_or("The waist lies beside the centre of this piece")?;
        Ok((centre, p.x - centre.x))
    }

    pub fn page(&self, line: &Line) -> Line {
        let line = line.turned(self.to.inverse());
        if self.turned { backwards(&line) } else { line }
    }

    /// An outline of the page on the common drawing.
    pub fn common(&self, line: &Line) -> Line {
        let line = line.turned(self.to);
        if self.turned { backwards(&line) } else { line }
    }

    /// `new`, an outline on the common drawing, back on the page. What is as it was is so to the last digit.
    pub fn outline(&self, new: &Line) -> Line {
        restored(self.page(new), &self.base.given.piece.outline)
    }

    /// The change to this outline when no part of the piece moved.
    pub fn change(&self, new: &Line) -> Change {
        let outline = self.outline(new);
        Change {
            piece: self.base.index,
            segments: replaced_segments(&outline, &self.base.given.piece.outline),
            inner: Some(self.base.inner(&outline)),
            outline: Some(outline),
            ..Change::default()
        }
    }

    /// The change to this outline when `parts` of the piece moved, each as it was on the common drawing.
    pub fn moved(&self, new: &Line, parts: &[(Line, Affine)]) -> Change {
        let outline = self.outline(new);
        let back = self.to.inverse();
        let parts: Vec<(Line, Affine)> = parts.iter().map(|(l, m)| (l.turned(back), back * *m * self.to)).collect();
        moved_on(&self.base, outline, &parts)
    }

    /// The outline on the common drawing with one part replaced; the new one has the same ends or moves those
    /// of its neighbours there.
    pub fn with(&self, new: &[(Role, Line)]) -> Line {
        let runs: Vec<Line> = ROLES.iter().map(|r| new.iter().find(|n| n.0 == *r).map_or_else(|| self.run(*r), |n| n.1.clone())).collect();
        crate::lay_on::run::close(&runs.iter().collect::<Vec<_>>())
    }
}

/// What becomes of the piece of `base` with the new `outline` when `parts` of it moved, each as it was.
pub fn moved_on(base: &Base<'_>, outline: Line, parts: &[(Line, Affine)]) -> Change {
    let old = &base.given.piece.outline;
    let ways: Vec<Affine> = parts.iter().map(|(_, m)| m.inverse()).collect();
    let mut segments = crate::book::darts::shared::origins(&outline, old, &|p| ways.iter().map(|m| *m * p).collect());
    fill(&mut segments, &outline, old, parts);
    Change {
        piece: base.index,
        segments,
        inner: Some(trimmed(inner(base.inner(&base.piece.outline), parts), &outline)),
        moved: parts.iter().filter(|(_, m)| !still(m)).map(|(l, m)| (l.turned(*m), *m)).collect(),
        outline: Some(outline),
        ..Change::default()
    }
}

fn still(m: &Affine) -> bool {
    m.as_coeffs().iter().zip(Affine::IDENTITY.as_coeffs()).all(|(a, b)| (a - b).abs() < 1e-12)
}

/// Every segment that lies on no old one takes the place of the nearest, but for the legs of darts.
fn fill(segments: &mut [Option<usize>], new: &Line, old: &Line, parts: &[(Line, Affine)]) {
    let tips: Vec<Point> = open_darts(new).into_iter().map(|d| d.tip).collect();
    for (i, s) in segments.iter_mut().enumerate().filter(|(_, s)| s.is_none()) {
        let Some(c) = new.segment(i) else { continue };
        if tips.iter().any(|t| t.distance(c.p0) < 1e-6 || t.distance(c.p3) < 1e-6) {
            continue;
        }
        let near = parts.iter().filter_map(|(_, m)| old.nearest(m.inverse() * c.eval(0.5))).min_by(|a, b| a.distance.total_cmp(&b.distance));
        *s = near.or_else(|| old.nearest(c.eval(0.5))).map(|n| n.seg);
    }
}

/// The lines on a piece whose `parts`, as they were, moved.
pub(crate) fn inner(lines: Vec<Inner>, parts: &[(Line, Affine)]) -> Vec<Inner> {
    placed(lines, parts, true)
}

/// The same for a piece that is made of these parts alone: what lies on none of them falls away.
pub(crate) fn inner_on(lines: Vec<Inner>, parts: &[(Line, Affine)]) -> Vec<Inner> {
    placed(lines, parts, false)
}

fn placed(lines: Vec<Inner>, parts: &[(Line, Affine)], all: bool) -> Vec<Inner> {
    let areas: Vec<_> = parts.iter().map(|(l, _)| l.to_path()).collect();
    let moves = parts.iter().any(|(_, m)| !still(m));
    let place = |bit: &Line| {
        let looks: Vec<Point> = bit.iter_segments().flat_map(|s| (1..8).map(move |k| s.eval(f64::from(k) / 8.0))).collect();
        let on = |i: &usize| areas.get(*i).map_or(0, |a| looks.iter().filter(|p| inside(a, **p)).count());
        (0..parts.len()).max_by_key(on).filter(|i| on(i) > 0).and_then(|i| parts.get(i)).map(|p| p.1).or(all.then_some(Affine::IDENTITY))
    };
    let mut out = vec![];
    for old in lines {
        // Only a border between parts that moved otherwise divides a line.
        let at: Vec<Point> = if moves || !all { parts.iter().flat_map(|(l, _)| meetings(&old.line, l)).collect() } else { vec![] };
        let mut made: Vec<(Line, Affine)> = vec![];
        for bit in divide_at(&old.line, &at) {
            let Some(by) = place(&bit) else { continue };
            match made.last_mut() {
                Some((last, was)) if *was == by && end(last).distance(start(&bit)) < SAME => *last = crate::lay_on::run::chain(&[last, &bit]),
                _ => made.push((bit, by)),
            }
        }
        match made.as_slice() {
            [(l, by)] if all || crate::measure::length(l) > crate::measure::length(&old.line) - 1e-6 => {
                out.push(Inner { line: old.line.turned(*by), ..old })
            }
            _ => out.extend(made.into_iter().map(|(l, by)| Inner { line: l.turned(by), from: old.from, divided: true })),
        }
    }
    out
}

/// The lines without what lies on no cloth any more.
pub(crate) fn trimmed(lines: Vec<Inner>, outline: &Line) -> Vec<Inner> {
    let area = outline.to_path();
    let on = |p: Point| inside(&area, p) || outline.nearest(p).is_some_and(|n| n.distance < 0.02);
    let mut out = vec![];
    for l in lines {
        if l.line.iter_segments().all(|s| (1..16).all(|k| on(s.eval(f64::from(k) / 16.0)))) {
            out.push(l);
        } else {
            out.extend(on_cloth(&l.line, outline).into_iter().map(|line| Inner { line, from: l.from, divided: true }));
        }
    }
    out
}

/// The points of `old` wherever `new` has them.
pub(in crate::book) fn restored(mut new: Line, old: &Line) -> Line {
    for n in &mut new.nodes {
        let Some(o) = old.nodes.iter().find(|o| o.p.distance(n.p) < 1e-9) else { continue };
        let p = n.p;
        let near = |h: Point| {
            if h == p { o.p } else { [o.h_in, o.h_out].into_iter().find(|q| q.distance(h) < 1e-9).unwrap_or(h) }
        };
        (n.h_in, n.h_out, n.p) = (near(n.h_in), near(n.h_out), o.p);
    }
    new
}

/// The length of `run`, a part of `outline`, without the legs of the darts in it.
pub fn bare(outline: &Line, run: &Line) -> f64 {
    let mut long = long(run);
    for d in open_darts(outline) {
        let at = |p: Point| run.nearest(p).filter(|n| n.distance < 0.02).is_some();
        if d.ends.iter().all(|e| at(*e)) && run.nodes.iter().any(|n| n.p.distance(d.tip) < 0.02) {
            long -= d.ends.iter().map(|e| e.distance(d.tip)).sum::<f64>();
        }
    }
    long
}

/// Where a line that runs up or down is at the height `y`; led on straight beyond its ends by a little.
pub fn level(line: &Line, y: f64) -> Option<Point> {
    let ray = Line::polyline([(-1e3, y), (1e3, y)]);
    let hits = crate::split::crossings(line, &ray);
    let touch = line.nodes.iter().map(|n| n.p).filter(|p| (p.y - y).abs() < 1e-6);
    hits.into_iter().chain(touch).next().or_else(|| {
        let ends = [start(line), end(line)];
        ends.into_iter().find(|p| (p.y - y).abs() < 1.5).map(|p| Point::new(p.x, y))
    })
}

/// The place where a side seam comes in most, from its upper end on.
pub fn waist_of(side: &Line) -> Option<Point> {
    let (a, b, whole) = (start(side), end(side), long(side));
    if whole < 8.0 {
        return None;
    }
    let v = b - a;
    let deep = |p: Point| v.cross(p - a) / v.hypot();
    let all: Vec<Point> = side.iter_segments().flat_map(|s| (0..=24).map(move |k| s.eval(f64::from(k) / 24.0))).collect();
    let within = |p: &Point| (4.0..whole - 3.0).contains(&far_along(side, *p));
    let inmost = all.iter().copied().filter(within).max_by(|p, q| deep(*p).total_cmp(&deep(*q)))?;
    let level = all.iter().copied().filter(within).min_by(|p, q| p.x.total_cmp(&q.x))?;
    // The narrowest place when both ends are wider, else the one that is farthest within the straight line.
    if level.x < a.x.min(b.x) - WAISTED { Some(level) } else { Some(inmost).filter(|p| deep(*p) > WAISTED) }
}

/// The outline on the common drawing, where each part begins, the way there from the page, and whether it was turned
/// round.
pub type Read = (Line, [usize; 6], Affine, bool);

/// The parts of `outline`. Neck and armhole, centre and side are told apart by the click and by the slope of the shoulder.
fn read(outline: &Line, up: Option<Vec2>, hint: Option<(Role, Point)>) -> Res<Read> {
    let e = Edge::of(outline);
    let n = e.at.all.len();
    let hit = hint.and_then(|(role, p)| e.at(p).map(|i| (role, i)));
    let mut best: Option<(f64, [Stretch; 6], bool)> = None;
    for i in (0..n).filter(|i| !e.at.is_leg(*i)) {
        for after in [true, false] {
            let Some(all) = parts(&e, i, after) else { continue };
            let [armhole, side, _, centre, neck, shoulder] = all;
            let of = |r: Role| match r {
                Role::Neck => neck,
                Role::Shoulder => shoulder,
                Role::Armhole => armhole,
                Role::Side => side,
                Role::Hem => all[2],
                Role::Centre => centre,
            };
            if hit.is_some_and(|(r, i)| !of(r).has(i)) || armhole.first != i {
                continue;
            }
            // Down from the neck and from the armhole.
            let run = |s: Stretch| if after { e.run(s) } else { backwards(&e.run(s)) };
            let (side, centre, shoulder) = (run(side), run(centre), run(shoulder));
            let way = |a: Point, b: Point| (b - a).normalize();
            // Centre and side run alongside, hem and shoulder across.
            let hem = run(all[2]);
            if way(start(&side), end(&side)).dot(way(end(&centre), start(&centre))) < 0.8
                || start(&shoulder).distance(end(&shoulder)) > 0.8 * long(&centre)
            {
                continue;
            }
            let down = (way(start(&side), end(&side)) + way(end(&centre), start(&centre))).normalize();
            let hollow = bulge(&e.run(armhole), outline);
            let slope = way(start(&shoulder), end(&shoulder)).dot(down);
            if !slope.is_finite() || hollow > 0.3 || slope.abs() > 0.8 || way(start(&hem), end(&hem)).dot(down).abs() > 0.6 {
                continue;
            }
            let straight = |l: &Line| if long(l) - start(l).distance(end(l)) < 0.02 { 0.1 } else { 0.0 };
            // From the neck the shoulder falls.
            let score = slope + 0.01 * (e.long(armhole) - e.long(neck)) + straight(&centre) - straight(&side);
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, all, after));
            }
        }
    }
    let (_, all, after) = best.ok_or(HALF)?;
    let [armhole, side, hem, centre, neck, shoulder] = all;
    let node = |s: Stretch| e.at.all.get(if after { s.first } else { s.last }).map_or(0, |s| if after { s.from } else { s.to });
    let count = outline.nodes.len();
    let line = if after { outline.clone() } else { backwards(outline) };
    let first = node(neck);
    let place = |i: usize| if after { i } else { (count - 1 + count - i % count) % count };
    let mut ends = [neck, shoulder, armhole, side, hem, centre].map(|s| place(node(s) % count));
    let zero = place(first % count);
    ends.iter_mut().for_each(|i| *i = (*i + count - zero) % count);
    let mut line = line;
    line.start_at(zero);
    let p = |i: usize| line.nodes.get(i).map_or(Point::ZERO, |n| n.p);
    let chord = (p(ends[5]) - p(ends[0])).normalize();
    // Without a grain up is up the page, unless the piece plainly lies aslant.
    let near = if up.is_some() { UPRIGHT } else { LEVEL };
    let grain = Some(-up.unwrap_or(Vec2::new(0.0, -1.0)).normalize()).filter(|u| u.is_finite() && u.dot(chord) > near.cos());
    let down = grain.unwrap_or(chord);
    // Out from the centre: to where the armhole is.
    let out = Vec2::new(down.y, -down.x);
    let out = if out.dot(p(ends[2]) - p(ends[0])) < 0.0 { -out } else { out };
    let k = p(ends[0]);
    let to = Affine::new([out.x, down.x, out.y, down.y, -out.dot(k.to_vec2()), -down.dot(k.to_vec2())]);
    let line = line.turned(to);
    if line.signed_area() <= 0.0 {
        return Err(HALF.into());
    }
    Ok((line, ends, to, !after))
}

/// The two halves of a line at a place on it, given by its height.
pub fn at_height(line: &Line, y: f64) -> Res<[Line; 2]> {
    let p = level(line, y).ok_or(NO_ROOM)?;
    crate::lay_on::run::cut(line, far_along(line, p)).ok_or_else(|| said(NO_ROOM))
}

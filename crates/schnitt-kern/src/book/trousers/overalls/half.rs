//! Half the front or back of an overall as somebody sees it: neck, shoulder, armhole, side, hem, inner leg seam
//! and centre. All of it is worked out on the same drawing: the centre on the left, the hem level, the outline
//! running from the top of the centre over the neck to the shoulder (cm, y down).

use kurbo::{Affine, Point, Vec2};

use crate::book::arms::walk::{Edge, Stretch};
use crate::book::darts::shared::{Base, Res};
use crate::book::shape::torso::{bare, moved_on};
use crate::book::{Change, NO_ROOM, Part, Work};
use crate::closed::{OpenDart, open_darts};
use crate::lay_on::run::{between, end, long, start};
use crate::shape::{Line, backwards, crosses_itself};
use crate::split::darts;

/// The parts of the outline, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edges {
    Neck,
    Shoulder,
    Armhole,
    Side,
    Hem,
    Inseam,
    Centre,
}

const ORDER: [Edges; 7] = [Edges::Neck, Edges::Shoulder, Edges::Armhole, Edges::Side, Edges::Hem, Edges::Inseam, Edges::Centre];

const HALF: &str = "Use half the front or back of an overall in one piece, from the neck down to the hem of the leg";
/// Two edges meet at a corner when they bend by more than this (degrees).
const CORNER: f64 = 28.0;
/// A drawing wider than this is no dart (cm).
const WIDEST: f64 = 12.0;

/// Parts of a piece as they were on the common drawing, and how each of them moved there.
pub type Moves = Vec<(Line, Affine)>;

/// A dart drawn at the waist: its upper and lower tip, and its legs at the waist, the one at the centre first.
#[derive(Clone, Copy, Debug)]
pub struct Diamond {
    pub up: Point,
    pub low: Point,
    pub at: [Point; 2],
}

pub struct Half<'a> {
    pub base: Base<'a>,
    pub line: Line,
    ends: [usize; 7],
    /// From the page to the common drawing.
    pub to: Affine,
    turned: bool,
    /// The dart at the waist, and its lines on the piece.
    pub waist: Option<(Diamond, Vec<Line>)>,
}

fn parts(e: &Edge<'_>, neck: usize, after: bool) -> Option<[Stretch; 7]> {
    let mut all = vec![e.whole(neck, CORNER)];
    for _ in 1..7 {
        let next = e.whole(all.last()?.beside(after), CORNER);
        if all.iter().any(|s| s.has(next.first)) {
            return None;
        }
        all.push(next);
    }
    let whole = all.last()?.beside(after) == if after { all.first()?.first } else { all.first()?.last };
    <[Stretch; 7]>::try_from(all).ok().filter(|_| whole)
}

/// How well these edges fit an overall; none when they don't.
fn score(e: &Edge<'_>, all: &[Stretch; 7], after: bool) -> Option<f64> {
    let run = |i: usize| all.get(i).map(|s| if after { e.run(*s) } else { backwards(&e.run(*s)) });
    let [neck, shoulder, armhole, side, hem, inseam, centre] = [run(0)?, run(1)?, run(2)?, run(3)?, run(4)?, run(5)?, run(6)?];
    let way = |l: &Line| (end(l) - start(l)).normalize();
    let chord = |l: &Line| start(l).distance(end(l));
    let straight = |l: &Line| long(l) < 1.004 * chord(l);
    let x = -way(&hem);
    let mut y = Vec2::new(-x.y, x.x);
    if (start(&neck) - start(&hem)).dot(y) > 0.0 {
        y = -y;
    }
    let down = |l: &Line| way(l).dot(y);
    let fits = straight(&hem)
        && chord(&hem) > 6.0
        && down(&side) > 0.9
        && down(&inseam) < -0.9
        && down(&centre) < -0.7
        && down(&armhole) > 0.3
        && way(&neck).dot(x) > 0.2
        && way(&shoulder).dot(x) > 0.3
        && all.get(1).is_some_and(|s| e.long(*s) < 0.35 * chord(&inseam))
        // The side goes on up beside the body, the inner seam ends at the crotch.
        && chord(&side) > chord(&inseam)
        && (end(&side) - end(&hem)).dot(x) > 0.0
        && (end(&armhole) - start(&neck)).dot(x) > 0.0
        && chord(&armhole) > 5.0;
    fits.then(|| chord(&inseam) + chord(&side))
}

/// Told when [`strap`] had to move it.
pub const NEARER: &str = "The shoulder is a little short: the strap begins nearer to the neck and ends at the armhole";
/// A strap that reaches over the shoulder by no more than this moves towards the neck (cm).
const OVER: f64 = 1.0;

/// Where the strap begins on a shoulder of this length, and whether that is nearer to the neck than asked for.
pub fn strap(w: &Work<'_>, shoulder: f64) -> Res<(f64, bool)> {
    let from = w.get("strapFrom");
    let over = from + w.get("strapWide") - shoulder;
    if over < 1e-6 {
        return Ok((from, false));
    }
    if over > OVER || from - over < 0.0 { Err("The shoulder is too short for this strap".into()) } else { Ok((from - over, true)) }
}

impl<'a> Half<'a> {
    /// The piece clicked for the ask `i`. `role` says which of its edges the click is on.
    pub fn of(w: &Work<'a>, i: usize, role: Edges, wrong: &str) -> Res<Self> {
        let (t, given) = w.taken(i).ok_or(HALF)?;
        let base = Base::new(w, t.piece, &[])?;
        let half = Self::read(base)?;
        let on = crate::book::clicks::seam_of(t, given).map_or(t.at, |s| crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length));
        let near = |r: Edges| half.run(r).nearest(half.to * on).map_or(f64::INFINITY, |n| n.distance);
        if near(role) > 0.02 { Err(wrong.into()) } else { Ok(half) }
    }

    fn read(base: Base<'a>) -> Res<Self> {
        let outline = &base.piece.outline;
        let e = Edge::of(outline);
        let mut best: Option<(f64, [Stretch; 7], bool)> = None;
        for i in (0..e.at.all.len()).filter(|i| !e.at.is_leg(*i)) {
            for after in [true, false] {
                let Some(all) = parts(&e, i, after).filter(|a| a.first().is_some_and(|s| s.first == i)) else { continue };
                let Some(s) = score(&e, &all, after) else { continue };
                if best.as_ref().is_none_or(|b| s > b.0) {
                    best = Some((s, all, after));
                }
            }
        }
        let (_, all, after) = best.ok_or(HALF)?;
        let count = outline.nodes.len();
        let node = |s: &Stretch| {
            let i = e.at.all.get(if after { s.first } else { s.last }).map_or(0, |s| if after { s.from } else { s.to }) % count;
            if after { i } else { count - 1 - i }
        };
        let mut ends = [0; 7];
        for (to, s) in ends.iter_mut().zip(&all) {
            *to = node(s);
        }
        let mut line = if after { outline.clone() } else { backwards(outline) };
        let zero = ends.first().copied().unwrap_or(0);
        line.start_at(zero);
        ends.iter_mut().for_each(|i| *i = (*i + count - zero) % count);
        let p = |i: usize| ends.get(i).and_then(|i| line.nodes.get(*i)).map_or(Point::ZERO, |n| n.p);
        let x = (p(4) - p(5)).normalize();
        let mut y = Vec2::new(-x.y, x.x);
        if (p(0) - p(4)).dot(y) > 0.0 {
            y = -y;
        }
        let o = p(0).to_vec2();
        let to = Affine::new([x.x, y.x, x.y, y.y, -o.dot(x), -o.dot(y)]);
        let line = line.turned(to);
        if line.signed_area() <= 0.0 {
            return Err(HALF.into());
        }
        let mut half = Self { base, line, ends, to, turned: !after, waist: None };
        half.waist = half.diamond();
        Ok(half)
    }

    /// The widest dart drawn within the piece that has a tip above and one below, and the lines it is drawn with.
    fn diamond(&self) -> Option<(Diamond, Vec<Line>)> {
        let drawn = &self.base.given.piece;
        let of = |d: &crate::split::Dart| {
            let (a, b) = (self.to * d.tip, self.to * d.other?);
            let (up, low) = if a.y < b.y { (a, b) } else { (b, a) };
            let axis = (low - up).normalize();
            // The farthest place of a leg from the line between the tips.
            let widest = |l: &Line| {
                let l = l.turned(self.to);
                let far = |p: Point| axis.cross(p - up).abs();
                let most = l.nodes.iter().map(|n| far(n.p)).fold(0.0, f64::max);
                // With more length at the waist two points are as far out: the waist is between them.
                let all: Vec<Point> = l.nodes.iter().map(|n| n.p).filter(|p| far(*p) > 0.9 * most).collect();
                Some(all.first()?.midpoint(*all.last()?))
            };
            let [one, two] = &d.legs;
            let mut at = [widest(one)?, widest(two)?];
            at.sort_by(|p, q| p.x.total_cmp(&q.x));
            let wide = at[0].distance(at[1]);
            let on = |l: &&Line| {
                let near = |p: Point| d.legs.iter().any(|leg| leg.nearest(p).is_some_and(|n| n.distance < 0.02));
                l.iter_segments().all(|s| near(s.p0) && near(s.p3) && near(kurbo::ParamCurve::eval(&s, 0.5)))
            };
            let lines = drawn.inner.iter().filter(on).cloned().collect();
            (wide < WIDEST && low.y - up.y > 6.0).then_some((wide, Diamond { up, low, at }, lines))
        };
        darts(drawn).iter().filter_map(of).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, d, lines)| (d, lines))
    }

    /// The same piece without the lines of the dart at its waist, which is told.
    pub fn without_waist(mut self, w: &Work<'a>) -> Res<(Self, Option<Diamond>)> {
        let Some((d, lines)) = self.waist.take() else { return Ok((self, None)) };
        self.base = Base::new(w, self.base.index, &lines)?;
        Ok((self, Some(d)))
    }

    /// One edge as an open line, with the darts in it.
    pub fn run(&self, e: Edges) -> Line {
        let i = ORDER.iter().position(|r| *r == e).unwrap_or(0);
        let at = |i: usize| self.ends.get(i % 7).copied().unwrap_or(0);
        between(&self.line, at(i), at(i + 1))
    }

    /// The length of an edge without its darts.
    pub fn bare(&self, e: Edges) -> f64 {
        bare(&self.line, &self.run(e))
    }

    pub fn darts(&self) -> Vec<OpenDart> {
        open_darts(&self.line)
    }

    pub fn page(&self, line: &Line) -> Line {
        let line = line.turned(self.to.inverse());
        if self.turned { backwards(&line) } else { line }
    }

    fn moves(&self, moves: &Moves) -> Moves {
        let home = self.to.inverse();
        moves.iter().map(|(l, m)| (l.turned(home), home * *m * self.to)).collect()
    }

    /// What becomes of the piece with the new outline.
    pub fn change(&self, new: &Line, moves: &Moves) -> Res<Change> {
        if crosses_itself(new) {
            return Err(NO_ROOM.into());
        }
        Ok(moved_on(&self.base, self.page(new), &self.moves(moves)))
    }

    /// The new part `name`, cut out of the piece.
    pub fn part(&self, name: &str, new: &Line, moves: &Moves) -> Res<Part> {
        let c = self.change(new, moves)?;
        let line = self.page(new);
        let ways: Vec<Affine> = self.moves(moves).iter().map(|m| m.1.inverse()).collect();
        let lines = c.inner.into_iter().flatten().map(|i| crate::book::darts::shared::kept(i.line)).collect();
        let mut part = self.base.part(name, line, lines, &|p| ways.iter().map(|m| *m * p).collect());
        let down = self.to.inverse() * Point::new(0.0, 1.0) - self.to.inverse() * Point::ZERO;
        (part.count, part.grain) = (2, Some((crate::book::clicks::within(&part.outline), down)));
        Ok(part)
    }
}

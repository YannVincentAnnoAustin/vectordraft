//! Darts that lie across a whole front: all darts are closed, and the front opens along two curved lines
//! from any places of the edge to the bust points, or the second line ends on the first.

use kurbo::{Point, Vec2};

use super::super::{Outcome, Unit, Work};
use super::shared::{Base, ONE_TIP, Res, dart_near, kept, on_cloth};
use super::turning::{Turning, bare, leg_lengths, shortened};
use crate::closed::{Closed, OpenDart, Shut, open_darts};
use crate::measure::length;
use crate::shape::{Line, Node, Piece, crosses_itself, inside};
use crate::split::crossings;

/// What the curve's 100 percent are of the way.
const BOW: f64 = 0.3;

/// A line from `a` to the tip `t`, bent up the page when `curve` is more than 0.
fn curved(a: Point, t: Point, up: Vec2, curve: f64) -> Line {
    let v = t - a;
    let n = Vec2::new(-v.y, v.x);
    let n = if n.dot(up) < 0.0 { -n } else { n } * (BOW * curve);
    Line { nodes: vec![Node::new(a, a, a.lerp(t, 0.35) + n), Node::new(t, a.lerp(t, 0.7) + n, t)], closed: false }
}

/// The piece with its darts closed so that it opens beside `lines`, which are asked of the closed piece.
fn closed(piece: &Piece, darts: &[OpenDart], two: [Point; 2], hold: Option<Point>, lines: &dyn Fn(&Closed) -> Vec<Line>) -> Res<Closed> {
    let edge = piece.outline.iter_segments().flat_map(|s| [0.5, 0.2, 0.8].map(|t| kurbo::ParamCurve::eval(&s, t)));
    let legs = |p: &Point| darts.iter().any(|d| Line::polyline([d.ends[0], d.tip, d.ends[1]]).nearest(*p).is_some_and(|n| n.distance < 0.1));
    let places: Vec<Point> = edge.filter(|p| !legs(p)).collect();
    let mut all: Vec<Option<Point>> = vec![None];
    all.extend(places.into_iter().map(Some));
    let good = |to: [Option<Point>; 2]| {
        let own = |d: &OpenDart| to[usize::from(d.tip.distance(two[0]) >= ONE_TIP)];
        let shuts: Vec<Shut> = darts.iter().map(|d| Shut { dart: *d, to: own(d) }).collect();
        let c = Closed::plan(piece, &shuts, hold).ok()?;
        let lines = lines(&c);
        let tips = two.map(|t| c.to_closed(t));
        // They touch the edge where they begin and at the tips, and nowhere else.
        let free = |l: &Line| {
            let begins = l.nodes.first().map(|n| n.p);
            crossings(l, &c.piece.outline).iter().all(|p| begins.is_some_and(|b| b.distance(*p) < 0.05) || tips.iter().any(|t| t.distance(*p) < 0.01))
        };
        lines.iter().all(free).then_some(c)
    };
    let pairs = all.iter().flat_map(|a| all.iter().map(move |b| [*a, *b]));
    pairs.into_iter().find_map(good).ok_or_else(|| "These lines cross the edge or each other: choose other places or another curve".into())
}

pub fn cross(w: &Work<'_>) -> Res<Outcome> {
    let (Some((a, _)), Some((b, _)), Some((p, _))) = (w.taken(0), w.taken(1), w.taken(2)) else { return Err(super::super::NO_ROOM.into()) };
    let q = w.taken(3).map(|(t, _)| t);
    if [b.piece, p.piece].iter().chain(q.map(|q| &q.piece)).any(|i| *i != a.piece) {
        return Err("Click everything on the same whole front".into());
    }
    let base = Base::new(w, a.piece, &[])?;
    let piece = &base.piece;
    let two = [dart_near(piece, a.at)?.tip, dart_near(piece, b.at)?.tip];
    if two[0].distance(two[1]) < ONE_TIP {
        return Err("Click a dart of each bust point: unfold a half front first".into());
    }
    let darts: Vec<OpenDart> = open_darts(&piece.outline).into_iter().filter(|d| two.iter().any(|t| t.distance(d.tip) < ONE_TIP)).collect();
    let hold = Some(two[0].midpoint(two[1])).filter(|p| inside(&piece.outline.to_path(), *p));
    let edge = |p: Point| piece.outline.nearest(p).map_or(p, |n| n.p);
    let starts = (edge(p.at), q.map(|q| edge(q.at)));
    // Up is where the neck is: the shorter way across the front lies there.
    let up = up(piece, two);
    let bow = 0.01 * w.get("curve");
    let lines = |c: &Closed| {
        let [s, t] = two.map(|t| c.to_closed(t));
        let first = curved(c.to_closed(starts.0), s, up, bow);
        let second = match starts.1 {
            Some(q) => curved(c.to_closed(q), t, up, bow),
            None => {
                let on = first.nodes.first().zip(first.segment(0)).map_or(s, |(_, l)| kurbo::ParamCurve::eval(&l, 0.01 * w.get("at")));
                curved(on, t, up, bow)
            }
        };
        vec![first, second]
    };
    let c = closed(piece, &darts, two, hold, &|c| {
        let mut all = lines(c);
        // One that ends on the first line has no place on the edge yet.
        if starts.1.is_none() {
            all.truncate(1);
        }
        all
    })?;
    let drawn = lines(&c);
    let [first, second] = drawn.as_slice() else { return Err(super::super::NO_ROOM.into()) };
    let meet = crossings(first, second).into_iter().any(|p| second.nodes.first().is_some_and(|n| n.p.distance(p) > 0.01));
    if meet {
        return Err("These lines cross the edge or each other: choose other places or another curve".into());
    }
    let [s, t] = two.map(|t| c.to_closed(t));
    let inner = c.inner.iter().filter(|i| i.from.is_some()).map(|i| i.line.clone()).collect();
    let mut now = Turning::of(Piece { outline: c.piece.outline.clone(), inner }, hold);
    let opening =
        |now: &Turning, tip: Point| open_darts(&now.piece.outline).into_iter().find(|d| d.tip.distance(tip) < 1e-5).ok_or(super::super::NO_ROOM);
    let short = w.get("short");
    let one = now.open(&opening(&now, s)?, first, 1.0)?.0;
    let (outline, one) = shortened(&now.piece.outline, &[(one, short)])?;
    let long = one.first().map_or([0.0; 2], |d| leg_lengths(&outline, d));
    now.piece.outline = outline;
    // The second line goes along with the part it lies on.
    let by = now.motion_at(t);
    let other = now.open(&opening(&now, by * t)?, &second.turned(by), 1.0)?.0;
    let (outline, other) = shortened(&now.piece.outline, &[(other, short)])?;
    let longs = [long, other.first().map_or([0.0; 2], |d| leg_lengths(&outline, d))];
    if crosses_itself(&outline) {
        return Err(super::super::NO_ROOM.into());
    }
    let mut out = Outcome::default();
    out.say("Edge without the darts before", bare(&piece.outline, &[]), Unit::Cm);
    out.say("Edge without the darts after", length(&outline) - longs.iter().flatten().sum::<f64>(), Unit::Cm);
    for (long, [a, b]) in longs
        .iter()
        .zip([["One leg of the first dart", "Other leg of the first dart"], ["One leg of the second dart", "Other leg of the second dart"]])
    {
        out.say(a, long[0], Unit::Cm);
        out.say(b, long[1], Unit::Cm);
    }
    let back = |p: Point| now.back(p).into_iter().flat_map(|q| [c.to_open(q).unwrap_or(q), q]).collect::<Vec<_>>();
    let lines = now.piece.inner.iter().flat_map(|l| on_cloth(l, &outline)).map(kept).collect();
    let mut part = base.part("Vorderteil", outline, lines, &back);
    part.count = 1;
    out.parts.push(part);
    out.notes.push("Mark the right side: this front can't be cut the other way round");
    Ok(out)
}

/// The direction from the bust points to the neck, square to the line between them.
fn up(piece: &Piece, [a, b]: [Point; 2]) -> Vec2 {
    let v = (b - a).normalize();
    let n = Vec2::new(-v.y, v.x);
    let far = |n: Vec2| {
        let ray = Line::polyline([a.midpoint(b), a.midpoint(b) + n * 300.0]);
        crossings(&ray, &piece.outline).into_iter().map(|p| p.distance(a.midpoint(b))).fold(f64::INFINITY, f64::min)
    };
    // A long front reaches farther down; on a short one the page tells.
    let (up, down) = (far(n), far(-n));
    let sure = (up - down).abs() > 25.0;
    if (sure && up < down) || (!sure && n.y < 0.0) { n } else { -n }
}

//! Seams that take up darts: over the tip of a dart, where its two parts turn together, or a little beside
//! it, where a small dart is left between the tip and the seam.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::super::{Outcome, Unit, Work};
use super::draw::lines;
use super::shared::{Base, ONE_TIP, REACH, Res, centre, dart_near, from_edge, kept, names, on_cloth, said, tips, turns};
use crate::closed::{Arm, OpenDart, hidden, open_darts, replaced};
use crate::cut::{Amount, Cut, Side};
use crate::seam::{self, Stretch, fit};
use crate::shape::{Line, Node, Piece, backwards, crosses_itself, inside};
use crate::split::{Dart, crossings, darts, moved, split, through_tips, trimmed};

/// A seam farther from a tip than this has nothing to do with its dart (cm).
const FAR: f64 = 8.0;
/// A drawn waist dart begins this near below the bust point (cm).
const BELOW: f64 = 6.0;
/// A seam that comes along a dart's leg leaves this much of the cloth beside it at the tip (radians).
const BESIDE: f64 = 0.03;
/// The most that both sides of a seam may differ to be evened out (cm).
const EVEN: f64 = 1.0;

/// One of the two pieces while it is made.
struct Half {
    outline: Line,
    inner: Vec<Line>,
    /// Where the seam ends and begins, and about how long it is.
    ends: [Point; 2],
    about: f64,
    /// The seam goes on along the leg of a dart for as long.
    tail: f64,
}

/// A seam to make: from where it begins, and how it is rounded.
struct Plan {
    line: Line,
    /// The dart whose legs it follows from the line's end on.
    into: Option<OpenDart>,
    near: f64,
    round: f64,
}

struct Made {
    halves: [Half; 2],
    /// The tip, and the darts that were there.
    tip: Point,
    darts: Vec<OpenDart>,
    closed: usize,
    /// How wide the small darts are at the seam.
    small: f64,
    evened: f64,
}

/// The stretch of `outline` between two of its points that is about `about` long.
fn run(outline: &Line, [a, b]: [Point; 2], about: f64) -> Option<Stretch> {
    let at = |p: Point| (0..outline.nodes.len()).filter(move |i| outline.nodes.get(*i).is_some_and(|n| n.p.distance(p) < 1e-5));
    let both = at(a).flat_map(|i| at(b).flat_map(move |k| [Stretch { from: i, to: k }, Stretch { from: k, to: i }])).filter(|s| s.from != s.to);
    both.min_by(|x, y| (seam::length(outline, *x) - about).abs().total_cmp(&(seam::length(outline, *y) - about).abs()))
}

impl Half {
    fn seam(&self) -> f64 {
        run(&self.outline, self.ends, self.about).map_or(0.0, |s| seam::length(&self.outline, s))
    }

    /// Make the seam `long` by moving its beginning.
    fn fit(&mut self, long: f64) -> Option<()> {
        let s = run(&self.outline, self.ends, self.about)?;
        let begins = self.outline.nodes.get(s.to)?.p.distance(self.ends[1]) < 1e-5;
        let made = fit(&self.outline, s, begins, long).ok()?;
        let n = made.line.nodes.len();
        self.ends[1] = made.line.nodes.get(if begins { made.stretch.to } else { made.stretch.from } % n)?.p;
        self.outline = made.line;
        self.about = long;
        Some(())
    }

    /// Lead the seam along the leg of a dart drawn on it, on the side of this half.
    fn along(&mut self, d: &Dart) -> Res<()> {
        let area = self.outline.to_path();
        let within = |l: &&Line| {
            let mid = l.segment(l.segments() / 2).map_or(d.tip, |s| s.eval(0.5));
            inside(&area, mid) && self.outline.nearest(mid).is_some_and(|n| n.distance > 1e-3)
        };
        let Some(leg) = d.legs.iter().find(within) else { return Ok(()) };
        let straight = d.other.map_or(0.0, |o| o.distance(d.tip));
        self.outline = replaced(&self.outline, leg, 0.05).map_err(said)?;
        self.about += crate::measure::length(leg) - straight;
        Ok(())
    }
}

/// `line` led through the tips nearer to it than `near`.
fn snapped(piece: &Piece, line: &Line, near: f64, drawn: &[Dart]) -> Line {
    let mut line = through_tips(piece, line, drawn, near);
    for t in tips(&open_darts(&piece.outline)) {
        let Some(at) = line.nearest(t).filter(|n| n.distance < near) else { continue };
        if let Some(n) = line.insert(at.seg, at.t).and_then(|i| line.nodes.get_mut(i)) {
            *n = moved(*n, t);
        }
    }
    line
}

/// The dart at the tip that `line`, which ends there, runs through: it comes over the open wedge.
fn into(line: &Line, darts: &[OpenDart]) -> Option<OpenDart> {
    let tip = line.nodes.last()?.p;
    let s = line.segment(line.segments().checked_sub(1)?)?;
    let v = [s.p2, s.p1, s.p0].into_iter().map(|p| p - tip).find(|v| v.hypot() > 1e-3)?;
    darts.iter().copied().find(|d| {
        let (a, b) = (d.ends[0] - tip, d.ends[1] - tip);
        a.cross(v) * a.cross(b) >= -1e-9 && b.cross(v) * b.cross(a) >= -1e-9 && v.dot(a + b) > 0.0
    })
}

/// Is `p` in the mouth of `d`, or near it?
fn in_mouth(d: &OpenDart, p: Point) -> bool {
    d.ends[0].distance(p) + d.ends[1].distance(p) < d.mouth() + 2.0 * REACH
}

/// `line`, which ends at the tip of `darts`, led beside a dart it runs over without beginning in its mouth:
/// on the cloth it can only come along the dart's leg, which closing the dart turns with it.
fn beside_wedge(line: Line, darts: &[OpenDart]) -> Line {
    let (Some(start), Some(tip)) = (line.nodes.first(), line.nodes.last().map(|n| n.p)) else { return line };
    let over = |d: &&OpenDart| d.ends.iter().any(|e| crossings(&line, &Line::polyline([*e, d.tip])).iter().any(|p| p.distance(tip) > 0.05));
    let Some(d) = darts.iter().find(over).copied().or_else(|| into(&line, darts)) else { return line };
    if in_mouth(&d, start.p) {
        return line;
    }
    let legs = d.ends.map(|e| (e - tip).normalize());
    let axis = legs[0] + legs[1];
    // The leg on the side the line comes from.
    let side = |v: Vec2| axis.cross(v);
    let leg = if side(legs[0]) * side(start.p - tip) > 0.0 { legs[0] } else { legs[1] };
    let out = Affine::rotate(BESIDE.copysign(side(leg))) * leg.to_point();
    let wedge = Line::polygon([d.ends[0], tip, d.ends[1]]).to_path();
    // From the last point that lies on the cloth on.
    let last = line.nodes.iter().rposition(|n| n.p.distance(tip) > 0.3 && !inside(&wedge, n.p)).unwrap_or(0);
    let mut nodes: Vec<Node> = line.nodes.get(..=last).unwrap_or(&[]).to_vec();
    let far = nodes.last().map_or(0.0, |n| n.p.distance(tip));
    nodes.push(Node::new(tip, tip + out.to_vec2() * 0.4 * far, tip));
    Line { nodes, closed: false }
}

/// Divide `piece` along the plan's line and take up the darts at the tip it runs over, or beside.
fn seam_over(piece: &Piece, plan: &Plan) -> Res<Made> {
    let all = open_darts(&piece.outline);
    let drawn: Vec<Dart> = darts(piece).into_iter().filter(|d| d.other.is_some()).collect();
    let line = snapped(piece, &plan.line, plan.near, &drawn);
    let far = |t: &Point| line.nearest(*t).map_or(f64::INFINITY, |n| n.distance);
    // Of the tips on the line, the one with darts that it doesn't run through.
    let at = |t: Point| all.iter().filter(|d| d.tip.distance(t) < ONE_TIP).copied().collect::<Vec<_>>();
    let on: Vec<Point> = tips(&all).into_iter().filter(|t| far(t) < 1e-3).collect();
    let parts = |t: Point| {
        let i = line.nodes.iter().position(|n| n.p.distance(t) < 1e-3)?;
        let part = |r: &[Node]| {
            let mut nodes = r.to_vec();
            nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
            nodes.last_mut().into_iter().for_each(|n| *n = n.without_out());
            Line { nodes, closed: false }
        };
        let both = [part(line.nodes.get(..=i)?), backwards(&part(line.nodes.get(i..)?))];
        Some(both.map(|l| beside_wedge(l, &at(t))))
    };
    let free = |t: &Point| {
        let ds = at(*t);
        let through = parts(*t).map_or(0, |p| p.iter().filter(|l| into(l, &ds).is_some()).count());
        ds.len() > through
    };
    if let Some(tip) = on.iter().copied().find(|t| free(t)).or(on.first().copied()) {
        let [first, last] = parts(tip).ok_or(super::super::NO_ROOM)?;
        return over_tip(piece, plan, tip, (at(tip), &all), [first, last], &drawn);
    }
    let near = tips(&all).into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|t| far(t) < FAR);
    let tip = near.ok_or("No dart ends near this line. Divide the piece with Line across Open Darts instead")?;
    beside_tip(piece, plan, &line, (tip, at(tip)), &drawn)
}

fn over_tip(piece: &Piece, plan: &Plan, tip: Point, (own, all): (Vec<OpenDart>, &[OpenDart]), parts: [Line; 2], drawn: &[Dart]) -> Res<Made> {
    let mut arms: Vec<Option<(Arm, Point)>> = vec![];
    for l in &parts {
        arms.push(if l.nodes.len() < 2 {
            None
        } else if let Some(d) = into(l, &own) {
            Some((Arm::Dart(d), d.tip))
        } else {
            let l = from_edge(&piece.outline, l).ok_or("The line must run on to the edge of the piece on both sides of the dart's tip")?;
            let start = l.nodes.first().map_or(tip, |n| n.p);
            Some((Arm::Line(l), start))
        });
    }
    // A line that ends at the tip goes on through the dart that lies opposite.
    let other = |arm: &Arm| {
        let way = match arm {
            Arm::Dart(d) => d.ends[0].midpoint(d.ends[1]) - tip,
            Arm::Line(l) => l.nodes.iter().rev().nth(1).map_or(Vec2::ZERO, |n| n.p - tip),
        };
        let axis = |d: &OpenDart| (d.ends[0].midpoint(d.ends[1]) - tip).normalize();
        let rest = own.iter().filter(|d| !matches!(arm, Arm::Dart(o) if o == *d));
        rest.min_by(|a, b| axis(a).dot(way).total_cmp(&axis(b).dot(way))).copied().filter(|d| axis(d).dot(way) < 0.0)
    };
    let [begin, on] = [arms.first().cloned().flatten(), arms.get(1).cloned().flatten()];
    let (begin, on) = match (begin, on) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) | (None, Some(a)) => {
            let d = plan.into.or_else(|| other(&a.0)).ok_or("The line must run on from the dart's tip to the edge")?;
            (a, (Arm::Dart(d), tip))
        }
        _ => return Err(super::super::NO_ROOM.into()),
    };
    let on_line = |a: &Arm, d: &Dart| matches!(a, Arm::Line(l) if d.tips().all(|t| l.nearest(t).is_some_and(|n| n.distance < 1e-3)));
    let made = |first: &Arm, last: &Arm| hidden(piece, tip, &[first.clone(), last.clone()], REACH).map_err(said);
    // The part next to the first arm stays: that is where a dart is drawn, and where the centre is.
    let mut swap = drawn.iter().any(|d| on_line(&begin.0, d));
    let mut two = if swap { made(&begin.0, &on.0)? } else { made(&on.0, &begin.0)? };
    let middle = centre(&piece.outline).map(|(p, _)| p);
    let still = |h: &[crate::closed::Hidden; 2]| {
        middle.is_none_or(|p| h.iter().any(|h| h.piece.outline.nearest(p).is_some_and(|n| (n.distance - 0.05).abs() < 1e-6)))
    };
    if !still(&two) && drawn.iter().all(|d| !on_line(&on.0, d) && !on_line(&begin.0, d)) {
        let turned = made(&begin.0, &on.0)?;
        if still(&turned) {
            (two, swap) = (turned, true);
        }
    }
    let tail = |a: &(Arm, Point)| {
        let d = all.iter().find(|d| matches!(a.0, Arm::Line(_)) && d.tip.distance(a.1) < 1e-3);
        d.map_or(0.0, |d| 0.5 * (d.ends[0].distance(d.tip) + d.ends[1].distance(d.tip)))
    };
    let tail = tail(&begin) + tail(&on);
    let closed = two.iter().map(|h| h.closed).sum();
    let mut halves = two.map(|h| {
        let end = |n: Option<&Node>| n.map_or(tip, |n| n.p);
        let (a, b) = (end(h.seam.nodes.first()), end(h.seam.nodes.last()));
        Half { about: h.length(), outline: h.piece.outline, inner: h.piece.inner, ends: if swap { [b, a] } else { [a, b] }, tail }
    });
    for h in &mut halves {
        for d in drawn.iter().filter(|d| on_line(&begin.0, d) || on_line(&on.0, d)) {
            h.along(d)?;
        }
        if plan.round > 0.0 {
            let corner = h.outline.nodes.iter().position(|n| n.p.distance(tip) < 1e-6);
            // A seam that runs straight over the tip needs no rounding.
            if let Some(line) = corner.and_then(|i| seam::round(&h.outline, i, plan.round).ok()) {
                h.outline = line;
            }
        }
    }
    let evened = even(&mut halves, middle);
    Ok(Made { halves, tip, darts: own, closed, small: 0.0, evened })
}

/// Make both sides of the seam equally long: that of the piece without the centre changes, where it begins.
fn even(halves: &mut [Half; 2], centre: Option<Point>) -> f64 {
    let long = halves.each_ref().map(Half::seam);
    let off = long[0] - long[1];
    if off.abs() < 1e-7 || off.abs() > EVEN {
        return 0.0;
    }
    let [a, b] = halves;
    let with = |h: &Half| centre.is_some_and(|p| inside(&h.outline.to_path(), p));
    let done = if with(a) || (!with(b) && long[0] < long[1]) { b.fit(long[0]) } else { a.fit(long[1]) };
    if done.is_some() { off.abs() } else { 0.0 }
}

/// The legs of a dart whose tip moved to `tip` made equally long: the shorter one goes on at the edge.
fn even_legs(halves: &mut [Half; 2], d: &OpenDart, tip: Point) -> f64 {
    let long = d.ends.map(|e| e.distance(tip));
    let k = usize::from(long[1] < long[0]);
    let off = (long[0] - long[1]).abs();
    let (Some(end), true) = (d.ends.get(k).copied(), off > 1e-7) else { return 0.0 };
    let to = end + (end - tip).normalize() * off;
    for h in halves {
        if let Some(n) = h.outline.nodes.iter_mut().find(|n| n.p.distance(end) < 1e-6) {
            *n = moved(*n, to);
            h.tail = long[1 - k];
        }
    }
    off
}

fn beside_tip(piece: &Piece, plan: &Plan, line: &Line, (tip, own): (Point, Vec<OpenDart>), drawn: &[Dart]) -> Res<Made> {
    let mut piece = piece.clone();
    let on = line.nearest(tip).ok_or(super::super::NO_ROOM)?;
    let end = |last: bool| if last { line.nodes.last() } else { line.nodes.first() }.map_or(tip, |n| n.p);
    // The dart whose legs become the seam: the line runs out over its mouth.
    let through = plan.into.or_else(|| own.iter().copied().find(|d| in_mouth(d, end(true)) || in_mouth(d, end(false))));
    let mut course = line.clone();
    let mut tail = 0.0;
    if let Some(d) = through {
        // Its tip moves onto the line, which ends there.
        let i = (0..piece.outline.nodes.len()).find(|i| {
            let n = piece.outline.nodes.len();
            let at = |k: usize| piece.outline.nodes.get(k % n).map_or(tip, |n| n.p);
            at(*i).distance(d.tip) < 1e-9 && at(i + n - 1).distance(d.ends[0]) < 1e-6 && at(i + 1).distance(d.ends[1]) < 1e-6
        });
        let i = i.ok_or("The legs of this dart have points between: let the seam run over its tip")?;
        piece.outline.nodes.get_mut(i).into_iter().for_each(|n| *n = Node::corner(on.p));
        let at = course.insert(on.seg, on.t).ok_or(super::super::NO_ROOM)?;
        let whole = course.nodes.clone();
        course.nodes = if plan.into.is_none() && in_mouth(&d, end(false)) { whole.get(at..) } else { whole.get(..=at) }.unwrap_or(&[]).to_vec();
        tail = 1.0;
    }
    let course = if through.is_some() {
        course
    } else {
        trimmed(&piece.outline, &course, REACH).ok_or("The line must run over the piece from edge to edge")?
    };
    let long = crate::measure::length(&course);
    let ends = [course.nodes.last(), course.nodes.first()].map(|n| n.map_or(tip, |n| n.p));
    // The seam begins where the line does, and at the tip of the dart it follows when there is one.
    let ends = if through.is_some() && ends[1].distance(on.p) < 1e-6 { [ends[1], ends[0]] } else { ends };
    let halves = split(&piece, &course, REACH).map_err(said)?;
    let rest: Vec<OpenDart> = own.iter().filter(|d| through != Some(**d)).copied().collect();
    let (mut small, mut closed) = (0.0, 0);
    let middle = centre(&piece.outline).map(|(p, _)| p);
    let mut out = vec![];
    for h in halves {
        let mut now = h.piece;
        let ends = ends.map(|e| now.outline.nearest(e).map_or(e, |n| n.p));
        let mut half = Half { outline: now.outline.clone(), inner: vec![], ends, about: long, tail: 0.0 };
        for d in drawn.iter().filter(|d| d.tips().all(|t| line.nearest(t).is_some_and(|n| n.distance < 1e-3))) {
            half.along(d)?;
        }
        now.outline = half.outline.clone();
        if let Some(d) = through {
            let leg = d.ends.iter().find(|e| now.outline.nodes.iter().any(|n| n.p.distance(**e) < 1e-6));
            half.tail = leg.map_or(0.0, |e| e.distance(on.p)) * tail;
        }
        // The darts that end within this half close, and open a little at the seam.
        let mut start = on.p;
        let has = now.outline.nodes.iter().any(|n| n.p.distance(tip) < 1e-6);
        for d in rest.iter().filter(|_| has) {
            let cut = Cut::plan(&now, start, tip, 1e-3).map_err(said)?;
            let stay = middle.is_some_and(|p| cut.contains(Side::A, p));
            let order = if stay { [Side::B, Side::A] } else { [Side::A, Side::B] };
            let is = |s: &Side| cut.dart(*s).is_some_and(|x| (x.angle.abs() - d.angle).abs() < 1e-6);
            let side = order.into_iter().find(is).ok_or("This dart can't be closed here")?;
            let angle = cut.angle_for(Amount::Percent(100.0), side).map_err(said)?;
            let made = cut.turn(side, angle);
            small += cut.opening(angle);
            closed += 1;
            for e in &mut half.ends {
                *e = [*e, made.by * *e].into_iter().find(|p| made.outline.nodes.iter().any(|n| n.p.distance(*p) < 1e-6)).unwrap_or(*e);
            }
            start = [start, made.by * start].into_iter().find(|p| made.outline.nearest(*p).is_some_and(|n| n.distance < 1e-6)).unwrap_or(start);
            now = made.into_piece();
        }
        (half.outline, half.inner) = (now.outline, now.inner);
        out.push(half);
    }
    let mut halves: [Half; 2] = out.try_into().map_err(|_| super::super::NO_ROOM.to_owned())?;
    let evened = through.map_or(0.0, |d| even_legs(&mut halves, &d, on.p));
    Ok(Made { halves, tip, darts: own, closed, small, evened })
}

/// The parts of a made seam, with what is to be told about them.
fn told(base: &Base<'_>, made: Made, names: [String; 2]) -> Res<Outcome> {
    let mut out = Outcome::default();
    if made.halves.iter().any(|h| crosses_itself(&h.outline)) {
        return Err(super::super::NO_ROOM.into());
    }
    let mut ways = turns(made.tip, &made.darts);
    ways.truncate(24);
    let back = |p: Point| ways.iter().map(|by| *by * p).collect::<Vec<_>>();
    for ((h, name), label) in made.halves.iter().zip(names).zip(["Seam on the first part", "Seam on the second part"]) {
        let lines = h.inner.iter().flat_map(|l| on_cloth(l, &h.outline)).map(kept).collect();
        out.parts.push(base.part(name, h.outline.clone(), lines, &back));
        // The little dart is sewn first: what it takes up is no part of the seam.
        let long = if made.small > 0.0 { h.about } else { h.seam() };
        out.say(label, long + h.tail, Unit::Cm);
    }
    out.say("Darts closed in the seam", made.closed as f64, Unit::Count);
    if made.small > 0.0 {
        out.say("Width of the small dart at the seam", made.small, Unit::Cm);
        out.notes.push("Sew the small dart at the seam first, or ease it in when it is only a few millimetres wide");
    }
    if made.evened > 1e-3 {
        out.say("Evened out at one end of the seam", made.evened, Unit::Cm);
    }
    if made.evened > 0.05 {
        out.notes.push("One side of the seam was evened out at one end: check the course of the edge there");
    }
    Ok(out)
}

/// A seam along a drawn line.
pub fn hide(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let drawn = lines(w, 1);
    let base = Base::new(w, t.piece, &drawn)?;
    let line = drawn.into_iter().next().ok_or(super::super::NO_ROOM)?;
    let plan = Plan { line, into: None, near: w.get("near"), round: w.get("round") };
    let made = seam_over(&base.piece, &plan)?;
    let names = by_place(&made);
    told(&base, made, names)
}

/// The parts by how they lie.
fn by_place(made: &Made) -> [String; 2] {
    names(&made.halves.each_ref().map(|h| h.outline.clone())).try_into().unwrap_or_default()
}

/// The part with the centre of the piece and the one beside it, else by how they lie.
fn by_centre(outline: &Line, made: &Made) -> [String; 2] {
    let Some((p, _)) = centre(outline) else { return by_place(made) };
    match made.halves.each_ref().map(|h| crate::shape::inside(&h.outline.to_path(), p)) {
        [true, false] => ["Teil Mitte", "Teil Seite"].map(str::to_owned),
        [false, true] => ["Teil Seite", "Teil Mitte"].map(str::to_owned),
        _ => by_place(made),
    }
}

/// A seam from a place on the edge over the bust point and on down.
pub fn princess(w: &Work<'_>) -> Res<Outcome> {
    let (Some((d, _)), Some((s, _))) = (w.taken(0), w.taken(1)) else { return Err(super::super::NO_ROOM.into()) };
    let base = Base::new(w, d.piece, &[])?;
    if s.piece != d.piece || w.taken(2).is_some_and(|(t, _)| t.piece != d.piece) {
        return Err("Click three places on the same piece".into());
    }
    let piece = &base.piece;
    let dart = dart_near(piece, d.at)?;
    let plan = course(piece, &dart, s.at, w.taken(2).map(|(t, _)| t.at), (0.01 * w.get("curve"), w.get("beside")))?;
    let made = seam_over(piece, &Plan { round: if w.get("beside") > 0.0 { 0.0 } else { w.get("round") }, ..plan })?;
    let names = by_centre(&piece.outline, &made);
    let made = if w.get("wide") > 0.0 { wider(piece, made, &dart, w.get("wide"), base.given.up)? } else { made };
    told(&base, made, names)
}

/// Both edges of the seam straight out to a wider hem, from the waist dart on, or over the last 20 cm.
fn wider(piece: &Piece, mut made: Made, dart: &OpenDart, by: f64, up: Option<Vec2>) -> Res<Made> {
    let down = -up.map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
    // The waist: the corners of the dart that is drawn below the bust.
    let corners: Vec<Point> = darts(piece)
        .iter()
        .filter(|d| d.other.is_some_and(|o| [o, d.tip].iter().any(|t| t.distance(dart.tip) < BELOW)))
        .flat_map(|d| d.legs.iter().flat_map(|l| l.nodes.iter().skip(1).rev().skip(1).map(|n| n.p)))
        .collect();
    for h in &mut made.halves {
        let low = usize::from((h.ends[1] - h.ends[0]).dot(down) > 0.0);
        let on = |p: &&Point| h.outline.nearest(**p).is_some_and(|n| n.distance < 0.1);
        let waist = corners.iter().find(on).copied();
        let (outline, to) = super::super::shape::legs::wider(&h.outline, down, h.ends[low], waist, by)?;
        (h.outline, h.ends[low]) = (outline, to);
    }
    Ok(made)
}

/// The first place where a ray from `p` meets the edge.
fn meets(outline: &Line, p: Point, way: Vec2) -> Option<Point> {
    let ray = Line::polyline([p, p + way * 500.0]);
    crossings(outline, &ray).into_iter().filter(|q| q.distance(p) > 0.3).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
}

/// The line of a seam that begins at `start`, runs over the tip of `dart` or `beside` it, and goes on through
/// the next dart, or straight down, or to `end`.
fn course(piece: &Piece, dart: &OpenDart, start: Point, end: Option<Point>, (curve, beside): (f64, f64)) -> Res<Plan> {
    let outline = &piece.outline;
    let tip = dart.tip;
    let axis = |d: &OpenDart| (d.ends[0].midpoint(d.ends[1]) - d.tip).normalize();
    let leg = Line::polyline([dart.ends[0], tip, dart.ends[1]]).nearest(start).is_some_and(|n| n.distance < 0.3);
    let through = leg || dart.ends[0].distance(start) + dart.ends[1].distance(start) < dart.mouth() + 0.6;
    let start = if through { dart.ends[0].midpoint(dart.ends[1]) } else { start };
    let away = tip - start;
    if away.hypot() < 1.0 {
        return Err("The seam must begin farther from the dart's tip".into());
    }
    let down = centre(outline).map_or(away.normalize(), |(_, v)| if v.dot(away) < 0.0 { -v } else { v });
    let open: Vec<OpenDart> = open_darts(outline).into_iter().filter(|d| d != dart && axis(d).dot(away) > 0.0).collect();
    let same = open.iter().find(|d| d.tip.distance(tip) < ONE_TIP).copied();
    let below = open.iter().filter(|d| d.tip.distance(tip) >= ONE_TIP && d.tip.distance(tip) < BELOW && (d.tip - tip).dot(down) > 0.0);
    let below = below.min_by(|a, b| a.tip.distance(tip).total_cmp(&b.tip.distance(tip))).copied();
    let diamond = darts(piece).into_iter().filter_map(|d| {
        let other = d.other?;
        let (near, far) = if d.tip.distance(tip) < other.distance(tip) { (d.tip, other) } else { (other, d.tip) };
        (near.distance(tip) < BELOW && (far - near).dot(down) > 0.0).then_some([near, far])
    });
    let diamond = diamond.min_by(|a, b| a[0].distance(tip).total_cmp(&b[0].distance(tip)));
    // What the seam runs through after the tip, and the direction it leaves the tip in.
    let mut on: Vec<Point> = vec![];
    let mut into = None;
    let mut near = 0.02;
    if let Some(e) = end {
        on.push(e);
    } else if let Some(d) = same {
        into = Some(d);
    } else if let Some(d) = below {
        on.push(d.tip);
        into = Some(d);
    } else if let Some([a, b]) = diamond {
        on.extend([a, b]);
        on.extend(meets(outline, b, down));
        near = 0.05;
    } else {
        on.extend(meets(outline, tip, down));
    }
    let way = match (on.first(), into) {
        (Some(p), _) if p.distance(tip) > 0.05 => (*p - tip).normalize(),
        (_, Some(d)) => axis(&d),
        _ => down,
    };
    // Beside the tip it is on the side where the seam begins.
    let side = Vec2::new(-way.y, way.x) * if Vec2::new(-way.y, way.x).dot(start - tip) < 0.0 { -1.0 } else { 1.0 };
    let over = tip + side * beside;
    if through && beside > 0.0 {
        return Err("The seam runs through this dart to its tip: beside the tip it can't begin at the dart".into());
    }
    let v = over - start;
    let level = over - way * v.dot(way);
    let round = curve * 0.55;
    // From the side it leaves the edge level; from above it goes straight for the tip.
    let share = v.cross(way).abs() / (v.cross(way).abs() + v.dot(way).abs());
    let aim = over.lerp(level, ((share - 0.25) / 0.2).clamp(0.0, 1.0));
    let (out, back) = if through || round < 1e-3 { (start, over) } else { (start.lerp(aim, round), over.lerp(level, round)) };
    let mut nodes = vec![Node::new(start, start, out), Node::new(over, back, over)];
    nodes.extend(on.into_iter().map(Node::corner));
    // Through a dart at the same tip the line ends there; one below is found by its own tip.
    let into = into.filter(|d| d.tip.distance(tip) < ONE_TIP);
    Ok(Plan { line: Line { nodes, closed: false }, into, near, round: 0.0 })
}

//! The dart at the waist of a jacket front with the slit of the pocket at its lower end: turned until it stands square on
//! the hem, or its slit put lower.

use kurbo::{Affine, Point, Vec2};

use super::body::{at as torso_at, broken, lines_meet, waist};
use crate::book::darts::shared::Res;
use crate::book::details::draw::drawn;
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Ask, Change, Field, Inner, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::closed::OpenDart;
use crate::lay_on::run::{chain, cut, end, leaves, long, pulled_at_start, start, straight};
use crate::shape::{Line, inside};
use crate::split::crossings;

const CLICK: &str = "Click the dart at the waist of a jacket front, or the slit of the pocket at its lower end";
/// Two points nearer than this are one (cm).
const ONE: f64 = 0.05;

pub fn dart_square() -> Kind {
    Kind {
        key: "dartSquare",
        label: "Turn the Waist Dart Square to the Hem",
        chapter: "Jackets",
        about: "Draws the hem square to the centre and turns the dart of the front until it stands upright on it.",
        asks: vec![Ask::one(Pick::Place, "Dart at the waist of the front"), Ask::maybe(Pick::Edge, "Waist at the side of the front")],
        fields: vec![Field::tick("dartGrain", "Draw the Grain Along the Dart", true)],
    }
}

pub fn slit_lower() -> Kind {
    Kind {
        key: "slitLower",
        label: "Put the Pocket Slit Lower",
        chapter: "Jackets",
        about: "Makes the dart of the front longer and puts the slit at its lower end lower, so that a new pocket hides it.",
        asks: vec![Ask::one(Pick::Place, "Pocket slit or dart of the front")],
        fields: vec![Field::cm("slitBy", "Slit Lower by", 5.0, 0.5, 15.0)],
    }
}

/// The dart that is drawn on a front and the slit that leads from its lower end to the side.
struct Slit {
    /// Where the side seam breaks off, and where it goes on.
    side: [Point; 2],
    /// The lower ends of the dart: the one towards the side, where the upper edge of the slit ends, and the other.
    foot: [Point; 2],
    /// The direction in which the leg at the centre arrives there.
    leg: Vec2,
    /// The slit when it is a line on the piece.
    line: Option<usize>,
    /// The dart when it is a line on the piece.
    dart: Option<usize>,
}

/// The closed lines on the piece on its common drawing, each with its number.
fn closed(t: &Torso<'_>) -> Vec<(usize, Line)> {
    t.base.given.piece.inner.iter().enumerate().filter(|(_, l)| l.closed).map(|(i, l)| (i, l.turned(t.to))).collect()
}

impl Slit {
    fn of(t: &Torso<'_>) -> Option<Self> {
        let [upper, path, lower] = broken(t)?.parts;
        let (a, b) = (end(&upper), start(&lower));
        let p = |k: usize| path.nodes.get(k).map(|n| n.p);
        if path.nodes.len() > 3 {
            // The dart is open into the slit.
            let n = path.nodes.len();
            let foot = [p(1)?, p(n - 2)?];
            return Some(Self { side: [a, b], foot, leg: foot[1] - p(n - 3)?, line: None, dart: None });
        }
        let inner = &t.base.given.piece.inner;
        let drawn = |l: &Line| [l.turned(t.to), crate::shape::backwards(&l.turned(t.to))].into_iter().find(|l| start(l).distance(b) < ONE);
        let line = inner.iter().enumerate().filter(|(_, l)| !l.closed).find_map(|(i, l)| Some((i, drawn(l)?)));
        let known = line.as_ref().map(|(_, l)| end(l));
        let tip = if path.nodes.len() == 3 { p(1) } else { None };
        let near = known.or(tip)?;
        // The dart has a point there, and the other end of the slit beside it.
        let found = closed(t).into_iter().find_map(|(i, l)| {
            let k = l.nodes.iter().position(|n| n.p.distance(near) < ONE)?;
            let n = l.nodes.len();
            let q = |k: usize| l.nodes.get(k % n).map(|n| n.p);
            // Both edges of the slit are equally long.
            let want = if known.is_some() { near.distance(b) } else { near.distance(a) };
            let other = if known.is_some() { a } else { b };
            let off = |k: usize| q(k).map_or(f64::MAX, |p| (p.distance(other) - want).abs() + 0.2 * p.distance(near));
            let j = if off(k + 1) < off(k + n - 1) { k + 1 } else { k + n - 1 };
            let (own, before) = if known.is_some() { (k, (2 * k + 2 * n - j % n) % n) } else { (j, (2 * j + 2 * n - k) % n) };
            let foot = if known.is_some() { [q(j)?, near] } else { [near, q(j)?] };
            Some(Self { side: [a, b], foot, leg: q(own)? - q(before)?, line: None, dart: Some(i) })
        });
        let line = line.map(|(i, _)| i);
        Some(found.map_or(Self { side: [a, b], foot: [near; 2], leg: Vec2::ZERO, line, dart: None }, |s| Self { line, ..s }))
    }

    /// The edges of the slit: the upper one and the lower one.
    fn edges(&self) -> [f64; 2] {
        [self.side[0].distance(self.foot[0]), self.side[1].distance(self.foot[1])]
    }
}

/// `line` with some of its points elsewhere.
fn replaced(line: &Line, new: &[(Point, Point)]) -> Line {
    let mut line = line.clone();
    for n in &mut line.nodes {
        if let Some((_, to)) = new.iter().find(|(from, _)| from.distance(n.p) < ONE) {
            *n = n.turned(Affine::translate(*to - n.p));
        }
    }
    line
}

/// The change with these lines on the piece, which are given on the common drawing, in the place of what they were.
fn with_lines(t: &Torso<'_>, mut change: Change, new: Vec<(usize, Line)>) -> Change {
    let back = t.to.inverse();
    let all = change.inner.get_or_insert_default();
    all.retain(|i| new.iter().all(|n| n.0 != i.from));
    all.extend(new.into_iter().map(|(from, l)| Inner { line: l.turned(back), from, divided: false }));
    all.sort_by_key(|i| i.from);
    change
}

/// The hem dart whose tip is at the lower end of a dart above it.
fn goes_on(t: &Torso<'_>, foot: &[Point; 2]) -> Option<OpenDart> {
    t.darts(Role::Hem).into_iter().find(|d| d.tip.distance(foot[0].midpoint(foot[1])) < 1.5)
}

pub fn run_lower(w: &Work<'_>) -> Res<Outcome> {
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, None)?;
    let s = Slit::of(&t).ok_or(CLICK)?;
    let p = t.to * taken.at;
    let own = Line::polyline([s.side[0], s.foot[0], s.foot[1], s.side[1]]);
    let dart = s.dart.and_then(|i| t.base.given.piece.inner.get(i)).map(|l| l.turned(t.to));
    let near = |l: &Line| l.nearest(p).is_some_and(|n| n.distance < 2.0);
    if !near(&own) && !dart.as_ref().is_some_and(|d| near(d) || inside(&d.to_path(), p)) {
        return Err(CLICK.into());
    }
    let by = w.get("slitBy");
    let [upper, path, lower] = broken(&t).ok_or(CLICK)?.parts;
    if by > long(&lower) - 3.0 {
        return Err("The side seam below the slit is too short for that".into());
    }
    let [strip, rest] = cut(&lower, by).ok_or(NO_ROOM)?;
    let ([a, b], [foot, inner]) = (s.side, s.foot);
    // What is cut off below the old slit goes to the side above it.
    let (u, v) = (inner - b, foot - a);
    let up = Affine::translate(a.to_vec2()) * Affine::rotate(u.cross(v).atan2(u.dot(v))) * Affine::translate(-b.to_vec2());
    let low = start(&rest);
    let leg = if s.leg.hypot() > ONE { s.leg } else { low - b };
    let new_inner = lines_meet(inner, leg, low, u).filter(|q| (*q - inner).dot(leg) > 0.0 && q.distance(inner) < by + 6.0).ok_or(NO_ROOM)?;
    let new_foot = up * new_inner;
    let above = chain(&[&upper, &strip.turned(up)]);
    // A leg goes on straight; in a slit without a dart there is one point.
    let one = foot.distance(inner) < 1e-6;
    let mut places = vec![(a, end(&above)), (b, low), (foot, new_foot)];
    if !one {
        places.push((inner, new_inner));
    }
    let path = replaced(&path, &places);
    let side = chain(&[&above, &path, &rest]);
    let mut roles = vec![(Role::Side, side)];
    if let Some(d) = goes_on(&t, &s.foot) {
        // On the middle of the mouth, so that its legs stay equal.
        let (m, way) = (d.ends[0].midpoint(d.ends[1]), (d.ends[1] - d.ends[0]).normalize());
        let new = d.tip + 0.5 * ((new_inner - inner) + (new_foot - foot));
        let new = new - way * (new - m).dot(way);
        roles.push((Role::Hem, replaced(&t.run(Role::Hem), &[(d.tip, new)])));
    }
    let new = t.with(&roles);
    let area = crate::lay_on::run::close(&[&straight(inner, b), &strip, &straight(low, new_inner), &straight(new_inner, inner)]);
    let mut lines = vec![];
    if let (Some(i), Some(d)) = (s.dart, &dart) {
        lines.push((i, replaced(d, &places)));
    }
    if let Some((i, l)) = s.line.and_then(|i| Some((i, t.base.given.piece.inner.get(i)?.turned(t.to)))) {
        lines.push((i, replaced(&l, &places)));
    }
    let change = with_lines(&t, t.moved(&new, &[(area, up)]), lines);
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("Upper edge of the slit", end(&above).distance(new_foot), Unit::Cm);
    out.say("Lower edge of the slit", low.distance(new_inner), Unit::Cm);
    out.say("Slit lower along the dart", new_inner.distance(inner), Unit::Cm);
    out.notes.push("The new pocket has to cover the slit from end to end");
    if s.dart.is_none() && one {
        out.notes.push("No dart ends at this slit: only the slit was put lower");
    }
    Ok(out)
}

pub fn run_square(w: &Work<'_>) -> Res<Outcome> {
    const FLAT: &str = "The hem of this front is not nearly straight: this works for a jacket, not for a waistcoat with a point";
    const OPEN: &str = "This dart goes on down to the hem: it can only be turned where the hem is not open";
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, None)?;
    let p = t.to * taken.at;
    let near = |l: &Line| l.nearest(p).map_or(f64::MAX, |n| if inside(&l.to_path(), p) { 0.0 } else { n.distance });
    let poly = closed(&t).into_iter().map(|(i, l)| (near(&l), i, l)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 2.0);
    let ends = |l: &Line| {
        let y = |f: fn(f64, f64) -> f64, from: f64| l.nodes.iter().map(|n| n.p.y).fold(from, f);
        let (top, low) = (y(f64::min, f64::MAX), y(f64::max, f64::MIN));
        let of = |y: f64| {
            let all: Vec<Point> = l.nodes.iter().map(|n| n.p).filter(|p| (p.y - y).abs() < 0.6).collect();
            (all.iter().map(|p| p.to_vec2()).sum::<Vec2>() / all.len().max(1) as f64).to_point()
        };
        [of(top), of(low)]
    };
    let Some((_, i, dart)) = poly else {
        let open = t.darts(Role::Hem).into_iter().any(|d| near(&Line::polygon([d.ends[0], d.tip, d.ends[1]])) < 1.5);
        return Err(if open { OPEN } else { CLICK }.into());
    };
    let [top, foot] = ends(&dart);
    if goes_on(&t, &[foot; 2]).is_some() {
        return Err(OPEN.into());
    }
    let high = waist(w, 1, &t)?.y;
    if high < top.y + 2.0 || high > foot.y - 2.0 {
        return Err("The waist does not cross this dart: click the waist on the side seam".into());
    }
    let across: Vec<Point> = crossings(&dart, &Line::polyline([(-1e3, high), (1e3, high)]));
    let middle = (across.iter().map(|p| p.to_vec2()).sum::<Vec2>() / across.len().max(1) as f64).to_point();
    // The hem from the lower end of the side square to the centre.
    let (hem, centre) = (t.run(Role::Hem), t.run(Role::Centre));
    let down = -leaves(&centre);
    let corner = start(&hem);
    let new_end = start(&centre) + down * (corner - start(&centre)).dot(down);
    let line = straight(corner, new_end);
    if hem.nodes.iter().any(|n| line.nearest(n.p).is_some_and(|q| q.distance > 4.0)) {
        return Err(FLAT.into());
    }
    let axis = foot - top;
    let angle = axis.cross(down).atan2(axis.dot(down));
    if angle.abs() > 0.35 {
        return Err("This dart lies too much aslant to be turned square to the hem".into());
    }
    let turn = Affine::rotate_about(angle, middle);
    let mut roles = vec![(Role::Hem, line.clone())];
    let first = crate::measure::seams(&centre).first().map_or(0.0, |s| s.length);
    let [low, rest] = cut(&centre, first).ok_or(NO_ROOM)?;
    roles.push((Role::Centre, chain(&[&pulled_at_start(&low, new_end - start(&centre)), &rest])));
    let mut out = Outcome::default();
    let mut lines = vec![];
    let slit = Slit::of(&t).filter(|s| s.dart == Some(i));
    let mut places = vec![];
    if let Some(s) = &slit {
        // Both edges of the slit stay equally long.
        let [upper, lower] = s.edges();
        let foot = turn * s.foot[0];
        let want = lower + s.side[0].distance(foot) - upper;
        let inner = s.side[1] + (turn * s.foot[1] - s.side[1]).normalize() * want;
        places = vec![(turn * s.foot[0], foot), (turn * s.foot[1], inner)];
        roles.push((Role::Side, replaced(&t.run(Role::Side), &[(s.foot[0], foot)])));
        if let Some((k, l)) = s.line.and_then(|k| Some((k, t.base.given.piece.inner.get(k)?.turned(t.to)))) {
            lines.push((k, replaced(&l, &[(s.foot[1], inner)])));
        }
        out.say("Upper edge of the slit", s.side[0].distance(foot), Unit::Cm);
        out.say("Lower edge of the slit", want, Unit::Cm);
    }
    lines.push((i, replaced(&dart.turned(turn), &places)));
    let mut change = with_lines(&t, t.change(&t.with(&roles)), lines);
    if w.on("dartGrain") {
        let on = line.nearest(middle).ok_or(NO_ROOM)?.p;
        let whole = on - middle;
        change.lines.push(drawn(t.page(&straight(middle + whole * 0.1, on - whole.normalize() * 1.5)), "Fadenlauf", Look::Arrow));
    }
    out.changes.push(change);
    out.say("Dart turned by", angle.to_degrees().abs(), Unit::Degrees);
    out.say("Hem at the centre higher by", (start(&centre) - new_end).dot(down), Unit::Cm);
    out.notes.push("Lay the grain of the front along the middle of the dart");
    Ok(out)
}


//! Both darts in one pleat at the centre, with a closure below it.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Bust, Moves, REACH};
use super::cuts::{dot, region};
use super::gather::noted;
use super::laid::on_change;
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::{Bit, Join, outline};
use crate::lay_on::run::{at, between, chain, close, curve, end, far_along, hit, long, right, start, straight};
use crate::pleats::{Hand, Kind as Lay, Pleat};
use crate::shape::Line;

/// The facing reaches this far up the leg of the pleat, and up the centre from the lowest point of the pleat (cm).
const UP: [f64; 2] = [4.0, 3.0];

pub fn kind() -> Kind {
    Kind {
        key: "pleatClosure",
        label: "Closure under a Centre Pleat",
        chapter: BUST,
        about: "Lays both darts in one pleat at the centre, and closes the edge below it with buttons and loops over a facing.",
        asks: vec![Ask::one(Pick::Piece, FRONT)],
        fields: vec![
            Field::cm("low", "Pleat below the Bust Point by", 8.5, 0.0, 30.0),
            Field::count("count", "Number of Buttons", 3.0, 1.0, 12.0),
            Field::cm("facing", "Facing Width", 3.0, 1.0, 8.0),
        ],
    }
}

/// The outline from the corner at `a` on to the corner at `z`.
pub fn from_to(line: &Line, a: Point, z: Point) -> Res<Line> {
    let find = |p: Point| {
        let far = |i: &usize| line.nodes.get(*i).map_or(f64::INFINITY, |n| n.p.distance(p));
        (0..line.nodes.len()).min_by(|x, y| far(x).total_cmp(&far(y))).filter(|i| far(i) < 1e-3)
    };
    Ok(between(line, find(a).ok_or(NO_ROOM)?, find(z).ok_or(NO_ROOM)?))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let ([c0, c1], tip) = (b.role(Role::Centre), b.tip);
    let probe = b.t.run(Role::Centre);
    let level = Point::new(tip.x, tip.y + w.get("low"));
    let cm = hit(&probe, level, Vec2::new(-1.0, 0.0)).ok_or("The centre ends above the pleat. Set the pleat higher")?;
    if long(&probe) - cm < UP[1] + 1.0 || cm < 3.0 {
        return Err("The pleat needs more room at the centre: at least 3 cm below it, and some above it".into());
    }
    let o = b.open(c0 + cm, c1 - 0.1)?;
    let [low, high] = o.mouth();
    let mut bits = o.bits(o.at, c1, Affine::IDENTITY, Join::On)?;
    bits.extend(o.bits(0.0, c0, Affine::IDENTITY, Join::On)?);
    bits.extend(o.bits(c0, o.at, Affine::IDENTITY, Join::On)?);
    for (a, z) in [(low, tip), (tip, high)] {
        bits.push(Bit::new(straight(a, z), Join::On));
    }
    let new = outline(&bits, REACH);
    let t = dot(tip);
    let moves: Moves = o.flat.refined(&region(&[&o.arc(o.at, c1)?, &o.arc(0.0, o.at)?, &t]), Affine::IDENTITY);
    let mut change = b.change(&new, &moves);
    let page = |p: Point| b.point_on_page(p);
    let mouth = page(low.midpoint(high));
    let foot = o.point(c0)?;
    let under = Hand::of(mouth, page(tip), page(low.lerp(foot, 0.5)));
    on_change(&mut change, &[Pleat::of_dart(mouth, Lay::OneWay { under })], page(Point::new(0.5, high.y - 1.0)))?;
    let laid = b.t.common(change.outline.as_ref().ok_or(NO_ROOM)?);

    // The edge below the pleat, upward, and the edge of the pleat on to the centre.
    let edge = straight(foot, low);
    let n = w.count("count") + 1;
    let spots: Vec<Point> = (1..n).filter_map(|k| at(&edge, long(&edge) * k as f64 / n as f64)).map(page).collect();
    change.notches.extend(&spots);
    let mut strip = facing(&b, &laid, w.get("facing"), [tip, low, high, foot])?;
    strip.notches = spots;
    let mut out = Outcome::default();
    out.say("Edge of the closure", long(&edge), Unit::Cm);
    out.say("Distance of the buttons", long(&edge) / n as f64, Unit::Cm);
    out.say("Side of the pleat", tip.distance(low), Unit::Cm);
    out.changes.push(change);
    out.parts.push(strip);
    out.notes.push("Sew the facing to the edge first, then lay the pleat. The centre above it is on the fold");
    out.notes.push("Put loops at the notches on one side and buttons on the other one");
    noted(&mut out, &b);
    Ok(out)
}

/// The facing: along the edge of the closure, and over the pleat to the centre.
fn facing(b: &Bust<'_>, laid: &Line, wide: f64, [tip, low, high, foot]: [Point; 4]) -> Res<Part> {
    let pleat = from_to(laid, low, high)?;
    let under = (0..pleat.nodes.len()).filter_map(|i| pleat.nodes.get(i)).map(|n| n.p).max_by(|a, z| a.y.total_cmp(&z.y)).ok_or(NO_ROOM)?;
    let down = (foot - low).normalize();
    // Into the piece from the edge, which runs upward along the outline.
    let into = right(-down);
    let top = under - Vec2::new(0.0, UP[1]);
    let leg = low + (tip - low).normalize() * UP[0].min(0.6 * tip.distance(low));
    let turn = low + into * wide + down * (0.5 * wide);
    if low.distance(foot) < 1.5 * wide {
        return Err("The facing is too wide for the edge below the pleat".into());
    }
    let side = from_to(laid, foot, low)?;
    let hem = {
        let cm = hit(laid, turn, down).ok_or(NO_ROOM)?;
        let on = at(laid, cm).ok_or(NO_ROOM)?;
        let before = laid.nodes.iter().position(|n| n.p.distance(foot) < 1e-3).ok_or(NO_ROOM)?;
        let mut l = laid.clone();
        l.start_at(before);
        // Along the outline up to its first point again.
        let open = Line { nodes: l.nodes.iter().copied().chain(l.nodes.first().copied()).collect(), closed: false };
        crate::lay_on::run::part(&open, far_along(&open, on), long(&open)).ok_or(NO_ROOM)?
    };
    let across = (Vec2::new(1.0, 0.0) + down).normalize();
    let upper = chain(&[&curve(top, Vec2::new(1.0, 0.0), leg, across), &curve(leg, across, turn, down), &straight(turn, start(&hem))]);
    let cut = far_along(&pleat, under);
    let below = crate::lay_on::run::part(&pleat, 0.0, cut).ok_or(NO_ROOM)?;
    let line = close(&[&upper, &hem, &side, &below, &straight(end(&below), top)]);
    let mut strip = Part::new("Beleg", b.t.page(&line));
    strip.fold = true;
    strip.grain = Some((crate::book::clicks::within(&strip.outline), b.down()));
    Ok(strip)
}

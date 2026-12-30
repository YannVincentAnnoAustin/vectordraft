//! A closure that is passed through: a slit sets the edge of the left front free, and it goes through two
//! slits in the right one.

use kurbo::{Affine, Point, Vec2};

use super::BUST;
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res, stays};
use crate::book::shape::torso::Torso;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, curve, end, hit, long, part, start, straight};
use crate::measure::seam_line;
use crate::shape::{Line, backwards};

/// Welts are this wide on either side of a slit (cm).
const WELT: f64 = 0.5;
/// The slits begin this far from the centre toward the edge (cm).
const PAST: f64 = 1.0;
/// The facing reaches this far past the slits, and this far above and below them (cm).
const AROUND: [f64; 2] = [2.0, 4.0];
/// The middle of a button lies this far from the edge (cm).
const BUTTON: f64 = 1.5;

pub fn kind() -> Kind {
    Kind {
        key: "passClosure",
        label: "Passed-Through Closure",
        chapter: BUST,
        about: "Frees the edge of the left front with a long slit and gives the right one two slits, so that the edge can be passed through them.",
        asks: vec![Ask::one(Pick::Seam, "Front edge"), Ask::maybe(Pick::Line, "Roll line of the lapel")],
        fields: vec![
            Field::cm("over", "Edge before the Centre by", 7.0, 3.0, 15.0),
            Field::cm("slit", "Width of the Long Slit", 1.0, 0.3, 3.0),
            Field::cm("long", "Its Length without a Roll Line", 28.0, 5.0, 80.0),
            Field::cm("high", "Upper Slit above the Hem by", 20.0, 3.0, 60.0),
            Field::cm("apart", "Lower Slit below It by", 6.0, 2.0, 20.0),
            Field::cm("ease", "Slits Longer than the Free Edge by", 4.0, 0.5, 10.0),
            Field::cm("facing", "Facing Width from the Edge", 14.0, 4.0, 30.0),
        ],
    }
}

/// The front with its edge upright on the left and the hem corner at the origin.
struct Upright {
    to: Affine,
    /// From the hem corner up the edge and all round, open.
    line: Line,
    tall: f64,
    turned: bool,
}

fn upright(w: &Work<'_>) -> Res<Upright> {
    let (t, given) = w.taken(0).ok_or(NO_ROOM)?;
    let outline = &given.piece.outline;
    let s = seam_of(t, given).ok_or(NO_ROOM)?;
    let edge = seam_line(outline, &s);
    if edge.nodes.iter().any(|n| straight(s.start, s.end).nearest(n.p).is_none_or(|n| n.distance > 0.3)) {
        return Err("The front edge has to be straight".into());
    }
    let up = given.up.or_else(|| {
        let page = Torso::at_page(w, t).ok()?.to.inverse();
        Some(page * Point::new(0.0, -1.0) - page * Point::ZERO)
    });
    let (mut low, mut high) = (s.start, s.end);
    if (high - low).dot(up.unwrap_or(Vec2::new(0.0, -1.0))) < 0.0 {
        std::mem::swap(&mut low, &mut high);
    }
    let way = high - low;
    let turn = Affine::rotate(-std::f64::consts::FRAC_PI_2 - way.atan2()) * Affine::translate(-low.to_vec2());
    let inner = turn * crate::book::clicks::within(outline);
    let to = if inner.x < 0.0 { Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) * turn } else { turn };
    let mut line = outline.turned(to);
    // The outline runs up the edge.
    let turned = line.signed_area() < 0.0;
    if turned {
        line = backwards(&line);
    }
    let first = line.nodes.iter().position(|n| n.p.distance(Point::ZERO) < 1e-6).ok_or(NO_ROOM)?;
    line.start_at(first);
    let nodes = line.nodes.iter().chain(line.nodes.first()).copied().collect();
    Ok(Upright { to, line: Line { nodes, closed: false }, tall: way.hypot(), turned })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let u = upright(w)?;
    let (t, _) = w.taken(0).ok_or(NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let (over, slit) = (w.get("over"), w.get("slit"));
    let free = over - slit;
    if free < 2.0 * BUTTON {
        return Err("The free edge is too narrow. Set the edge farther before the centre".into());
    }
    let hem = |x: f64| hit(&u.line, Point::new(x, -0.4 * u.tall.min(10.0)), Vec2::new(0.0, 1.0)).ok_or(NO_ROOM);
    let (inner, outer) = (hem(over)?, hem(free)?);
    let (a, z) = (at(&u.line, inner).ok_or(NO_ROOM)?, at(&u.line, outer).ok_or(NO_ROOM)?);
    let centre = straight(a, Point::new(over, a.y - 200.0));
    let long_slit = match w.taken(1).and_then(|(r, _)| r.line.as_ref()) {
        Some(roll) => {
            let roll = roll.turned(u.to);
            let (p, q) = (start(&roll), end(&roll));
            let v = (q - p).normalize();
            let cross = crate::split::crossings(&centre, &straight(p - v * 30.0, q + v * 30.0));
            a.y - cross.first().ok_or("The roll line does not cross the centre")?.y
        }
        None => w.get("long"),
    };
    let r = 0.5 * slit;
    let top = a.y - long_slit;
    let room = hit(&u.line, a - Vec2::new(0.0, 0.5), Vec2::new(0.0, -1.0)).and_then(|cm| at(&u.line, cm)).ok_or(NO_ROOM)?;
    if long_slit < 4.0 || top < room.y + 2.0 {
        return Err("The long slit does not fit into the front. Make it shorter, or the front wider before the centre".into());
    }

    // The left front: the slit is cut out of the hem and rounded at its upper end.
    let (right, left, peak) = (Point::new(over, top + r), Point::new(free, top + r), Point::new(over - r, top));
    let bow = chain(&[
        &straight(a, right),
        &curve(right, Vec2::new(0.0, -1.0), peak, Vec2::new(-1.0, 0.0)),
        &curve(peak, Vec2::new(-1.0, 0.0), left, Vec2::new(0.0, 1.0)),
        &straight(left, z),
    ]);
    let whole = long(&u.line);
    let new = close(&[&part(&u.line, 0.0, inner).ok_or(NO_ROOM)?, &bow, &part(&u.line, outer, whole).ok_or(NO_ROOM)?]);
    let page = u.to.inverse();
    let on_page = |l: &Line| l.turned(page);
    let draw = |l: &Line, name: &'static str, look: Look| Drawn { line: on_page(l), name, look };
    let middle = |top: f64| draw(&straight(a, Point::new(over, top)), "Vordere Mitte", Look::Help);
    let knob = 0.0 - u.tall + 1.0;
    let buttons = [BUTTON, 2.0 * over - BUTTON].map(|x| Point::new(x, knob));
    let button = |p: Point| {
        let v = Vec2::new(0.6, 0.0);
        [draw(&straight(p - v, p + v), "Knopf", Look::Plain), draw(&straight(p - Vec2::new(0.0, 0.6), p + Vec2::new(0.0, 0.6)), "Knopf", Look::Plain)]
    };
    let named = |name: &str, l: &Line, more: Vec<Drawn>| -> Part {
        let line = on_page(l);
        let line = if u.turned { backwards(&line) } else { line };
        let mut lines = base.lines_on(&line);
        lines.extend(more);
        let mut p = base.part(name, line, lines, &stays);
        p.grain = Some((page * Point::new(over + 2.0, a.y - 0.4 * u.tall), page * Point::new(0.0, 1.0) - page * Point::ZERO));
        p.count = 1;
        p
    };
    let one = named("Vorderteil links", &new, buttons.iter().flat_map(|p| button(*p)).collect());

    // The right front: two slits across the centre, with welts, and the facing that is wider round them.
    let from = over - PAST;
    let reach = free + w.get("ease");
    let (high, low) = (a.y - w.get("high"), a.y - w.get("high") + w.get("apart"));
    if low > -1.5 || high < room.y + 1.0 + AROUND[1].min(2.0) {
        return Err("The slits have no room between the hem and the neck. Change their height".into());
    }
    if [high, low].iter().any(|y| {
        hit(&u.line, Point::new(over + 0.1, *y), Vec2::new(1.0, 0.0)).and_then(|cm| at(&u.line, cm)).is_none_or(|p| p.x < from + reach + 1.0)
    }) {
        return Err("The front has no room for the slits. If a dart lies there, turn it to another place first".into());
    }
    let mut lines = vec![middle(room.y + 0.05)];
    for y in [high, low] {
        let (p, q) = (Point::new(from, y), Point::new(from + reach, y));
        lines.push(draw(&straight(p, q), "Durchsteckschlitz", Look::Cut));
        let v = Vec2::new(0.0, WELT);
        lines.push(draw(&Line::polygon([p - v, q - v, q + v, p + v]), "Paspel", Look::Plain));
    }
    lines.push(draw(&facing(w, &u, [high, low], from + reach + AROUND[0])?, "Belegkante", Look::Help));
    lines.extend(buttons.iter().flat_map(|p| button(*p)));
    let two = named("Vorderteil rechts", &close(&[&u.line]), lines);
    // Turned over beside the edge.
    let over_there = page * Affine::new([-1.0, 0.0, 0.0, 1.0, -4.0, 0.0]) * u.to;
    let mut out = Outcome::default();
    out.say("Width of the free edge", free, Unit::Cm);
    out.say("Length of the two slits", reach, Unit::Cm);
    out.say("Length of the long slit", long_slit, Unit::Cm);
    out.parts = vec![one, two.turned(over_there)];
    out.notes.push("Try on paper if the free edge goes through the slits before you cut them");
    out.notes.push("The front that you clicked stays as it was. The new ones are the left and the right front");
    Ok(out)
}

/// The inner edge of the facing, from the hem up, wider round the slits.
fn facing(w: &Work<'_>, u: &Upright, [high, low]: [f64; 2], wide: f64) -> Res<Line> {
    let x = w.get("facing");
    let hem = hit(&u.line, Point::new(x, -1.0), Vec2::new(0.0, 1.0)).and_then(|cm| at(&u.line, cm)).ok_or("The facing is wider than the front")?;
    let top = hit(&u.line, Point::new(x, high), Vec2::new(0.0, -1.0)).and_then(|cm| at(&u.line, cm)).ok_or("The facing is wider than the front")?;
    if x >= wide - 0.1 {
        return Ok(straight(hem, top));
    }
    let (under, above) = ((low + AROUND[1]).min(hem.y - 0.2), (high - AROUND[1]).max(top.y + 0.2));
    let up = Vec2::new(0.0, -1.0);
    let (a, b, c, d) = (Point::new(x, under), Point::new(wide, low), Point::new(wide, high), Point::new(x, above));
    let across = Vec2::new(1.0, 0.0);
    Ok(chain(&[&straight(hem, a), &curve(a, across, b, up), &straight(b, c), &curve(c, up, d, -across), &straight(d, top)]))
}

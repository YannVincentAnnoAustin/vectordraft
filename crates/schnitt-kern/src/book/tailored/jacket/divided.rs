//! A jacket without its side piece: that is shared out between the front and the back.

use kurbo::{Affine, Point, Shape, Vec2};

use super::body::{broken, half, panel, waist};
use super::hole::{How, New};
use crate::book::darts::shared::Res;
use crate::book::details::draw::{drawn, on_piece};
use crate::book::shape::star::notch;
use crate::book::shape::torso::{Role, Torso, level};
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, curve, cut, end, far_along, leaves, long, quarter, right, start, straight};
use crate::closed::open_darts;
use crate::shape::{Line, Node, backwards};
use crate::split::crossings;

/// From the waist down to the hip.
const HIP: f64 = 20.0;

pub fn no_side_panel() -> Kind {
    Kind {
        key: "noSidePanel",
        label: "Do Away with the Side Piece",
        chapter: "Jackets",
        about: "Shares the side piece of a jacket out between the front and the back, so that it has one plain side seam.",
        asks: vec![
            Ask::one(Pick::Seam, "Armhole of the front"),
            Ask::one(Pick::Seam, "Armhole of the back"),
            Ask::one(Pick::Seam, "Armhole of the side piece"),
            Ask::maybe(Pick::Edge, "Waist at the side of the front"),
        ],
        fields: vec![
            Field::cm("forward", "Side Seam Before the Middle by", 1.5, -6.0, 6.0),
            Field::cm("sideIn", "Taken In at the Waist, Each Side", 1.0, 0.0, 4.0),
            Field::cm("holeDeeper", "Armhole Deeper at the Side by", 3.0, 0.0, 8.0),
            Field::cm("holeFront", "Armhole of the Front Farther Out by", 0.8, -3.0, 5.0),
            Field::cm("holeBack", "Armhole of the Back Farther Out by", 1.2, -3.0, 5.0),
            Field::cm("bladeDart", "Dart in the Back, Width", 2.0, 0.0, 5.0),
            Field::cm("backLength", "Back Longer by", 3.0, 0.0, 12.0),
            Field::cm("slit", "Slit at the Side, Length", 22.0, 0.0, 40.0),
        ],
    }
}

/// Lays the place `a` with the direction `way` on `b` with `to`; the piece is turned over.
fn over(a: Point, way: Vec2, b: Point, to: Vec2) -> Affine {
    let flip = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let way = flip * way.to_point();
    let turn = way.to_vec2().cross(to).atan2(way.to_vec2().dot(to));
    Affine::translate(b.to_vec2()) * Affine::rotate(turn) * flip * Affine::translate(-a.to_vec2())
}

/// A seam through these places, the last stretch straight.
fn seam([top, waist, hip, hem]: [Point; 4]) -> Line {
    let v = (hip - top).normalize();
    let low = (hem - hip).normalize();
    let far = [top.distance(waist) / 3.0, waist.distance(hip) / 3.0];
    let first = (waist - v * far[0] - top).normalize();
    let mut nodes = vec![Node::new(top, top, top + first * far[0]), Node::new(waist, waist - v * far[0], waist + v * far[1])];
    if hem.distance(hip) > 1.0 {
        nodes.extend([Node::new(hip, hip - low * far[1], hip), Node::corner(hem)]);
    } else {
        nodes.push(Node::new(hem, hem - v * far[1], hem));
    }
    nodes.iter_mut().for_each(|n| n.smooth = n.h_in != n.p && n.h_out != n.p);
    Line { nodes, closed: false }
}

/// `hole` down to `far` along it, and on in one curve to `to`, where it arrives in direction `into`.
fn bowl(hole: &Line, far: f64, to: Point, into: Vec2) -> Res<Line> {
    let upper = cut(hole, far).ok_or(NO_ROOM)?[0].clone();
    let down = arrives(&upper);
    Ok(chain(&[&upper, &quarter(end(&upper), Vec2::new(down.x.max(0.0), down.y), to, into)]))
}

/// What is sewn to the old seams, laid to the front: its armhole from the front on, its seam to the back from the top on
/// and its hem from the back on.
struct Laid {
    hole: Line,
    back: Line,
    hem: Line,
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (front, back, side) = (half(w, 0, Role::Armhole)?, half(w, 1, Role::Armhole)?, panel(w, 2)?);
    let same = [(&front, &back), (&front, &side), (&back, &side)].iter().any(|(a, b)| a.base.index == b.base.index);
    if same {
        return Err("Click three pieces: the front, the back and the side piece".into());
    }
    let own = front.run(Role::Side);
    let seam_there = side.run(Role::Side);
    let lay = over(start(&seam_there), end(&seam_there) - start(&seam_there), start(&own), end(&own) - start(&own));
    let laid = Laid {
        hole: backwards(&side.run(Role::Armhole).turned(lay)),
        back: backwards(&side.run(Role::Centre).turned(lay)),
        hem: backwards(&side.run(Role::Hem).turned(lay)),
    };
    // Where the new seam runs.
    let (top, waist) = (start(&own), waist(w, 3, &front)?);
    let low = end(&own).y.min(end(&laid.back).y);
    let hip = (waist.y + HIP).min(low - 3.0);
    if hip < waist.y + 3.0 || waist.y < top.y + 6.0 {
        return Err("Click the waist on the side seam of the front".into());
    }
    let before = front.run(Role::Armhole).to_path().bounding_box().x0;
    let halfway = |y: f64| level(&laid.back, y).map(|p| 0.5 * (before + p.x) - w.get("forward")).ok_or(NO_ROOM);
    let (chest, at_hip) = (halfway(top.y)?, halfway(hip)?);
    let holes = chain(&[&front.run(Role::Armhole), &laid.hole]);
    let hems = chain(&[&laid.hem, &straight(end(&laid.hem), end(&own)), &front.run(Role::Hem)]);
    let upright = |x: f64| Line::polyline([(x, -1e3), (x, 1e3)]);
    let q = crossings(&holes, &upright(chest)).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).ok_or(NO_ROOM)?;
    let z = crossings(&hems, &upright(at_hip)).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).ok_or(NO_ROOM)?;
    let middle = chest + (at_hip - chest) * (waist.y - top.y) / (hip - top.y);
    let made = |by: f64| seam([q, Point::new(middle + by, waist.y), Point::new(at_hip, hip), z]);
    let taken = w.get("sideIn");
    let far = cut(&hems, far_along(&hems, z)).ok_or(NO_ROOM)?[0].clone();
    // The armhole of the front in one curve from its notch on, its hem in one from the side to before a dart.
    let (level_out, own_hole) = (Vec2::new(1.0, 0.0), front.run(Role::Armhole));
    let hole = bowl(&own_hole, long(&own_hole) - notch(&front), q, level_out)?;
    let old = front.run(Role::Hem);
    let free = crate::measure::seams(&old).first().map_or(0.0, |s| s.length);
    let join = cut(&old, 0.6 * free).ok_or(NO_ROOM)?[1].clone();
    let side = made(-taken);
    let hem = chain(&[&curve(z, right(arrives(&side)), start(&join), leaves(&join)), &join]);
    let how = |out: &str| How { deeper: w.get("holeDeeper"), out: Some(w.get(out)).filter(|o| *o != 0.0), ..How::default() };
    // The front, without its dart and the slit unless the dart goes on to the hem.
    let slit = broken(&front).map(|b| b.parts[1].clone());
    let (gone, slitted) = (gone(&front, slit.as_ref()), slit.is_some());
    let runs = [front.run(Role::Neck), front.run(Role::Shoulder), hole, side, hem, front.run(Role::Centre)];
    let mut front = New::of(front.remade(&runs), how("holeFront"))?;
    front.hollow()?;
    // The rest with the back, laid at the seam between them.
    let own = back.run(Role::Side);
    let on = over(start(&laid.back), end(&laid.back) - start(&laid.back), start(&own), end(&own) - start(&own));
    let hem = chain(&[&backwards(&far.turned(on)), &straight(on * end(&laid.back), end(&own)), &back.run(Role::Hem)]);
    let own_hole = back.run(Role::Armhole);
    let hole = bowl(&own_hole, long(&own_hole), on * q, level_out)?;
    let at_seam = long(&hole) - long(&own_hole);
    let runs = [back.run(Role::Neck), back.run(Role::Shoulder), hole, made(taken).turned(on), hem, back.run(Role::Centre)];
    let mut back = New::of(back.remade(&runs), How { notch: Some(at_seam), ..how("holeBack") })?;
    back.hollow()?;
    back.even_side(long(&front.side));
    let mut out = Outcome::default();
    out.say("New side seam of the front", long(&front.side), Unit::Cm);
    out.say("New side seam of the back without the slit's extra length", long(&back.side), Unit::Cm);
    let dart = blade_dart(w, &back.t, on * Point::new(middle + taken, waist.y))?;
    let before = long(&back.side);
    back.longer(w.get("backLength"))?;
    let more = long(&back.side) - before;
    let (mut f, mut b) = (front.change(), back.change());
    if let Some(inner) = f.inner.as_mut() {
        inner.retain(|i| !gone.contains(&i.from));
    }
    let slit = w.get("slit");
    if slit > 0.0 {
        let up = |new: &New<'_>, cm: f64| at(&new.side, long(&new.side) - cm).filter(|_| cm > 0.0 && cm < long(&new.side) - 3.0);
        let both = (up(&front, slit - more), up(&back, slit));
        let (Some(p), Some(q)) = both else { return Err("The slit is longer than the side seam or shorter than what is added to the back".into()) };
        f.notches.push(front.t.to.inverse() * p);
        b.notches.push(back.t.to.inverse() * q);
    }
    b.lines.extend(dart.filter(|d| b.outline.as_ref().is_some_and(|o| on_piece(o, &d.line))));
    out.say("Armhole of the front", long(&front.hole), Unit::Cm);
    out.say("Armhole of the back", long(&back.hole), Unit::Cm);
    out.changes = vec![f, b];
    out.notes.push("The side piece is no longer needed: delete it");
    if gone.is_empty() && slitted {
        out.notes.push("The dart and the pocket slit of the front are still there");
    } else if slitted {
        out.notes.push("The dart and the pocket slit of the front are gone: draw the pocket anew");
    }
    Ok(out)
}

/// The lines on the front that go with the slit of its pocket: the slit and the dart that ends there.
fn gone(front: &Torso<'_>, slit: Option<&Line>) -> Vec<usize> {
    let Some(slit) = slit.filter(|_| open_darts(&front.line).iter().all(|d| !front.darts(Role::Hem).iter().any(|h| h.tip == d.tip))) else {
        return vec![];
    };
    let touches = |l: &Line| l.turned(front.to).nodes.iter().any(|n| slit.nearest(n.p).is_some_and(|q| q.distance < 0.05));
    front.base.given.piece.inner.iter().enumerate().filter(|(_, l)| touches(l)).map(|(i, _)| i).collect()
}

/// The dart that brings the back its shape again: beside the middle of its waist.
fn blade_dart(w: &Work<'_>, back: &Torso<'_>, waist: Point) -> Res<Option<Drawn>> {
    let wide = 0.5 * w.get("bladeDart");
    if wide <= 0.0 {
        return Ok(None);
    }
    let centre = back.run(Role::Centre);
    let c = level(&centre, waist.y).ok_or(NO_ROOM)?;
    // Along the centre below the waist.
    let v = (c - start(&centre)).normalize();
    let p = Point::new(c.x + 0.5 * (waist.x - c.x) - 2.0, waist.y);
    let line = Line::polygon([p + v * 16.0, p + Vec2::new(wide, 0.0), p - v * 16.0, p - Vec2::new(wide, 0.0)]);
    let line = back.page(&line);
    Ok(Some(drawn(line, "Abnäher", Look::Plain)))
}

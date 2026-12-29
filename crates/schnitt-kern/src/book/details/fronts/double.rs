//! A double-breasted front: the wide overlap, a hem that is square to it, and the buttons mirrored at the
//! centre front.

use kurbo::{Affine, Point, Vec2};

use super::{CHAPTER, Front, HEM_SHORT};
use crate::book::details::draw::{MOVE, Res, button, hole, other};
use crate::book::details::edge::{bit, walk, way};
use crate::book::{Ask, Field, Inner, Kind, Outcome, Pick, Unit, Work};
use crate::made::curve::chain;
use crate::measure::length;
use crate::shape::{Line, Node, SAME, inside};

pub fn kind() -> Kind {
    Kind {
        key: "doubleBreasted",
        label: "Double-Breasted Front",
        chapter: CHAPTER,
        about: "A wide overlap with a hem square to it, and two rows of buttons mirrored at the centre front.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front"), Ask::maybe(Pick::Line, "Drawn waist dart that turns with the new hem")],
        fields: vec![
            Field::cm("over", "Edge before the Centre Front", 6.5, 1.0, 25.0),
            Field::count("pairs", "Pairs of Buttons", 3.0, 1.0, 10.0),
            Field::count("fasten", "Pairs with a Buttonhole, from Below", 1.0, 0.0, 10.0),
            Field::cm("low", "Lowest Button above the Hem", 28.0, 1.0, 120.0),
            Field::cm("spacing", "Distance", 12.0, 1.0, 40.0),
            Field::cm("lean", "Top Button Farther to the Side by", 5.0, -10.0, 20.0),
            Field::cm("edge", "Buttonhole from the Edge", 1.3, 0.3, 10.0),
            Field::cm("hole", "Length of a Buttonhole", 2.3, 0.5, 6.0),
            other(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut f = Front::clicked(w, (t, given))?;
    f.whole_hem()?;
    let (over, inset) = (w.get("over"), w.get("edge"));
    if inset > over - 0.3 {
        return Err("The buttonhole lies behind the centre front. Move it nearer to the edge".into());
    }
    let [neck, own, low] = f.e.sides();
    let (a, b, down, off) = (f.e.a, f.e.b, f.down, f.out);
    // Parallel to the lower end of the centre front; the hem is square to it as far as the overlap reaches.
    let (corner, turn) = (b + off * over, b - off * over);
    let top = corner - down * (b - a).dot(down);
    if (f.far - turn).dot(-off) < 1.0 {
        return Err(HEM_SHORT.into());
    }
    let level = (f.far - turn).dot(down).abs() < 1e-3;
    let hem = if level {
        Line::polyline([corner, f.far])
    } else {
        let bow = turn - off * (0.5 * (f.far - turn).dot(-off));
        let curve = Line {
            nodes: vec![Node::new(turn, turn, turn.lerp(bow, 2.0 / 3.0)), Node::new(f.far, f.far.lerp(bow, 2.0 / 3.0), f.far)],
            closed: false,
        };
        chain(&[Line::polyline([corner, turn]), curve])
    };
    let mut out = Outcome::default();
    out.say("Front edge, before", f.e.length, Unit::Cm);
    out.say("Front edge, after", top.distance(corner), Unit::Cm);
    out.say("Hem, before", length(&f.hem.0), Unit::Cm);
    out.say("Hem, after", length(&hem), Unit::Cm);
    f.e.replace(way(vec![bit(Line::polyline([a, top]), neck), bit(Line::polyline([top, corner]), own), bit(hem.clone(), low)]))?;
    let mut change = f.e.change(t.piece);
    let new = change.outline.clone().ok_or(MOVE)?;
    change.lines = f.centre(&new);
    if let Some(dart) = w.all(1).first().and_then(|t| t.line.as_ref()) {
        let by = turning(dart, &hem)?;
        let own = given.piece.inner.iter().position(|l| same(l, dart)).ok_or("The dart must be drawn on the same piece")?;
        let line = |(from, l): (usize, &Line)| Inner { line: if from == own { l.turned(by.0) } else { l.clone() }, from, divided: false };
        change.inner = Some(given.piece.inner.iter().enumerate().map(line).collect());
        out.say("Dart turned by", by.1, Unit::Degrees);
        out.notes.push("The middle of the dart is the new grain");
    }
    // Both rows, seen on the front that lies on top: the holes at its edge, the buttons mirrored behind the centre.
    let (pairs, fasten) = (w.count("pairs"), w.count("fasten").min(w.count("pairs")));
    let leans = pairs.saturating_sub(fasten.max(1));
    let region = new.to_path();
    let beside = over - inset;
    let mut set = 0;
    for k in 0..pairs {
        let on = b - down * (w.get("low") + w.get("spacing") * k as f64);
        let more = if leans > 0 { w.get("lean") * (k + 1).saturating_sub(fasten.max(1)) as f64 / leans as f64 } else { 0.0 };
        let (button_at, hole_at) = (on - off * (beside + more), on + off * beside);
        if !inside(&region, button_at) || (on - top).dot(down) < 0.5 {
            break;
        }
        change.lines.extend(button(button_at, down));
        if k < fasten {
            change.lines.push(hole(hole_at, off, w.get("hole")));
        }
        set += 1;
    }
    if set == 0 {
        return Err("There is no room for these buttons".into());
    }
    if set < pairs {
        out.notes.push("Not all buttons fit below the neck. Move them down or closer together");
    }
    out.say("Pairs of buttons", set as f64, Unit::Count);
    out.say("Button and buttonhole from the centre front", beside, Unit::Cm);
    out.notes.push("Mark the same buttons on the other front");
    out.changes.push(change);
    Ok(out)
}

fn same(a: &Line, b: &Line) -> bool {
    a.nodes.len() == b.nodes.len() && a.nodes.iter().zip(&b.nodes).all(|(x, y)| x.p.distance(y.p) < 1e-3)
}

/// How the drawn `dart` turns around its middle where it is widest, so that this middle stands square on
/// `hem`; and by how many degrees.
fn turning(dart: &Line, hem: &Line) -> Res<(Affine, f64)> {
    let no = "Click a drawn dart that points away from the hem";
    let points: Vec<Point> = dart.nodes.iter().map(|n| n.p).collect();
    let n = points.len();
    let pairs = points.iter().zip(points.iter().rev()).take(n / 2);
    let (p, q) = pairs.max_by(|a, b| a.0.distance(*a.1).total_cmp(&b.0.distance(*b.1))).ok_or(no)?;
    let (one, two) = points.first().zip(points.last()).ok_or(no)?;
    let (pivot, open) = (p.midpoint(*q), one.midpoint(*two));
    let tip = points.iter().max_by(|a, b| a.distance(open).total_cmp(&b.distance(open))).ok_or(no)?;
    let axis: Vec2 = open - *tip;
    let near = hem.nearest(open).ok_or(no)?;
    let before: f64 = (0..near.seg).map(|i| crate::measure::segment_length(hem, i)).sum();
    let along = walk(hem, before + hem.into_segment(&near)).1;
    let square = Vec2::new(-along.y, along.x);
    let square = if square.dot(axis) < 0.0 { -square } else { square };
    let angle = axis.cross(square).atan2(axis.dot(square));
    if n < 3 || axis.hypot() < SAME || angle.abs() > 0.5 {
        return Err(no.into());
    }
    Ok((Affine::rotate_about(angle, pivot), angle.abs().to_degrees()))
}

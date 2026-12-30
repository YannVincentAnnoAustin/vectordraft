//! A short zip at the neck: the slit in the front, and the strip behind it whose upper end folds over the slider.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::CHAPTER;
use crate::book::darts::shared::Base;
use crate::book::details::draw::{MOVE, Res, cut, drawn, fold, frame, other};
use crate::book::details::edge::{Edge, End, bit, way};
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::shape::{Line, Node};

pub const KEY: &str = "zipNeck";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Short Zip with a Chin Guard",
        chapter: CHAPTER,
        about: "A slit for a short zip in the centre of the front, and a strip behind it that folds over the slider at the chin.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front")],
        fields: vec![
            Field::cm("zipAll", "Length of the Zip with the Collar", 26.0, 8.0, 60.0),
            Field::cm("collar", "Height of the Collar", 7.0, 0.0, 20.0),
            Field::cm("half", "Half the Width of the Teeth", 0.7, 0.0, 2.0),
            Field::cm("wide", "Width of the Strip", 3.0, 2.0, 8.0),
            Field::cm("guard", "Height of the Chin Guard", 3.0, 1.5, 8.0),
            Field::cm("tilt", "Chin Guard Turned Out by", 0.3, 0.0, 1.0),
            other(),
        ],
    }
}

/// The strip from its fold at the zip's upper end down, with the chin guard above it. The zip lies at the left.
fn strip(w: &Work<'_>) -> Part {
    let (wide, high, long, tilt) = (w.get("wide"), w.get("guard"), w.get("zipAll"), w.get("tilt"));
    let (a, b) = (Point::ZERO, Point::new(wide, -tilt));
    // The end is drawn on the strip and mirrored over its upper edge.
    let v = (b - a).normalize();
    let over = Affine::new([v.x * v.x - v.y * v.y, 2.0 * v.x * v.y, 2.0 * v.x * v.y, v.y * v.y - v.x * v.x, 0.0, 0.0]);
    let round = CubicBez::new((0.0, high), (0.6 * wide, high), (wide, 0.55 * high), (b.x, b.y));
    let c = over * round;
    let corner = Node::corner;
    let mut nodes =
        vec![Node::new(c.p0, c.p0, c.p1), Node::new(b, c.p2, b), corner(Point::new(wide, long)), corner(Point::new(0.0, long)), corner(a)];
    nodes.dedup_by(|p, q| p.p.distance(q.p) < 1e-6);
    let mut part = Part::new("Untertritt mit Kinnschutz", Line { nodes, closed: true });
    let collar = w.get("collar");
    part.lines.push(fold(a, b));
    part.notches = vec![a, b];
    if collar > 0.1 {
        part.lines.push(drawn(Line::polyline([(0.0, collar), (wide, collar)]), "Kragenansatz", Look::Help));
        part.notches.extend([Point::new(0.0, collar), Point::new(wide, collar)]);
    }
    part
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let (all, collar) = (w.get("zipAll"), w.get("collar"));
    let slit = all - collar;
    let mut e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    if slit < 2.0 {
        return Err("The zip must reach farther down than the collar".into());
    }
    if slit > e.length - 2.0 {
        return Err("The zip is longer than the centre of the front".into());
    }
    let own = e.sides()[1];
    let (down, half, foot) = (e.chord(), w.get("half"), e.at(slit).0);
    let (centre, away) = (e.seam.clone(), e.out(down));
    let start = e.a;
    let mut out = Outcome::default();
    let mut change = Change { piece: t.piece, notches: vec![foot], ..Change::default() };
    if half > 0.05 {
        let back = e.inset(0.0, slit, half)?;
        let last = back.nodes.last().ok_or(MOVE)?.p;
        e.point(back.nodes.first().ok_or(MOVE)?.p)?;
        e.point(foot)?;
        e.replace(way(vec![bit(back, own), bit(Line::polyline([last, foot]), None)]))?;
        change = e.change(t.piece);
        let new = change.outline.as_ref().ok_or(MOVE)?;
        change.inner = Some(Base::new(w, t.piece, &[])?.inner(new));
        change.notches.push(last);
        out.shown.push(centre);
    }
    out.changes.push(change);
    let strip = strip(w);
    out.parts.push(cut(strip, 2, Vec2::new(0.0, 1.0)).turned(frame(start + away * (w.get("wide") + 3.0) - down * collar, -away, down)));
    out.say("Slit in the front", slit, Unit::Cm);
    out.say("Slit and collar", slit + collar, Unit::Cm);
    out.say("Zip", all, Unit::Cm);
    out.notes.push("Below the slit the front stays on the fold or is sewn together");
    out.notes.push("The strip is sewn behind one side of the zip; its rounded end folds over the slider");
    Ok(out)
}

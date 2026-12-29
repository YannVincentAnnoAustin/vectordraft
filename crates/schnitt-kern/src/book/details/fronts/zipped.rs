//! The front edge for a zip: set back by half the teeth or stitched beside them, and the strip behind it.

use kurbo::{Point, Vec2};

use super::{CHAPTER, changed};
use crate::book::details::draw::{MOVE, Res, cut, drawn, fold, frame, other, stitch};
use crate::book::details::edge::{Edge, End, bit, way};
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::measure::length;
use crate::shape::{Line, SAME};

pub fn kind() -> Kind {
    Kind {
        key: "zipEdge",
        label: "Front Edge for a Zip",
        chapter: CHAPTER,
        about: "The front edge goes back by half the zip's teeth, or gets a stitching that hides them, with a strip behind the zip.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front")],
        fields: vec![
            Field::choice("teeth", "Teeth of the Zip", &[("shown", "They Show"), ("hidden", "Hidden behind the Edge")]),
            Field::cm("half", "Half the Width of the Teeth", 0.6, 0.1, 3.0).with("teeth", 0),
            Field::cm("stitch", "Stitching beside the Edge", 1.0, 0.2, 5.0).with("teeth", 1),
            Field::tick("whole", "Zip as Long as the Edge", true),
            Field::cm("zip", "Length of the Zip", 42.0, 5.0, 120.0).with("whole", 0),
            Field::tick("guard", "Strip behind the Zip", true),
            Field::cm("width", "Finished Width of the Strip", 3.0, 1.0, 12.0).with("guard", 1),
            Field::cm("collar", "Height of the Collar It Goes On over", 0.0, 0.0, 30.0).with("guard", 1),
            Field::cm("slope", "Its Free Edge Shorter at Each End by", 0.0, 0.0, 5.0).with("guard", 1),
            other(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    let whole = w.on("whole");
    let zip = if whole { e.length } else { w.get("zip") };
    if !whole && zip > e.length - 0.5 {
        return Err("The zip is longer than this seam".into());
    }
    let own = e.sides()[1];
    let down = e.chord();
    let end = e.at(zip).0;
    let mut out = Outcome::default();
    out.say("Front edge, before", e.length, Unit::Cm);
    let (edge, mut change) = if w.count("teeth") == 0 {
        let back = e.inset(0.0, zip, w.get("half"))?;
        let (first, last) = (back.nodes.first().ok_or(MOVE)?.p, back.nodes.last().ok_or(MOVE)?.p);
        let centre = e.seam.clone();
        e.point(first)?;
        e.point(if whole { last } else { end })?;
        let mut bits = vec![bit(back.clone(), own)];
        if !whole {
            bits.push(bit(Line::polyline([last, end]), None));
        }
        e.replace(way(bits))?;
        let mut change = changed(w, t, &e)?;
        // The centre front is in the middle of the teeth, off the cloth.
        out.shown.push(centre);
        if !whole {
            change.notches.push(last);
        }
        (back, change)
    } else {
        let line = e.inset(0.0, zip, w.get("stitch"))?;
        let mut line = line;
        if !whole {
            let last = line.nodes.last().ok_or(MOVE)?.p;
            line = crate::made::curve::chain(&[line, Line::polyline([last, end])]);
        }
        let change = Change { piece: t.piece, lines: vec![stitch(line)], notches: if whole { vec![] } else { vec![end] }, ..Change::default() };
        (e.stretch(0.0, zip)?, change)
    };
    change.lines.retain(|d| length(&d.line) > SAME);
    let long = length(&edge);
    out.say("Edge that the zip is sewn to", long, Unit::Cm);
    if w.on("guard") {
        let (wide, collar, slope) = (w.get("width"), w.get("collar"), w.get("slope"));
        let all = long + collar;
        if 2.0 * slope > all - 1.0 {
            return Err("The free edge gets too short".into());
        }
        let p = |x: f64, y: f64| Point::new(x, y);
        let outline = Line::polygon([p(0.0, 0.0), p(wide, slope), p(2.0 * wide, 0.0), p(2.0 * wide, all), p(wide, all - slope), p(0.0, all)]);
        let outline = if slope > SAME { outline } else { super::super::draw::rect(2.0 * wide, all) };
        let mut strip = Part::new("Untertritt Reißverschluss", outline);
        strip.lines.push(fold(p(wide, slope), p(wide, all - slope)));
        if collar > SAME {
            strip.lines.push(drawn(Line::polyline([p(0.0, collar), p(2.0 * wide, collar)]), "Kragenansatz", Look::Help));
            strip.notches = vec![p(0.0, collar), p(2.0 * wide, collar)];
        }
        let from = edge.nodes.first().ok_or(MOVE)?.p;
        out.parts.push(cut(strip, 1, Vec2::new(0.0, 1.0)).turned(frame(from - down * collar, e.out(down), down)));
        out.say("Edge of the strip", all, Unit::Cm);
        out.notes.push("The strip is sewn to one front only");
    }
    out.changes.push(change);
    Ok(out)
}

//! Pleats, tucks and gathers along lines that are clicked from edge to edge.

use kurbo::{Point, Vec2};

use super::super::{Given, Part, Taken};
use super::common::{REACH, change, kind_of, say_cloth, say_edges, say_outline, side};
use super::{Ask, DARTS, Field, Kind, NO_ROOM, Outcome, PLEATS, Pick, SIDES, TOWARD, TUCKS, Unit, WAY, Work, depth, depth_end, stitched};
use crate::meet::hits;
use crate::pleats::{self, Hand, Pleat, Taper, lay, rough, row};
use crate::shape::Line;
use crate::spread::between;

const TOP: &str = "Start of the pleat on the edge";
const END: &str = "End of the pleat on the edge";

fn two() -> Vec<Ask> {
    vec![Ask::one(Pick::Edge, TOP), Ask::one(Pick::Edge, END)]
}

const fn count(label: &'static str, start: f64) -> Field {
    Field::count("count", label, start, 1.0, 40.0)
}

const fn spacing(start: f64) -> Field {
    Field::cm("spacing", "Distance between the Lines", start, 0.3, 60.0)
}

const NEXT: Field = Field::choice("next", "Further Lines Go Toward", &[("wide", "The Wider Part"), ("narrow", "The Narrower Part")]);
const TAKE_IN: Field = Field::cm("takeIn", "Each Pleat Takes In at the Start", 0.0, 0.0, 10.0);
const OVER: Field = Field::cm("over", "Taking In Fades Out Over", 12.0, 1.0, 60.0);
const FLARE: Field = Field::cm("flare", "Each Pleat Flares at the End by", 0.0, 0.0, 10.0);
const LOOSE: Field = Field::tick("loose", "Second End Falls Open", false);
/// A pleat that falls open is folded over this length, or half its line (cm).
const FOLDED: f64 = 12.0;
const TUCK_WIDE: Field = Field::cm("depth", "Cloth in Each Tuck", 1.0, 0.1, 10.0);
const TUCK_SIDE: Field = Field::choice("toward", "Tuck Lies Toward", SIDES);

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |key, label, chapter, about, asks, fields| Kind { key, label, chapter, about, asks, fields };
    vec![
        kind(
            "pleat",
            "Pleat on a Line",
            PLEATS,
            "One pleat along a line from edge to edge; the edge is cut as it lies folded.",
            two(),
            vec![WAY, TOWARD, depth(8.0), depth_end(8.0), stitched(0.0), LOOSE],
        ),
        kind(
            "row",
            "Row of Pleats",
            PLEATS,
            "Several pleats side by side; draw the first one and say how many and how far apart.",
            two(),
            vec![
                WAY,
                TOWARD,
                count("Number of Pleats", 3.0),
                spacing(4.5),
                NEXT,
                depth(6.0),
                depth_end(6.0),
                stitched(0.0),
                TAKE_IN,
                OVER,
                FLARE,
                LOOSE,
            ],
        ),
        kind(
            "between",
            "Pleats between Two Lines",
            PLEATS,
            "Pleats spread evenly from a first line to a last one.",
            vec![
                Ask::one(Pick::Edge, "Start of the first line"),
                Ask::one(Pick::Edge, "End of the first line"),
                Ask::one(Pick::Edge, "Start of the last line"),
                Ask::one(Pick::Edge, "End of the last line"),
            ],
            vec![WAY, TOWARD, Field::count("count", "Number of Pleats", 3.0, 2.0, 40.0), depth(6.0), depth_end(6.0), stitched(0.0), FLARE],
        ),
        kind(
            "waistPleats",
            "Waist Pleats of Trousers",
            PLEATS,
            "The front is opened from the waist along the crease; the pleats run out to nothing at the hem.",
            vec![Ask::one(Pick::Edge, "Crease at the waist"), Ask::one(Pick::Edge, "Crease at the hem")],
            vec![
                count("Number of Pleats", 2.0),
                Field::cm("depth", "Depth at the Waist", 3.5, 0.5, 15.0),
                spacing(2.5),
                NEXT,
                LAID_TOWARD,
                stitched(0.0),
            ],
        ),
        kind(
            "tuck",
            "Single Tuck",
            TUCKS,
            "A narrow fold that is stitched along the line.",
            two(),
            vec![TUCK_SIDE, TUCK_WIDE, depth_end(1.0), ROUGH],
        ),
        kind(
            "tucks",
            "Row of Tucks",
            TUCKS,
            "Several stitched tucks side by side, for example on a shirt front.",
            two(),
            vec![TUCK_SIDE, TUCK_WIDE, depth_end(1.0), count("Number of Tucks", 5.0), spacing(2.0), NEXT, ROUGH],
        ),
        kind(
            "gather",
            "Gathering on a Line",
            TUCKS,
            "The piece is opened along the line; the added width is gathered in again.",
            two(),
            vec![depth(6.0), depth_end(0.0), count("Number of Lines", 1.0), spacing(4.0), NEXT],
        ),
        kind(
            "belowDart",
            "Pleat below a Dart",
            DARTS,
            "The dart goes into a pleat that runs on from its point to the edge.",
            vec![Ask::one(Pick::Edge, "Point of the dart"), Ask::one(Pick::Edge, END)],
            vec![WAY, TOWARD, depth(4.0), depth_end(4.0), stitched(0.0)],
        ),
    ]
}

const LAID_TOWARD: Field = Field::choice("toward", "Fold Is Laid Toward", SIDES);
const ROUGH: Field = Field::tick("rough", "Also Make a Rough Cutting Piece", false);

/// The click for the ask `i`; all of them must be on the first one's piece.
fn click<'a>(w: &Work<'a>, i: usize) -> Result<(&'a Taken, &'a Given), String> {
    let (first, given) = w.input.taken.first().and_then(|t| t.first()).and_then(|t| Some((t, w.input.pieces.get(t.piece)?))).ok_or(NO_ROOM)?;
    let t = w.input.taken.get(i).and_then(|t| t.first()).ok_or(NO_ROOM)?;
    if t.piece != first.piece {
        return Err("All clicks must be on the same piece".into());
    }
    Ok((t, given))
}

/// The lines the pleats run along.
fn courses(w: &Work<'_>) -> Result<Vec<(Point, Point)>, String> {
    let (a, given) = click(w, 0)?;
    let (b, _) = click(w, 1)?;
    let (start, end) = (a.at, b.at);
    let outline = &given.piece.outline;
    if start.distance(end) < 0.5 {
        return Err("Click two different places".into());
    }
    match w.kind.key {
        "between" => {
            let (mut c, mut d) = (click(w, 2)?.0.at, click(w, 3)?.0.at);
            // The second line clicked the other way round.
            if start.distance(c) + end.distance(d) > start.distance(d) + end.distance(c) {
                std::mem::swap(&mut c, &mut d);
            }
            Ok(between(outline, (start, end), (c, d), w.count("count"), REACH))
        }
        "pleat" | "tuck" | "belowDart" => Ok(vec![(start, end)]),
        _ => {
            let wide = roomier(outline, start, end);
            let to = if w.on("next") { wide.other() } else { wide };
            row(outline, start, end, w.count("count"), w.get("spacing"), to, REACH).map_err(|e| e.to_string())
        }
    }
}

/// The side of the line from `start` to `end` on which the piece goes on farther.
fn roomier(outline: &Line, start: Point, end: Point) -> Hand {
    let middle = start.midpoint(end);
    let room = |hand: Hand| {
        let ray = kurbo::Line::new(middle, middle + hand.square(end - start) * 2_000.0);
        outline.iter_segments().flat_map(|s| hits(&s, ray)).map(|h| h.on_line).filter(|t| *t > 1e-9).fold(2.0, f64::min)
    };
    if room(Hand::Left) > room(Hand::Right) { Hand::Left } else { Hand::Right }
}

pub(super) fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let (first, given) = click(w, 0)?;
    let lines = courses(w)?;
    let &(start, end) = lines.first().ok_or(NO_ROOM)?;
    let right = w.on("toward");
    let kind = match w.kind.key {
        "tuck" | "tucks" => pleats::Kind::Tuck { over: side(start, end, right) },
        "gather" => pleats::Kind::Gather,
        "waistPleats" => kind_of(0, start, end, right),
        _ => kind_of(w.count("way"), start, end, right),
    };
    let depth = match w.kind.key {
        "waistPleats" => [w.get("depth"), 0.0],
        _ => [w.get("depth"), w.get("depthEnd")],
    };
    if depth == [0.0; 2] && w.kind.key != "belowDart" {
        return Err("Give the pleat a depth".into());
    }
    let pleat = |(a, b): &(Point, Point)| {
        let long = a.distance(*b);
        let over = |cm: f64| cm.min(long - 0.5).max(1.0);
        let taper = [
            Taper { narrower: w.get("takeIn"), over: over(w.get("over")) },
            // It begins about a hand below the start.
            Taper { narrower: -w.get("flare"), over: over(long - 9.0) },
        ];
        // There are no folds below a place inside the piece, and the edge beyond stays open.
        let to = if w.on("loose") { a.lerp(*b, (FOLDED / long).min(0.5)) } else { *b };
        Pleat { taper, stitched: w.get("stitched"), ..Pleat::new(*a, to, kind, depth) }
    };
    let pleats: Vec<Pleat> = lines.iter().map(pleat).collect();
    let outline = &given.piece.outline;
    let made = lay(&given.piece, &pleats, None, REACH).map_err(|e| e.to_string())?;
    let mut out = Outcome { changes: vec![change(first.piece, &made)], ..Outcome::default() };
    out.shown = lines.iter().map(|(a, b)| Line::polyline([*a, *b])).collect();
    if w.kind.key == "belowDart" {
        say_outline(&mut out, outline, &made);
    } else {
        say_edges(&mut out, outline, [start, end], &made.outline, &made.from, &made.pleats);
    }
    if kind == pleats::Kind::Gather {
        out.say("Width to gather in per line at the start", depth[0], Unit::Cm);
        out.say("Width to gather in per line at the end", depth[1], Unit::Cm);
        out.notes.push("Draw the thread in between the notches until the edge is as long as before");
    } else {
        say_cloth(&mut out, &made.pleats);
        out.notes.push("Fold the pleats as the arrows show before you cut the edge");
    }
    if w.on("loose") {
        out.notes.push("The second end is not folded: round off the edge there");
    }
    match w.kind.key {
        "waistPleats" => out.notes.push("The hem turns a little at each pleat: smooth it, and narrow it at both seams if the model asks for it"),
        "tuck" | "tucks" => out.notes.push("Stitch the tucks first and cut the piece afterwards"),
        _ => {}
    }
    if w.on("rough") {
        let way: Vec2 = end - start;
        let mut cloth = Part::new("Rohzuschnitt", rough(&made.outline, way, 2.0));
        cloth.grain = Some((super::super::clicks::within(&cloth.outline), way));
        out.parts.push(cloth);
    }
    Ok(out)
}

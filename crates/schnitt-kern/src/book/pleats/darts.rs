//! A dart becomes a pleat, or is shared out among several.

use kurbo::{Point, Vec2};

use super::common::{REACH, change, say_outline};
use super::{Ask, DARTS, Field, Kind, NO_ROOM, Outcome, Pick, SIDES, Unit, Work, stitched};
use crate::measure::segment_length;
use crate::pleats::{self, Pleat, Pleated, lay, share_dart};
use crate::shape::{Line, Piece};

const WAY: Field = Field::choice(
    "way",
    "Kind of Pleat",
    &[("oneWay", "One-Way Pleat"), ("inverted", "Inverted Pleat"), ("box", "Box Pleat"), ("gather", "Gathers")],
);
const TOWARD: Field = Field::choice("toward", "Fold Is Laid Toward", SIDES).with("way", 0);
const DART: &str = "Dart, clicked on one of its sides";

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |key, label, about, asks| Kind { key, label, chapter: DARTS, about, asks, fields: vec![WAY, TOWARD, stitched(0.0)] };
    vec![
        kind(
            "dartPleat",
            "Dart as a Soft Pleat",
            "The dart is not sewn; its width is laid as a pleat or gathered.",
            vec![Ask::one(Pick::Edge, DART)],
        ),
        kind(
            "dartShare",
            "Dart Shared among Pleats",
            "The dart is closed and its width opened again in several places that all point to its tip.",
            vec![Ask::one(Pick::Edge, DART), Ask::some(Pick::Edge, "Places where the pleats begin", 1)],
        ),
    ]
}

/// The pleat of the dart at `at`, with its arrow pointing to the chosen side.
fn pleats_of(piece: &Piece, at: &[Point], way: usize, right: bool, down: f64) -> Result<Pleated, String> {
    let laid = |kind| {
        let all: Vec<Pleat> = at.iter().map(|p| Pleat { stitched: down, ..Pleat::of_dart(*p, kind) }).collect();
        lay(piece, &all, None, REACH).map_err(|e| e.to_string())
    };
    match way {
        0 => {
            let made = laid(pleats::Kind::OneWay { under: pleats::Hand::Left })?;
            let arrow = made.pleats.first().and_then(|l| l.arrows.first());
            let way: Vec2 = arrow.and_then(|a| Some(a.nodes.get(1)?.p - a.nodes.first()?.p)).unwrap_or_default();
            let points_right = if way.x.abs() >= way.y.abs() { way.x > 0.0 } else { way.y > 0.0 };
            if points_right == right { Ok(made) } else { laid(pleats::Kind::OneWay { under: pleats::Hand::Right }) }
        }
        1 => laid(pleats::Kind::Inverted),
        2 => laid(pleats::Kind::Box),
        _ => laid(pleats::Kind::Gather),
    }
}

/// Share the dart out. The order of the openings matters to the rotations, not to the person, so other
/// orders are tried when the one clicked leaves a dart that can't be found again.
fn shared_out(piece: &Piece, dart: Point, mut starts: Vec<Point>) -> Result<(Piece, Vec<Point>, f64), String> {
    let mut error = NO_ROOM.to_owned();
    for turn in 0..2 * starts.len() {
        if turn == starts.len() {
            starts.reverse();
        } else if turn > 0 {
            starts.rotate_left(1);
        }
        let tried = share_dart(piece, dart, &starts, REACH).and_then(|(made, at, width)| {
            let pleats: Vec<Pleat> = at.iter().map(|p| Pleat::of_dart(*p, pleats::Kind::Gather)).collect();
            lay(&made, &pleats, None, REACH)?;
            Ok((made, at, width))
        });
        match tried {
            Ok(made) => return Ok(made),
            Err(e) => error = e.to_string(),
        }
    }
    Err(error)
}

/// For each segment of `new` the one of `old` that it was: the same place, or else the same length.
fn matched(old: &Line, new: &Line) -> Vec<usize> {
    let mut last = 0;
    let find = |i: usize| {
        let s = new.segment(i)?;
        let middle = kurbo::ParamCurve::eval(&s, 0.5);
        let here = old.nearest(middle).filter(|n| n.distance < 1e-4).map(|n| n.seg);
        let long = segment_length(new, i);
        here.or_else(|| (0..old.segments()).find(|k| (segment_length(old, *k) - long).abs() < 1e-6))
    };
    (0..new.segments())
        .map(|i| {
            last = find(i).unwrap_or(last);
            last
        })
        .collect()
}

pub(super) fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let (dart, given) = w.taken(0).ok_or(NO_ROOM)?;
    let piece = &given.piece;
    let shared = w.kind.key == "dartShare";
    let (made_piece, at, each) = if shared {
        let starts = w.all(1);
        if starts.iter().any(|t| t.piece != dart.piece) {
            return Err("All clicks must be on the same piece".into());
        }
        let starts: Vec<Point> = starts.iter().map(|t| t.at).collect();
        let (made, at, width) = shared_out(piece, dart.at, starts)?;
        (made, at, Some(width))
    } else {
        (piece.clone(), vec![dart.at], None)
    };
    let made = pleats_of(&made_piece, &at, w.count("way"), w.on("toward"), w.get("stitched"))?;
    let mut change = change(dart.piece, &made);
    if shared {
        // The pieces turned before the pleats were laid: find the old segments again.
        let back = matched(&piece.outline, &made_piece.outline);
        change.segments = made.from.iter().map(|s| back.get(*s).copied()).collect();
        let old = piece.inner.len();
        change.inner.iter_mut().flatten().for_each(|i| i.from = i.from.min(old.saturating_sub(1)));
    }
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    say_outline(&mut out, &made_piece.outline, &made);
    out.say("Width in each pleat", each.or_else(|| made.pleats.first().map(|l| l.width[0])).unwrap_or(0.0), Unit::Cm);
    if w.count("way") == 3 {
        out.notes.push("Draw the thread in between the notches until the edge is as long as before");
    } else {
        out.notes.push("Fold the pleats as the arrows show before you cut the edge");
    }
    Ok(out)
}

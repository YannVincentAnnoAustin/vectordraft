//! A turn-up cut in one with a sleeve, or its upper half with a facing of its own. The hem is made straight,
//! and beyond every fold the side seams run as they do on the sleeve beneath.

use kurbo::{Point, Vec2};

use super::frame::replaced;
use super::{Input, Made, MadeError, Measure, Need, Role, Set, cm, flag};
use crate::measure::{directions, seam_line, seams};
use crate::shape::{Line, inside};

pub(super) const NEEDS: &[Need] = &[Need::Piece { label: "Sleeve", seams: &["Hem"] }];
pub(super) const MEASURES: &[Measure] = &[
    cm("width", "Width of the turn-up", 3.0, 1.0, 20.0),
    cm("hem", "Turned in at the end", 2.0, 0.0, 6.0),
    flag("faced", "With a facing of its own", false),
];

/// An end of the hem: where it is, and how far the side seam comes out for every centimetre up the sleeve.
struct End {
    at: Point,
    along: Vec2,
}

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let base = input.pieces.first().ok_or(MadeError::Missing("Sleeve"))?;
    let outline = &base.piece.outline;
    let hem = base.seams.first().and_then(|i| seams(outline).get(*i).copied()).ok_or(MadeError::NoSeam("Hem"))?;
    let chord = (hem.end - hem.start).normalize();
    let square = Vec2::new(-chord.y, chord.x);
    let middle = hem.start.midpoint(hem.end);
    let out = if inside(&outline.to_path(), middle + 2.0 * square) { -square } else { square };
    // The straight hem lies halfway to the lowest place of the old one.
    let places = seam_line(outline, &hem)
        .iter_segments()
        .flat_map(|c| (0..=16).map(move |k| kurbo::ParamCurve::eval(&c, f64::from(k) / 16.0)))
        .collect::<Vec<_>>();
    let lowest = places.iter().map(|p| (*p - hem.start).dot(out)).fold(0.0, f64::max);
    let end = |p: Point, way: Option<Vec2>| {
        let way = way.filter(|w| w.dot(out) > 0.2).ok_or(MadeError::NoRoom)?;
        let along = way / way.dot(out);
        Ok::<_, MadeError>(End { at: p + 0.5 * lowest * along, along })
    };
    let (a, b) = (end(hem.start, directions(outline, hem.from).0)?, end(hem.end, directions(outline, hem.to).1.map(|v| -v))?);
    let (width, turned, faced) = (set.get("width"), set.get("hem"), set.on("faced"));
    // `down` below the straight hem the cloth lies `up` on the sleeve when it is folded.
    let at = |e: &End, down: f64, up: f64| e.at + down * out - up * (e.along - out);
    let steps: Vec<(f64, f64)> = [(0.0, 0.0), (width, width), (2.0 * width, 0.0), (2.0 * width + turned, turned)]
        .into_iter()
        .take(if turned > 0.01 { 4 } else { 3 })
        .collect();
    let level = |(d, u): (f64, f64)| Line::polyline([at(&a, d, u), at(&b, d, u)]);
    let around = |steps: &[(f64, f64)]| -> Vec<Point> {
        steps.iter().map(|(d, u)| at(&a, *d, *u)).chain(steps.iter().rev().map(|(d, u)| at(&b, *d, *u))).collect()
    };
    let (own, rest) = if faced { steps.split_at(2) } else { steps.split_at(steps.len()) };
    let new = replaced(outline, hem.start, hem.end, &Line::polyline(around(own))).ok_or(MadeError::NoRoom)?;
    let mut made = Made::new("Sleeve", new, 2).grained(out);
    made.lines = base.piece.inner.iter().map(|l| (l.clone(), Role::Kept)).collect();
    let last = own.len().saturating_sub(1);
    made.lines.extend(own.iter().take(last).map(|s| (level(*s), Role::Fold)));
    made.notches = own.iter().take(last).flat_map(|(d, u)| [at(&a, *d, *u), at(&b, *d, *u)]).collect();
    made.sewn = vec![level((width, width))];
    let mut pieces = vec![made];
    if faced {
        let steps: Vec<_> = own.last().into_iter().chain(rest).copied().collect();
        let mut facing = Made::new("Turn-up facing", Line::polygon(around(&steps)), 2).grained(out);
        facing.lines = steps.iter().take(steps.len() - 1).skip(1).map(|s| (level(*s), Role::Fold)).collect();
        facing.sewn = vec![level((width, width))];
        pieces.push(facing);
    }
    Ok(pieces)
}

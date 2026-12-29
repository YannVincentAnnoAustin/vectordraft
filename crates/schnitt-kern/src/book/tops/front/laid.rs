//! Pleats laid into a front that was made anew before.

use kurbo::{Affine, Point, Shape};

use crate::book::darts::shared::{Res, said};
use crate::book::pleats::common::drawn;
use crate::book::{Change, Drawn, Inner, NO_ROOM, Part};
use crate::flat::{divided, near};
use crate::pleats::{Pleat, Pleated, lay};
use crate::shape::{Line, Piece, inside, roomy};

/// How near a pleat has to begin to the edge (cm).
const REACH: f64 = 0.05;

fn marks(made: &Pleated) -> Vec<Drawn> {
    drawn(made.pleats.iter().flat_map(|l| &l.marks), made.pleats.iter().flat_map(|l| &l.arrows))
}

/// Where a place of the piece lies now.
fn led(made: &Pleated, p: Point) -> Point {
    let on = made.parts.iter().find(|(l, _)| l.closed && inside(&l.to_path(), p));
    let on = on.or_else(|| made.parts.iter().min_by(|a, b| near(a, p).total_cmp(&near(b, p))));
    on.map_or(p, |(_, m)| *m * p)
}

/// Lay `pleats` into `part`. What lies at `hold` stays.
pub fn on_part(part: &mut Part, pleats: &[Pleat], hold: Point) -> Res<Pleated> {
    let piece = Piece { outline: part.outline.clone(), inner: part.lines.iter().map(|d| d.line.clone()).collect() };
    let made = lay(&piece, pleats, Some(hold), REACH).map_err(said)?;
    if let Some((_, from)) = &mut part.from {
        *from = made.from.iter().map(|i| from.get(*i).copied().flatten()).collect();
    }
    let lines = made.inner.iter().filter_map(|i| part.lines.get(i.from).map(|d| Drawn { line: i.line.clone(), ..d.clone() }));
    part.lines = lines.chain(marks(&made)).collect();
    part.notches = part.notches.iter().map(|p| led(&made, *p)).collect();
    part.notches.extend(made.pleats.iter().flat_map(|l| l.notches.iter().copied()));
    part.outline = made.outline.clone();
    Ok(made)
}

/// Lay `pleats` into what became of a piece. What lies at `hold` stays.
pub fn on_change(change: &mut Change, pleats: &[Pleat], hold: Point) -> Res<Pleated> {
    let old = change.inner.take().unwrap_or_default();
    let piece = Piece { outline: change.outline.clone().ok_or(NO_ROOM)?, inner: old.iter().map(|i| i.line.clone()).collect() };
    let made = lay(&piece, pleats, Some(hold), REACH).map_err(said)?;
    change.segments = made.from.iter().map(|i| change.segments.get(*i).copied().flatten()).collect();
    let inner =
        made.inner.iter().filter_map(|i| old.get(i.from).map(|o| Inner { line: i.line.clone(), from: o.from, divided: o.divided || i.divided }));
    change.inner = Some(inner.collect());
    let drawn = std::mem::take(&mut change.lines).into_iter().map(|d| Drawn { line: d.line.turned(at(&made, &d.line)), ..d });
    change.lines = drawn.chain(marks(&made)).collect();
    change.notches = change.notches.iter().map(|p| led(&made, *p)).collect();
    change.notches.extend(made.pleats.iter().flat_map(|l| l.notches.iter().copied()));
    change.moved = regions(std::mem::take(&mut change.moved), &made);
    change.outline = Some(made.outline.clone());
    Ok(made)
}

fn at(made: &Pleated, line: &Line) -> Affine {
    let p = crate::lay_on::run::at(line, 0.5 * crate::lay_on::run::long(line)).unwrap_or_default();
    let on = made.parts.iter().find(|(l, _)| inside(&l.to_path(), p));
    on.map_or(Affine::IDENTITY, |x| x.1)
}

/// The parts that moved before, and once more with the pleats: each divided where the parts between the pleats meet.
fn regions(moved: Vec<(Line, Affine)>, made: &Pleated) -> Vec<(Line, Affine)> {
    let mut all = vec![];
    for (part, by) in &made.parts {
        // Where nothing moved before, only the pleats count.
        if *by != Affine::IDENTITY {
            all.push((part.turned(*by), *by));
        }
    }
    for (l, was) in moved {
        let mut pieces = vec![l];
        for (part, _) in &made.parts {
            let edges = part.iter_segments().map(|s| Line::polyline([s.p0, s.p3])).filter(|e| crate::lay_on::run::long(e) > 1.0);
            for e in edges {
                pieces = pieces.into_iter().flat_map(|p| divided(p, &e)).collect();
            }
        }
        for p in pieces {
            let mid = roomy(&p, p.to_path().bounding_box().center());
            let by = made.parts.iter().find(|(l, _)| inside(&l.to_path(), mid)).map_or(Affine::IDENTITY, |x| x.1);
            all.insert(0, (p.turned(by), by * was));
        }
    }
    all
}

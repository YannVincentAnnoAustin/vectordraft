//! Both halves of a sleeve in one, without a seam along the upper arm or with a pleat in its place.

use kurbo::{Affine, Point};

use super::kind::{Key, Measures};
use super::made::{Joint, Role};
use super::parts::Draft;
use super::run::{arrives, at, close, curve, end, leaves, long, part, right, start, straight};
use super::{Ends, SleeveError, lay_seam};
use crate::cut::place;
use crate::points::ON_LINE;
use crate::shape::{Line, Piece, SAME, backwards};
use crate::spread::{Opening, Spread, spread};

/// A dart that is less open than this at the neck is left out (cm).
const LEAST_OPEN: f64 = 1.0;

/// Lay the back half on the front half along the upper arm and make them one. The first `dart` cm of the
/// two edges stay open: that is the shoulder, which is sewn as a dart.
pub(super) fn whole(front: &Draft, back: &Draft, dart: [f64; 2], m: &Measures) -> Result<Draft, SleeveError> {
    let (top, hem) = (m.get(Key::Pleat), m.get(Key::PleatHem));
    let edge = |d: &Draft, dart: f64| {
        let line = d.seam(Joint::UpperArm).ok_or(SleeveError::NoRoom)?;
        let from = at(line, dart).ok_or(SleeveError::NoRoom)?;
        let legs = part(line, 0.0, dart).ok_or(SleeveError::NoRoom)?;
        Ok::<_, SleeveError>((Ends { start: from, end: end(line) }, legs))
    };
    let [dart_f, dart_b] = dart;
    let ((on, leg_f), (seam, leg_b)) = (edge(front, dart_f)?, edge(back, dart_b)?);
    let piece = |d: &Draft| Piece { outline: d.outline.clone(), inner: vec![] };
    let laid = lay_seam(&piece(front), on, &piece(back), seam, top)?;
    // Where the shoulder goes on almost straight into the sleeve there is nothing to sew away.
    if dart_f > 0.0 {
        let apart = laid.by * start(&leg_b) - start(&leg_f);
        if apart.dot(-right(on.end - on.start)) < LEAST_OPEN {
            return whole(front, back, [0.0; 2], m);
        }
    }
    // A pleat of another depth at the hem turns the half around its top.
    let top_b = laid.by * seam.start;
    let lean = ((hem - top) / on.start.distance(on.end)).clamp(-0.9, 0.9).asin();
    let away = (top_b - on.start).cross(on.end - on.start);
    let by = Affine::rotate_about(if away > 0.0 { -lean } else { lean }, top_b) * laid.by;
    let (back, seam) = (back.turned(by), Ends { start: by * seam.start, end: by * seam.end });
    let (first, second) = (rest(&front.outline, on)?, backwards(&rest(&back.outline, seam)?));
    let outline = if top > 0.0 || hem > 0.0 {
        close(&[&first, &straight(on.start, seam.start), &second, &straight(seam.end, on.end)])
    } else {
        close(&[&first, &second])
    };
    let keep = |d: &Draft| d.seams.iter().filter(|(j, _)| *j != Joint::UpperArm).cloned().collect::<Vec<_>>();
    let mut seams = keep(front);
    seams.extend(keep(&back));
    if dart_f > SAME && dart_b > SAME {
        seams.extend([(Joint::Shoulder, leg_f), (Joint::Shoulder, leg_b.turned(by))]);
    }
    let marks = front.marks.iter().chain(&back.marks).copied().filter(|p| outline.nearest(*p).is_some_and(|n| n.distance < 0.02));
    let mut marks: Vec<Point> = marks.collect();
    marks.dedup_by(|a, b| a.distance(*b) < 0.02);
    let mut made = Draft::new(Role::Sleeve, outline, marks, seams);
    made.inner = front.inner.iter().chain(&back.inner).cloned().collect();
    made.folds = front.folds.iter().chain(&back.folds).cloned().collect();
    if top > 0.0 {
        let middle = straight(on.start.midpoint(seam.start), on.end.midpoint(seam.end));
        made.inner.extend([straight(on.start, on.end), middle, straight(seam.start, seam.end)]);
        made.marks.extend([on.start, seam.start]);
    }
    Ok(made)
}

/// The outline of half a sleeve without its seam along the upper arm: from the hem round to its top.
fn rest(outline: &Line, seam: Ends) -> Result<Line, SleeveError> {
    let mut line = outline.clone();
    let mut put = |p: Point| place(&mut line, p, ON_LINE).and_then(|i| line.nodes.get(i)).map(|n| n.p).ok_or(SleeveError::NoRoom);
    let (a, b) = (put(seam.end)?, put(seam.start)?);
    let find = |p: Point| line.nodes.iter().position(|n| n.p.distance(p) < SAME).ok_or(SleeveError::NoRoom);
    Ok(super::run::between(&line, find(a)?, find(b)?))
}

/// How the part of an opened piece moved that is nearest to a place.
pub(super) fn moved(made: &Spread, p: Point) -> Affine {
    let near = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
    made.parts.iter().min_by(|a, b| near(&a.0).total_cmp(&near(&b.0))).map_or(Affine::IDENTITY, |(_, by)| *by)
}

/// `draft` opened by `cm` for gathers from the middle of its seam `joint` straight down to `low`, where it
/// turns. The part that `hold` lies on stays. The seam is drawn anew as one curve across the opening.
pub(super) fn gathered(draft: &Draft, joint: Joint, low: Point, hold: Point, cm: f64) -> Result<Draft, SleeveError> {
    let seam = draft.seam(joint).ok_or(SleeveError::NoRoom)?;
    let top = at(seam, 0.5 * long(seam)).ok_or(SleeveError::NoRoom)?;
    let piece = Piece { outline: draft.outline.clone(), inner: draft.inner.clone() };
    let opening = Opening { start: top, end: low, at_start: cm, at_end: 0.0 };
    let made = spread(&piece, &[opening], Some(hold), false, ON_LINE).map_err(|_| SleeveError::NoRoom)?;
    let motion = |p: Point| moved(&made, p);
    let ends = |l: &Line| Some((at(l, 0.02)?, at(l, long(l) - 0.02)?));
    let (a, b) = ends(seam).ok_or(SleeveError::NoRoom)?;
    let (first, last) = (seam.turned(motion(a)), seam.turned(motion(b)));
    let new = curve(start(&first), leaves(&first), end(&last), arrives(&last));
    let edge = rest(&made.outline, Ends { start: start(&new), end: end(&new) })
        .and_then(|l| if long(&l) > 0.5 * long(&made.outline) { Ok((l, new.clone())) } else { Err(SleeveError::NoRoom) })
        .or_else(|_| rest(&made.outline, Ends { start: end(&new), end: start(&new) }).map(|l| (l, backwards(&new))))?;
    let seams = draft.seams.iter().filter_map(|(j, l)| {
        let (a, b) = ends(l)?;
        Some((*j, if *j == joint { new.clone() } else { l.turned(motion(a.midpoint(b))) }))
    });
    let seams: Vec<_> = seams.collect();
    let marks = draft.marks.iter().map(|p| motion(*p) * *p).collect();
    let mut out = Draft::new(draft.role, close(&[&edge.0, &edge.1]), marks, seams);
    out.inner = made.inner.iter().map(|i| i.line.clone()).collect();
    Ok(out)
}

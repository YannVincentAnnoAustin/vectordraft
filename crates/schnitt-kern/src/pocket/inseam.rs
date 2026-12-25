//! A pocket in a seam: the seam stays open for a stretch, and two bags hang behind it.

use kurbo::{Affine, Point, Vec2};

use super::{Field, Made, ON, Part, PocketError, Settings, Tick, What, joined};
use crate::cut::divide_at;
use crate::facing::facing;
use crate::measure::{length, place_on, seam_line, seams};
use crate::meet::inside;
use crate::shape::{Line, Node, Piece, backwards, crosses_itself};

/// How much deeper than the end of the opening the bag is at least (cm).
const LEAST: f64 = 2.0;
/// A notch this near to the end of the seam would only be in the way (cm).
const AT_END: f64 = 0.3;

pub(super) fn inseam(piece: &Piece, seam: usize, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let outline = &piece.outline;
    let s = *seams(outline).get(seam).ok_or(PocketError::NoOutline)?;
    let chord = (s.end - s.start).normalize();
    // A seam across the grain: down is along it.
    let down = if chord.dot(down).abs() > 0.5 { down } else { chord };
    let (top, long) = (set.get(Field::Top), set.get(Field::Length));
    if top + long > s.length + ON {
        return Err(PocketError::SeamTooShort);
    }
    let falls = chord.dot(down) > 0.0;
    let at = |cm: f64| place_on(outline, &s, if falls { cm } else { s.length - cm });
    let (from, to) = (at(top), at((top + long).min(s.length)));
    // The stretch that stays open, from its upper end on.
    let line = seam_line(outline, &s);
    let middle = at(top + 0.5 * long);
    let far = |l: &Line| l.nearest(middle).map_or(f64::INFINITY, |n| n.distance);
    let open = divide_at(&line, &[from, to]).into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).ok_or(PocketError::NoOutline)?;
    let open = if falls { open } else { backwards(&open) };

    let level = Vec2::new(-down.y, down.x);
    let beside = |v: Vec2| inside(&outline.to_path(), middle + 0.05 * v);
    let into = if beside(level) { level } else { -level };
    let (wide, depth) = (set.get(Field::Wide), set.get(Field::Depth));
    if (to - from).dot(down) + LEAST > depth {
        return Err(PocketError::Shallow);
    }
    let p = |x: f64, y: f64| from + x * into + y * down;
    // Level at the top, wide where the hand lies, and round below.
    let reach = 0.45 * (depth - (to - from).dot(down)).min(wide);
    let back = Line {
        nodes: vec![
            Node::new(to, to, to + reach * (into + down).normalize()),
            Node { smooth: true, ..Node::new(p(0.55 * wide, depth), p(0.3 * wide, depth), p(0.8 * wide, depth)) },
            Node { smooth: true, ..Node::new(p(wide, 0.55 * depth), p(wide, 0.8 * depth), p(wide, 0.25 * depth)) },
            Node::new(from, p(0.55 * wide, 0.0), from),
        ],
        closed: false,
    };
    let bag = joined(&[open.clone(), back]);
    if crosses_itself(&bag) {
        return Err(PocketError::Bag);
    }
    let mut made = Made { opening: Some(open.clone()), ..Made::default() };
    if set.has(Tick::Bag) {
        // The one behind is its mirror image.
        let mirrored = bag.turned(Affine::reflect(from, down));
        made.parts.push(Part::new(What::FrontBag, bag.clone(), down));
        made.parts.push(Part::new(What::BackBag, mirrored, down));
        made.drawn.push((What::Bag, vec![bag.clone()]));
    }
    if set.has(Tick::Facing) {
        let own = Piece { outline: bag, inner: vec![] };
        let seam = seam_at(&own.outline, &open).ok_or(PocketError::Bag)?;
        let strip = facing(&own, seam, set.get(Field::FacingWidth))?;
        made.parts.push(Part::new(What::Facing, strip.piece.outline, down));
    }
    let near = |p: Point| p.distance(s.start) < AT_END || p.distance(s.end) < AT_END;
    made.notches = [from, to].into_iter().filter(|p| !near(*p)).collect();
    Ok(made)
}

/// The seam of `outline` that runs along `line`.
pub(super) fn seam_at(outline: &Line, line: &Line) -> Option<usize> {
    let all = seams(outline);
    all.iter()
        .position(|s| (s.length - length(line)).abs() < ON && line.nearest(place_on(outline, s, 0.5 * s.length)).is_some_and(|n| n.distance < ON))
}

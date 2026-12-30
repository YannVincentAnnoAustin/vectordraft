//! What a change made of a piece: whether it has another shape at all, or was only moved, turned or
//! mirrored, and by how much it is longer and wider now.

use kurbo::{Affine, ParamCurve, Point, Rect, Shape, Vec2};

use crate::Line;

/// Outlines nearer to each other than this all the way are the same (cm).
pub const SAME: f64 = 0.004;
/// A length that changed by less is not told (cm).
const TOLD: f64 = 0.05;

fn places(line: &Line) -> impl Iterator<Item = Point> + '_ {
    line.iter_segments().flat_map(|s| [0.0, 0.25, 0.5, 0.75].map(|t| s.eval(t)))
}

/// Does `a`, moved by `by`, lie on `b` all the way, and `b` on it?
fn lies_on(a: &Line, b: &Line, by: Affine) -> bool {
    let near = |line: &Line, p: Point| line.nearest(p).is_some_and(|n| n.distance < SAME);
    let a = a.turned(by);
    let boxes = (bounds(&a), bounds(b));
    let apart = |x: f64, y: f64| (x - y).abs() > SAME;
    if apart(boxes.0.x0, boxes.1.x0) || apart(boxes.0.y0, boxes.1.y0) || apart(boxes.0.x1, boxes.1.x1) || apart(boxes.0.y1, boxes.1.y1) {
        return false;
    }
    places(&a).all(|p| near(b, p)) && places(b).all(|p| near(&a, p))
}

fn bounds(line: &Line) -> Rect {
    line.to_path().bounding_box()
}

/// The motion that lays `a` on `b` when both have the same shape: none at all, a way, a turn or a turn of the
/// mirrored piece.
pub fn motion(a: &Line, b: &Line) -> Option<Affine> {
    if a == b {
        return Some(Affine::IDENTITY);
    }
    let away = Affine::translate(bounds(b).origin() - bounds(a).origin());
    if let Some(by) = [Affine::IDENTITY, away].into_iter().find(|by| lies_on(a, b, *by)) {
        return Some(by);
    }
    if a.nodes.len() != b.nodes.len() {
        return None;
    }
    // Two points tell the turn: the first one and the one farthest from it.
    let (from, to) = (a.nodes.first()?.p, b.nodes.first()?.p);
    let far = a.nodes.iter().enumerate().max_by(|x, y| x.1.p.distance(from).total_cmp(&y.1.p.distance(from)))?.0;
    let (v, w): (Vec2, Vec2) = (a.nodes.get(far)?.p - from, b.nodes.get(far)?.p - to);
    if v.hypot() < SAME || (v.hypot() - w.hypot()).abs() > SAME {
        return None;
    }
    let onto = |angle: f64, first: Affine| Affine::translate(to.to_vec2()) * Affine::rotate(angle) * first * Affine::translate(-from.to_vec2());
    let mirrored = Vec2::new(-v.x, v.y);
    let ways = [onto(w.atan2() - v.atan2(), Affine::IDENTITY), onto(w.atan2() - mirrored.atan2(), Affine::scale_non_uniform(-1.0, 1.0))];
    ways.into_iter().find(|by| lies_on(a, b, *by))
}

/// Are the same lines drawn on the piece, moved by `by`? Their order and how they are divided do not count.
pub fn same_lines(a: &[Line], b: &[Line], by: Affine) -> bool {
    let near = |all: &[Line], p: Point| all.iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < SAME));
    let moved: Vec<Line> = a.iter().map(|l| l.turned(by)).collect();
    a.is_empty() == b.is_empty() && moved.iter().flat_map(places).all(|p| near(b, p)) && b.iter().flat_map(places).all(|p| near(&moved, p))
}

/// By how much a piece became longer (down the page) and wider (across it), in centimetres. Nothing for what
/// changed by less than half a millimetre.
pub fn grown(before: &Line, now: &Line) -> (Option<f64>, Option<f64>) {
    let (a, b) = (bounds(before), bounds(now));
    let told = |by: f64| (by.abs() >= TOLD).then_some(by);
    (told(b.height() - a.height()), told(b.width() - a.width()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece() -> Line {
        Line::polygon([(0.0, 0.0), (20.0, 1.0), (24.0, 40.0), (0.0, 42.0)])
    }

    #[test]
    fn a_piece_that_was_only_moved_turned_or_mirrored_has_the_same_shape() {
        for by in [
            Affine::translate((130.0, -4.0)),
            Affine::rotate(0.7) * Affine::translate((3.0, 9.0)),
            Affine::rotate(-2.0) * Affine::scale_non_uniform(-1.0, 1.0),
        ] {
            let there = piece().turned(by);
            let found = motion(&piece(), &there).expect("the same shape");
            assert!(piece().turned(found).nodes.iter().zip(&there.nodes).all(|(a, b)| a.p.distance(b.p) < 1e-6));
        }
    }

    #[test]
    fn a_point_more_is_no_other_shape_and_a_moved_one_is() {
        let mut more = piece();
        more.insert(1, 0.4);
        assert!(motion(&piece(), &more).is_some());
        let mut other = piece();
        other.nodes[2].p.y += 0.1;
        assert!(motion(&piece(), &other).is_none());
        assert_eq!(grown(&piece(), &piece().turned(Affine::translate((9.0, 9.0)))), (None, None));
        let mut long = piece();
        long.nodes[2].p.y += 2.5;
        long.nodes[3].p.y += 2.5;
        let (length, width) = grown(&piece(), &long);
        assert!((length.expect("longer") - 2.5).abs() < 1e-6 && width.is_none());
    }

    #[test]
    fn lines_drawn_on_a_piece_are_compared_wherever_it_lies() {
        let line = |x: f64| Line::polyline([(x, 0.0), (x, 10.0)]);
        let by = Affine::translate((50.0, 0.0));
        assert!(same_lines(&[line(1.0), line(2.0)], &[line(52.0), line(51.0)], by));
        assert!(!same_lines(&[line(1.0)], &[line(51.0), line(53.0)], by));
        assert!(!same_lines(&[], &[line(51.0)], by));
    }
}

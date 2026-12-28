//! Laying pieces on each other and joining them, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Vec2};
use schnitt_kern::lay_on::{Anchor, Ends, Kind, LayError, Measures, Turn, join, lay, lay_seam, overlap, together};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::overlap::overlaps_itself;
use schnitt_kern::shape::backwards;
use schnitt_kern::{Line, Node, Piece};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn piece(outline: Line) -> Piece {
    Piece { outline, inner: vec![] }
}

fn closed<const N: usize>(points: [Point; N]) -> Piece {
    piece(Line { closed: true, ..Line::polyline(points) })
}

#[test]
fn a_piece_is_laid_by_a_point_and_turned_until_the_second_place_is_right() {
    let (from, second) = (p(1.0, 2.0), p(6.0, 3.0));
    let anchor = Anchor { gap: 1.5, way: Vec2::new(0.0, 4.0), ..Anchor::new(from, p(20.0, 10.0)) };
    let rest = anchor.rests();
    assert!((rest - p(20.0, 11.5)).hypot() < 1e-12);
    let far = from.distance(second);

    let to_point = lay(&anchor, &Turn::ToPoint { point: second, on: p(20.0, 30.0) }).unwrap();
    let q = to_point.by * second;
    assert!((q.x - 20.0).abs() < 1e-9 && q.y > rest.y);
    assert!((q.distance(p(20.0, 30.0)) - to_point.off.abs()).abs() < 1e-9);

    let line =
        Line { nodes: vec![Node::new((22.0, 0.0), (22.0, 0.0), (26.0, 8.0)), Node::new((22.0, 25.0), (25.0, 18.0), (22.0, 25.0))], closed: false };
    let to_line = lay(&anchor, &Turn::ToLine { point: second, on: line.clone() }).unwrap();
    assert!(line.nearest(to_line.by * second).unwrap().distance < 1e-8);

    let (centre, radius) = (p(27.0, 14.0), 4.0);
    let to_arc = lay(&anchor, &Turn::ToArc { point: second, centre, radius }).unwrap();
    assert!(((to_arc.by * second).distance(centre) - radius).abs() < 1e-9);

    let place = p(23.0, 9.0);
    let own = Line::polyline([p(1.0, 5.0), p(9.0, 4.0)]);
    let through = lay(&anchor, &Turn::Through { line: own.clone(), place }).unwrap();
    assert!(own.turned(through.by).nearest(place).unwrap().distance < 1e-8);

    let turned = lay(&anchor, &Turn::Degrees(30.0)).unwrap();
    for l in [to_point, to_line, to_arc, through, turned] {
        // Every one of them is laid by the same point, and nothing is stretched.
        assert!((l.by * from).distance(rest) < 1e-9);
        assert!(((l.by * second).distance(rest) - far).abs() < 1e-9 && !l.mirrored);
    }
    assert!((turned.turned.to_degrees() - 30.0).abs() < 1e-9);
    // Of two places on the circle, the one with the smaller turn.
    let other = lay(&anchor, &Turn::Degrees(to_arc.turned.to_degrees() + 1.0)).unwrap();
    assert!(((other.by * second).distance(centre) - radius).abs() > 1e-3);
    assert_eq!(lay(&anchor, &Turn::ToArc { point: second, centre: p(60.0, 0.0), radius }), Err(LayError::OutOfReach));
}

#[test]
fn what_overlaps_is_measured() {
    let square = |x: f64, y: f64| Line::polygon([p(x, y), p(x + 10.0, y), p(x + 10.0, y + 10.0), p(x, y + 10.0)]);
    let (a, b) = (square(0.0, 0.0), square(7.0, 6.0));
    for (a, b) in [(a.clone(), b.clone()), (backwards(&a), b.clone()), (b.clone(), backwards(&a))] {
        let over = overlap(&a, &b);
        assert!((over.area - 12.0).abs() < 1e-9, "{}", over.area);
        let round: f64 = over.edges.iter().flat_map(|e| e.windows(2)).map(|w| w[0].distance(w[1])).sum();
        assert!((round - 14.0).abs() < 1e-9);
    }
    // Side by side they only touch.
    let beside = overlap(&a, &square(10.0, 0.0));
    assert!(beside.area == 0.0 && beside.edges.is_empty());
    // One inside the other counts as a whole.
    let small = Line::polygon([p(2.0, 2.0), p(4.0, 2.0), p(4.0, 5.0), p(2.0, 5.0)]);
    assert!((overlap(&a, &small).area - 6.0).abs() < 1e-9);
}

/// Yokes of front and back with the same side seam, each curved at its upper edge.
fn yokes() -> [Piece; 2] {
    let front = Line {
        nodes: vec![
            Node::corner((0.0, 20.0)),
            Node::new((0.0, 10.0), (0.0, 10.0), (8.0, 10.5)),
            Node::new((22.0, 7.0), (15.0, 9.5), (22.0, 7.0)),
            Node::new((23.5, 17.0), (23.5, 17.0), (15.0, 19.5)),
        ],
        closed: true,
    };
    let back = Line {
        nodes: vec![
            Node::corner((70.0, 20.0)),
            Node::new((70.0, 10.0), (70.0, 10.0), (60.0, 10.0)),
            Node::new((49.0, 8.0), (56.0, 9.5), (49.0, 8.0)),
            Node::new((47.5, 18.0), (47.5, 18.0), (56.0, 20.0)),
        ],
        closed: true,
    };
    let inner = vec![Line::polyline([p(55.0, 12.0), p(65.0, 12.0)])];
    [piece(front), Piece { outline: back, inner }]
}

#[test]
fn two_yokes_become_one_along_their_side_seam() {
    let [front, back] = yokes();
    let on = Ends { start: p(22.0, 7.0), end: p(23.5, 17.0) };
    let seam = Ends { start: p(49.0, 8.0), end: p(47.5, 18.0) };
    let side = on.start.distance(on.end);
    let ways = [Affine::IDENTITY, Affine::rotate(1.1), Affine::FLIP_X, Affine::FLIP_Y * Affine::rotate(0.4)];
    for (i, by) in ways.into_iter().enumerate() {
        for turned in [false, true] {
            let outline = back.outline.turned(by);
            let outline = if turned { backwards(&outline) } else { outline };
            let back = Piece { outline, inner: back.inner.iter().map(|l| l.turned(by)).collect() };
            let seam = Ends { start: by * seam.start, end: by * seam.end };
            let (one, laid) = together(&front, on, &back, seam).unwrap();
            // Turned over only when it has to be to lie beside the front.
            assert_eq!(laid.mirrored, by.determinant() < 0.0, "{i}");
            assert!((area(&one.outline) - area(&front.outline) - area(&back.outline)).abs() < 1e-6, "{i}");
            assert!((length(&one.outline) - length(&front.outline) - length(&back.outline) + 2.0 * side).abs() < 1e-5, "{i}");
            assert!(!overlaps_itself(&one.outline) && one.inner.len() == 1);
            let l = &one.inner[0];
            assert!(schnitt_kern::shape::inside(&one.outline.to_path(), l.nodes[0].p));
        }
    }
}

#[test]
fn a_yoke_of_front_and_back_is_joined_at_the_shoulder() {
    // The upper parts of a shirt: the back's shoulder is a little longer.
    let front = closed([p(0.0, 8.0), p(7.0, 0.0), p(19.5, 4.5), p(18.5, 9.0)]);
    let back = closed([p(60.0, 1.5), p(52.6, -1.0), p(39.8, 3.2), p(41.0, 9.0), p(60.0, 9.0)]);
    let on = Ends { start: p(7.0, 0.0), end: p(19.5, 4.5) };
    let seam = Ends { start: p(52.6, -1.0), end: p(39.8, 3.2) };
    let (one, laid) = together(&front, on, &back, seam).unwrap();
    assert!(!laid.mirrored);
    assert!((laid.by * seam.start).distance(on.start) < 0.2);
    assert!((area(&one.outline) - area(&front.outline) - area(&back.outline)).abs() < 1.5);
    assert!(!overlaps_itself(&one.outline));
}

#[test]
fn a_gap_keeps_seams_apart_and_less_than_none_overlaps_them() {
    let [front, back] = yokes();
    let on = Ends { start: p(22.0, 7.0), end: p(23.5, 17.0) };
    let seam = Ends { start: p(49.0, 8.0), end: p(47.5, 18.0) };
    let laid = |gap| lay_seam(&front, on, &back, seam, gap).unwrap();
    for gap in [0.0, 2.0, -1.0] {
        let by = laid(gap).by;
        assert!(((by * seam.start).distance(on.start) - gap.abs()).abs() < 1e-9);
        assert!(((by * seam.end).distance(on.end) - gap.abs()).abs() < 1e-9);
        let over = overlap(&front.outline, &back.outline.turned(by)).area;
        assert!(if gap < 0.0 { over > 9.0 } else { over < 1e-3 }, "{gap} {over}");
    }
    let far = Piece { outline: back.outline.clone(), inner: vec![] };
    assert_eq!(join(&front, on, &far, seam).map(|_| ()), Err(LayError::Apart));
    assert_eq!(lay_seam(&front, Ends { start: p(11.0, 15.0), end: on.end }, &back, seam, 0.0).map(|_| ()), Err(LayError::OffEdge));
}

#[test]
fn seams_of_different_length_leave_a_step_and_small_differences_even_out() {
    let square = |h: f64| piece(Line::polygon([p(0.0, 0.0), p(10.0, 0.0), p(10.0, h), p(0.0, h)]));
    let on = |h: f64| Ends { start: p(10.0, 0.0), end: p(10.0, h) };
    let own = |h: f64| Ends { start: p(0.0, 0.0), end: p(0.0, h) };
    let even = together(&square(8.0), on(8.0), &square(8.03), own(8.03)).unwrap().0;
    let step = together(&square(8.0), on(8.0), &square(8.5), own(8.5)).unwrap().0;
    // The hem runs on through one point, or makes a step of half a centimetre.
    assert_eq!(seams(&even.outline).len(), 4);
    assert!(seams(&step.outline).iter().any(|s| (s.length - 0.5).abs() < 1e-9));
}

#[test]
fn every_form_has_its_measures_within_what_is_allowed() {
    for kind in Kind::ALL {
        assert_eq!(Kind::from_key(kind.key()), Some(kind));
        let mut m = Measures::new(kind);
        for (i, measure) in kind.measures().iter().enumerate() {
            let (from, to) = measure.range;
            assert!(from <= measure.start && measure.start <= to && from < to, "{kind:?} {:?}", measure.key);
            assert!(kind.measures()[..i].iter().all(|other| other.key != measure.key), "{kind:?} {:?}", measure.key);
            assert!(m.set(measure.key, to) && m.get(measure.key) == to);
            assert!(!m.set(measure.key, to + 0.1) && !m.set(measure.key, f64::NAN) && m.get(measure.key) == to);
        }
    }
}

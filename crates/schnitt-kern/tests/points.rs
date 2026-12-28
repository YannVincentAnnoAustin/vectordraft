//! Points on a line: dividing ones and those that only shape the curve.

use kurbo::Point;
use schnitt_kern::allowance::keep::{self, Given, plan_for};
use schnitt_kern::allowance::{allowance, check};
use schnitt_kern::measure::{is_corner, length, seams};
use schnitt_kern::points::{PointError, along, bent, between, crossings_near, divided, moved, place_from, shapes, toggled, way};
use schnitt_kern::{Line, Node};

/// 40 × 60 cm; its right side is one curve of two segments that bulges out.
fn piece() -> Line {
    let mut l = Line::polygon([(0.0, 0.0), (40.0, 0.0), (44.0, 30.0), (40.0, 60.0), (0.0, 60.0)]);
    l.nodes[1].h_out = Point::new(42.0, 10.0);
    l.nodes[2] = Node { smooth: true, ..Node::new((44.0, 30.0), (44.0, 20.0), (44.0, 40.0)) };
    l.nodes[3].h_in = Point::new(42.0, 50.0);
    l
}

#[test]
fn a_point_lies_as_far_from_the_corner_as_asked_and_leaves_the_line_alone() {
    let line = piece();
    let whole = length(&line);
    let side = seams(&line)[1].length;
    for (corner, forwards, cm) in [(1, true, 7.5), (3, false, 7.5), (1, true, 40.0), (3, false, 40.0), (0, true, 12.0)] {
        let at = place_from(&line, corner, forwards, cm).unwrap();
        let (new, i) = divided(&line, &at).unwrap();
        assert!((length(&new) - whole).abs() < 1e-6);
        assert_eq!(seams(&new).len(), seams(&line).len() + 1);
        assert!(is_corner(&new, i));
        let seam = seams(&new).into_iter().find(|s| if forwards { s.to == i } else { s.from == i }).unwrap();
        assert!((seam.length - cm).abs() < 1e-5, "{cm}: {}", seam.length);
        for k in 0..=20 {
            let p = kurbo::ParamCurve::eval(&line.segment(k % 5).unwrap(), f64::from(k as u32) / 20.0);
            assert!(new.nearest(p).unwrap().distance < 1e-6);
        }
    }
    assert_eq!(place_from(&line, 1, true, side + 0.1), Err(PointError::TooFar));
    assert!(place_from(&line, 1, true, side).is_ok());
}

#[test]
fn a_place_knows_how_far_the_corners_are_past_points_that_only_shape() {
    let line = piece();
    let at = line.nearest(Point::new(43.0, 45.0)).unwrap();
    let b = between(&line, &at).unwrap();
    assert_eq!((b.corners, b.nearer()), ([1, 3], 1));
    assert!((b.far[0] + b.far[1] - seams(&line)[1].length).abs() < 1e-6);
    // Its middle point divides the side now.
    let (line, _) = divided(&line, &line.nearest(Point::new(44.0, 30.0)).unwrap()).unwrap();
    assert_eq!(between(&line, &at).unwrap().corners, [2, 3]);
}

#[test]
fn a_point_changes_between_dividing_and_shaping_but_a_corner_stays() {
    let line = piece();
    assert!(shapes(&line, 2));
    let divides = toggled(&line, 2).unwrap();
    assert_eq!(seams(&divides).len(), 5);
    let back = toggled(&divides, 2).unwrap();
    assert_eq!(back.nodes, line.nodes);
    assert_eq!(toggled(&line, 1), Err(PointError::Sharp));
    assert_eq!(toggled(&Line::polyline([(0.0, 0.0), (5.0, 0.0)]), 0), Err(PointError::End));
}

#[test]
fn a_shaping_point_on_a_straight_line_bends_it_smoothly() {
    let line = piece();
    let (line, i) = divided(&line, &place_from(&line, 0, true, 10.0).unwrap()).unwrap();
    let line = toggled(&line, i).unwrap();
    assert!((length(&line) - length(&piece())).abs() < 1e-6);
    let new = moved(&line, i, Point::new(10.0, -2.0)).unwrap();
    assert!(shapes(&new, i));
    assert_eq!(seams(&new).len(), seams(&piece()).len());
    // A dividing point beside it moves; the curve still runs through without a corner.
    let mut far = new.clone();
    (far.nodes[0].p, far.nodes[0].h_in, far.nodes[0].h_out) = (Point::new(0.0, 6.0), Point::new(0.0, 6.0), Point::new(0.0, 6.0));
    assert!(shapes(&far, i));
}

#[test]
fn the_other_handle_turns_along_unless_there_is_a_corner() {
    let line = piece();
    let new = bent(&line, 2, true, Point::new(47.0, 38.0)).unwrap();
    assert!(shapes(&new, 2));
    assert!((new.nodes[2].h_in.distance(new.nodes[2].p) - 10.0).abs() < 1e-9);
    let corner = bent(&line, 1, true, Point::new(45.0, 9.0)).unwrap();
    assert_eq!(corner.nodes[1].h_in, line.nodes[1].h_in);
}

#[test]
fn seam_allowances_run_on_past_a_dividing_point() {
    let old = piece();
    let mut given: Vec<Given> = keep::first(&old);
    given[1].width = 1.5;
    given[0].width = 2.0;
    for (corner, forwards, cm) in [(1, true, 7.5), (0, true, 12.0)] {
        let (new, i) = divided(&old, &place_from(&old, corner, forwards, cm).unwrap()).unwrap();
        let widths = keep::moved((&old, &given), &new, keep::USUAL, |p| p);
        assert_eq!(widths.len(), given.len() + 1);
        let before = allowance(&old, &plan_for(&given, &old, false)).unwrap().cut_line;
        let plan = plan_for(&widths, &new, false);
        let after = allowance(&new, &plan).unwrap();
        // The same cutting line as without the point.
        assert!((after.cut_line.signed_area() - before.signed_area()).abs() < 1e-3);
        assert!((length(&after.cut_line) - length(&before)).abs() < 1e-3);
        assert!(check(&new, &plan.seams, &after.cut_line).is_empty());
        // Both sides of the point may get widths of their own.
        let mut two = widths.clone();
        let at = seams(&new).iter().position(|s| s.from == i).unwrap();
        two[at].width += 1.0;
        let stepped = allowance(&new, &plan_for(&two, &new, false)).unwrap().cut_line;
        assert!(stepped.signed_area().abs() > after.cut_line.signed_area().abs());
    }
}

#[test]
fn a_measure_runs_along_the_line_past_its_corners_the_shorter_way() {
    let line = piece();
    let side = seams(&line)[1].length;
    // From a place on the top edge, past the corner, into the bulging side.
    let (a, b) = (Point::new(30.0, 0.0), line.nearest(Point::new(43.0, 15.0)).unwrap().p);
    let w = way(&line, a, b).unwrap();
    assert!(w.forwards && w.long > 24.0 && w.long < 27.0);
    let (at, stretch) = along(&line, &w.from, w.forwards, 17.5).unwrap();
    assert_eq!(at.seg, 1);
    assert!((between(&line, &at).unwrap().far[0] - 7.5).abs() < 1e-5);
    assert!((stretch.iter().map(|s| kurbo::ParamCurveArclen::arclen(s, 1e-7)).sum::<f64>() - 17.5).abs() < 1e-5);
    assert_eq!(stretch.first().unwrap().p0, a);
    assert!(stretch.last().unwrap().p3.distance(at.p) < 1e-9);
    // Back again, and backwards over the line's first point.
    let back = way(&line, b, a).unwrap();
    assert!(!back.forwards && (back.long - w.long).abs() < 1e-6);
    let round = way(&line, Point::new(5.0, 0.0), Point::new(0.0, 7.0)).unwrap();
    assert!(!round.forwards && (round.long - 12.0).abs() < 1e-9);
    assert!(along(&line, &round.from, false, 12.0).unwrap().0.p.distance(Point::new(0.0, 7.0)) < 1e-9);
    // Not farther than the line goes.
    assert_eq!(along(&line, &w.from, true, 160.0 + side).unwrap_err(), PointError::TooFar);
    let open = Line::polyline([(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
    let w = way(&open, Point::new(2.0, 0.0), Point::new(10.0, 1.0)).unwrap();
    assert_eq!(along(&open, &w.from, true, 13.5).unwrap_err(), PointError::TooFar);
    assert!(along(&open, &w.from, true, 13.0).unwrap().0.p.distance(Point::new(10.0, 5.0)) < 1e-9);
    assert!(way(&open, Point::new(2.0, 0.2), Point::new(10.0, 1.0)).is_none(), "2 mm beside it is not on it");
}

#[test]
fn lines_cross_where_they_meet_but_not_where_they_run_along_each_other() {
    let line = piece();
    let level = Line::polyline([(-5.0, 30.0), (60.0, 30.0)]);
    let at = crossings_near(&line, &level, Point::new(43.5, 30.4), 1.0);
    assert!(!at.is_empty() && at.iter().all(|p| p.distance(Point::new(44.0, 30.0)) < 1e-6), "{at:?}");
    assert!(crossings_near(&line, &level, Point::new(20.0, 30.0), 1.0).is_empty());
    assert!(crossings_near(&line, &line, line.nearest(Point::new(43.0, 15.0)).unwrap().p, 1.0).is_empty());
}

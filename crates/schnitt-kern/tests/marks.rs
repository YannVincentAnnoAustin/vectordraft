//! Notches and grain lines, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Vec2};
use schnitt_kern::allowance::{Plan, allowance};
use schnitt_kern::{Line, marks, sample};

#[test]
fn a_notch_runs_square_from_the_seam_to_the_cutting_line() {
    let (p, _) = sample::front();
    let cut = allowance(&p.outline, &Plan::even(&p.outline, 1.5)).unwrap().cut_line;
    for at in [Point::new(0.0, 20.0), Point::new(24.0, 14.0), Point::new(26.0, 36.0), Point::new(9.0, 0.8)] {
        let on = p.outline.nearest(at).unwrap().p;
        let n = marks::notch(&p.outline, Some(&cut), at).unwrap();
        assert!(n.nodes[0].p.distance(on) < 1e-9);
        assert!((n.nodes[1].p.distance(on) - 1.5).abs() < 0.01, "{at:?} {}", n.nodes[1].p.distance(on));
        assert!(cut.nearest(n.nodes[1].p).unwrap().distance < 1e-6);
    }
    // Without an allowance it points into the piece.
    let n = marks::notch(&p.outline, None, Point::new(0.0, 20.0)).unwrap();
    assert!((n.nodes[1].p.x - marks::INWARD).abs() < 1e-9);
}

#[test]
fn a_grain_line_lies_in_the_piece() {
    let l = Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 50.0), (0.0, 50.0)]);
    let g = marks::grain(&l, Point::new(7.0, 10.0), Vec2::new(0.0, 2.0)).unwrap();
    assert!(g.nodes.iter().all(|n| l.nearest(n.p).unwrap().distance > 3.0));
    assert!((g.nodes[1].p.distance(g.nodes[4].p) - 35.0).abs() < 1e-9 && (g.nodes[1].p.x - 7.0).abs() < 1e-9);
    assert!(marks::grain(&l, Point::new(70.0, 10.0), Vec2::new(0.0, 1.0)).is_none());
    assert!(marks::grain(&l, Point::new(7.0, 10.0), Vec2::ZERO).is_none());
}

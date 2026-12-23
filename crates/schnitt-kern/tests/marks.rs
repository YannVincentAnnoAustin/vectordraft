//! Notches and grain lines, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Point, Vec2};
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

/// At the mouth of a dart and on its legs a notch must not run across the dart into the piece.
#[test]
fn a_notch_at_a_dart_goes_to_the_seam_beside_it() {
    use schnitt_kern::allowance::{allowance, keep};
    let (p, _) = schnitt_kern::sample::front();
    for backwards in [false, true] {
        let mut outline = p.outline.clone();
        if backwards {
            outline.nodes.reverse();
            outline.nodes.iter_mut().for_each(|n| std::mem::swap(&mut n.h_in, &mut n.h_out));
        }
        let cut = allowance(&outline, &keep::plan(&keep::first(&outline))).unwrap().cut_line;
        for i in 0..outline.nodes.len() {
            for t in [0.0, 0.3, 0.5, 0.9] {
                let at = kurbo::ParamCurve::eval(&outline.segment(i).unwrap(), t);
                let n = marks::notch(&outline, Some(&cut), at).unwrap();
                let l = schnitt_kern::measure::length(&n);
                assert!(l < 1.6, "{backwards} {i} {t}: {l}");
            }
        }
        let mouth = outline.nodes.iter().map(|n| n.p).find(|q| q.distance((16.646, 2.416).into()) < 0.01).unwrap();
        let n = marks::notch(&outline, Some(&cut), mouth).unwrap();
        assert!((0.99..1.1).contains(&schnitt_kern::measure::length(&n)), "{n:?}");
    }
}

/// The distance shown along a seam is the one to the place itself, on straight edges and on curves.
#[test]
fn a_place_is_as_far_along_its_edge_as_measured() {
    let (p, _) = sample::front();
    let line = &p.outline;
    for (i, s) in line.iter_segments().enumerate() {
        let path = |k: usize| s.eval(k as f64 / 400.0);
        for k in [40, 130, 200, 310] {
            let at = line.nearest(path(k)).unwrap();
            let walked: f64 = (0..k).map(|j| path(j).distance(path(j + 1))).sum();
            assert_eq!(at.seg, i);
            assert!((line.into_segment(&at) - walked).abs() < 1e-3, "{i} {k}: {} {walked}", line.into_segment(&at));
        }
    }
}

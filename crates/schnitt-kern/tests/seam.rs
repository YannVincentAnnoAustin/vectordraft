//! Dividing pieces and making seams equally long, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Point};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::seam::{self, Fit, Stretch};
use schnitt_kern::split::{self, SplitError};
use schnitt_kern::{Amount, Cut, Line, Node, Piece, sample};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// The sample front with its dart moved into the armhole.
fn turned_front() -> Piece {
    let (p, _) = sample::front();
    let armhole = p.outline.segment(5).unwrap().eval(0.6);
    let cut = Cut::plan(&p, armhole, sample::TIP, 0.01).unwrap();
    let side = cut.smaller();
    cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap()).into_piece()
}

#[test]
fn a_seam_from_the_dart_to_the_hem_makes_two_pieces() {
    let p = turned_front();
    let hem = pt(12.0, 43.0);
    let line = Line::polyline([sample::TIP, hem]);
    let [a, b] = split::split(&p, &line, 0.01).unwrap().map(|h| h.piece);
    near(area(&a.outline) + area(&b.outline), area(&p.outline), 1e-6);
    let new = sample::TIP.distance(hem);
    near(length(&a.outline) + length(&b.outline), length(&p.outline) + 2.0 * new, 1e-6);
    // Each piece has one leg of the dart, and the new seam goes on from its tip.
    for q in [&a, &b] {
        assert!(q.outline.closed);
        assert_eq!(q.outline.nodes.iter().filter(|n| n.p.distance(sample::TIP) < 1e-9).count(), 1);
        assert!(seams(&q.outline).iter().any(|s| (s.length - new).abs() < 1e-9));
    }
    // The lines on the piece are divided between the two and keep their whole length.
    let total = |q: &Piece| q.inner.iter().map(length).sum::<f64>();
    near(total(&a) + total(&b), total(&p), 1e-6);
}

#[test]
fn a_piece_is_divided_along_a_curved_line() {
    let p = Piece { outline: Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 40.0), (0.0, 40.0)]), inner: vec![] };
    let line =
        Line { nodes: vec![Node::new((8.0, 0.0), (8.0, 0.0), (14.0, 14.0)), Node::new((12.0, 40.0), (4.0, 28.0), (12.0, 40.0))], closed: false };
    let [a, b] = split::split(&p, &line, 0.01).unwrap().map(|h| h.piece);
    near(area(&a.outline) + area(&b.outline), 800.0, 1e-6);
    near(length(&a.outline) + length(&b.outline), 120.0 + 2.0 * length(&line), 1e-6);
    // Both pieces have the curve itself.
    for q in [&a, &b] {
        assert!(seams(&q.outline).iter().any(|s| (s.length - length(&line)).abs() < 1e-6));
    }
}

#[test]
fn lines_that_do_not_divide_a_piece_say_why() {
    let (p, _) = sample::front();
    let say = |points: &[(f64, f64)]| split::split(&p, &Line::polyline(points.iter().copied()), 0.01).unwrap_err();
    assert_eq!(say(&[(0.0, 20.0), (5.0, 20.0)]), SplitError::EndInside);
    assert_eq!(say(&[(0.0, 20.0)]), SplitError::NoLine);
    assert_eq!(say(&[(0.0, 20.0), (0.0, 30.0)]), SplitError::AlongEdge);
    // Out of the piece and in again.
    assert_eq!(say(&[(0.0, 20.0), (-5.0, 25.0), (0.0, 30.0)]), SplitError::Crosses);
}

#[test]
fn a_seam_is_measured_over_several_stretches() {
    let (p, _) = sample::front();
    let n = p.outline.nodes.len();
    // From the neck point over the shoulder: the stretch between two points, in the outline's order.
    let s = Stretch { from: 1, to: 3 };
    near(seam::length(&p.outline, s), pt(7.0, 0.0).distance(pt(11.0, 1.6)) + pt(11.0, 1.6).distance(sample::TIP), 1e-9);
    let all = Stretch { from: 0, to: n };
    near(seam::length(&p.outline, all), length(&p.outline), 1e-9);
}

#[test]
fn the_shorter_seam_grows_and_the_longer_one_shrinks_by_the_exact_difference() {
    // A straight side and a curved one.
    let straight = Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 30.0), (0.0, 30.0)]);
    let curved = Line {
        nodes: vec![
            Node::corner((0.0, 0.0)),
            Node::new((10.0, 0.0), (10.0, 0.0), (15.0, 10.0)),
            Node::new((10.0, 30.0), (15.0, 20.0), (10.0, 30.0)),
            Node::corner((0.0, 30.0)),
        ],
        closed: true,
    };
    let s = Stretch { from: 1, to: 2 };
    let (a, b) = (seam::length(&straight, s), seam::length(&curved, s));
    assert!(b > a + 1.0);
    for at_end in [true, false] {
        let longer = seam::fit(&straight, s, at_end, b).unwrap();
        near(seam::length(&longer.line, longer.stretch), b, 1e-6);
        let shorter = seam::fit(&curved, s, at_end, a).unwrap();
        near(seam::length(&shorter.line, shorter.stretch), a, 1e-6);
        // Only the chosen end moved, and the seam's shape is the same up to there.
        let kept = |f: &Fit, l: &Line| {
            let (new, old) =
                (&f.line.nodes[if at_end { f.stretch.from } else { f.stretch.to % f.line.nodes.len() }], &l.nodes[if at_end { 1 } else { 2 }]);
            assert_eq!(new.p, old.p);
        };
        kept(&longer, &straight);
        kept(&shorter, &curved);
        assert!(longer.line.closed && shorter.line.closed);
        for q in shorter.line.nodes.iter().map(|n| n.p) {
            assert!(curved.nearest(q).unwrap().distance < 1e-6 || q == pt(0.0, 0.0), "{q:?} is on the old seam");
        }
    }
    // Growing a curved seam goes on straight in its own direction.
    let grown = seam::fit(&curved, s, true, b + 2.0).unwrap();
    near(seam::length(&grown.line, grown.stretch), b + 2.0, 1e-6);
    assert!(seam::fit(&curved, s, true, 0.0).is_err());
    assert!(seam::fit(&curved, s, true, f64::NAN).is_err());
}

#[test]
fn a_seam_can_shrink_past_its_points() {
    let l = Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (10.0, 30.0), (0.0, 30.0)]);
    // Two segments of 5 and 25 cm, cut to 4 cm: the point between them goes.
    let f = seam::fit(&l, Stretch { from: 1, to: 3 }, true, 4.0).unwrap();
    near(seam::length(&f.line, f.stretch), 4.0, 1e-9);
    assert_eq!(f.line.nodes.len(), 4);
}

#[test]
fn a_line_drawn_past_the_edges_is_trimmed_to_the_piece() {
    let (p, _) = sample::front();
    let line = Line::polyline([(-3.0, 30.0), (10.0, 32.0), (40.0, 30.0)]);
    let t = split::trimmed(&p.outline, &line, 0.1).unwrap();
    near(t.nodes[0].p.x, 0.0, 1e-9);
    let [a, b] = split::split(&p, &t, 0.01).unwrap();
    near(area(&a.piece.outline) + area(&b.piece.outline), area(&p.outline), 1e-6);
    // The new seam is where the halves say, on both.
    for h in [&a, &b] {
        near(seam::length(&h.piece.outline, h.seam), length(&t), 1e-9);
        assert_eq!(h.from.len(), h.piece.inner.len());
    }
    // An end that stops a little short is no matter; one in the middle of the piece is.
    let short = |x: f64| split::trimmed(&p.outline, &Line::polyline([(-3.0, 30.0), (x, 30.0)]), 0.1);
    assert!(short(12.0).is_none());
    // Starting in the dart's tip and running over the hem.
    let from_tip = split::trimmed(&p.outline, &Line::polyline([sample::TIP + (0.02, 0.05), pt(12.0, 50.0)]), 0.1).unwrap();
    assert!(split::split(&p, &from_tip, 0.1).is_ok());
}

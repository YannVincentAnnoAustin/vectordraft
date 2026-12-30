//! Dividing pieces through darts that are drawn on them, and rounding the corners after it. The
//! shapes are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Point};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::seam::{self, RoundError};
use schnitt_kern::split::{Half, darts, split, split_at_darts};
use schnitt_kern::{Line, Node, Piece};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// A sheet 40 wide and 80 long with a dart open at the top, whose tip is at (20, 20).
fn sheet(inner: Vec<Line>) -> Piece {
    let outline = Line::polygon([(0.0, 0.0), (17.0, 0.0), (20.0, 20.0), (24.0, 0.0), (40.0, 0.0), (40.0, 80.0), (0.0, 80.0)]);
    Piece { outline, inner }
}

/// A diamond from (20, `top`) on, 30 long and 3 wide.
fn diamond(top: f64) -> [(f64, f64); 4] {
    [(20.0, top), (18.0, top + 14.0), (20.0, top + 30.0), (21.0, top + 14.0)]
}

fn leg(points: &[(f64, f64)]) -> f64 {
    length(&Line::polyline(points.iter().copied()))
}

fn divided(p: &Piece, line: &[(f64, f64)]) -> [Half; 2] {
    split_at_darts(p, &Line::polyline(line.iter().copied()), 0.01, &darts(p), 0.3).unwrap()
}

/// Lengths of the new seams, the one of the left part first.
fn new_seams(halves: &[Half; 2]) -> (f64, f64) {
    let one = |h: &Half| (h.piece.outline.to_path().segments().map(|s| s.eval(0.5).x).sum::<f64>(), seam::length(&h.piece.outline, h.seam));
    let mut all = halves.iter().map(one).collect::<Vec<_>>();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    (all[0].1, all[1].1)
}

fn sum(halves: &[Half; 2], of: impl Fn(&Piece) -> f64) -> f64 {
    halves.iter().map(|h| of(&h.piece)).sum()
}

#[test]
fn each_part_gets_its_own_leg_and_the_cloth_between_falls_away() {
    let waist = Line::polyline([(0.0, 34.0), (40.0, 34.0)]);
    let d = diamond(20.0);
    // The diamond as one closed line, and as four lines with one down its middle and the waist in parts.
    let whole = sheet(vec![Line::polygon(d), waist.clone()]);
    let lines = sheet(vec![
        Line::polyline([d[1], d[0]]),
        Line::polyline([d[1], d[2]]),
        Line::polyline([d[2], d[3]]),
        Line::polyline([d[0], d[3]]),
        Line::polyline([d[0], d[2]]),
        Line::polyline([(0.0, 34.0), d[1]]),
        Line::polyline([d[1], d[3]]),
        Line::polyline([d[3], (40.0, 34.0)]),
    ]);
    let (left, right) = (leg(&d[..3]) + 30.0, leg(&[d[0], d[3], d[2]]) + 30.0);
    for p in [whole, lines] {
        let whole = area(&p.outline);
        // Down through the middle, up again, a little beside the lower tip, and along a leg.
        let courses: [&[(f64, f64)]; 4] =
            [&[(20.0, 20.0), (20.0, 80.0)], &[(20.0, 80.0), (20.0, 20.0)], &[(20.0, 20.0), (19.8, 80.0)], &[(20.0, 20.0), d[3], d[2], (20.0, 80.0)]];
        for line in courses {
            let made = divided(&p, line);
            let (a, b) = new_seams(&made);
            near(a, left, 1e-2);
            near(b, right, 1e-2);
            near(sum(&made, |q| area(&q.outline)), whole - 45.0, 1e-6);
            // Of the lines only the waist is left, without its stretch over the dart.
            near(sum(&made, |q| q.inner.iter().map(length).sum()), 37.0, 1e-6);
            assert!(made.iter().all(|h| h.piece.inner.len() == 1));
        }
    }
}

#[test]
fn darts_in_a_row_and_curved_ones_fall_away_together() {
    let curved =
        Line { nodes: vec![Node::new((20.0, 45.0), (22.0, 55.0), (18.0, 55.0)), Node::new((20.0, 75.0), (18.0, 65.0), (22.0, 65.0))], closed: true };
    let bow = area(&curved);
    let mut small = diamond(22.0);
    small.iter_mut().skip(1).for_each(|p| p.1 = 22.0 + 0.6 * (p.1 - 22.0));
    let p = sheet(vec![curved.clone(), Line::polygon(small)]);
    let whole = area(&p.outline);
    let made = divided(&p, &[(20.0, 20.0), (20.0, 80.0)]);
    near(sum(&made, |q| area(&q.outline)), whole - bow - area(&Line::polygon(small)), 1e-6);
    assert!(made.iter().all(|h| h.piece.inner.is_empty()));
    let (a, b) = new_seams(&made);
    let bows = 0.5 * length(&curved);
    near(a, 2.0 + leg(&small[..3]) + 5.0 + bows + 5.0, 1e-6);
    near(b, 2.0 + leg(&[small[0], small[3], small[2]]) + 5.0 + bows + 5.0, 1e-6);
}

#[test]
fn a_wedge_open_at_the_edge_falls_away_to_its_mouth() {
    let p = sheet(vec![Line::polyline([(18.0, 80.0), (20.0, 50.0), (21.5, 80.0)])]);
    let whole = area(&p.outline);
    for line in [[(20.0, 20.0), (20.0, 80.0)], [(19.5, 80.0), (20.0, 20.0)]] {
        // The second one runs beside the tip and is led to it.
        let made = divided(&p, &line);
        near(sum(&made, |q| area(&q.outline)), whole - 0.5 * 3.5 * 30.0, 0.1);
        let (a, b) = new_seams(&made);
        near(a, 30.0 + leg(&[(20.0, 50.0), (18.0, 80.0)]), 1e-2);
        near(b, 30.0 + leg(&[(20.0, 50.0), (21.5, 80.0)]), 1e-2);
        assert!(made.iter().all(|h| h.piece.inner.is_empty()));
    }
}

#[test]
fn only_what_is_a_dart_falls_away() {
    // A square crossed from corner to corner, and a diamond that the line cuts across.
    let square = Line::polygon([(15.0, 40.0), (20.0, 35.0), (25.0, 40.0), (20.0, 45.0)]);
    let p = sheet(vec![square, Line::polygon(diamond(47.0))]);
    assert_eq!(darts(&p).len(), 1);
    let whole = area(&p.outline);
    let through = split_at_darts(&p, &Line::polyline([(20.0, 20.0), (20.0, 46.5), (25.0, 80.0)]), 0.01, &darts(&p), 0.3).unwrap();
    near(sum(&through, |q| area(&q.outline)), whole, 1e-6);
    let across = divided(&p, &[(0.0, 61.0), (40.0, 61.0)]);
    near(sum(&across, |q| area(&q.outline)), whole, 1e-6);
}

#[test]
fn a_line_that_becomes_an_edge_lies_there_only_once() {
    // Along the drawn line, which is longer than the seam, and beside another line that ends on it.
    let drawn = Line::polyline([(10.0, -5.0), (10.0, 30.0), (12.0, 80.0)]);
    let p = sheet(vec![drawn, Line::polyline([(0.0, 50.0), (10.8, 50.0)])]);
    let line = Line::polyline([(10.0, 0.0), (10.0, 30.0), (12.0, 80.0)]);
    let made = split(&p, &line, 0.01).unwrap();
    near(sum(&made, |q| q.inner.iter().map(length).sum()), 5.0 + 10.8, 1e-6);
}

#[test]
fn a_rounded_corner_runs_on_smoothly_and_keeps_the_rest() {
    let l = Line::polygon([(0.0, 0.0), (30.0, 0.0), (36.0, 20.0), (30.0, 60.0), (0.0, 60.0)]);
    let made = seam::round(&l, 2, 5.0).unwrap();
    assert_eq!(seams(&l).len(), 5);
    assert_eq!(seams(&made).len(), 4, "no corner is left there");
    // It leaves the edge 5 cm before the corner and is back 5 cm after it.
    let on = |p: Point| made.nodes.iter().any(|n| n.p.distance(p) < 1e-6 && n.smooth);
    let corner = Point::new(36.0, 20.0);
    for other in [Point::new(30.0, 0.0), Point::new(30.0, 60.0)] {
        assert!(on(corner + (other - corner).normalize() * 5.0));
    }
    let shorter = length(&l) - length(&made);
    assert!(shorter > 0.0 && shorter < 0.5, "{shorter}");
    assert!(area(&made) < area(&l));
    // Every other point is where it was, wherever the line starts.
    assert_eq!(l.nodes.iter().filter(|n| made.nodes.iter().any(|m| m.p == n.p)).count(), 4);
    // Asked for more than there is, it leaves half of each side to the next corner.
    let most = seam::round(&l, 2, 100.0).unwrap();
    let half = 0.5 * Point::new(30.0, 0.0).distance(corner);
    assert!(most.nodes.iter().any(|n| (n.p.distance(Point::new(30.0, 0.0)) - half).abs() < 1e-6));
    // The first and the last point, too, and an open line.
    for i in [0, 4] {
        assert_eq!(seams(&seam::round(&l, i, 3.0).unwrap()).len(), 4);
    }
    let open = Line { closed: false, ..l.clone() };
    assert_eq!(seam::round(&open, 0, 3.0), Err(RoundError::NoCorner));
    assert_eq!(seams(&seam::round(&open, 1, 3.0).unwrap()).len(), 3);
}

#[test]
fn a_corner_between_curves_is_rounded_along_them() {
    let l = Line {
        nodes: vec![
            Node::new((0.0, 0.0), (0.0, 0.0), (10.0, 0.0)),
            Node::new((30.0, 5.0), (20.0, 0.0), (30.0, 20.0)),
            Node::corner((25.0, 60.0)),
            Node::corner((0.0, 60.0)),
        ],
        closed: true,
    };
    let made = seam::round(&l, 1, 4.0).unwrap();
    for (i, _) in made.nodes.iter().enumerate().filter(|(_, n)| n.smooth) {
        assert!(seam::turn(&made, i) < 1e-3);
    }
    assert_eq!(seams(&made).len(), seams(&l).len() - 1);
}

/// The draft of a jacket has two lines from the corner of the chest up to the armhole, one behind the other: that is
/// no dart, though one drawn askew from the edge is.
#[test]
fn lines_of_a_draft_along_the_edge_are_no_dart() {
    let from = |tip: (f64, f64), ends: [(f64, f64); 2]| sheet(ends.map(|e| Line::polyline([tip, e])).to_vec());
    let along = from((39.0, 30.0), [(40.0, 38.0), (40.0, 36.0)]);
    let askew = from((33.0, 30.0), [(40.0, 38.0), (40.0, 36.0)]);
    assert!(darts(&along).iter().all(|d| d.other.is_some()), "{:?}", darts(&along));
    assert_eq!(darts(&askew).len(), 1);
}

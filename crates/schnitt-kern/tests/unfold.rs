//! Making whole pieces of half ones, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::unfold::{UnfoldError, unfold};
use schnitt_kern::{Line, Piece, sample};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// The number of the seam at the centre front.
fn front_seam(p: &Piece) -> usize {
    seams(&p.outline).iter().position(|s| s.start.x.abs() < 1e-9 && s.end.x.abs() < 1e-9).unwrap()
}

#[test]
fn the_whole_front_is_twice_the_half_without_the_fold() {
    let (p, _) = sample::front();
    let made = unfold(&p, front_seam(&p)).unwrap();
    let whole = &made.piece.outline;
    near(area(whole), 2.0 * area(&p.outline), 1e-9);
    near(length(whole), 2.0 * (length(&p.outline) - 35.0), 1e-9);
    // Every point has its mirror image.
    for n in &whole.nodes {
        assert!(whole.nodes.iter().any(|m| m.p.distance(Point::new(-n.p.x, n.p.y)) < 1e-9), "{:?}", n.p);
    }
    // Neck and waist run over the centre without a corner: one seam less than twice as many on each.
    assert_eq!(seams(whole).len(), 2 * (seams(&p.outline).len() - 1) - 2);
    assert_eq!(made.segments.len(), whole.nodes.len());
    for (i, seg) in made.segments.iter().enumerate() {
        let (new, old) = (whole.segment(i).unwrap(), p.outline.segment(*seg).unwrap());
        near(new.p0.distance(new.p3), old.p0.distance(old.p3), 1e-9);
    }
}

#[test]
fn lines_that_end_on_the_fold_go_on_and_others_come_twice() {
    let (p, _) = sample::front();
    let made = unfold(&p, front_seam(&p)).unwrap();
    // Bust and waist line go across; the square is there twice.
    assert_eq!(made.from, [0, 1, 2, 2]);
    near(length(&made.piece.inner[0]), 2.0 * length(&p.inner[0]), 1e-9);
    near(area(&made.piece.inner[3]), 100.0, 1e-9);
}

#[test]
fn a_curved_seam_is_no_fold() {
    let (p, _) = sample::front();
    let neck = seams(&p.outline).iter().position(|s| s.end.distance(Point::new(7.0, 0.0)) < 1e-9).unwrap();
    assert_eq!(unfold(&p, neck), Err(UnfoldError::NotStraight));
    let l = Piece { outline: Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (5.0, 5.0), (5.0, 10.0), (0.0, 10.0)]), inner: vec![] };
    let step = seams(&l.outline).iter().position(|s| s.start == Point::new(10.0, 5.0)).unwrap();
    assert_eq!(unfold(&l, step), Err(UnfoldError::BothSides));
}

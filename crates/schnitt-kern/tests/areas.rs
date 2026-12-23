//! Copying a piece out of a draft, on invented lines.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point, Shape};
use proptest::prelude::*;
use schnitt_kern::areas::{AreaError, Areas};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::{Line, Node, sample};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

fn line(points: &[(f64, f64)]) -> Line {
    Line::polyline(points.iter().copied())
}

/// A draft: a frame of single lines that run past each other, with a level across it.
fn grid() -> Vec<Line> {
    vec![
        line(&[(-2.0, 0.0), (22.0, 0.0)]),
        line(&[(-2.0, 40.0), (22.0, 40.0)]),
        line(&[(0.0, -2.0), (0.0, 42.0)]),
        line(&[(20.0, -2.0), (20.0, 42.0)]),
        line(&[(-2.0, 15.0), (25.0, 15.0)]),
        // A line that ends in the lower area.
        line(&[(5.0, 40.0), (5.0, 30.0)]),
    ]
}

#[test]
fn crossing_lines_enclose_areas() {
    let a = Areas::of(&grid()).unwrap();
    assert_eq!(a.len(), 2);
    let (top, low) = (a.at(pt(10.0, 5.0)).unwrap(), a.at(pt(10.0, 30.0)).unwrap());
    near(a.path(top).unwrap().area().abs(), 300.0, 1e-9);
    near(a.path(low).unwrap().area().abs(), 500.0, 1e-9);
    assert_eq!(a.at(pt(-1.0, 5.0)), None);
    // One area: four corners, and only the line in it.
    let one = a.copy_out(&[low]).unwrap();
    near(area(&one.outline), 500.0, 1e-9);
    assert_eq!(one.outline.nodes.len(), 4);
    assert_eq!(one.inner.len(), 1);
    assert_eq!(one.inner[0].1, 5);
    near(length(&one.inner[0].0), 10.0, 1e-9);
    // Both together: the level between them is a line on the piece.
    let both = a.copy_out(&[top, low]).unwrap();
    near(area(&both.outline), 800.0, 1e-9);
    assert_eq!(both.outline.nodes.len(), 4, "{:?}", both.outline);
    let level = both.inner.iter().find(|l| l.1 == 4).unwrap();
    near(length(&level.0), 20.0, 1e-9);
    assert_eq!(a.copy_out(&[]), Err(AreaError::NoArea));
}

#[test]
fn a_whole_front_comes_out_unchanged() {
    let (p, _) = sample::front();
    let mut lines = vec![p.outline.clone()];
    lines.extend(p.inner.clone());
    let a = Areas::of(&lines).unwrap();
    // Above the bust line, between it and the waist (around the square), below, and the square.
    assert_eq!(a.len(), 5, "the dart's tip on the bust line divides the upper part");
    let all: Vec<usize> = (0..a.len()).collect();
    let copy = a.copy_out(&all).unwrap();
    near(area(&copy.outline), area(&p.outline), 1e-6);
    near(length(&copy.outline), length(&p.outline), 1e-6);
    assert_eq!(copy.outline.nodes.len(), p.outline.nodes.len());
    near(copy.inner.iter().map(|l| length(&l.0)).sum(), p.inner.iter().map(length).sum(), 1e-6);
    let square = copy.inner.iter().find(|l| l.1 == 3).unwrap();
    assert!(square.0.closed);
    near(area(&square.0), 100.0, 1e-9);
    // The curves are the same curves: every seam keeps its length.
    let lengths = |l: &Line| {
        let mut v: Vec<f64> = seams(l).iter().map(|s| s.length).collect();
        v.sort_by(f64::total_cmp);
        v
    };
    for (x, y) in lengths(&copy.outline).into_iter().zip(lengths(&p.outline)) {
        near(x, y, 1e-6);
    }
}

#[test]
fn part_of_a_front_ends_at_the_lines() {
    let (p, _) = sample::front();
    let mut lines = vec![p.outline.clone()];
    lines.extend(p.inner.clone());
    let a = Areas::of(&lines).unwrap();
    let low = a.at(pt(5.0, 42.0)).unwrap();
    let copy = a.copy_out(&[low]).unwrap();
    assert_eq!(copy.outline.nodes.len(), 4);
    assert!(copy.inner.is_empty());
}

#[test]
fn areas_that_only_touch_at_a_point_or_not_at_all_are_apart() {
    let boxes = [Line::polygon([(0.0, 0.0), (5.0, 0.0), (5.0, 5.0), (0.0, 5.0)]), Line::polygon([(8.0, 0.0), (12.0, 0.0), (12.0, 5.0), (8.0, 5.0)])];
    let a = Areas::of(&boxes).unwrap();
    assert_eq!(a.copy_out(&[0, 1]), Err(AreaError::Apart));
    // One box in the other: the inner one is a line on the piece, whether it is chosen or not.
    let nested = [Line::polygon([(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)]), Line::polygon([(3.0, 3.0), (6.0, 3.0), (6.0, 6.0), (3.0, 6.0)])];
    let a = Areas::of(&nested).unwrap();
    for chosen in [vec![a.at(pt(1.0, 1.0)).unwrap()], vec![a.at(pt(1.0, 1.0)).unwrap(), a.at(pt(4.0, 4.0)).unwrap()]] {
        let c = a.copy_out(&chosen).unwrap();
        near(area(&c.outline), 81.0, 1e-9);
        assert_eq!(c.inner.len(), 1);
    }
}

#[test]
fn nearly_joined_and_doubled_lines_work() {
    // The lines stop up to 0.05 mm short of each other, and one side is drawn twice.
    let lines = [
        line(&[(0.0, 0.0), (10.0, 0.005)]),
        line(&[(10.0, 0.0), (10.0, 10.0)]),
        line(&[(10.0, 9.996), (0.0, 10.0)]),
        line(&[(0.0, 10.0), (0.0, 0.0)]),
        line(&[(0.0, 0.0), (0.0, 10.0)]),
        line(&[(0.0, 2.0), (0.0, 7.0)]),
    ];
    let a = Areas::of(&lines).unwrap();
    assert_eq!(a.len(), 1);
    near(area(&a.copy_out(&[0]).unwrap().outline), 100.0, 0.1);
}

#[test]
fn curves_that_cross_and_touch() {
    // An armhole-like curve that starts along a straight line before it leaves it.
    let curve = Line { nodes: vec![Node::new((0.0, 0.0), (0.0, 0.0), (6.0, 0.0)), Node::new((10.0, 8.0), (10.0, 3.0), (10.0, 8.0))], closed: false };
    let lines = [curve.clone(), line(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0)]), line(&[(0.0, 0.0), (10.0, 8.0)])];
    let a = Areas::of(&lines).unwrap();
    assert_eq!(a.len(), 2);
    let corner = a.at(pt(9.8, 0.3)).unwrap();
    let c = a.copy_out(&[corner]).unwrap();
    near(length(&c.outline), 18.0 + length(&curve), 1e-6);
    // Two curves that cross twice.
    let other = Line { nodes: vec![Node::new((0.0, 2.0), (0.0, 2.0), (4.0, 2.0)), Node::new((9.0, 9.0), (12.0, 2.0), (9.0, 9.0))], closed: false };
    let a = Areas::of(&[curve.clone(), other.clone(), line(&[(0.0, 0.0), (0.0, 2.0)])]).unwrap();
    assert!(!a.is_empty());
    let mid = curve.segment(0).unwrap().eval(0.5);
    assert!(a.path(0).unwrap().area().abs() > 0.1 && mid.is_finite());
}

proptest! {
    /// Any lines across a square divide it into areas that fill it exactly.
    #[test]
    fn lines_across_a_square_divide_all_of_it(
        cuts in prop::collection::vec((0.5f64..29.5, 0.5f64..29.5, any::<bool>()), 1..7),
        turn in 0.0f64..360.0,
    ) {
        let mut lines = vec![Line::polygon([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)])];
        for (a, b, level) in &cuts {
            lines.push(if *level { line(&[(-3.0, *a), (33.0, *b)]) } else { line(&[(*a, -3.0), (*b, 33.0)]) });
        }
        let by = Affine::rotate(turn.to_radians());
        let lines: Vec<Line> = lines.iter().map(|l| l.turned(by)).collect();
        let a = Areas::of(&lines).unwrap();
        let on: Vec<usize> = (0..a.len()).filter(|i| {
            let c = a.path(*i).unwrap().bounding_box().center();
            // The areas outside the square are triangles between the lines' ends.
            let c = by.inverse() * c;
            (0.0..30.0).contains(&c.x) && (0.0..30.0).contains(&c.y)
        }).collect();
        // Each cut makes one more area, and so does each place where two cuts cross in the square.
        let crossings = cuts.iter().enumerate().flat_map(|(i, x)| cuts.iter().skip(i + 1).map(move |y| (x, y))).filter(|(x, y)| {
            if x.2 != y.2 { true } else {
                let at = |c: &(f64, f64, bool), t: f64| c.0 + (c.1 - c.0) * (t + 3.0) / 36.0;
                (at(x, 0.0) - at(y, 0.0)) * (at(x, 30.0) - at(y, 30.0)) < 0.0
            }
        }).count();
        // Cuts that meet in one point, or closer than lines are joined, make fewer; that is rare.
        prop_assert!(on.len() <= 1 + cuts.len() + crossings && on.len() > cuts.len() / 2, "{} areas", on.len());
        let sum: f64 = on.iter().map(|i| a.path(*i).unwrap().area().abs()).sum();
        prop_assert!((sum - 900.0).abs() < 1.0, "{} areas: {sum}", on.len());
        let all = a.copy_out(&on).unwrap();
        prop_assert!((area(&all.outline) - 900.0).abs() < 1.0);
    }
}

//! The piece that picked lines go around, on invented lines.

#![allow(clippy::unwrap_used)]

use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, Point};
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::picked::{PickError, around};
use schnitt_kern::{Line, Node};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn line(points: &[(f64, f64)]) -> Line {
    Line::polyline(points.iter().copied())
}

fn curve(c: CubicBez) -> Line {
    Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// The straight line through `a` and `b` that sticks out by `by` at both ends.
fn past(a: Point, b: Point, by: f64) -> Line {
    let u = (b - a).normalize() * by;
    Line::polyline([a - u, b + u])
}

fn sorted(outline: &Line) -> Vec<f64> {
    let mut all: Vec<f64> = seams(outline).iter().map(|s| s.length).collect();
    all.sort_by(f64::total_cmp);
    all
}

/// All orders of `n` things.
fn orders(n: usize) -> Vec<Vec<usize>> {
    let Some(k) = n.checked_sub(1) else { return vec![vec![]] };
    orders(k).into_iter().flat_map(|o| (0..n).map(move |i| [&o[..i], &[k], &o[i..]].concat())).collect()
}

fn open(lines: &[Line]) -> Vec<Point> {
    let Err(PickError::Open(at)) = around(lines) else { unreachable!("it is not open") };
    at
}

/// A side that bends, between two slanted lines that cross it, and a straight side.
fn crossing() -> (Vec<Line>, Vec<f64>) {
    let side = CubicBez::new((20.0, -4.0), (26.0, 8.0), (14.0, 30.0), (21.0, 46.0));
    let (top, low) = (side.eval(0.11), side.eval(0.87));
    let (a, b) = (pt(1.3, 0.7), pt(-0.4, 39.1));
    let lines = vec![past(a, top, 3.0), curve(side), past(low, b, 1.5), past(b, a, 2.0)];
    let mut lengths = vec![a.distance(top), side.subsegment(0.11..0.87).arclen(1e-10), low.distance(b), b.distance(a)];
    lengths.sort_by(f64::total_cmp);
    (lines, lengths)
}

#[test]
fn lines_that_cross_are_cut_there_whatever_the_order_of_picking() {
    let (lines, lengths) = crossing();
    let first = around(&lines).unwrap();
    for order in orders(4) {
        let picked: Vec<Line> = order.iter().map(|i| lines[*i].clone()).collect();
        let made = around(&picked).unwrap();
        assert_eq!(made.outline, first.outline);
        assert_eq!(made.lines, picked, "nothing had to be moved");
    }
    let found = sorted(&first.outline);
    assert_eq!(found.len(), 4);
    assert!(found.iter().zip(&lengths).all(|(a, b)| (a - b).abs() < 1e-6), "{found:?} {lengths:?}");
    assert_eq!(first.edge, [true; 4]);
}

#[test]
fn the_seams_of_a_finished_outline_make_it_again() {
    let outline = Line {
        nodes: vec![
            Node::corner((0.0, 0.0)),
            Node::new((18.0, 1.0), (18.0, 1.0), (15.0, 9.0)),
            Node::new((22.0, 17.0), (17.0, 17.0), (22.0, 17.0)),
            Node::corner((21.0, 40.0)),
            Node::corner((0.0, 38.0)),
        ],
        closed: true,
    };
    let mut picked: Vec<Line> = seams(&outline).iter().map(|s| seam_line(&outline, s)).collect();
    assert_eq!(picked.len(), 5);
    let made = around(&picked).unwrap();
    assert!((area(&made.outline) - area(&outline)).abs() < 1e-9);
    assert_eq!(made.outline.nodes.len(), 5);

    // With a line across in place of the hem only what is above it is enclosed: the sides end there.
    picked.remove(3);
    picked.push(line(&[(-3.0, 25.0), (30.0, 25.0)]));
    let made = around(&picked).unwrap();
    assert_eq!(made.edge, [true; 5]);
    let side = sorted(&made.outline);
    assert!(side.iter().any(|l| (l - 25.0).abs() < 1e-6), "{side:?}");
}

#[test]
fn ends_that_nearly_meet_do() {
    // The top stops 0.8 mm before the right side, the hem runs 0.05 mm past it, and at the left the corner
    // is open by 0.7 mm.
    let lines = [
        line(&[(0.0, 0.05), (19.92, 0.05)]),
        line(&[(20.0, -3.0), (20.0, 30.0)]),
        line(&[(20.005, 27.0), (-1.0, 27.0)]),
        line(&[(-0.05, 0.0), (0.0, 29.0)]),
    ];
    for order in orders(4) {
        let made = around(&order.iter().map(|i| lines[*i].clone()).collect::<Vec<_>>()).unwrap();
        assert_eq!(seams(&made.outline).len(), 4, "{:?}", made.outline);
        // The right side runs exactly from where the top goes on straight to the hem.
        assert!(sorted(&made.outline).iter().any(|l| (l - 26.95).abs() < 0.03), "{:?}", sorted(&made.outline));
        let hem = order.iter().position(|i| *i == 2).unwrap();
        assert!(made.lines[hem].nodes.iter().any(|n| n.p.distance(pt(20.0, 27.0)) < 1e-9));
    }
    // A line that sticks out by a millimetre is no gap: it stays as it is drawn.
    let mut lines = crossing().0;
    let (a, b) = (lines[0].nodes[1].p, lines[0].nodes[0].p);
    lines[0].nodes[1].p = a + (b - a).normalize() * 2.95;
    lines[0].nodes[1] = Node::corner(lines[0].nodes[1].p);
    assert_eq!(around(&lines).unwrap().lines, lines);
    assert!(sorted(&around(&lines).unwrap().outline).iter().zip(crossing().1).all(|(a, b)| (a - b).abs() < 1e-6));
    // Two millimetres stay open.
    let wide = [line(&[(0.0, 0.0), (19.8, 0.0)]), line(&[(20.0, 0.0), (20.0, 30.0), (0.0, 30.0), (0.0, 0.0)])];
    assert_eq!(open(&wide).len(), 2);
}

#[test]
fn an_open_outline_says_where_to_go_on() {
    let (lines, _) = crossing();
    let near = |at: &[Point], p: Point| at.iter().any(|q| q.distance(p) < 1e-9);
    // One line: both ends. Three that cross: the far ends of the first and the last.
    assert_eq!(open(&lines[..1]).len(), 2);
    let at = open(&lines[..3]);
    assert!(at.len() == 2 && near(&at, lines[0].nodes[0].p) && near(&at, lines[2].nodes[1].p), "{at:?}");
    // An area is enclosed already, but a line beside it is not part of it: it is told, not dropped.
    let mut more = lines.clone();
    more.push(line(&[(40.0, 10.0), (40.0, 30.0)]));
    assert_eq!(open(&more), [pt(40.0, 10.0), pt(40.0, 30.0)]);
    assert_eq!(open(&[]), []);
}

#[test]
fn several_areas_are_one_piece_with_the_lines_between_them_on_it() {
    let mut lines = vec![
        line(&[(-2.0, 0.0), (22.0, 0.0)]),
        line(&[(-2.0, 40.0), (22.0, 40.0)]),
        line(&[(0.0, -2.0), (0.0, 42.0)]),
        line(&[(20.0, -2.0), (20.0, 42.0)]),
        // Across the piece and beyond it, a line that ends in it, and a closed one.
        line(&[(-2.0, 15.0), (25.0, 15.0)]),
        line(&[(5.0, 40.0), (5.0, 30.0)]),
        Line::polygon([(9.0, 20.0), (11.0, 20.0), (10.0, 28.0)]),
        // The left side is drawn twice.
        line(&[(0.0, 0.0), (0.0, 40.0)]),
    ];
    let made = around(&lines).unwrap();
    assert!((area(&made.outline) - 800.0).abs() < 1e-9 && (length(&made.outline) - 120.0).abs() < 1e-6);
    assert_eq!(made.outline.nodes.len(), 4);
    assert_eq!(made.edge, [true, true, true, true, false, false, false, true]);
    // Another part beside it is not one piece with it.
    lines.push(Line::polygon([(30.0, 0.0), (40.0, 0.0), (40.0, 9.0)]));
    assert_eq!(around(&lines), Err(PickError::Apart));
}

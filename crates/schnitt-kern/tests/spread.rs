//! Opening pieces along lines, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::measure::{area, seams};
use schnitt_kern::spread::{Opening, SpreadError, between, spread};
use schnitt_kern::{Line, Node, Piece, sample};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

fn opening(start: Point, end: Point, at_start: f64, at_end: f64) -> Opening {
    Opening { start, end, at_start, at_end }
}

/// A piece 20 cm wide and 30 cm long with a line across it.
fn skirt() -> Piece {
    Piece { outline: Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 30.0), (0.0, 30.0)]), inner: vec![Line::polyline([(0.0, 10.0), (20.0, 10.0)])] }
}

fn down(x: f64) -> (Point, Point) {
    (pt(x, 0.0), pt(x, 30.0))
}

#[test]
fn opened_evenly_the_piece_gets_wider_and_stays_a_rectangle() {
    let p = skirt();
    let (a, b) = down(8.0);
    let made = spread(&p, &[opening(a, b, 5.0, 5.0)], Some(pt(1.0, 1.0)), true, 0.01).unwrap();
    near(area(&made.outline), 30.0 * 25.0, 1e-6);
    let all = seams(&made.outline);
    assert_eq!(all.len(), 4, "the edge runs on without corners");
    for (s, l) in all.iter().zip([25.0, 30.0, 25.0, 30.0]) {
        near(s.length, l, 1e-6);
    }
    // The left part was held; the right one moved.
    assert!(made.outline.nodes.iter().any(|n| n.p.distance(pt(0.0, 0.0)) < 1e-9));
    assert!(made.outline.nodes.iter().any(|n| n.p.distance(pt(25.0, 30.0)) < 1e-9));
    // The line across was divided, and its right part went along.
    assert_eq!(made.inner.len(), 2);
    assert!(
        made.inner
            .iter()
            .any(|l| l.divided && l.line.nodes[0].p.distance(pt(13.0, 10.0)) < 1e-6 || l.line.nodes[1].p.distance(pt(13.0, 10.0)) < 1e-6)
    );
    assert_eq!(made.from.len(), made.outline.nodes.len());
}

#[test]
fn an_end_without_an_amount_is_the_point_to_turn_around() {
    let p = skirt();
    let (a, b) = down(10.0);
    let made = spread(&p, &[opening(a, b, 0.0, 6.0)], None, false, 0.01).unwrap();
    // The gap is a triangle with two legs of 30 cm and a base of 6 cm.
    near(area(&made.outline), 600.0 + 3.0 * (900.0f64 - 9.0).sqrt(), 1e-6);
    // The waist keeps its length, the hem is longer by 6 cm.
    let all: f64 = seams(&made.outline).iter().map(|s| s.length).sum();
    near(all, 106.0, 1e-6);
    assert_eq!(made.outline.nodes.iter().filter(|n| n.p.distance(a) < 1e-9).count(), 1);
}

#[test]
fn different_amounts_at_both_ends_measure_straight_across() {
    let p = skirt();
    let (a, b) = down(7.0);
    let made = spread(&p, &[opening(a, b, 2.0, 9.0)], Some(pt(19.0, 1.0)), false, 0.01).unwrap();
    let held = made.outline.nodes.iter().filter(|n| n.p == a || n.p == b).count();
    assert_eq!(held, 2);
    let gaps: Vec<f64> =
        made.outline.iter_segments().map(|s| s.p0.distance(s.p3)).filter(|l| [2.0, 9.0].iter().any(|g| (l - g).abs() < 1e-9)).collect();
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    // Each part keeps its area.
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    near(parts, 600.0, 1e-6);
}

#[test]
fn many_lines_open_at_once_evenly() {
    let p = skirt();
    let lines = between(&p.outline, down(4.0), down(16.0), 4, 0.01);
    assert_eq!(lines.len(), 4);
    for ((a, b), x) in lines.iter().zip([4.0, 8.0, 12.0, 16.0]) {
        assert!(a.distance(pt(x, 0.0)) < 1e-4 && b.distance(pt(x, 30.0)) < 1e-4, "{a:?} {b:?}");
    }
    let all: Vec<Opening> = lines.iter().map(|(a, b)| opening(*a, *b, 1.5, 1.5)).collect();
    let made = spread(&p, &all, None, true, 0.01).unwrap();
    near(area(&made.outline), 30.0 * 26.0, 1e-3);
    assert_eq!(made.parts.len(), 5);
    let fan: Vec<Opening> = lines.iter().map(|(a, b)| opening(*a, *b, 0.0, 3.0)).collect();
    let made = spread(&p, &fan, None, true, 0.01).unwrap();
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    near(parts, 600.0, 1e-3);
    near(area(&made.outline), 600.0 + 4.0 * 1.5 * (900.0f64 - 2.25).sqrt(), 1.0);
}

#[test]
fn overlapping_makes_the_edge_shorter_by_the_amount() {
    let p = skirt();
    let (a, b) = down(8.0);
    let made = spread(&p, &[opening(a, b, -2.0, -2.0)], None, true, 0.01).unwrap();
    near(area(&made.outline), 30.0 * 18.0, 1e-6);
    let made = spread(&p, &[opening(a, b, 0.0, -2.0)], None, true, 0.01).unwrap();
    let hem: f64 = made.outline.iter_segments().filter(|s| s.p0.y > 20.0 && s.p3.y > 20.0).map(|s| s.p0.distance(s.p3)).sum();
    near(hem, 18.0, 0.02);
}

#[test]
fn lines_that_share_an_end_open_like_a_fan() {
    let p = skirt();
    let top = pt(10.0, 0.0);
    let all = [5.0, 10.0, 15.0].map(|x| opening(top, pt(x, 30.0), 0.0, 4.0));
    let made = spread(&p, &all, Some(pt(1.0, 20.0)), false, 0.01).unwrap();
    assert_eq!(made.parts.len(), 4);
    assert_eq!(made.outline.nodes.iter().filter(|n| n.p.distance(top) < 1e-6).count(), 1);
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    near(parts, 600.0, 1e-6);
    // Opened at the shared end as well, the gaps follow one another there.
    let all = [5.0, 10.0, 15.0].map(|x| opening(top, pt(x, 30.0), 1.0, 4.0));
    let made = spread(&p, &all, Some(pt(1.0, 20.0)), false, 0.01).unwrap();
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    near(parts, 600.0, 1e-6);
    assert_eq!(made.outline.iter_segments().filter(|s| (s.p0.distance(s.p3) - 1.0).abs() < 1e-9).count(), 3);
}

#[test]
fn a_curved_edge_runs_on_across_the_gap() {
    let hem = Node::new((20.0, 30.0), (20.0, 30.0), (14.0, 34.0));
    let end = Node::new((0.0, 30.0), (6.0, 34.0), (0.0, 30.0));
    let p = Piece { outline: Line { nodes: vec![Node::corner((0.0, 0.0)), Node::corner((20.0, 0.0)), hem, end], closed: true }, inner: vec![] };
    let low = p.outline.segment(2).unwrap();
    use kurbo::ParamCurve;
    let b = low.eval(0.5);
    let made = spread(&p, &[opening(pt(b.x, 0.0), b, 0.0, 4.0)], None, true, 0.01).unwrap();
    assert_eq!(seams(&made.outline).len(), 4, "the hem stays one seam");
    let sharp = spread(&p, &[opening(pt(b.x, 0.0), b, 0.0, 4.0)], None, false, 0.01).unwrap();
    let bent = |l: &Line| l.iter_segments().filter(|s| (s.p0.distance(s.p3) - 4.0).abs() < 1e-9).any(|s| s.p1 != s.p0);
    assert!(bent(&made.outline) && !bent(&sharp.outline));
}

#[test]
fn opening_by_nothing_leaves_everything_as_it_was() {
    let (p, _) = sample::front();
    let made = spread(&p, &[opening(pt(4.0, 43.0), pt(0.0, 20.0), 0.0, 0.0)], None, true, 0.01).unwrap();
    near(area(&made.outline), area(&p.outline), 1e-9);
    assert_eq!(seams(&made.outline).len(), seams(&p.outline).len());
}

#[test]
fn a_line_may_end_at_a_darts_tip() {
    let (p, _) = sample::front();
    let made = spread(&p, &[opening(pt(12.0, 43.0), sample::TIP, 5.0, 0.0)], None, false, 0.01).unwrap();
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    near(parts, area(&p.outline), 1e-6);
    let gap = 2.5 * (sample::TIP.distance(pt(12.0, 43.0)).powi(2) - 6.25).sqrt();
    assert!((area(&made.outline) - area(&p.outline) - gap).abs() < 0.01, "{} {}", area(&made.outline) - area(&p.outline), gap);
}

#[test]
fn what_cannot_be_opened_says_why() {
    let p = skirt();
    let (a, b) = down(8.0);
    assert_eq!(spread(&p, &[], None, true, 0.01), Err(SpreadError::NoLine));
    let crossing = [opening(a, b, 1.0, 1.0), opening(pt(5.0, 0.0), pt(12.0, 30.0), 1.0, 1.0)];
    assert_eq!(spread(&p, &crossing, None, true, 0.01), Err(SpreadError::LinesCross));
    assert_eq!(spread(&p, &[opening(a, pt(8.0, 20.0), 1.0, 1.0)], None, true, 0.01), Err(SpreadError::EndInside));
    assert_eq!(spread(&p, &[opening(a, b, 0.0, 90.0)], None, true, 0.01), Err(SpreadError::TooFar));
}

/// Round pieces with several lines that don't cross, opened by all kinds of amounts: no part changes
/// its shape, every gap is a trapezoid between two parts, and the outline closes around all of it.
#[test]
fn whatever_is_opened_every_part_keeps_its_shape() {
    let mut seed = 7u64;
    let mut random = |from: f64, to: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * ((seed >> 33) as f64 / (1u64 << 31) as f64)
    };
    for round in 0..300 {
        let n = 40;
        let points: Vec<Point> = (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                let r = random(19.0, 20.0);
                pt(r * a.cos(), 1.4 * r * a.sin())
            })
            .collect();
        let backwards = round % 2 == 1;
        let shape = Line::polygon(if backwards { points.iter().rev().copied().collect::<Vec<_>>() } else { points.clone() });
        let p = Piece { outline: shape, inner: vec![Line::polyline([(-10.0, 0.3), (10.0, 0.2)])] };
        // Lines side by side from the lower edge to the upper one.
        let count = 1 + round % 4;
        let amounts: Vec<(f64, f64)> = (0..count).map(|_| (random(0.0, 3.0), random(0.0, 3.0))).collect();
        let all: Vec<Opening> = amounts
            .iter()
            .enumerate()
            .map(|(i, (a, b))| {
                let k = 5 + 3 * i;
                let line = (points[k], points[n - k]);
                if i % 2 == 0 { opening(line.0, line.1, *a, *b) } else { opening(line.1, line.0, *b, *a) }
            })
            .collect();
        let made = spread(&p, &all, None, false, 0.001).unwrap();
        assert_eq!(made.parts.len(), count + 1);
        let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
        near(parts, area(&p.outline), 1e-6);
        let gaps: f64 = all
            .iter()
            .map(|o| {
                let l = o.start.distance(o.end);
                let d = o.at_start - o.at_end;
                0.5 * (o.at_start + o.at_end) * (l * l - 0.25 * d * d).sqrt()
            })
            .sum();
        // The gaps lie side by side, so the areas add up exactly.
        near(area(&made.outline), parts + gaps, 1e-6);
        let inner: f64 = made.inner.iter().map(|l| schnitt_kern::measure::length(&l.line)).sum();
        near(inner, schnitt_kern::measure::length(&p.inner[0]), 1e-6);
        assert!((made.outline.signed_area() < 0.0) == (p.outline.signed_area() < 0.0));
    }
}

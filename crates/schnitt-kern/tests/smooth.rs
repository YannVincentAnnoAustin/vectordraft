//! Two lines made one rounded line, on invented armholes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, ParamCurveDeriv, Point, Vec2};
use schnitt_kern::measure::length;
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::smooth::{ROUNDNESS, SmoothError, Way, one_line, two_lines};
use schnitt_kern::{Cut, Line, Node, sample};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// A line of curves: point, handle, handle, point, handle…
fn curves(p: &[(f64, f64)]) -> Line {
    let at = |i: usize| p.get(i).copied().map(Point::from);
    let node = |i: usize| {
        let p = at(3 * i).unwrap();
        Node { p, h_in: (3 * i).checked_sub(1).and_then(at).unwrap_or(p), h_out: at(3 * i + 1).unwrap_or(p), smooth: true, divides: false }
    };
    Line { nodes: (0..=(p.len() - 1) / 3).map(node).collect(), closed: false }
}

fn armhole() -> Line {
    curves(&[(0.0, 0.0), (-1.2, 6.0), (-1.5, 9.0), (-0.5, 12.5), (0.6, 16.0), (4.0, 18.8), (9.5, 19.0)])
}

/// The two parts of `line`, divided at `t` of segment `seg`.
fn divided(line: &Line, seg: usize, t: f64) -> (Line, Line) {
    let mut l = line.clone();
    let i = l.insert(seg, t).unwrap();
    let of = |nodes: &[Node]| Line { nodes: nodes.to_vec(), closed: false };
    (of(&l.nodes[..=i]), of(&l.nodes[i..]))
}

fn places(line: &Line) -> Vec<Point> {
    line.iter_segments().flat_map(|c| (0..=40).map(move |k| c.eval(f64::from(k) / 40.0))).collect()
}

fn farthest(from: &Line, to: &Line) -> f64 {
    places(from).into_iter().map(|p| to.nearest(p).unwrap().distance).fold(0.0, f64::max)
}

fn direction(line: &Line, at_end: bool) -> Vec2 {
    let s = line.segment(if at_end { line.segments() - 1 } else { 0 }).unwrap();
    s.deriv().eval(if at_end { 1.0 } else { 0.0 }).to_vec2().normalize()
}

/// The ways the line bends, one after the other.
fn waves(line: &Line) -> usize {
    let mut last = 0.0;
    let mut count = 0;
    for c in line.iter_segments() {
        let (d, dd) = (c.deriv(), c.deriv().deriv());
        for k in 0..=60 {
            let t = f64::from(k) / 60.0;
            let (v, w) = (d.eval(t).to_vec2(), dd.eval(t).to_vec2());
            let bend = v.cross(w) / v.hypot().powi(3);
            if bend.abs() > 0.005 {
                count += usize::from(bend * last < 0.0);
                last = bend;
            }
        }
    }
    count
}

/// Without a corner anywhere, and with as few points as an armhole is drawn with.
fn assert_even(line: &Line) {
    assert!(line.nodes.len() <= 3, "{} points", line.nodes.len());
    for i in 1..line.nodes.len() - 1 {
        assert!(schnitt_kern::seam::turn(line, i) < 1e-6);
    }
}

fn turned(line: &Line, degrees: f64, about: (f64, f64)) -> Line {
    line.turned(Affine::rotate_about(degrees.to_radians(), Point::from(about)))
}

#[test]
fn a_kink_a_gap_and_an_overlap_become_one_curve_near_both() {
    for (seg, t) in [(0, 0.85), (1, 0.35)] {
        let (a, b) = divided(&armhole(), seg, t);
        let at = b.nodes[0].p;
        // Turned about the place where it was cut, about a point inside the piece to open and to overlap,
        // and moved to the side.
        for b in
            [turned(&b, -12.0, (at.x, at.y)), turned(&b, -9.0, (15.0, 7.0)), turned(&b, 8.0, (15.0, 7.0)), b.turned(Affine::translate((0.8, 0.2)))]
        {
            let made = two_lines(&a, &b, [0, 0], None, ROUNDNESS).unwrap();
            assert_eq!(made.way, Way::Along);
            assert_even(&made.line);
            // The outer ends and the directions there stay.
            let (first, last) = (made.line.nodes.first().unwrap().p, made.line.nodes.last().unwrap().p);
            assert_eq!((first, last), (a.nodes[0].p, b.nodes.last().unwrap().p));
            near(direction(&made.line, false).cross(direction(&a, false)), 0.0, 1e-9);
            near(direction(&made.line, true).cross(direction(&b, true)), 0.0, 1e-9);
            // It bends one way as the armhole did, and is off neither part by more than half the step or so.
            assert_eq!(waves(&made.line), waves(&armhole()));
            assert!(farthest(&a, &made.line).max(farthest(&b, &made.line)) < 0.75);
            near(made.after, length(&made.line), 1e-9);
            near(made.before[0] + made.before[1], length(&a) + length(&b), 1e-6);
            // The lines may be given and drawn either way round.
            for (x, y) in [(b.clone(), a.clone()), (a.clone(), backwards(&b)), (backwards(&b), backwards(&a))] {
                let other = two_lines(&x, &y, [0, 0], None, ROUNDNESS).unwrap();
                assert!(farthest(&other.line, &made.line) < 0.02, "{}", farthest(&other.line, &made.line));
                // It runs the way the first of them did.
                assert!(other.line.nodes[0].p == x.nodes[0].p || other.line.nodes.last().unwrap().p == x.nodes.last().unwrap().p);
            }
        }
    }
}

#[test]
fn an_uncut_line_stays_as_it_is_and_roundness_goes_from_near_to_round() {
    let (a, b) = divided(&armhole(), 0, 0.85);
    let same = two_lines(&a, &b, [0, 0], Some(Way::Along), 0.0).unwrap();
    assert!(farthest(&armhole(), &same.line) < 0.05);
    near(same.after, length(&armhole()), 0.03);
    let at = b.nodes[0].p;
    let b = turned(&b, -12.0, (at.x, at.y));
    let off: Vec<f64> = [0.0, 50.0, 100.0]
        .into_iter()
        .map(|r| two_lines(&a, &b, [0, 0], None, r).unwrap().line)
        .map(|l| farthest(&a, &l).max(farthest(&b, &l)))
        .collect();
    assert!(off[0] < off[1] && off[1] < off[2], "{off:?}");
}

#[test]
fn both_halves_of_a_sleeve_cap_keep_their_one_turn() {
    let cap = curves(&[(0.0, 14.0), (4.0, 14.0), (6.0, 9.0), (9.0, 4.5), (11.0, 1.5), (14.0, 0.0), (17.0, 0.0)]);
    let (a, b) = divided(&cap, 1, 0.3);
    let at = b.nodes[0].p;
    let made = two_lines(&a, &turned(&b, 8.0, (at.x, at.y)), [0, 0], None, ROUNDNESS).unwrap();
    assert_even(&made.line);
    assert_eq!(waves(&made.line), 1);
}

#[test]
fn lines_beside_each_other_become_the_line_in_the_middle() {
    let a = armhole();
    let b = curves(&[(0.6, 0.0), (0.6, 8.0), (1.2, 12.0), (2.8, 15.0), (4.5, 18.0), (7.0, 19.2), (10.0, 19.0)]);
    for b in [b.clone(), backwards(&b)] {
        let made = two_lines(&a, &b, [0, 0], None, ROUNDNESS).unwrap();
        assert_eq!(made.way, Way::Between);
        let forward = if b.nodes[0].p.y < 1.0 { b.clone() } else { backwards(&b) };
        // Halfway between the places that are the same share of the way along each line.
        let along = |l: &Line, t: f64| schnitt_kern::measure::place_on(l, &schnitt_kern::measure::seams(l)[0], t * length(l));
        for k in 0..=20 {
            let t = f64::from(k) / 20.0;
            let middle = along(&a, t).midpoint(along(&forward, t));
            assert!(made.line.nearest(middle).unwrap().distance < 0.015, "{t}");
        }
        assert_eq!(made.line.nodes[0].p, a.nodes[0].p.midpoint(forward.nodes[0].p));
    }
    // Between two straight lines it is straight, and exactly as long as their mean here.
    let (a, b) = (Line::polyline([(0.0, 0.0), (0.0, 20.0)]), Line::polyline([(2.0, 0.0), (2.0, 24.0)]));
    let made = two_lines(&a, &b, [0, 0], None, ROUNDNESS).unwrap();
    assert_eq!(made.line, Line::polyline([(1.0, 0.0), (1.0, 22.0)]));
}

/// The two parts of the armhole of the sample front after it was cut to the dart's tip and turned.
fn cut_open(degrees: f64) -> (Line, usize, usize) {
    let (piece, _) = sample::front();
    let arm = piece.outline.segment(5).unwrap();
    let cut = Cut::plan(&piece, arm.eval(0.5), sample::TIP, 0.05).unwrap();
    let turned = cut.turn(cut.smaller(), degrees.to_radians());
    let near = |p: Point| {
        let l = &turned.outline;
        let off = |i: usize| l.segment(i).unwrap().eval(0.5).distance(p);
        (0..l.segments()).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap()
    };
    let (upper, lower) = (near(turned.by * arm.subsegment(0.0..0.5).eval(0.5)), near(arm.subsegment(0.5..1.0).eval(0.5)));
    (turned.outline.clone(), upper, lower)
}

#[test]
fn a_cut_armhole_is_one_edge_of_a_closed_piece_again() {
    for degrees in [5.0, 12.0, -4.0, -8.0] {
        let (outline, upper, lower) = cut_open(degrees);
        for (a, b) in [(upper, lower), (lower, upper)] {
            let made = one_line(&outline, a, b, None, ROUNDNESS).unwrap();
            assert_eq!(made.way, Way::Along);
            assert!(made.line.closed && !crosses_itself(&made.line), "{degrees}");
            assert_even(&made.curve);
            // The cut's two edges are gone; every other edge is there, unchanged.
            assert_eq!(made.line.segments(), outline.segments() - 4 + made.curve.segments());
            assert_eq!(made.from.len(), made.line.segments());
            for (i, old) in made.from.iter().enumerate().skip(made.curve.segments()) {
                assert_eq!(made.line.segment(i), outline.segment(*old));
            }
            let sum = schnitt_kern::measure::segment_length(&outline, upper) + schnitt_kern::measure::segment_length(&outline, lower);
            near(made.before[0] + made.before[1], sum, 1e-9);
            assert!((made.line.signed_area() / outline.signed_area() - 1.0).abs() < 0.05);
        }
    }
}

#[test]
fn a_slight_kink_divides_one_edge_and_a_smooth_one_is_refused() {
    // 3 degrees are no corner: both clicks are on one seam.
    let (a, b) = divided(&armhole(), 0, 0.85);
    let at = b.nodes[0].p;
    let b = turned(&b, -3.0, (at.x, at.y));
    let mut nodes = a.nodes.clone();
    nodes.last_mut().unwrap().h_out = b.nodes[0].h_out;
    nodes.extend(b.nodes.iter().skip(1));
    nodes.extend([Node::corner((30.0, 20.0)), Node::corner((30.0, 0.0))]);
    let outline = Line { nodes, closed: true };
    let made = one_line(&outline, 0, 2, None, ROUNDNESS).unwrap();
    assert_even(&made.curve);
    near(made.before[0], length(&a), 1e-6);
    assert_eq!(one_line(&outline, 0, 0, None, ROUNDNESS), Err(SmoothError::SameLine));
    // The two long edges of a square run back to back: there is no line in the middle for the piece.
    let square = Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)]);
    for way in [Some(Way::Between), None] {
        assert_eq!(one_line(&square, 0, 2, way, ROUNDNESS), Err(SmoothError::BackToBack));
    }
    let far = two_lines(&Line::polyline([(0.0, 0.0), (5.0, 0.0)]), &Line::polyline([(40.0, 0.0), (45.0, 0.0)]), [0, 0], None, ROUNDNESS);
    assert_eq!(far, Err(SmoothError::TooFar));
    let ring = Line {
        nodes: curves(&[(0.0, 0.0), (0.0, 5.0), (10.0, 5.0), (10.0, 0.0), (10.0, -5.0), (0.0, -5.0), (0.0, 0.0)]).nodes[..2].to_vec(),
        closed: true,
    };
    assert!(one_line(&ring, 0, 1, None, ROUNDNESS).is_err());
}

//! Cutting and turning invented pieces: lengths, areas and closed outlines.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use proptest::prelude::*;
use schnitt_kern::measure::{self, length, seams};
use schnitt_kern::{Amount, Cut, CutError, Line, Node, Piece, Side};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// An invented front: neckline, shoulder with a dart of 14°, armhole, side, waist, centre front.
/// The second shoulder part has `longer` cm more dart leg than the first.
fn front(longer: f64) -> Piece {
    let tip = pt(10.5, 25.0);
    let open = Affine::rotate_about(14f64.to_radians(), tip);
    let mouth = pt(11.0, 1.6);
    let mut second = open * mouth;
    second += (second - tip).normalize() * longer;
    let shoulder = second + (8.2, 3.6);
    let end = shoulder + (2.2, 16.5);
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::corner(mouth),
            Node::corner(tip),
            Node::corner(second),
            Node::new(shoulder, shoulder, shoulder + (-2.6, 6.5)),
            Node::new(end, shoulder + (-2.2, 14.0), end),
            Node::corner((end.x - 1.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    let bust = Line::polyline([(0.0, 25.0), (end.x - 0.4, 25.0)]);
    let waist = Line::polyline([(0.0, 40.0), (end.x - 0.9, 40.0)]);
    let square = Line::polygon([(1.0, 27.0), (11.0, 27.0), (11.0, 37.0), (1.0, 37.0)]);
    Piece { outline, inner: vec![bust, waist, square] }
}

/// A place in the middle of the armhole.
fn armhole(p: &Piece) -> Point {
    let s = p.outline.segment(5).unwrap();
    kurbo::ParamCurve::eval(&s, 0.6)
}

const TIP: Point = Point::new(10.5, 25.0);

fn total(p: &Piece) -> f64 {
    measure::area(&p.outline)
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

#[test]
fn closing_the_shoulder_dart_moves_it_into_the_armhole() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let dart = cut.dart(side).unwrap();
    near(dart.angle.to_degrees(), 14.0, 1e-9);
    near(dart.legs.0, dart.legs.1, 1e-9);
    let before = seams(&p.outline);
    let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    assert!(t.joined);
    assert_eq!(t.step, 0.0);
    // One closed outline with the same area; the dart's opening went from the shoulder to the armhole.
    near(measure::area(&t.outline), total(&p), 1e-6);
    let after = seams(&t.outline);
    let lengths = |s: &[schnitt_kern::measure::Seam]| s.iter().map(|s| s.length).collect::<Vec<_>>();
    let (b, a) = (lengths(&before), lengths(&after));
    // Before: neck, shoulder 1, leg, leg, shoulder 2, armhole, side, waist, centre.
    // After: neck, shoulder 1, shoulder 2, armhole top, leg, leg, armhole bottom, side, waist, centre.
    assert_eq!((b.len(), a.len()), (9, 10), "{b:?}\n{a:?}");
    let find = |list: &[f64], v: f64| list.iter().any(|x| (x - v).abs() < 1e-5);
    for i in [0, 1, 4, 6, 7, 8] {
        assert!(find(&a, b[i]), "seam {i} of {} is gone: {a:?}", b[i]);
    }
    let legs: Vec<f64> = a.iter().copied().filter(|v| (v - cut.length()).abs() < 1e-6).collect();
    assert_eq!(legs.len(), 2);
    near(a.iter().sum::<f64>(), b.iter().sum::<f64>() - 2.0 * dart.legs.0 + 2.0 * cut.length(), 1e-5);
    // The line the closed dart leaves runs from the shoulder to the tip.
    let old = t.inner.iter().find(|i| i.from.is_none()).unwrap();
    near(length(&old.line), dart.legs.0, 1e-9);
    assert_eq!(old.line.nodes[1].p, TIP);
}

#[test]
fn both_sides_close_the_dart_and_each_part_keeps_its_area() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    near(cut.area(Side::A) + cut.area(Side::B), total(&p), 1e-6);
    for side in [Side::A, Side::B] {
        for percent in [0.0, 50.0, 100.0, 120.0] {
            let angle = cut.angle_for(Amount::Percent(percent), side).unwrap();
            let t = cut.turn(side, angle);
            assert_eq!(t.joined, percent == 100.0);
            assert!(t.outline.closed);
            // Turned as a whole: the turned part's signed area and the rest's add up.
            near(measure::area(&t.outline), total(&p), 1e-6);
            let moved = t.by * cut.region(side).clone();
            near(moved.area().abs(), cut.area(side), 1e-9);
            near(cut.opening(angle), 2.0 * cut.length() * (angle / 2.0).sin(), 1e-12);
        }
    }
}

#[test]
fn the_new_dart_opens_by_the_typed_centimetres() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let t = cut.turn(side, cut.angle_for(Amount::Cm(2.5), side).unwrap());
    let ends: Vec<Point> = t.outline.nodes.iter().map(|n| n.p).filter(|q| (q.distance(TIP) - cut.length()).abs() < 1e-9).collect();
    assert_eq!(ends.len(), 2);
    near(ends[0].distance(ends[1]), 2.5, 1e-9);
    assert!(!cut.contains(Side::A, ends[0].midpoint(ends[1])) || !cut.contains(Side::B, ends[0].midpoint(ends[1])));
    // The gap between them is outside the piece.
    assert_eq!(t.outline.to_path().winding(ends[0].midpoint(ends[1])), 0);
    assert_eq!(cut.angle_for(Amount::Cm(100.0), side), Err(CutError::TooWide));
}

#[test]
fn a_clockwise_or_mirrored_piece_closes_the_same_way() {
    let p = front(0.0);
    let mirror = Affine::scale_non_uniform(-1.0, 1.0);
    let reversed = |l: &Line| Line { nodes: l.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect(), closed: l.closed };
    let pieces = [
        (Piece { outline: reversed(&p.outline), inner: p.inner.clone() }, Affine::IDENTITY),
        (Piece { outline: p.outline.turned(mirror), inner: vec![] }, mirror),
        (Piece { outline: reversed(&p.outline.turned(mirror)), inner: vec![] }, mirror),
    ];
    for (q, by) in pieces {
        let cut = Cut::plan(&q, by * armhole(&p), by * TIP, 0.01).unwrap();
        for side in [Side::A, Side::B] {
            near(cut.dart(side).unwrap().angle.to_degrees(), 14.0, 1e-9);
            let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
            assert!(t.joined);
            near(measure::area(&t.outline), total(&p), 1e-6);
        }
    }
}

#[test]
fn legs_of_unequal_length_leave_a_step() {
    let p = front(0.7);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    for side in [Side::A, Side::B] {
        let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
        assert!(t.joined);
        near(t.step, 0.7, 1e-9);
        near(measure::area(&t.outline), total(&p), 1e-6);
        assert!(seams(&t.outline).iter().any(|s| (s.length - 0.7).abs() < 1e-9));
    }
}

#[test]
fn a_piece_without_a_dart_opens_around_the_end_of_the_line() {
    let p = Piece { outline: Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 60.0), (0.0, 60.0)]), inner: vec![] };
    let cut = Cut::plan(&p, pt(8.0, 60.0), pt(9.0, 0.0), 0.01).unwrap();
    let side = cut.smaller();
    assert_eq!(cut.dart(side), None);
    assert_eq!(cut.angle_for(Amount::Percent(50.0), side), Err(CutError::NoDart));
    let t = cut.turn(side, cut.angle_for(Amount::Cm(3.0), side).unwrap());
    near(measure::area(&t.outline), 1200.0, 1e-9);
    let hem: Vec<Point> = t.outline.nodes.iter().map(|n| n.p).filter(|q| (q.distance(cut.tip()) - cut.length()).abs() < 1e-9).collect();
    near(hem[0].distance(hem[1]), 3.0, 1e-9);
    // Back to nothing: the outline is what it was, with the two points of the line.
    let closed = cut.turn(side, cut.angle_for(Amount::Cm(0.0), side).unwrap());
    near(measure::area(&closed.outline), 1200.0, 1e-9);
    assert_eq!(closed.outline.nodes.len(), 6);
    // Taking width out overlaps, and stays one closed outline.
    let less = cut.turn(side, cut.angle_for(Amount::Cm(-2.0), side).unwrap());
    near(measure::area(&less.outline), 1200.0, 1e-9);
}

#[test]
fn what_is_left_of_a_dart_can_be_moved_again() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let half = cut.turn(side, cut.angle_for(Amount::Percent(50.0), side).unwrap()).into_piece();
    assert_eq!(half.outline.nodes.iter().filter(|n| n.p == TIP).count(), 2);
    // From the waist: one side closes what is left at the shoulder, the other what is in the armhole.
    let cut = Cut::plan(&half, pt(12.0, 43.0), TIP, 0.01).unwrap();
    let (a, b) = (cut.dart(Side::A).unwrap(), cut.dart(Side::B).unwrap());
    near(a.angle.to_degrees(), 7.0, 1e-9);
    near(b.angle.to_degrees(), 7.0, 1e-9);
    assert!((a.legs.0 - b.legs.0).abs() > 1.0, "two different darts");
    for side in [Side::A, Side::B] {
        let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
        assert!(t.joined);
        near(measure::area(&t.outline), total(&p), 1e-6);
        assert_eq!(t.outline.nodes.iter().filter(|n| n.p == TIP).count(), 2);
    }
    // And the part between the two darts turns on its own.
    let shoulder = half.outline.nearest(pt(16.0, 2.0)).unwrap().p;
    let top = Cut::plan(&half, shoulder, TIP, 0.01).unwrap();
    assert!(top.dart(Side::A).is_some() && top.dart(Side::B).is_some());
}

#[test]
fn a_dart_turned_past_closed_closes_backwards() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let over = cut.turn(side, cut.angle_for(Amount::Percent(120.0), side).unwrap()).into_piece();
    let cut = Cut::plan(&over, pt(12.0, 43.0), TIP, 0.01).unwrap();
    let angles = [Side::A, Side::B].map(|s| cut.dart(s).unwrap().angle.to_degrees());
    assert!(angles.iter().any(|a| (a + 2.8).abs() < 1e-9), "{angles:?}");
    assert!(angles.iter().any(|a| (a - 16.8).abs() < 1e-9), "{angles:?}");
}

#[test]
fn lines_inside_are_cut_and_turn_along() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    let of = |i: usize| t.inner.iter().filter(|q| q.from == Some(i)).collect::<Vec<_>>();
    // The bust line goes through the tip and is divided there; the part below the armhole stays.
    let bust = of(0);
    assert_eq!(bust.len(), 2);
    near(bust.iter().map(|q| length(&q.line)).sum(), length(&p.inner[0]), 1e-9);
    // The waist line and the control square are untouched.
    for i in [1, 2] {
        let q = of(i);
        assert_eq!(q.len(), 1);
        assert_eq!((&q[0].line, q[0].divided), (&p.inner[i], false));
        assert!(!q[0].moved);
    }
}

#[test]
fn a_closed_line_inside_is_divided_where_the_cut_crosses_it() {
    let p = Piece {
        outline: Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 60.0), (0.0, 60.0)]),
        inner: vec![Line::polygon([(5.0, 20.0), (15.0, 20.0), (15.0, 30.0), (5.0, 30.0)])],
    };
    let cut = Cut::plan(&p, pt(10.0, 60.0), pt(10.0, 0.0), 0.01).unwrap();
    let t = cut.turn(Side::A, cut.angle_for(Amount::Cm(3.0), Side::A).unwrap());
    assert_eq!(t.inner.len(), 2);
    assert_eq!(t.inner.iter().filter(|q| q.moved).count(), 1);
    for q in &t.inner {
        assert!(q.divided && !q.line.closed);
        near(length(&q.line), 20.0, 1e-9);
    }
}

#[test]
fn a_curved_leg_closes_without_joining() {
    let mut p = front(0.0);
    p.outline.nodes[2].h_out = pt(10.2, 12.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let dart = cut.dart(side).unwrap();
    assert!(!dart.straight);
    let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    assert!(!t.joined && t.outline.closed);
    near(measure::area(&t.outline), total(&p), 1e-6);
}

#[test]
fn points_on_the_legs_do_not_stop_the_dart_from_closing() {
    let mut p = front(0.0);
    p.outline.insert(2, 0.3).unwrap();
    p.outline.insert(4, 0.5).unwrap();
    let cut = Cut::plan(&p, armhole(&front(0.0)), TIP, 0.01).unwrap();
    let side = cut.smaller();
    let t = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    assert!(t.joined);
    near(measure::area(&t.outline), total(&p), 1e-6);
    // The tip and one end of the legs are gone, the cut's three points are new.
    assert_eq!(t.outline.nodes.len(), 10);
}

#[test]
fn lines_that_cannot_be_cut_say_why() {
    let p = front(0.0);
    let plan = |s: Point, t: Point| Cut::plan(&p, s, t, 0.01).map(|_| ()).unwrap_err();
    assert_eq!(plan(armhole(&p), pt(12.0, 30.0)), CutError::TipInside);
    assert_eq!(plan(pt(12.0, 30.0), TIP), CutError::StartOffEdge);
    assert_eq!(plan(TIP, TIP), CutError::TooShort);
    // Down the dart's leg, from its end and from a place on it.
    assert_eq!(plan(pt(11.0, 1.6), TIP), CutError::AlongEdge);
    assert_eq!(plan(pt(11.0, 1.6).lerp(TIP, 0.4), TIP), CutError::AlongEdge);
    // Across the dart.
    assert_eq!(plan(armhole(&p), pt(9.0, 0.8)), CutError::Crosses);
    // Outside: between the two ends of the dart's legs.
    let second = Affine::rotate_about(14f64.to_radians(), TIP) * pt(11.0, 1.6);
    assert_eq!(plan(pt(11.0, 1.6), second), CutError::Outside);
    let open = Piece { outline: Line::polyline([(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)]), inner: vec![] };
    assert_eq!(Cut::plan(&open, pt(0.0, 0.0), pt(5.0, 5.0), 0.01).map(|_| ()), Err(CutError::NoOutline));
}

#[test]
fn the_cut_can_start_at_a_corner() {
    let p = front(0.0);
    let shoulder = p.outline.nodes[5].p;
    let cut = Cut::plan(&p, shoulder, TIP, 0.01).unwrap();
    let t = cut.turn(cut.smaller(), cut.angle_for(Amount::Percent(100.0), cut.smaller()).unwrap());
    assert!(t.joined);
    near(measure::area(&t.outline), total(&p), 1e-6);
}

#[test]
fn one_turn_takes_less_than_a_millisecond_or_so() {
    let p = front(0.0);
    let cut = Cut::plan(&p, armhole(&p), TIP, 0.01).unwrap();
    let start = std::time::Instant::now();
    for i in 0..200 {
        std::hint::black_box(cut.turn(Side::A, f64::from(i) * 0.001));
    }
    // Far above what it takes, also in a debug build on a busy machine.
    assert!(start.elapsed().as_millis() < 200 * 5, "{:?}", start.elapsed());
}

proptest! {
    /// A many-sided piece with one dart of any width: closing it from any edge keeps the area,
    /// every seam and one closed outline.
    #[test]
    fn any_piece_with_a_dart_keeps_its_measures(
        radii in prop::collection::vec(20.0f64..40.0, 5..12),
        width in 2.0f64..40.0,
        depth in 0.3f64..0.7,
        pick in 0usize..100,
        t in 0.05f64..0.95,
        percent in -30.0f64..140.0,
        first in any::<bool>(),
    ) {
        let n = radii.len();
        // The dart sits at angle 0, the corners are spread over the rest of the circle.
        let mouth = radii[0].max(25.0);
        let tip = pt(mouth * (1.0 - depth), 0.0);
        let half = (width / 2.0).to_radians();
        let leg = mouth * depth;
        let mut points = vec![tip, tip + leg * kurbo::Vec2::new(half.cos(), half.sin())];
        for (i, r) in radii.iter().enumerate() {
            let a = 0.9 + (std::f64::consts::TAU - 1.8) * i as f64 / (n - 1) as f64;
            points.push(pt(r * a.cos(), r * a.sin()));
        }
        points.push(tip + leg * kurbo::Vec2::new(half.cos(), -half.sin()));
        let p = Piece { outline: Line::polygon(points), inner: vec![] };
        let edge = 2 + pick % (n - 1);
        let s = p.outline.nodes[edge].p.lerp(p.outline.nodes[edge + 1].p, t);
        let Ok(cut) = Cut::plan(&p, s, tip, 0.01) else { return Ok(()) };
        let side = if first { Side::A } else { Side::B };
        let dart = cut.dart(side).unwrap();
        prop_assert!((dart.angle.to_degrees() - width).abs() < 1e-6);
        let before = length(&p.outline);
        for amount in [percent, 100.0] {
            let turned = cut.turn(side, cut.angle_for(Amount::Percent(amount), side).unwrap());
            prop_assert!((measure::area(&turned.outline) - total(&p)).abs() < 1e-6);
            let legs = if turned.joined { 2.0 * cut.length() - 2.0 * leg } else { 2.0 * cut.length() };
            prop_assert!((length(&turned.outline) - before - legs).abs() < 1e-6);
            prop_assert_eq!(turned.joined, (amount - 100.0).abs() < 1e-9);
        }
    }
}

/// A line drawn from the armhole to the tip, its ends moved by `short` (at the tip) and `out` (at the
/// armhole) cm along it.
fn drawn(p: &Piece, short: f64, out: f64) -> Line {
    let (a, way) = (armhole(p), (TIP - armhole(p)).normalize());
    Line::polyline([a - way * out, TIP - way * short])
}

fn ends(cut: &Line) -> (Point, Point) {
    (cut.nodes.first().unwrap().p, cut.nodes.last().unwrap().p)
}

#[test]
fn a_drawn_line_gives_the_cut_on_its_own_points() {
    let p = front(0.0);
    let a = armhole(&p);
    // Exactly, a millimetre short of the tip, and drawn out beyond the armhole.
    for (short, out) in [(0.0, 0.0), (0.09, 0.0), (0.0, 2.0), (0.0, -0.09)] {
        let (start, tip) = ends(&schnitt_kern::drawn_cut(&p.outline, &drawn(&p, short, out), TIP).unwrap().unwrap());
        near(start.distance(a), 0.0, 1e-9);
        near(tip.distance(TIP), 0.0, 1e-9);
    }
}

#[test]
fn a_drawn_line_that_misses_says_by_how_much() {
    let p = front(0.0);
    let says = |line: Line| schnitt_kern::drawn_cut(&p.outline, &line, TIP).unwrap().unwrap_err().to_string();
    assert_eq!(says(drawn(&p, 0.3, 0.0)), "The line ends 3 mm before the dart's tip");
    assert_eq!(says(drawn(&p, 0.0, -0.45)), "The line ends 4.5 mm before the edge");
    let a = armhole(&p);
    assert!(says(Line::polyline([a, TIP + (0.0, 0.8)])).contains("8 mm beside the dart's tip"));
    let bent = a.midpoint(TIP) + (0.0, 1.0);
    assert!(says(Line::polyline([a, bent, TIP])).contains("corner"));
    // A line somewhere else is none of this piece.
    assert!(schnitt_kern::drawn_cut(&p.outline, &Line::polyline([(60.0, 10.0), (60.0, 30.0)]), TIP).is_none());
}

#[test]
fn without_a_dart_at_it_the_end_nearer_to_the_click_opens() {
    let p = front(0.0);
    let line = Line::polyline([(-3.0, 33.0), (40.0, 33.0)]);
    let side = |x: f64| ends(&schnitt_kern::drawn_cut(&p.outline, &line, pt(x, 33.0)).unwrap().unwrap());
    let (start, tip) = side(2.0);
    near(start.distance(pt(0.0, 33.0)), 0.0, 1e-9);
    near(tip.y, 33.0, 1e-9);
    let (other, turns) = side(20.0);
    near(other.distance(tip), 0.0, 1e-9);
    near(turns.distance(start), 0.0, 1e-9);
}

/// A curve from `from` to `to` that bows `by` to one side, drawn in two stretches.
fn bow(from: Point, to: Point, by: kurbo::Vec2) -> Line {
    let mut line = Line { nodes: vec![Node::new(from, from, from.lerp(to, 0.3) + by), Node::new(to, from.lerp(to, 0.7) + by, to)], closed: false };
    line.insert(0, 0.4);
    line
}

/// The two legs that a cut to `tip` opened: the seams that end and start there.
fn legs(outline: &Line, tip: Point) -> Vec<f64> {
    let mut all: Vec<f64> = seams(outline).iter().filter(|s| s.start.distance(tip) < 1e-6 || s.end.distance(tip) < 1e-6).map(|s| s.length).collect();
    all.sort_by(f64::total_cmp);
    all
}

#[test]
fn a_curved_cut_turns_the_part_and_both_legs_are_the_same_curve() {
    let p = front(0.0);
    let line = bow(armhole(&p), TIP, (0.0, 1.8).into());
    let long = length(&line);
    assert!(long > armhole(&p).distance(TIP) + 0.1);
    let cut = Cut::plan_along(&p, &line, 1e-3).unwrap();
    near(cut.length(), long, 1e-6);
    near(cut.area(Side::A) + cut.area(Side::B), total(&p), 1e-6);
    for side in [Side::A, Side::B] {
        for percent in [40.0, 100.0] {
            let turned = cut.turn(side, cut.angle_for(Amount::Percent(percent), side).unwrap());
            let closed = percent == 100.0;
            assert_eq!(turned.joined, closed);
            near(measure::area(&turned.outline), total(&p), 1e-6);
            let old = if closed { 2.0 * pt(11.0, 1.6).distance(TIP) } else { 0.0 };
            near(length(&turned.outline), length(&p.outline) + 2.0 * long - old, 1e-6);
            let legs = legs(&turned.outline, TIP);
            assert_eq!(legs.len(), if closed { 2 } else { 4 });
            assert_eq!(legs.iter().filter(|l| (**l - long).abs() < 1e-6).count(), 2, "{legs:?}");
            // The lines on the piece keep their length, whatever the curve divides.
            let inner = |i: usize| turned.inner.iter().filter(|l| l.from == Some(i)).map(|l| length(&l.line)).sum::<f64>();
            p.inner.iter().enumerate().for_each(|(i, l)| near(inner(i), length(l), 1e-4));
        }
    }
    // Its opening is as wide as was asked for, straight across.
    let turned = cut.turn(Side::B, cut.angle_for(Amount::Cm(2.0), Side::B).unwrap());
    let a = armhole(&p);
    near(a.distance(turned.by * a), 2.0, 1e-9);
}

#[test]
fn a_dart_with_curved_legs_closes_into_one_curve_again() {
    let p = front(0.0);
    let line = bow(armhole(&p), TIP, (0.0, 1.8).into());
    let cut = Cut::plan_along(&p, &line, 1e-3).unwrap();
    let there = cut.turn(Side::B, cut.angle_for(Amount::Percent(100.0), Side::B).unwrap());
    let moved = Piece { outline: there.outline, inner: vec![] };
    // Back to the side seam, along another curve.
    let side = moved.outline.nearest(pt(24.0, 34.0)).unwrap().p;
    let next = Cut::plan_along(&moved, &bow(side, TIP, (0.0, -1.0).into()), 1e-3).unwrap();
    for side in [Side::A, Side::B] {
        let back = next.turn(side, next.angle_for(Amount::Percent(100.0), side).unwrap());
        assert!(back.joined);
        let old = back.inner.iter().find(|l| l.from.is_none()).unwrap();
        near(length(&old.line), length(&line), 1e-5);
        near(measure::area(&back.outline), total(&p), 1e-5);
        near(length(&back.outline), length(&moved.outline) - 2.0 * length(&line) + 2.0 * next.length(), 1e-5);
    }
}

#[test]
fn a_drawn_curve_is_cut_along_from_the_edge_to_the_tip_or_the_other_edge() {
    let p = front(0.0);
    let a = armhole(&p);
    let cut = |line: &Line, near: Point| schnitt_kern::drawn_cut(&p.outline, line, near).unwrap();
    let line = bow(a, TIP, (0.0, 1.8).into());
    let found = cut(&line, TIP).unwrap();
    near(ends(&found).0.distance(a), 0.0, 1e-9);
    near(length(&found), length(&line), 1e-6);
    // Drawn from the tip, and out beyond the armhole: what sticks out is left off.
    let out = bow(TIP, a + (a - TIP).normalize() * 2.0, (0.0, 1.8).into());
    let (start, tip) = ends(&cut(&out, TIP).unwrap());
    near(p.outline.nearest(start).unwrap().distance, 0.0, 1e-6);
    near(tip.distance(TIP), 0.0, 1e-9);
    // From edge to edge the clicked end opens.
    let across = bow(pt(-3.0, 33.0), pt(40.0, 33.0), (0.0, 2.0).into());
    let (start, tip) = ends(&cut(&across, pt(1.0, 33.0)).unwrap());
    near(start.x, 0.0, 1e-6);
    let (other, turns) = ends(&cut(&across, pt(20.0, 34.0)).unwrap());
    near(other.distance(tip), 0.0, 1e-6);
    near(turns.distance(start), 0.0, 1e-6);
    // A curve that misses says why.
    let says = |line: &Line| cut(line, TIP).unwrap_err().to_string();
    assert!(says(&bow(a, TIP + (0.0, 0.8), (0.0, 1.8).into())).contains("mm"));
    let mut bent = line.clone();
    bent.nodes[1].h_in = bent.nodes[1].p + (0.0, -3.0);
    assert!(says(&bent).contains("corner"));
    let leaves = bow(a, TIP, (12.0, 0.0).into());
    assert!(Cut::plan_along(&p, &leaves, 1e-3).is_err());
}

#[test]
fn a_segment_is_bent_through_the_place_it_is_pulled_to() {
    let s = Line::polyline([(0.0, 0.0), (10.0, 0.0)]).segment(0).unwrap();
    let (to, t) = (pt(4.0, 2.0), 0.4);
    let bent = schnitt_kern::shape::bowed(&s, t, to);
    near(kurbo::ParamCurve::eval(&bent, t).distance(to), 0.0, 1e-9);
    assert_eq!((bent.p0, bent.p3), (s.p0, s.p3));
    let back = schnitt_kern::shape::bowed(&bent, 0.5, pt(5.0, 0.0));
    near(kurbo::ParamCurve::eval(&back, 0.5).y, 0.0, 1e-9);
}

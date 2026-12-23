//! Seam allowances of invented pieces, checked against coordinates worked out by hand and by folding.
#![allow(clippy::unwrap_used)] // the helpers of tests may unwrap like the tests themselves

use kurbo::{Affine, ParamCurve, ParamCurveArclen, Point, Shape, Vec2};
use proptest::prelude::*;
use schnitt_kern::allowance::{Allowance, AllowanceError, Corner, Fold, NoteKind, Plan, Width, allowance, check, darts};
use schnitt_kern::measure::seams;
use schnitt_kern::{Line, Node};

const ROOT2: f64 = std::f64::consts::SQRT_2;
const TIP: Point = Point::new(10.5, 25.0);
const DART: f64 = 14.0;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

fn has(line: &Line, x: f64, y: f64) {
    let p = pt(x, y);
    assert!(line.nodes.iter().any(|n| n.p.distance(p) < 1e-6), "no point at {p:?}: {:?}", points(line));
}

fn points(line: &Line) -> Vec<(f64, f64)> {
    line.nodes.iter().map(|n| (n.p.x, n.p.y)).collect()
}

/// Exactly these points in this order, wherever the line starts.
fn is_polygon(line: &Line, wanted: &[(f64, f64)]) {
    assert_eq!(line.nodes.len(), wanted.len(), "{:?} is not {wanted:?}", points(line));
    let same = |k: usize| (0..wanted.len()).all(|i| line.nodes[(i + k) % wanted.len()].p.distance(wanted[i].into()) < 1e-6);
    assert!((0..wanted.len()).any(same), "{:?} is not {wanted:?}", points(line));
    assert!(line.nodes.iter().all(|n| n.h_in == n.p && n.h_out == n.p));
}

/// Points along the line, `per` for every curve.
fn samples(line: &Line, per: usize) -> Vec<Point> {
    let straight = |s: &kurbo::CubicBez| s.p0 == s.p1 && s.p2 == s.p3;
    line.iter_segments().flat_map(|s| (0..if straight(&s) { 1 } else { per }).map(move |k| s.eval(k as f64 / per as f64))).collect()
}

/// Do two stretches cross in their middles?
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| (q - p).cross(r - p) / (q - p).hypot().max(1e-12);
    let apart = |x: f64, y: f64| (x > 1e-7 && y < -1e-7) || (x < -1e-7 && y > 1e-7);
    apart(side(a, b, c), side(a, b, d)) && apart(side(c, d, a), side(c, d, b))
}

fn crosses_itself(line: &Line) -> bool {
    let p = samples(line, 240);
    let n = p.len();
    (0..n).any(|i| (i + 1..n).any(|j| cross(p[i], p[(i + 1) % n], p[j], p[(j + 1) % n])))
}

fn surrounds(cut: &Line, outline: &Line) -> bool {
    let path = cut.to_path();
    let on = |p: Point| cut.nearest(p).is_some_and(|n| n.distance < 1e-4);
    outline.iter_segments().all(|s| (0..=20).map(|k| s.eval(f64::from(k) / 20.0)).all(|p| path.winding(p) != 0 || on(p)))
}

/// What every cutting line must be. Returns the allowance.
fn made(outline: &Line, plan: &Plan) -> Allowance {
    let a = allowance(outline, plan).unwrap();
    sound(outline, plan, &a).unwrap();
    a
}

fn sound(outline: &Line, plan: &Plan, a: &Allowance) -> Result<(), String> {
    let cut = &a.cut_line;
    if !cut.closed || cut.nodes.len() < 2 {
        return Err("open".into());
    }
    if crosses_itself(cut) {
        return Err(format!("crosses itself: {:?}", points(cut)));
    }
    if !surrounds(cut, outline) {
        return Err(format!("does not surround the seam line: {:?}", points(cut)));
    }
    if outline.signed_area().signum() != cut.signed_area().signum() {
        return Err("runs the other way round".into());
    }
    // Where there is no room the allowance may be wider, but narrower only in a tight inner curve.
    let tight = |seam: usize| noted(a, |k| *k == NoteKind::TightCurve { seam });
    match check(outline, &plan.seams, cut).iter().find(|d| !d.no_room || (d.found < d.wanted - 0.005 && !tight(d.seam))) {
        Some(d) => Err(format!("{d:?}: {:?}", points(cut))),
        None => Ok(()),
    }
}

fn widths(w: &[f64]) -> Vec<Width> {
    w.iter().map(|w| Width::even(*w)).collect()
}

fn plan(outline: &Line, w: &[f64]) -> Plan {
    Plan { seams: widths(w), ..Plan::even(outline, 1.0) }
}

fn noted(a: &Allowance, f: impl Fn(&NoteKind) -> bool) -> bool {
    a.notes.iter().any(|n| f(&n.kind))
}

fn reversed(l: &Line) -> Line {
    Line { nodes: l.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect(), closed: l.closed }
}

/// The invented front of `sample::front()`: neck, shoulder, dart, shoulder, armhole, side, hem, centre front.
fn front() -> Line {
    let mouth = pt(11.0, 1.6);
    let second = Affine::rotate_about(DART.to_radians(), TIP) * mouth;
    let shoulder = second + (8.2, 3.6);
    let end = shoulder + (2.2, 16.5);
    Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::corner(mouth),
            Node::corner(TIP),
            Node::corner(second),
            Node::new(shoulder, shoulder, shoulder + (-2.6, 6.5)),
            Node::new(end, shoulder + (-2.2, 14.0), end),
            Node::corner((end.x - 1.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    }
}

const FRONT: [f64; 9] = [1.0, 1.5, 0.0, 0.0, 1.5, 1.0, 1.5, 4.0, 0.0];

fn front_plan() -> Plan {
    let mut p = plan(&front(), &FRONT);
    p.corners[6] = Corner::MirrorSecond;
    p.corners[7] = Corner::MirrorFirst;
    p
}

// Rectangles and single corners.

fn rectangle() -> Line {
    Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)])
}

#[test]
fn a_rectangle_with_another_width_on_every_edge() {
    let r = rectangle();
    let a = made(&r, &plan(&r, &[1.0, 2.0, 3.0, 0.5]));
    is_polygon(&a.cut_line, &[(-0.5, -1.0), (12.0, -1.0), (12.0, 23.0), (-0.5, 23.0)]);
    assert!(a.notes.is_empty(), "{:?}", a.notes);
}

#[test]
fn an_edge_on_the_fold_gets_nothing() {
    let r = rectangle();
    let a = made(&r, &plan(&r, &[1.0, 2.0, 3.0, 0.0]));
    is_polygon(&a.cut_line, &[(0.0, -1.0), (12.0, -1.0), (12.0, 23.0), (0.0, 23.0)]);
    let none = made(&r, &plan(&r, &[0.0; 4]));
    is_polygon(&none.cut_line, &[(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)]);
}

#[test]
fn without_any_width_the_cutting_line_is_the_seam_line() {
    // Only the dart's mouth is bridged by its roof.
    let f = front();
    let a = made(&f, &plan(&f, &[0.0; 9]));
    for n in f.nodes.iter().filter(|n| n.p != TIP) {
        assert!(a.cut_line.nearest(n.p).unwrap().distance < 1e-6);
    }
    assert!(a.cut_line.nearest(TIP).unwrap().distance > 5.0);
}

#[test]
fn a_width_that_grows_along_the_edge() {
    let r = rectangle();
    let mut p = plan(&r, &[0.0; 4]);
    p.seams[0] = Width { start: 1.0, end: 3.0 };
    let a = made(&r, &p);
    is_polygon(&a.cut_line, &[(0.0, -1.0), (10.0, -3.0), (10.0, 20.0), (0.0, 20.0)]);
}

/// A corner of 135° at (10, 0) between a level edge of width 1 and a slanted one of width 2.
fn one_corner(kind: Corner) -> Allowance {
    let o = Line::polygon([(0.0, 0.0), (10.0, 0.0), (15.0, 5.0), (15.0, 20.0), (0.0, 20.0)]);
    let mut p = plan(&o, &[1.0, 2.0, 1.0, 1.0, 1.0]);
    p.corners[0] = kind;
    let a = made(&o, &p);
    // The other corners never change.
    for (x, y) in [(16.0, 21.0), (-1.0, 21.0), (-1.0, -1.0), (16.0, 16.0 - 10.0 - 2.0 * ROOT2)] {
        has(&a.cut_line, x, y);
    }
    a
}

fn corner_is(kind: Corner, wanted: &[(f64, f64)]) {
    let a = one_corner(kind);
    let mut all = vec![(-1.0, -1.0)];
    all.extend(wanted);
    all.extend([(16.0, 6.0 - 2.0 * ROOT2), (16.0, 21.0), (-1.0, 21.0)]);
    is_polygon(&a.cut_line, &all);
    assert!(a.notes.is_empty(), "{:?}", a.notes);
}

#[test]
fn both_edges_are_extended_until_they_meet() {
    corner_is(Corner::Extend, &[(9.0 + 2.0 * ROOT2, -1.0)]);
}

#[test]
fn square_to_the_first_seam() {
    // The first seam line runs on to the second one's edge; there the end is square to it.
    corner_is(Corner::SquareToFirst, &[(10.0 + 2.0 * ROOT2, -1.0), (10.0 + 2.0 * ROOT2, 0.0)]);
}

#[test]
fn square_to_the_second_seam() {
    corner_is(Corner::SquareToSecond, &[(9.0, -1.0), (9.0 + ROOT2, -1.0 - ROOT2)]);
}

#[test]
fn mirrored_across_the_first_seam() {
    corner_is(Corner::MirrorFirst, &[(11.0 + 2.0 * ROOT2, -1.0), (10.0 + 2.0 * ROOT2, 0.0)]);
}

#[test]
fn mirrored_across_the_second_seam() {
    corner_is(Corner::MirrorSecond, &[(9.0, -1.0), (9.0, -1.0 - 2.0 * ROOT2)]);
}

#[test]
fn a_blunt_corner() {
    corner_is(Corner::Blunt, &[(10.0, -1.0), (10.0 + ROOT2, -ROOT2)]);
}

#[test]
fn an_inner_corner_is_where_the_edges_cross() {
    let l = Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.0, 10.0), (10.0, 20.0), (0.0, 20.0)]);
    for kind in [Corner::Extend, Corner::Blunt] {
        let mut p = plan(&l, &[1.0, 1.0, 1.5, 2.0, 1.0, 1.0]);
        p.corners[2] = kind;
        let a = made(&l, &p);
        is_polygon(&a.cut_line, &[(-1.0, -1.0), (21.0, -1.0), (21.0, 11.5), (12.0, 11.5), (12.0, 21.0), (-1.0, 21.0)]);
    }
    // Squaring or mirroring makes no sense there, which is said.
    let mut p = plan(&l, &[1.0, 1.0, 1.5, 2.0, 1.0, 1.0]);
    p.corners[2] = Corner::SquareToFirst;
    let a = made(&l, &p);
    has(&a.cut_line, 12.0, 11.5);
    assert!(noted(&a, |k| matches!(k, NoteKind::CornerExtended { corner: 2, .. })), "{:?}", a.notes);
}

#[test]
fn a_shallow_inner_corner_with_unequal_widths_is_extended() {
    // 150° outside at (10, 0): the wide edge must run on to meet the narrow one.
    let (s, c) = 30f64.to_radians().sin_cos();
    let o = Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0 + 10.0 * c, -10.0 * s), (30.0, 20.0), (0.0, 20.0)]);
    let a = made(&o, &plan(&o, &[0.5, 1.5, 0.5, 0.5, 0.5]));
    // y = -0.5 on the line 1.5 above the slanted seam.
    has(&a.cut_line, 10.0 - (1.5 / c - 0.5) / (s / c), -0.5);
}

#[test]
fn a_long_spike_is_cut_off_square_to_the_bisector() {
    let tip = pt(20.0, 0.0);
    let o = Line::polygon([(0.0, -2.0), (20.0, 0.0), (0.0, 2.0)]);
    let a = made(&o, &Plan::even(&o, 1.0));
    let ends: Vec<Point> = a.cut_line.nodes.iter().map(|n| n.p).filter(|p| p.distance(tip) < 3.5 && p.x > 20.0).collect();
    assert_eq!(ends.len(), 2, "{:?}", points(&a.cut_line));
    for p in &ends {
        near(p.x, 22.5, 1e-9);
    }
    assert!(noted(&a, |k| matches!(k, NoteKind::SpikeCut { corner: 0 })));
    // With a higher limit the edges meet in a point.
    let far = made(&o, &Plan { limit: 12.0, ..Plan::even(&o, 1.0) });
    let half = (2.0f64 / 20.0).atan();
    has(&far.cut_line, 20.0 + 1.0 / half.sin(), 0.0);
}

// Hems.

fn skirt(below: f64) -> Line {
    Line::polygon([(0.0, 0.0), (20.0, 0.0), (below, 40.0), (0.0, 40.0)])
}

#[test]
fn a_mirrored_hem_folds_onto_the_piece() {
    for below in [26.0, 20.0, 15.0] {
        let o = skirt(below);
        let mut p = plan(&o, &[1.0, 1.5, 4.0, 0.0]);
        p.corners[1] = Corner::MirrorSecond;
        p.corners[2] = Corner::MirrorFirst;
        let a = made(&o, &p);
        // The side's allowance edge at the height x = side(y) + 1.5 / cos.
        let slope = (below - 20.0) / 40.0;
        let edge = |y: f64| 20.0 + slope * y + 1.5 * slope.hypot(1.0);
        if below != 20.0 {
            has(&a.cut_line, edge(40.0), 40.0);
        }
        has(&a.cut_line, edge(36.0), 44.0);
        has(&a.cut_line, 0.0, 44.0);
        assert!(a.notes.is_empty(), "{:?}", a.notes);
    }
}

#[test]
fn a_hem_under_a_curved_side_folds_onto_the_piece() {
    let mut o = skirt(26.0);
    o.nodes[1].h_out = pt(26.0, 14.0);
    o.nodes[2].h_in = pt(27.0, 34.0);
    let mut p = plan(&o, &[1.0, 1.5, 4.0, 0.0]);
    p.corners[1] = Corner::MirrorSecond;
    let a = made(&o, &p);
    let below: Vec<Point> = samples(&a.cut_line, 60).into_iter().filter(|q| q.y > 40.0 && q.y < 44.0 && q.x > 5.0).collect();
    assert!(below.len() > 5);
    for q in below {
        let folded = pt(q.x, 80.0 - q.y);
        assert!(a.cut_line.nearest(folded).unwrap().distance < 1e-3, "{folded:?} is not on the edge");
    }
}

#[test]
fn a_mirrored_curved_hem_is_only_nearly_right_and_says_so() {
    let mut o = skirt(26.0);
    o.nodes[2].h_out = pt(17.0, 42.5);
    o.nodes[3].h_in = pt(9.0, 42.0);
    let mut p = plan(&o, &[1.0, 1.5, 4.0, 0.0]);
    p.corners[1] = Corner::MirrorSecond;
    let a = made(&o, &p);
    assert!(noted(&a, |k| matches!(k, NoteKind::CurvedFold { corner: 1 })));
}

// The front with its dart.

#[test]
fn the_sample_front() {
    let f = front();
    let a = made(&f, &front_plan());
    // The hem is 4 cm deep and lies on the fold at the centre front.
    has(&a.cut_line, 0.0, 47.0);
    has(&a.cut_line, 0.0, 7.0);
    assert!(a.cut_line.nodes.len() < 30, "{} points", a.cut_line.nodes.len());
    assert_eq!(darts(&f).len(), 1);
    near(darts(&f)[0].opening.to_degrees(), DART, 1e-9);
    // The dart is not cut out.
    assert_ne!(a.cut_line.to_path().winding(TIP + (2.0, -15.0)), 0);
}

/// The front with its dart closed: the second shoulder turned about the tip, the legs gone.
fn closed_front(f: &Line, by: Affine) -> Line {
    let mut nodes: Vec<Node> = f.nodes[..3].to_vec();
    let second = f.nodes[4].turned(by);
    nodes[2].h_out = if f.nodes[4].h_out == f.nodes[4].p { nodes[2].p } else { second.h_out };
    nodes.push(f.nodes[5].turned(by));
    nodes.push(Node::new(by * f.nodes[6].p, by * f.nodes[6].h_in, by * f.nodes[6].p));
    nodes.extend([Node::corner((20.0, 43.0)), Node::corner((0.0, 43.0))]);
    Line { nodes, closed: true }
}

/// Fold the dart of `f` closed and compare its cutting line with the closed piece's own.
fn fold_check(f: &Line, w: [f64; 3], fold: Fold) {
    let mut p = plan(f, &FRONT);
    p.seams[1] = Width::even(w[0]);
    p.seams[4] = Width::even(w[1]);
    p.seams[5] = Width::even(w[2]);
    p.fold = fold;
    let a = made(f, &p);
    let (m1, m2) = (f.nodes[2].p, f.nodes[4].p);
    let angle = (m1 - TIP).cross(m2 - TIP).atan2((m1 - TIP).dot(m2 - TIP));
    let close = Affine::rotate_about(-angle, TIP);
    let closed = closed_front(f, close);
    let mut q = Plan::even(&closed, 1.0);
    q.seams = widths(&[1.0, w[0], w[1], w[2], 1.0, 1.0, 0.0]);
    if q.corners.len() < 7 {
        q = Plan::even(&closed, 1.0);
        q.seams = widths(&[1.0, w[0], w[2], 1.0, 1.0, 0.0]);
    }
    let whole = made(&closed, &q).cut_line;
    folds_onto(&a.cut_line, &whole, TIP, m1, angle, fold, 100.0).unwrap();
}

/// Fold a dart: the leg to `mouth`, opened by `angle`. The cutting line around the mouth, no
/// farther than `far` from it, must come to lie on the closed piece's cutting line `whole`.
fn folds_onto(cut: &Line, whole: &Line, tip: Point, mouth: Point, angle: f64, fold: Fold, far: f64) -> Result<(), String> {
    let leg = mouth - tip;
    let close = Affine::rotate_about(-angle, tip);
    let mirror = Affine::reflect(tip, leg);
    let mut looked = [0; 4];
    for place in samples_dense(cut) {
        let v = place - tip;
        let turn = leg.cross(v).atan2(leg.dot(v));
        if v.hypot() < 0.3 * leg.hypot() || !(-0.1..angle + 0.1).contains(&turn) || place.distance(mouth) > far {
            continue;
        }
        // Which layer it is, and where folding brings it.
        let (layer, folded) = match (turn, fold) {
            (t, _) if t < 0.0 => (0, place),
            (t, _) if t > angle => (3, close * place),
            (t, Fold::Start) if t < angle / 2.0 => (1, mirror * place),
            (_, Fold::Start) => (2, close * place),
            (t, Fold::End) if t < angle / 2.0 => (1, place),
            (_, Fold::End) => (2, mirror * (close * place)),
        };
        looked[layer] += 1;
        let off = whole.nearest(folded).unwrap().distance;
        if off > 0.01 {
            return Err(format!("{place:?} folds to {folded:?}, {off} off the closed edge (layer {layer}, {fold:?})"));
        }
    }
    if looked.iter().all(|n| *n > 2) { Ok(()) } else { Err(format!("too few places: {looked:?}")) }
}

fn samples_dense(l: &Line) -> Vec<Point> {
    let mut out = vec![];
    for s in l.iter_segments() {
        let n = (s.arclen(1e-3) / 0.02).ceil().max(1.0) as usize;
        out.extend((0..n).map(|k| s.eval(k as f64 / n as f64)));
    }
    out
}

#[test]
fn the_dart_roof_folds_onto_the_shoulder_edge() {
    for fold in [Fold::Start, Fold::End] {
        fold_check(&front(), [1.5, 1.5, 1.0], fold);
        fold_check(&front(), [1.0, 1.0, 1.5], fold);
        fold_check(&front(), [1.5, 1.2, 1.0], fold);
    }
}

#[test]
fn a_dart_roof_beside_curved_shoulders() {
    let mut f = front();
    f.nodes[1].h_out = pt(8.2, 0.9);
    f.nodes[2].h_in = pt(9.6, 1.5);
    f.nodes[4].h_out = f.nodes[4].p + (2.5, 0.7);
    f.nodes[5].h_in = f.nodes[5].p + (-2.5, -1.6);
    for fold in [Fold::Start, Fold::End] {
        fold_check(&f, [1.5, 1.5, 1.0], fold);
    }
}

#[test]
fn a_dart_roof_when_the_legs_differ() {
    let mut f = front();
    let v = (f.nodes[4].p - TIP).normalize() * 0.6;
    f.nodes[4].p += v;
    f.nodes[4].h_in = f.nodes[4].p;
    f.nodes[4].h_out = f.nodes[4].p;
    for fold in [Fold::Start, Fold::End] {
        let a = made(&f, &Plan { fold, ..front_plan() });
        assert!(noted(&a, |k| matches!(k, NoteKind::UnequalLegs { corner: 2, by } if (by - 0.6).abs() < 1e-6)), "{:?}", a.notes);
    }
}

#[test]
fn an_allowance_along_the_dart_legs() {
    let f = front();
    let mut p = front_plan();
    p.seams[2] = Width::even(1.0);
    p.seams[3] = Width::even(1.0);
    let a = made(&f, &p);
    // Cut out as far as there is room: in the middle of the mouth, but not at the tip.
    let path = a.cut_line.to_path();
    let middle = |t: f64| TIP.lerp(f.nodes[2].p.midpoint(f.nodes[4].p), t);
    assert_eq!(path.winding(middle(0.95)), 0);
    assert_ne!(path.winding(middle(0.2)), 0);
}

#[test]
fn a_narrow_and_a_wide_dart_in_a_waist() {
    for (half, depth) in [(0.4, 9.0), (1.5, 12.0), (4.0, 7.0)] {
        // The waist is raised at the dart so that it is level when the dart is closed.
        let rise = depth - f64::sqrt(depth * depth - half * half);
        let o = Line::polygon([(0.0, 0.0), (15.0 - half, rise), (15.0, depth), (15.0 + half, rise), (30.0, 0.0), (30.0, 50.0), (0.0, 50.0)]);
        for fold in [Fold::Start, Fold::End] {
            let a = made(&o, &Plan { fold, ..Plan::even(&o, 1.0) });
            assert!(noted(&a, |k| matches!(k, NoteKind::DartRoof { corner: 1 })), "{:?}", a.notes);
        }
    }
}

// Turned round and mirrored.

/// Two cutting lines that run the same way, however their points are spread.
/// Two darts that begin at one point: only one of them can lie under a roof, and the other says so.
#[test]
fn two_darts_that_share_a_mouth_point() {
    let o = Line::polygon(
        [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (13.0, 20.0), (11.5, 14.0), (10.0, 20.0), (8.5, 14.0), (7.0, 20.0), (0.0, 20.0)]
            .map(|(x, y)| pt(x, y)),
    );
    let a = made(&o, &Plan::even(&o, 1.0));
    assert!(noted(&a, |k| matches!(k, NoteKind::DartRoof { .. })) && noted(&a, |k| matches!(k, NoteKind::NoRoof { .. })), "{:?}", a.notes);
}

fn same_shape(a: &Line, b: &Line, tol: f64) {
    for (x, y) in [(a, b), (b, a)] {
        for p in samples(x, 30) {
            let d = y.nearest(p).unwrap().distance;
            assert!(d < tol, "{p:?} is {d} off");
        }
    }
}

/// `plan` for the outline walked backwards.
fn backwards(o: &Line, plan: &Plan) -> (Line, Plan) {
    let back = reversed(o);
    let (from, to) = (seams(o), seams(&back));
    let of = |p: Point, q: Point| from.iter().position(|s| s.start.distance(q) < 1e-9 && s.end.distance(p) < 1e-9).unwrap();
    let order: Vec<usize> = to.iter().map(|s| of(s.start, s.end)).collect();
    let n = order.len();
    let swap = |c: Corner| match c {
        Corner::SquareToFirst => Corner::SquareToSecond,
        Corner::SquareToSecond => Corner::SquareToFirst,
        Corner::MirrorFirst => Corner::MirrorSecond,
        Corner::MirrorSecond => Corner::MirrorFirst,
        c => c,
    };
    let q = Plan {
        seams: order.iter().map(|i| Width { start: plan.seams[*i].end, end: plan.seams[*i].start }).collect(),
        corners: order.iter().map(|i| swap(plan.corners[(i + n - 1) % n])).collect(),
        fold: if plan.fold == Fold::Start { Fold::End } else { Fold::Start },
        limit: plan.limit,
        over: plan.over.clone(),
    };
    (back, q)
}

#[test]
fn clockwise_and_mirrored_pieces_give_the_mirrored_cutting_line() {
    let (f, p) = (front(), front_plan());
    let a = made(&f, &p).cut_line;
    let mirror = Affine::scale_non_uniform(-1.0, 1.0);
    let m = made(&f.turned(mirror), &p).cut_line;
    assert_eq!(m.nodes.len(), a.nodes.len());
    for (x, y) in m.nodes.iter().zip(a.turned(mirror).nodes) {
        assert!(x.p.distance(y.p) < 1e-9 && x.h_in.distance(y.h_in) < 1e-9 && x.h_out.distance(y.h_out) < 1e-9);
    }
    let (back, q) = backwards(&f, &p);
    same_shape(&made(&back, &q).cut_line, &a, 0.005);
    let (back, q) = backwards(&f.turned(mirror), &p);
    same_shape(&made(&back, &q).cut_line, &a.turned(mirror), 0.005);
}

#[test]
fn a_turned_piece_gives_the_turned_cutting_line() {
    let (f, p) = (front(), front_plan());
    let a = made(&f, &p).cut_line;
    for degrees in [37.0, 90.0, 201.0f64] {
        let by = Affine::rotate(degrees.to_radians());
        same_shape(&made(&f.turned(by), &p).cut_line, &a.turned(by), 0.004);
    }
}

// Curves.

/// A sleeve: a cap of four curves, slanted side seams, a hem.
fn sleeve() -> Line {
    let node = |x: f64, y: f64, dx: f64, dy: f64, a: f64, b: f64| Node {
        smooth: true,
        ..Node::new((x, y), (x - a * dx, y - a * dy), (x + b * dx, y + b * dy))
    };
    Line {
        nodes: vec![
            Node::new((0.0, 15.0), (0.0, 15.0), (3.5, 14.6)),
            node(7.0, 8.0, 0.55, -0.835, 3.5, 3.6),
            node(16.0, 0.0, 1.0, 0.0, 4.2, 4.4),
            node(26.0, 7.5, 0.52, 0.854, 4.0, 4.4),
            Node::new((33.0, 15.0), (29.8, 14.4), (33.0, 15.0)),
            Node::corner((29.0, 58.0)),
            Node::corner((4.0, 58.0)),
        ],
        closed: true,
    }
}

#[test]
fn a_sleeve_cap() {
    let s = sleeve();
    assert_eq!(seams(&s).len(), 4);
    let mut p = plan(&s, &[1.0, 1.5, 4.0, 1.5]);
    p.corners[1] = Corner::MirrorSecond;
    p.corners[2] = Corner::MirrorFirst;
    let a = made(&s, &p);
    assert!(a.cut_line.nodes.len() <= 16, "{} points", a.cut_line.nodes.len());
    // The smooth cap stays smooth.
    assert!(a.cut_line.nodes.iter().filter(|n| n.smooth).count() >= 3);
}

#[test]
fn a_width_that_changes_along_a_curve() {
    let s = sleeve();
    let mut p = plan(&s, &[1.0, 1.5, 4.0, 1.5]);
    p.seams[0] = Width { start: 0.7, end: 2.2 };
    let a = made(&s, &p);
    assert!(a.cut_line.nodes.len() <= 20, "{} points", a.cut_line.nodes.len());
}

#[test]
fn a_tight_inner_curve_has_no_loops() {
    // A notch with a round end of about 0.8 cm radius, and 1.5 cm allowance.
    for w in [0.5, 1.0, 1.5, 2.5] {
        let mut o = Line::polygon([(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]);
        o.nodes[0].h_out = pt(7.0, 0.0);
        o.nodes[1] = Node { smooth: true, ..Node::new((10.0, 8.0), (7.93, 8.0), (12.07, 8.0)) };
        o.nodes[2].h_in = pt(13.0, 0.0);
        let a = made(&o, &Plan::even(&o, w));
        let tight = noted(&a, |k| matches!(k, NoteKind::TightCurve { seam: 0 }));
        assert_eq!(tight, w > 0.8, "{w}: {:?}", a.notes);
        assert!(a.cut_line.nodes.len() < 20, "{} points", a.cut_line.nodes.len());
    }
}

#[test]
fn a_small_round_inner_corner_disappears() {
    // An inner corner rounded with 0.3 cm between two seams that are one with it.
    let k = 0.3 * 0.5523;
    let mut o = Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.3, 10.0), (10.0, 10.3), (10.0, 20.0), (0.0, 20.0)]);
    o.nodes[3].h_out = pt(10.3 - k, 10.0);
    o.nodes[4].h_in = pt(10.0, 10.3 - k);
    let a = made(&o, &Plan::even(&o, 1.0));
    has(&a.cut_line, 11.0, 11.0);
    assert_eq!(a.cut_line.nodes.len(), 6, "{:?}", points(&a.cut_line));
}

#[test]
fn a_circle_without_corners() {
    let c = |r: f64| {
        let k = r * 0.552_284_75;
        let n = |x: f64, y: f64| {
            let t = Vec2::new(-y, x) * k;
            let p = pt(x * r, y * r);
            Node { smooth: true, ..Node::new(p, p - t, p + t) }
        };
        Line { nodes: vec![n(1.0, 0.0), n(0.0, 1.0), n(-1.0, 0.0), n(0.0, -1.0)], closed: true }
    };
    let a = made(&c(5.0), &Plan::even(&c(5.0), 1.0));
    same_shape(&a.cut_line, &c(6.0), 0.005);
    assert_eq!(a.cut_line.nodes.len(), 4);
}

#[test]
fn a_drop_with_one_corner() {
    let bottom = Node { smooth: true, ..Node::new((0.0, 9.0), (-3.0, 9.0), (3.0, 9.0)) };
    let drop = Line { nodes: vec![Node::new((0.0, 0.0), (2.0, 4.0), (-2.0, 4.0)), bottom], closed: true };
    // One seam from the corner back to itself.
    assert_eq!(seams(&drop).len(), 1);
    made(&drop, &Plan::even(&drop, 0.8));
    made(&reversed(&drop), &Plan::even(&drop, 0.8));
}

// The checker is not fooled.

#[test]
fn the_checker_finds_a_wrong_cutting_line() {
    let r = rectangle();
    let w = widths(&[1.0; 4]);
    let right = Line::polygon([(-1.0, -1.0), (11.0, -1.0), (11.0, 21.0), (-1.0, 21.0)]);
    assert!(check(&r, &w, &right).is_empty());
    let wrong = Line::polygon([(-1.0, -1.0), (11.02, -1.0), (11.02, 21.0), (-1.0, 21.0)]);
    let found = check(&r, &w, &wrong);
    assert!(!found.is_empty() && found.iter().all(|d| d.seam == 1 && !d.no_room && (d.found - 1.02).abs() < 1e-9 && d.wanted == 1.0));
    // Too narrow, and inside the piece.
    let inside = Line::polygon([(-1.0, 1.0), (11.0, 1.0), (11.0, 21.0), (-1.0, 21.0)]);
    assert!(check(&r, &w, &inside).iter().any(|d| d.seam == 0));
}

#[test]
fn plans_that_do_not_fit_say_why() {
    let r = rectangle();
    let of = |o: &Line, p: &Plan| allowance(o, p).map(|_| ()).unwrap_err();
    let good = Plan::even(&r, 1.0);
    let open = Line { closed: false, ..r.clone() };
    assert_eq!(of(&open, &good), AllowanceError::NotClosed);
    assert_eq!(of(&r, &Plan { seams: widths(&[1.0; 3]), ..good.clone() }), AllowanceError::SeamCount { seams: 4, widths: 3 });
    assert_eq!(of(&r, &Plan { corners: vec![], ..good.clone() }), AllowanceError::CornerCount { corners: 4, given: 0 });
    assert_eq!(of(&r, &Plan { seams: widths(&[1.0, -1.0, 1.0, 1.0]), ..good.clone() }), AllowanceError::BadWidth { seam: 1 });
    assert_eq!(of(&r, &Plan { seams: widths(&[1.0, 1.0, f64::NAN, 1.0]), ..good.clone() }), AllowanceError::BadWidth { seam: 2 });
    assert_eq!(of(&r, &Plan { limit: 0.5, ..good.clone() }), AllowanceError::BadLimit);
    let bow = Line::polygon([(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 12.0)]);
    assert_eq!(of(&bow, &Plan::even(&bow, 1.0)), AllowanceError::CrossesItself);
    let flat = Line::polygon([(0.0, 0.0), (10.0, 0.0), (5.0, 0.0)]);
    assert_eq!(of(&flat, &Plan::even(&flat, 1.0)), AllowanceError::NoArea);
    let nan = Line::polygon([(0.0, 0.0), (f64::NAN, 0.0), (5.0, 9.0)]);
    assert_eq!(of(&nan, &good), AllowanceError::NotFinite);
    assert!(AllowanceError::SeamCount { seams: 4, widths: 3 }.to_string().contains("4 seams"));
}

#[test]
fn it_is_quick() {
    let (f, p) = (front(), front_plan());
    let start = std::time::Instant::now();
    for _ in 0..10 {
        std::hint::black_box(allowance(&f, &p).unwrap());
    }
    assert!(start.elapsed().as_millis() < 10 * 200, "{:?}", start.elapsed());
}

// Random pieces.

/// A many-sided piece around the origin: no two of its edges cross.
fn star(radii: &[f64], shift: f64) -> Line {
    let n = radii.len() as f64;
    Line::polygon(radii.iter().enumerate().map(|(i, r)| {
        let a = shift + std::f64::consts::TAU * i as f64 / n;
        pt(r * a.cos(), r * a.sin())
    }))
}

/// Bend every edge by these parts of its length.
fn bend_edges(o: &mut Line, bends: &[f64]) {
    let n = o.nodes.len();
    for i in 0..n {
        let (a, b) = (o.nodes[i].p, o.nodes[(i + 1) % n].p);
        let across = Vec2::new(b.y - a.y, a.x - b.x);
        o.nodes[i].h_out = a.lerp(b, 0.33) + across * bends[2 * i];
        o.nodes[(i + 1) % n].h_in = a.lerp(b, 0.67) + across * bends[2 * i + 1];
    }
}

const KINDS: [Corner; 6] = [Corner::Extend, Corner::Blunt, Corner::SquareToFirst, Corner::SquareToSecond, Corner::MirrorFirst, Corner::MirrorSecond];

fn random_plan(o: &Line, w: &[f64], kinds: &[usize], extend: bool) -> Plan {
    let mut p = Plan::even(o, 1.0);
    for (i, s) in p.seams.iter_mut().enumerate() {
        *s = Width::even(w[i % w.len()]);
    }
    if !extend {
        for (i, c) in p.corners.iter_mut().enumerate() {
            *c = KINDS[kinds[i % kinds.len()]];
        }
    }
    p
}

#[test]
fn a_very_tight_curve_beside_a_corner_leaves_no_slit() {
    let mut o = star(&[2.0, 2.0, 6.19, 4.96, 2.0], 0.0);
    bend_edges(&mut o, &[0.0, 0.0, 0.0, 0.0, 0.223, -0.389, 0.0, 0.0, 0.0, 0.0]);
    let mut p = Plan::even(&o, 0.0);
    p.seams[2] = Width { start: 2.0, end: 2.94 };
    let a = made(&o, &p);
    assert!(noted(&a, |k| matches!(k, NoteKind::TightCurve { seam: 2 })));
    // Beside the edge it is outside: no hairline runs back into the piece. A nick below 0.15 cm may stay.
    let path = a.cut_line.to_path();
    for s in a.cut_line.iter_segments().filter(|s| s.arclen(1e-4) > 0.15) {
        let v = s.eval(0.51) - s.eval(0.49);
        let out = s.eval(0.5) + 0.05 * Vec2::new(v.y, -v.x) / v.hypot();
        assert_eq!(path.winding(out), 0, "a slit at {out:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

    #[test]
    fn any_polygon_with_any_widths(
        radii in prop::collection::vec(4.0f64..40.0, 3..13),
        shift in 0.0f64..1.0,
        w in prop::collection::vec(0.3f64..3.0, 13),
        kinds in prop::collection::vec(0usize..6, 13),
        extend in any::<bool>(),
        back in any::<bool>(),
    ) {
        let o = star(&radii, shift);
        let o = if back { reversed(&o) } else { o };
        let p = random_plan(&o, &w, &kinds, extend);
        let a = allowance(&o, &p).map_err(|e| TestCaseError::fail(e.to_string()))?;
        if let Err(why) = sound(&o, &p, &a) {
            return Err(TestCaseError::fail(why));
        }
    }

    /// The same with bent edges.
    #[test]
    fn any_piece_with_curved_edges(
        radii in prop::collection::vec(12.0f64..30.0, 4..9),
        w in prop::collection::vec(0.3f64..3.0, 9),
        bends in prop::collection::vec(-0.12f64..0.12, 18),
        kinds in prop::collection::vec(0usize..6, 9),
        extend in any::<bool>(),
    ) {
        let mut o = star(&radii, 0.3);
        bend_edges(&mut o, &bends);
        let p = random_plan(&o, &w, &kinds, extend);
        match allowance(&o, &p) {
            // Bent edges of a sharp corner may cross each other.
            Err(AllowanceError::CrossesItself) => {}
            Err(e) => return Err(TestCaseError::fail(e.to_string())),
            Ok(a) => {
                if let Err(why) = sound(&o, &p, &a) {
                    return Err(TestCaseError::fail(why));
                }
            }
        }
    }

    /// A piece with one dart of any width: closed again, the roof is the closed piece's edge.
    #[test]
    fn any_dart_gets_a_roof(
        width in 2.0f64..60.0,
        depth in 6.0f64..14.0,
        left in -20.0f64..20.0,
        right in -20.0f64..20.0,
        w in 0.3f64..3.0,
        end in any::<bool>(),
    ) {
        // The edges beside the dart slant by `left` and `right` degrees once it is closed.
        let tip = pt(0.0, depth);
        let half = (width / 2.0).to_radians();
        let mouth = |s: f64| tip + depth * Vec2::new(s * half.sin(), -half.cos());
        let beside = |s: f64, slant: f64| {
            let a = slant.to_radians() + half;
            mouth(s) + 18.0 * Vec2::new(s * a.cos(), a.sin())
        };
        let (l, r) = (beside(-1.0, left), beside(1.0, right));
        let o = Line::polygon([mouth(-1.0), tip, mouth(1.0), r, pt(r.x, 45.0), pt(l.x, 45.0), l]);
        let fold = if end { Fold::End } else { Fold::Start };
        let p = Plan { fold, ..Plan::even(&o, w) };
        let a = allowance(&o, &p).map_err(|e| TestCaseError::fail(e.to_string()))?;
        if let Err(why) = sound(&o, &p, &a) {
            return Err(TestCaseError::fail(why));
        }
        let has_roof = noted(&a, |k| matches!(k, NoteKind::DartRoof { .. }));
        prop_assert!(has_roof);
        // The closed piece, with the second side turned onto the first one.
        let close = Affine::rotate_about(-width.to_radians(), tip);
        let closed = Line::polygon([l, mouth(-1.0), close * r, pt(40.0, 60.0), pt(-40.0, 60.0)]);
        let n = seams(&closed).len();
        let whole = allowance(&closed, &Plan { seams: vec![Width::even(w); n], ..Plan::even(&closed, w) });
        let whole = whole.map_err(|e| TestCaseError::fail(e.to_string()))?.cut_line;
        if let Err(why) = folds_onto(&a.cut_line, &whole, tip, mouth(-1.0), width.to_radians(), fold, 20.0) {
            return Err(TestCaseError::fail(why));
        }
    }

    /// Small pieces with wide allowances, so that whole edges disappear, some on the fold and some
    /// with a width that changes, and curves that may be tighter than their width.
    #[test]
    fn small_bent_pieces_with_wide_and_changing_widths(
        radii in prop::collection::vec(2.0f64..14.0, 3..10),
        shift in 0.0f64..1.0,
        w in prop::collection::vec((prop_oneof![1 => Just(0.0), 4 => 0.3f64..3.0], prop_oneof![1 => Just(1.0), 1 => 0.5f64..1.6]), 10),
        bends in prop::collection::vec(-0.4f64..0.4, 20),
        bent in any::<bool>(),
        kinds in prop::collection::vec(0usize..6, 10),
    ) {
        let mut o = star(&radii, shift);
        if bent {
            bend_edges(&mut o, &bends);
        }
        let mut p = random_plan(&o, &[1.0], &kinds, false);
        for (s, (start, by)) in p.seams.iter_mut().zip(&w) {
            *s = Width { start: *start, end: start * by };
        }
        match allowance(&o, &p) {
            Err(AllowanceError::CrossesItself) => {}
            Err(e) => return Err(TestCaseError::fail(e.to_string())),
            Ok(a) => {
                if let Err(why) = sound(&o, &p, &a) {
                    return Err(TestCaseError::fail(why));
                }
            }
        }
    }
}

mod keep {
    use kurbo::Point;
    use schnitt_kern::allowance::{allowance, check, keep};
    use schnitt_kern::measure::seams;
    use schnitt_kern::{Amount, Cut, Line, sample};

    #[test]
    fn widths_stay_with_their_seams_when_a_dart_is_turned() {
        let (p, _) = sample::front();
        let mut given = keep::first(&p.outline);
        assert_eq!(given.iter().filter(|g| g.width == 0.0).count(), 2, "the legs of the dart");
        // Every seam its own width, so that each is known again.
        given.iter_mut().enumerate().filter(|(_, g)| g.width > 0.0).for_each(|(i, g)| g.width = 1.0 + 0.1 * i as f64);
        let start = kurbo::ParamCurve::eval(&p.outline.segment(5).unwrap(), 0.6);
        let cut = Cut::plan(&p, start, sample::TIP, 0.01).unwrap();
        let side = cut.smaller();
        let turned = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
        let back = |q: Point| {
            let was = turned.by.inverse() * q;
            if p.outline.nearest(was).unwrap().distance < 1e-6 { was } else { q }
        };
        let new = keep::moved((&p.outline, &given), &turned.outline, 9.0, back);
        let now = seams(&turned.outline);
        assert_eq!(new.len(), now.len());
        assert_eq!(new.iter().filter(|g| g.width == 0.0).count(), 2, "{new:?}");
        assert!(new.iter().all(|g| g.width < 9.0), "no seam is unknown: {new:?}");
        // The waist is as long as before and has its own width.
        let old_waist = seams(&p.outline).iter().position(|s| s.start.y > 40.0 && s.end.y > 40.0).unwrap();
        let waist = now.iter().position(|s| s.start.y > 40.0 && s.end.y > 40.0).unwrap();
        assert_eq!(new[waist].width, given[old_waist].width);
        // The same number of seams: in order. Another number: by length.
        assert_eq!(keep::carried(&given, &p.outline), given);
        assert_eq!(keep::carried(&given, &turned.outline)[waist].width, given[old_waist].width);
        let plan = keep::plan(&new);
        let made = allowance(&turned.outline, &plan).unwrap();
        assert!(check(&turned.outline, &plan.seams, &made.cut_line).is_empty());
    }

    #[test]
    fn a_hem_is_mirrored_at_both_ends() {
        // A flared skirt panel: the hem's allowance gets narrower below, so that it fits when folded.
        let l = Line::polygon([(5.0, 0.0), (15.0, 0.0), (20.0, 40.0), (0.0, 40.0)]);
        let mut given = keep::first(&l);
        given[2] = keep::Given::new(4.0, true, 20.0);
        let made = allowance(&l, &keep::plan(&given)).unwrap();
        let low: Vec<f64> = made.cut_line.nodes.iter().filter(|n| (n.p.y - 44.0).abs() < 1e-6).map(|n| n.p.x).collect();
        assert_eq!(low.len(), 2, "{:?}", made.cut_line);
        let width = (low[0] - low[1]).abs();
        // 4 cm above the hem the piece is 19 cm wide and has 1 cm on both sides, measured square to it.
        let side = 2.0 * (1.0f64 + (5.0 / 40.0f64).powi(2)).sqrt();
        assert!((width - 19.0 - side).abs() < 1e-6, "{width}");
    }
}

/// A dart with curved legs that was closed: both legs stay in the outline, nearly on each other.
#[test]
fn a_closed_curved_dart_leaves_no_slit_in_the_allowance() {
    use schnitt_kern::allowance::keep::{first, moved, plan};
    use schnitt_kern::{Amount, Cut, Piece};
    for bulge in [0.05, 0.3, -0.05, -0.3] {
        let (tip, a, b) = (Point::new(10.0, 12.0), Point::new(8.5, 0.0), Point::new(11.5, 0.0));
        let curve = |p: Point, q: Point, way: f64| {
            let v = (q - p) / 3.0;
            let side = kurbo::Vec2::new(-v.y, v.x).normalize() * way;
            (p + v + side, p + v * 2.0 + side)
        };
        let (h1, h2) = curve(a, tip, bulge);
        let (h3, h4) = curve(tip, b, bulge);
        let outline = Line {
            nodes: vec![
                Node::corner((0.0, 0.0)),
                Node::new(a, a, h1),
                Node::new(tip, h2, h3),
                Node::new(b, h4, b),
                Node::corner((24.0, 0.0)),
                Node::corner((24.0, 40.0)),
                Node::corner((0.0, 40.0)),
            ],
            closed: true,
        };
        let p = Piece { outline, inner: vec![] };
        let cut = Cut::plan(&p, Point::new(24.0, 20.0), tip, 0.01).unwrap();
        let side = cut.smaller();
        let closed = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
        let given = moved((&p.outline, &first(&p.outline)), &closed.outline, 0.0, |q| {
            if p.outline.nearest(q).unwrap().distance < 1e-4 { q } else { closed.by.inverse() * q }
        });
        assert!(given.iter().filter(|g| g.width == 0.0).count() >= 2, "{given:?}");
        let made = allowance(&closed.outline, &plan(&given)).unwrap();
        // Along the old mouth the cutting line runs 1 cm outside the seam.
        let mouth = made.cut_line.nearest(a).unwrap().distance;
        assert!(mouth > 0.9, "{bulge}: {mouth}");
    }
}

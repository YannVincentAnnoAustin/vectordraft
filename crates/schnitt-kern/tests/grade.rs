//! A finished model in other sizes, on invented pieces.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape, Vec2};
use proptest::prelude::*;
use schnitt_kern::grade::{Class, GradeError, Graded, Model, Part, Steps};
use schnitt_kern::measure::{place_on, seams};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Node, Piece};

#[path = "grade/models.rs"]
mod models;
#[path = "grade/sewn.rs"]
mod sewn;
use models::*;
use sewn::{Seams, all, seam_at};

fn parts(pieces: &[Piece]) -> Vec<Part> {
    pieces.iter().map(|p| Part { piece: p.clone(), ..Part::default() }).collect()
}

fn graded(pieces: &[Piece], steps: &Steps, n: i32) -> Vec<Piece> {
    Model::of(&parts(pieces), false).unwrap().grade(steps, n).unwrap().0.into_iter().map(|g| g.piece).collect()
}

/// How long the seams of `now` are together that lie at these places of `was`.
fn long(was: &[Piece], now: &[Piece], list: &Seams) -> f64 {
    list.iter().map(|(i, at)| seams(&now[*i].outline)[seam_at(&was[*i], *at)].length).sum()
}

/// How far two outlines, point by point, are from each other at most.
fn apart(a: &Line, b: &Line) -> f64 {
    assert_eq!(a.nodes.len(), b.nodes.len());
    let one = |(n, m): (&Node, &Node)| n.p.distance(m.p).max(n.h_in.distance(m.h_in)).max(n.h_out.distance(m.h_out));
    a.nodes.iter().zip(&b.nodes).map(one).fold(0.0, f64::max)
}

#[test]
fn seams_that_are_sewn_together_keep_their_difference() {
    for m in all() {
        for n in [-3, -1, 1, 4] {
            let now = graded(&m.pieces, &Steps::default(), n);
            for (a, b) in &m.seams {
                let before = long(&m.pieces, &m.pieces, a) - long(&m.pieces, &m.pieces, b);
                let after = long(&m.pieces, &now, a) - long(&m.pieces, &now, b);
                assert!((before - after).abs() < 1e-6, "{} {n}: {a:?} {b:?} {before} {after}", m.name);
            }
            for (p, was) in now.iter().zip(&m.pieces) {
                assert!(p.outline.closed && !crosses_itself(&p.outline), "{} {n}", m.name);
                let larger = p.outline.to_path().area().abs() > was.outline.to_path().area().abs();
                assert_eq!(larger, n > 0, "{} {n}", m.name);
            }
        }
    }
}

#[test]
fn the_girth_grows_by_the_step() {
    let steps = Steps { bust: 5.0, waist: 3.0, ..Steps::default() };
    let hems: Seams = vec![(0, (4.0, 41.6)), (0, (17.0, 41.3)), (1, (10.0, 41.1))];
    let pieces = [front(), back()];
    for n in [-2, 1, 3] {
        let now = graded(&pieces, &steps, n);
        // From the straight centre to the underarm, twice for the other half of the body.
        let wide = |all: &[Piece]| {
            2.0 * (all[0].outline.nodes[3].p.x - all[0].outline.nodes[0].p.x + all[1].outline.nodes[3].p.x - all[1].outline.nodes[0].p.x)
        };
        assert!((wide(&now) - wide(&pieces) - 5.0 * f64::from(n)).abs() < 1e-6);
        assert!((2.0 * (long(&pieces, &now, &hems) - long(&pieces, &pieces, &hems)) - 3.0 * f64::from(n)).abs() < 1e-6);
    }
}

/// What a model says about its girth grows as it was told to, however the pieces are divided.
#[test]
fn every_model_grows_around_the_body() {
    for m in all() {
        let model = Model::of(&parts(&m.pieces), false).unwrap();
        let (before, after) = (model.grade(&Steps::default(), 0).unwrap().1, model.grade(&Steps::default(), 2).unwrap().1);
        let more = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| b - a);
        if let Some(by) = more(before.bust, after.bust) {
            assert!((by - 8.0).abs() < 1e-6, "{} {by}", m.name);
        }
        for by in [more(before.waist, after.waist), more(before.hip, after.hip)].into_iter().flatten() {
            assert!((by - 8.0).abs() < 0.1, "{} {by}", m.name);
        }
        assert!(before.bust.or(before.hip).is_some() && after.off < 1e-6, "{}", m.name);
        assert!((0..m.pieces.len()).all(|i| !model.stays(i)), "{}", m.name);
    }
}

#[test]
fn shoulder_and_neck_grow_by_what_is_said() {
    let steps = Steps { shoulder: 0.5, neck: 1.0, ..Steps::default() };
    let pieces = [front(), back()];
    let now = graded(&pieces, &steps, 1);
    let more = |list: &Seams| long(&pieces, &now, list) - long(&pieces, &pieces, list);
    assert!((more(&vec![(0, (13.0, 2.0))]) - 0.5).abs() < 1e-6 && (more(&vec![(1, (13.4, 1.8))]) - 0.5).abs() < 1e-6);
    assert!((more(&vec![(0, (5.0, 6.0)), (1, (4.0, 1.7))]) - 0.5).abs() < 1e-6);
}

#[test]
fn no_step_is_exactly_the_original() {
    for m in all() {
        assert_eq!(graded(&m.pieces, &Steps::default(), 0), m.pieces, "{}", m.name);
        assert_eq!(graded(&m.pieces, &Steps::NONE, 3), m.pieces, "{}", m.name);
    }
}

/// The larger model is looked at anew, as if somebody had drawn it.
#[test]
fn there_and_back_is_the_original() {
    for m in all() {
        for n in [-2, 3] {
            let there = graded(&m.pieces, &Steps::default(), n);
            let back = graded(&there, &Steps::default(), -n);
            for (a, b) in back.iter().zip(&m.pieces) {
                assert!(apart(&a.outline, &b.outline) < 5e-3, "{} {n}: {}", m.name, apart(&a.outline, &b.outline));
                assert!(a.inner.iter().zip(&b.inner).all(|(a, b)| apart(a, b) < 5e-3), "{} {n}", m.name);
            }
        }
    }
}

/// Pieces may lie anywhere, turned over and drawn the other way round.
#[test]
fn it_does_not_matter_how_the_pieces_lie() {
    let flip = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    for m in all() {
        let straight = graded(&m.pieces, &Steps::default(), 2);
        for (over, around) in [(true, false), (false, true), (true, true)] {
            // Every other piece only, so that they lie differently.
            let by =
                |i: usize| Affine::translate((40.0 * i as f64, -7.0 * i as f64)) * if over && i.is_multiple_of(2) { flip } else { Affine::IDENTITY };
            let lay = |i: usize, p: &Piece| if around && i % 3 != 1 { turned_around(&moved(p, by(i))) } else { moved(p, by(i)) };
            let laid: Vec<Piece> = m.pieces.iter().enumerate().map(|(i, p)| lay(i, p)).collect();
            let now = graded(&laid, &Steps::default(), 2);
            for (i, (a, b)) in now.iter().zip(&straight).enumerate() {
                let b = lay(i, b);
                // Alike in form; a piece that grows to both sides may lie a little beside.
                let off = a.outline.nodes[0].p - b.outline.nodes[0].p;
                assert!(
                    apart(&a.outline.turned(Affine::translate(-off)), &b.outline) < 1e-4 && off.hypot() < 3.0,
                    "{} {over} {around} {i}: {off:?} {}",
                    m.name,
                    apart(&a.outline.turned(Affine::translate(-off)), &b.outline)
                );
            }
        }
    }
}

#[test]
fn a_piece_that_lies_turned_follows_its_grain() {
    let turn = Affine::rotate(0.7);
    let given = [front(), back()];
    let mut laid = parts(&given.clone().map(|p| moved(&p, turn)));
    laid.iter_mut().for_each(|p| p.up = Some(Vec2::from_angle(0.7 - std::f64::consts::FRAC_PI_2)));
    let now = Model::of(&laid, false).unwrap().grade(&Steps::default(), 1).unwrap().0;
    for (a, b) in now.iter().zip(graded(&given, &Steps::default(), 1)) {
        assert!(apart(&a.piece.outline, &b.outline.turned(turn)) < 1e-6);
    }
}

#[test]
fn the_whole_body_takes_the_step_once() {
    let flip = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let whole = [front(), moved(&front(), flip), back(), moved(&back(), flip), arm()];
    let model = Model::of(&parts(&whole), true).unwrap();
    let half = graded(&[front(), back(), arm()], &Steps::default(), 2);
    let now = model.grade(&Steps::default(), 2).unwrap().0;
    for (i, k) in [(0, 0), (2, 1), (4, 2)] {
        assert!(apart(&now[i].piece.outline, &half[k].outline) < 0.05, "{i}");
    }
    let off = apart(&now[1].piece.outline, &now[0].piece.outline.turned(flip));
    assert!(off < 1e-4, "{off}");
}

#[test]
fn darts_keep_their_mouth_or_grow() {
    let pieces = [front(), back()];
    let mouth = |p: &Piece| p.outline.nodes[5].p.distance(p.outline.nodes[7].p);
    let legs = |p: &Piece| [5, 7].map(|k| p.outline.nodes[k].p.distance(p.outline.nodes[6].p));
    let hems: Seams = vec![(0, (4.0, 41.6)), (0, (17.0, 41.3)), (1, (10.0, 41.1))];
    for darts in [false, true] {
        let steps = Steps { darts, ..Steps::default() };
        let now = graded(&pieces, &steps, 2);
        assert_eq!(mouth(&now[0]) - mouth(&pieces[0]) > 0.05, darts);
        assert!(darts || (mouth(&now[0]) - mouth(&pieces[0])).abs() < 1e-9);
        assert!((legs(&now[0])[0] - legs(&now[0])[1]).abs() < 1e-6);
        // The waist is right with its darts closed.
        assert!((long(&pieces, &now, &hems) - long(&pieces, &pieces, &hems) - 4.0).abs() < 1e-6);
    }
}

#[test]
fn centres_stay_straight_and_curves_smooth() {
    for m in all() {
        let now = graded(&m.pieces, &Steps { waist: 2.0, ..Steps::default() }, 3);
        for (a, b) in now.iter().zip(&m.pieces) {
            for (n, was) in a.outline.nodes.iter().zip(&b.outline.nodes) {
                let turn = |n: &Node| (n.p - n.h_in).normalize().cross((n.h_out - n.p).normalize()).abs();
                if was.h_in != was.p && was.h_out != was.p && turn(was) < 1e-3 {
                    assert!(turn(n) < 3e-3, "{} {:?} {}", m.name, n.p, turn(n));
                }
            }
        }
    }
    let f = &graded(&[front(), back()], &Steps { waist: 2.0, ..Steps::default() }, 3)[0].outline.nodes;
    assert!(f[0].p.x.abs() < 1e-9 && f[8].p.x.abs() < 1e-9);
}

#[test]
fn notches_stay_at_their_share_and_lines_go_along() {
    let mut all = parts(&[front(), back()]);
    for (p, k) in all.iter_mut().zip([3, 3]) {
        let s = seams(&p.piece.outline)[k];
        p.notches = vec![place_on(&p.piece.outline, &s, 0.25 * s.length)];
    }
    let now = Model::of(&all, false).unwrap().grade(&Steps::default(), 2).unwrap().0;
    let down = |g: &Graded| {
        let s = seams(&g.piece.outline)[3];
        (g.notches[0].distance(s.start), s.length)
    };
    let [(a, long), (b, _)] = [down(&now[0]), down(&now[1])];
    assert!((a - 0.25 * long).abs() < 1e-6 && (a - b).abs() < 2e-3, "{a} {b} {long}");
    // The bust line still runs from edge to edge, and the pocket is as large as before.
    let (line, pocket) = (&now[0].piece.inner[0], &now[0].piece.inner[1]);
    assert!(line.nodes.iter().all(|n| now[0].piece.outline.nearest(n.p).unwrap().distance < 1e-6));
    assert!((pocket.signed_area().abs() - 25.0).abs() < 1e-6);
    assert!(pocket.nodes[0].p.distance(Point::new(4.0, 14.0)) > 0.1);
}

#[test]
fn pieces_that_belong_to_nothing_stay_and_say_so() {
    let flap = Piece { outline: Line::polygon([(0.0, 0.0), (14.0, 0.0), (14.0, 6.0), (0.0, 6.0)]), inner: vec![] };
    let model = Model::of(&parts(&[front(), back(), flap.clone()]), false).unwrap();
    assert!(model.stays(2) && model.class(2) == Some(Class::Follows));
    assert_eq!(model.grade(&Steps::default(), 2).unwrap().0[2].piece, flap);
    assert_eq!(Model::of(&parts(std::slice::from_ref(&flap)), false).err(), Some(GradeError::NoBody));
    let open = Piece { outline: Line { closed: false, ..flap.outline }, inner: vec![] };
    assert_eq!(Model::of(&parts(&[open]), false).err(), Some(GradeError::NoOutline));
}

#[test]
fn what_somebody_says_about_a_piece_counts() {
    let mut all = parts(&[front(), back(), arm()]);
    assert_eq!(Model::of(&all, false).unwrap().class(2), Some(Class::Sleeve));
    all[2].class = Some(Class::Follows);
    let model = Model::of(&all, false).unwrap();
    assert_eq!(model.class(2), Some(Class::Follows));
}

fn any_piece() -> impl Strategy<Value = Piece> {
    let node = (0.0..60.0_f64, 0.0..90.0_f64, prop::option::of((-9.0..9.0_f64, -9.0..9.0_f64)));
    (prop::collection::vec(node, 3..10), any::<bool>()).prop_map(|(all, back)| {
        // Around a middle, so that most of them don't cross themselves.
        let n = all.len() as f64;
        let nodes = all.iter().enumerate().map(|(i, (x, y, h))| {
            let way = Vec2::from_angle(std::f64::consts::TAU * i as f64 / n);
            let p = Point::new(way.x * (5.0 + 0.4 * x), way.y * (5.0 + 0.5 * y));
            let h = h.map_or(Vec2::ZERO, Vec2::from);
            Node::new(p, p - h, p + h)
        });
        let l = Line { nodes: nodes.collect(), closed: true };
        Piece { outline: if back { backwards(&l) } else { l }, inner: vec![Line::polyline([(0.0, 0.0), (3.0, 5.0)])] }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    /// Whatever is clicked, it comes out sound or is refused.
    #[test]
    fn any_shapes_are_graded_or_refused(pieces in prop::collection::vec(any_piece(), 1..6), n in -3..4_i32, bust in -4.0..12.0_f64, whole: bool) {
        let made = Model::of(&parts(&pieces), whole).and_then(|m| m.grade(&Steps { bust, ..Steps::default() }, n));
        for g in made.iter().flat_map(|(now, _)| now) {
            prop_assert!(g.piece.outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite()));
        }
    }
}

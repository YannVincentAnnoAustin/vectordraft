//! Bat sleeves, laid on and drawn on, on invented shapes.

#![allow(clippy::unwrap_used)]

mod laid;

use kurbo::Point;
use laid::{all_ways, arm, back, front, front_with_dart, holds, made};
use schnitt_kern::lay_on::{Joint, Key, Kind, Made, Measures, Note, Role, SleeveError, sleeve};
use schnitt_kern::measure::area;

const LAID: [Kind; 4] = [Kind::Bat, Kind::WideBat, Kind::DeepBat, Kind::BatRaglan];
const DRAWN: [Kind; 2] = [Kind::DrawnBat, Kind::FoldBat];

fn with(kind: Kind, changes: &[(Key, f64)]) -> Measures {
    changes.iter().fold(Measures::new(kind), |m, (key, value)| m.with(*key, *value).unwrap())
}

fn joint(made: &Made, joint: Joint) -> (f64, f64) {
    made.sewn.iter().find(|s| s.joint == joint).unwrap().lengths()
}

#[test]
fn sewn_seams_are_equally_long_whatever_way_the_pieces_lie() {
    for kind in LAID.into_iter().chain(DRAWN) {
        for front in [front(), front_with_dart()] {
            let mut first: Option<Vec<f64>> = None;
            for [f, b, a] in all_ways(&front) {
                let mut m = Measures::new(kind);
                if front.dart.is_some() && kind == Kind::DeepBat {
                    m = m.with(Key::Loosen, 1.5).unwrap();
                }
                let made = sleeve(&f.body(), &b.body(), Some(&a.sleeve()), &m).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
                if DRAWN.contains(&kind) {
                    // Both are drawn from the back, so not even the shoulders differ.
                    assert!(made.sewn.iter().all(|s| s.ease().abs() < 1e-9), "{kind:?}");
                } else {
                    holds(&made, &m);
                }
                let areas: Vec<f64> = made.parts.iter().map(|p| area(&p.piece.outline)).collect();
                assert_eq!(areas.len(), [2, 4, 1][usize::from(kind == Kind::BatRaglan) + 2 * usize::from(kind == Kind::FoldBat)]);
                let old = first.get_or_insert_with(|| areas.clone());
                assert!(old.iter().zip(&areas).all(|(a, b)| (a - b).abs() < 1e-3), "{kind:?}: {old:?} {areas:?}");
            }
        }
    }
}

#[test]
fn the_round_seam_is_the_same_line_at_front_and_back() {
    for kind in [Kind::Bat, Kind::WideBat, Kind::DeepBat, Kind::DrawnBat] {
        let made = made(&Measures::new(kind)).unwrap();
        let under = made.sewn.iter().find(|s| s.joint == Joint::UnderArm).unwrap();
        let [a, b] = [&under.first.1, &under.second.1];
        assert_eq!(a.nodes.len(), b.nodes.len());
        // Every point is as far from the seam's ends on both.
        for (p, q) in a.nodes.iter().zip(&b.nodes) {
            for end in [0, a.nodes.len() - 1] {
                let far = [p.p.distance(a.nodes[end].p), q.p.distance(b.nodes[end].p)];
                assert!((far[0] - far[1]).abs() < 1e-7, "{kind:?} {far:?}");
            }
        }
    }
}

/// The highest place of the sleeve's hem on the front.
fn hem(made: &Made) -> Point {
    let line = &made.sewn.iter().find(|s| s.joint == Joint::UpperArm).unwrap().first.1;
    line.nodes[line.nodes.len() - 1].p
}

#[test]
fn more_space_at_the_side_raises_the_sleeve() {
    for kind in [Kind::Bat, Kind::WideBat, Kind::DeepBat] {
        let of = |changes: &[(Key, f64)]| made(&with(kind, changes)).unwrap();
        let (near, far) = (of(&[(Key::Apart, 3.0)]), of(&[(Key::Apart, 5.0)]));
        assert!(hem(&far).y < hem(&near).y - 1.0, "{kind:?}");
        // Pushed in farther, the upper arm gets shorter by that.
        let (whole, less) = (of(&[(Key::Short, 0.0)]), of(&[(Key::Short, 2.0)]));
        let shorter = joint(&whole, Joint::UpperArm).0 - joint(&less, Joint::UpperArm).0;
        assert!((shorter - 2.0).abs() < 0.2, "{kind:?} {shorter}");
    }
}

#[test]
fn a_curve_from_the_hip_leaves_less_side_and_more_under_the_arm() {
    let [bat, deep] = [Kind::Bat, Kind::DeepBat].map(|k| made(&Measures::new(k)).unwrap());
    let less = joint(&bat, Joint::Side).0 - joint(&deep, Joint::Side).0;
    let lower = Measures::new(Kind::DeepBat).get(Key::Start) - Measures::new(Kind::Bat).get(Key::Start);
    assert!((less - lower).abs() < 0.3, "{less} {lower}");
    let [a, b] = [&bat, &deep].map(|m| area(&m.part(Role::Front).unwrap().piece.outline));
    assert!(b > a + 100.0, "{a} {b}");
    // The curve can't turn below where it begins.
    let wrong = with(Kind::Bat, &[(Key::Start, 8.0), (Key::Deepen, 10.0)]);
    assert_eq!(made(&wrong).map(|_| ()), Err(SleeveError::NoRoom));
}

#[test]
fn a_raglan_seam_ends_in_the_curve_and_the_sleeve_reaches_over_the_piece() {
    let of = |over: f64| made(&with(Kind::BatRaglan, &[(Key::Over, over)])).unwrap();
    let (none, some) = (of(0.0), of(3.0));
    let size = |m: &Made, r: Role| area(&m.part(r).unwrap().piece.outline);
    // Without it, piece and sleeve are what the bat sleeve was.
    let bat = made(&Measures::new(Kind::Bat)).unwrap();
    assert!((size(&none, Role::Front) + size(&none, Role::FrontSleeve) - size(&bat, Role::Front)).abs() < 0.01);
    assert!((size(&some, Role::Front) - size(&none, Role::Front)).abs() < 1e-6);
    assert!(size(&some, Role::FrontSleeve) > size(&none, Role::FrontSleeve) + 5.0);
    let m = with(Kind::BatRaglan, &[(Key::Seam, 0.0)]);
    let one = made(&m).unwrap();
    holds(&one, &m);
    assert!(one.part(Role::Sleeve).is_some() && one.parts.len() == 3);
}

#[test]
fn a_drawn_sleeve_needs_no_sleeve_and_is_as_long_as_typed() {
    for (kind, length) in [(Kind::DrawnBat, 30.0), (Kind::DrawnBat, 66.0), (Kind::FoldBat, 45.0), (Kind::FoldBat, 72.0)] {
        assert!(!kind.needs_sleeve());
        let m = with(kind, &[(Key::Length, length)]);
        let made = sleeve(&front().body(), &back().body(), None, &m).unwrap();
        for part in &made.parts {
            assert!(!schnitt_kern::shape::crosses_itself(&part.piece.outline));
        }
        let (a, b) = joint(&made, Joint::UpperArm);
        assert!((a - length).abs() < 1e-6 && (b - length).abs() < 1e-6, "{kind:?} {a} {b}");
    }
    assert_eq!(sleeve(&front().body(), &back().body(), None, &Measures::new(Kind::Bat)).map(|_| ()), Err(SleeveError::NoSleeve));
}

#[test]
fn a_drawn_front_is_the_back_with_a_deeper_neck() {
    let of = |deep: f64| made(&with(Kind::DrawnBat, &[(Key::FrontNeck, deep)])).unwrap();
    let sizes = |m: &Made| [Role::Front, Role::Back].map(|r| area(&m.part(r).unwrap().piece.outline));
    let (flat, deep) = (sizes(&of(0.0)), sizes(&of(1.0)));
    assert!(flat[0] < flat[1] - 5.0 && deep[0] < flat[0] - 2.0 && (deep[1] - flat[1]).abs() < 1e-9, "{flat:?} {deep:?}");
    // The front lies on the front.
    let neck = front().at[0];
    let on = of(0.0).part(Role::Front).unwrap().piece.outline.nearest(neck).unwrap().distance;
    assert!(on < 1e-6, "{on}");
}

#[test]
fn folded_under_the_arm_front_and_back_are_one_piece() {
    let m = Measures::new(Kind::FoldBat);
    let made = made(&m).unwrap();
    assert_eq!(made.notes, vec![Note::WaistSeam]);
    let whole = made.part(Role::Whole).unwrap();
    // Folded, the two upper edges lie on each other: the fold is as far from both.
    let fold = whole.piece.inner.last().unwrap();
    let [a, b] = [fold.nodes[0].p, fold.nodes[1].p];
    let far = |p: Point| ((b - a).cross(p - a) / a.distance(b)).abs();
    let s = &made.sewn[0];
    for (p, q) in s.first.1.nodes.iter().zip(&s.second.1.nodes) {
        assert!((far(p.p) - far(q.p)).abs() < 1e-7);
    }
    // The hem is square to it and as wide as typed on either side.
    let last = s.first.1.nodes.last().unwrap().p;
    assert!((far(last) - m.get(Key::Hem)).abs() < 1e-9 && ((last - b).dot(b - a)).abs() < 1e-7);
}

#[test]
fn lines_drawn_on_the_pieces_come_along() {
    let made = made(&Measures::new(Kind::Bat)).unwrap();
    let drawn: usize = [front(), back(), arm()].iter().map(|m| m.piece.inner.len()).sum();
    let kept: usize = made.parts.iter().map(|p| p.piece.inner.len()).sum();
    assert!(kept + 1 >= drawn, "{kept} {drawn}");
}

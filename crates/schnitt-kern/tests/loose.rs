//! Loose and square sleeves, on invented shapes.

#![allow(clippy::unwrap_used)]

mod laid;

use kurbo::Point;
use laid::{all_ways, arm_with_dart, back, front, holds, made};
use schnitt_kern::lay_on::{Joint, Key, Kind, Made, Measures, Role, overlap, sleeve};
use schnitt_kern::measure::{area, length};

const KINDS: [Kind; 4] = [Kind::LooseYoke, Kind::LooseInside, Kind::LooseOutside, Kind::Square];

fn with(kind: Kind, changes: &[(Key, f64)]) -> Measures {
    changes.iter().fold(Measures::new(kind), |m, (key, value)| m.with(*key, *value).unwrap())
}

fn joint(made: &Made, joint: Joint) -> (f64, f64) {
    made.sewn.iter().find(|s| s.joint == joint).unwrap().lengths()
}

#[test]
fn sewn_seams_are_equally_long_whatever_way_the_pieces_lie() {
    for kind in KINDS {
        let mut first: Option<Vec<f64>> = None;
        for [front, back, arm] in all_ways(&front()) {
            for seam in [0.0, 1.0] {
                let m = with(kind, &[(Key::Seam, seam)]);
                let made = sleeve(&front.body(), &back.body(), Some(&arm.sleeve()), &m).unwrap_or_else(|e| panic!("{kind:?} {seam}: {e}"));
                holds(&made, &m);
                assert_eq!(made.parts.len(), if seam > 0.5 { 4 } else { 3 });
                if seam > 0.5 {
                    let areas: Vec<f64> = made.parts.iter().map(|p| area(&p.piece.outline)).collect();
                    let old = first.get_or_insert_with(|| areas.clone());
                    assert!(old.iter().zip(&areas).all(|(a, b)| (a - b).abs() < 1e-3), "{kind:?}: {old:?} {areas:?}");
                }
            }
        }
    }
}

#[test]
fn a_seam_inside_the_armhole_takes_from_the_piece_and_one_outside_adds_to_it() {
    let of = |kind, inset: f64| {
        let m = with(kind, &[(Key::Inset, inset)]);
        let made = made(&m).unwrap();
        area(&made.part(Role::Front).unwrap().piece.outline)
    };
    assert!(of(Kind::LooseInside, 0.5) > of(Kind::LooseInside, 1.5) + 5.0);
    assert!(of(Kind::LooseOutside, -2.0) > of(Kind::LooseOutside, -1.0) + 5.0);
    assert!(of(Kind::LooseOutside, -1.25) > of(Kind::LooseInside, 1.5) + 40.0);
}

#[test]
fn a_deeper_armhole_shortens_the_side_and_the_seam_under_the_arm() {
    for kind in KINDS {
        let of = |deep: f64| made(&with(kind, &[(Key::Deepen, deep)])).unwrap();
        let (less, more) = (of(4.0), of(6.0));
        let [a, b] = [&less, &more].map(|m| joint(m, Joint::Side).0);
        assert!((a - b - 2.0).abs() < 0.2, "{kind:?} {a} {b}");
        let [a, b] = [&less, &more].map(|m| joint(m, Joint::UnderArm).0);
        assert!(a > b + 0.5 && a < b + 2.5, "{kind:?} {a} {b}");
    }
}

#[test]
fn a_square_sleeve_has_a_corner_and_is_opened_for_raising_the_arm() {
    let of = |lift: f64| made(&with(Kind::Square, &[(Key::Lift, lift)])).unwrap();
    let (flat, open) = (of(0.0), of(4.0));
    let [a, b] = [&flat, &open].map(|m| joint(m, Joint::UnderArm).0);
    // The opening is evened out to a curve, which takes some of it.
    assert!(b > a + 1.0 && b < a + 4.0, "{a} {b}");
    // The armhole doesn't change, and its corner is a right one.
    assert!((joint(&flat, Joint::FrontArmhole).0 - joint(&open, Joint::FrontArmhole).0).abs() < 1e-9);
    let piece = open.part(Role::Front).unwrap();
    let corner: Point = piece.marks[0];
    let nodes = &piece.piece.outline.nodes;
    let i = nodes.iter().position(|n| n.p.distance(corner) < 1e-6).unwrap();
    let (before, after) = (corner - nodes[i - 1].p, nodes[i + 1].p - corner);
    assert!(before.normalize().dot(after.normalize()).abs() < 1e-6);
}

#[test]
fn a_sleeve_with_an_elbow_dart_is_divided_in_the_middle_of_its_hem() {
    for kind in [Kind::Raglan, Kind::Square] {
        let m = Measures::new(kind);
        let arm = arm_with_dart();
        let made = sleeve(&front().body(), &back().body(), Some(&arm.sleeve()), &m).unwrap();
        // The back of the seam is a little longer, as it was.
        let under = joint(&made, Joint::UnderArm);
        let [front, back] = [(3, 5), (4, 6)].map(|(top, hem)| {
            let nodes = &arm.piece.outline.nodes;
            let at = |p: Point| nodes.iter().position(|n| n.p == p).unwrap();
            let (i, k) = (at(arm.at[top]), at(arm.at[hem]));
            let elbow = nodes[if i == 0 { nodes.len() - 1 } else { i.midpoint(k) }].p;
            nodes[i].p.distance(elbow) + elbow.distance(nodes[k].p)
        });
        assert!((under.1 - under.0 - back + front).abs() < 1e-5, "{under:?} {front} {back}");
        let hems = [Role::FrontSleeve, Role::BackSleeve].map(|r| {
            // The hem without the legs of the dart.
            let line = &made.part(r).unwrap().piece.outline;
            let darts = schnitt_kern::allowance::darts(line);
            assert_eq!(darts.len(), usize::from(r == Role::BackSleeve));
            length(line)
        });
        assert!(hems[1] > hems[0] + 40.0, "{hems:?}");
    }
}

#[test]
fn pushed_in_the_sleeve_lies_on_the_shoulder() {
    // Farther in, piece and sleeve have more in common where they were laid on each other.
    let of = |short: f64| {
        let made = made(&with(Kind::LooseInside, &[(Key::Short, short)])).unwrap();
        let [a, b] = [Role::Front, Role::FrontSleeve].map(|r| made.part(r).unwrap().piece.outline.clone());
        (joint(&made, Joint::UpperArm).0, overlap(&a, &b).area)
    };
    let (none, much) = (of(0.0), of(2.5));
    assert!(none.0 > much.0 + 1.0, "{none:?} {much:?}");
}

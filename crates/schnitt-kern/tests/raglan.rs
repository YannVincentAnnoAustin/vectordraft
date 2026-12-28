//! Raglan sleeves and those with a yoke, a panel or a seam across the arm, on invented shapes.

#![allow(clippy::unwrap_used)]

mod laid;

use kurbo::Point;
use laid::{all_ways, arm, back, front, front_with_dart, holds, made, shoulders};
use schnitt_kern::lay_on::{Joint, Key, Kind, Made, Measures, Note, Role, SleeveError, overlap, sleeve};
use schnitt_kern::measure::{area, length};
use schnitt_kern::shape::inside;

const KINDS: [Kind; 8] =
    [Kind::Raglan, Kind::LooseRaglan, Kind::HalfRaglan, Kind::YokeSleeve, Kind::Princess, Kind::CrossSeam, Kind::PointedYoke, Kind::RoundYoke];

fn joint(made: &Made, joint: Joint) -> (f64, f64) {
    made.sewn.iter().find(|s| s.joint == joint).unwrap().lengths()
}

fn with(kind: Kind, changes: &[(Key, f64)]) -> Measures {
    changes.iter().fold(Measures::new(kind), |m, (key, value)| m.with(*key, *value).unwrap())
}

#[test]
fn sewn_seams_are_equally_long_whatever_way_the_pieces_lie() {
    let mut first: Vec<Vec<f64>> = vec![];
    for (i, [front, back, arm]) in all_ways(&front()).iter().enumerate() {
        for (k, kind) in KINDS.into_iter().enumerate() {
            let m = Measures::new(kind);
            let made = sleeve(&front.body(), &back.body(), Some(&arm.sleeve()), &m).unwrap_or_else(|e| panic!("{i} {kind:?}: {e}"));
            holds(&made, &m);
            // The same pieces come out, whichever way they lay.
            let areas: Vec<f64> = made.parts.iter().map(|p| area(&p.piece.outline)).collect();
            match first.get(k) {
                Some(old) => assert!(old.iter().zip(&areas).all(|(a, b)| (a - b).abs() < 1e-3), "{i} {kind:?}: {old:?} {areas:?}"),
                None => first.push(areas),
            }
        }
    }
}

#[test]
fn a_raglan_seam_takes_the_typed_width_off_the_neck_and_ends_at_the_notch() {
    let m = with(Kind::Raglan, &[(Key::Neck, 4.0)]);
    let made = made(&m).unwrap();
    for (role, sleeve, from) in [(Role::Front, Role::FrontSleeve, front()), (Role::Back, Role::BackSleeve, back())] {
        let (piece, sleeve) = (made.part(role).unwrap(), made.part(sleeve).unwrap());
        // The piece lost its tongue and nothing else.
        let old = &from.piece.outline;
        let lost = area(old) - area(&piece.piece.outline);
        let (within, whole) = (overlap(old, &piece.piece.outline).area, area(&piece.piece.outline));
        assert!((within - whole).abs() < 3e-4 * whole, "{within} {whole}");
        assert!(lost > 20.0 && lost < 120.0, "{lost}");
        // The notch is on both, at the same place, and the shoulder's end is marked on the sleeve.
        assert!(piece.marks.iter().any(|p| p.distance(from.at[2]) < 1e-6) && sleeve.marks.iter().any(|p| p.distance(from.at[2]) < 1e-6));
        assert!(sleeve.marks.iter().any(|p| p.distance(from.at[1]) < 1e-6));
        // From the neck on, 4 cm of the neckline are the sleeve's.
        let first = made.sewn.iter().find(|s| made.parts[s.first.0].role == role && s.joint != Joint::Side).unwrap();
        let begins = first.first.1.nodes[0].p;
        let along = |p: Point| {
            let i = old.nodes.iter().position(|n| n.p.distance(from.at[0]) < 1e-9).unwrap();
            let c = old.segment(i - 1).unwrap();
            let t = kurbo::ParamCurveNearest::nearest(&c, p, 1e-9).t;
            kurbo::ParamCurveArclen::arclen(&kurbo::ParamCurve::subsegment(&c, t..1.0), 1e-8)
        };
        assert!((along(begins) - 4.0).abs() < 1e-5);
    }
}

#[test]
fn a_loose_raglan_opens_and_deepens_the_armhole_and_takes_from_the_dart() {
    let m = with(Kind::LooseRaglan, &[(Key::Raise, 0.0), (Key::Spread, 0.0)]);
    let of = |m: &Measures| sleeve(&front_with_dart().body(), &back().body(), Some(&arm().sleeve()), m).unwrap();
    let made = of(&m);
    holds(&made, &m);
    assert_eq!(made.notes, vec![Note::NotOpened], "the back has no dart");
    let plain = of(&with(Kind::LooseRaglan, &[(Key::Raise, 0.0), (Key::Spread, 0.0), (Key::Loosen, 0.0), (Key::Deepen, 0.0)]));
    let [new, old] = [&made, &plain].map(|m| joint(m, Joint::Side));
    // Side and armhole change together: 2 cm less, the armhole longer.
    assert!((old.0 - new.0 - 2.0).abs() < 0.1, "{old:?} {new:?}");
    assert!(joint(&made, Joint::FrontArmhole).0 > joint(&plain, Joint::FrontArmhole).0 + 1.0);
    // The dart's legs at the hem come nearer to each other.
    let dart = |m: &Made| {
        let line = &m.part(Role::Front).unwrap().piece.outline;
        let i = line.nodes.iter().position(|n| n.p.distance(Point::new(10.5, 24.0)) < 1e-6).unwrap();
        line.nodes[i - 1].p.distance(line.nodes[i + 1].p)
    };
    assert!(dart(&made) < dart(&plain) - 1.0, "{} {}", dart(&made), dart(&plain));
    let more = with(Kind::LooseRaglan, &[(Key::Loosen, 3.0)]);
    let mut small = front_with_dart();
    small.piece.outline.nodes[7].p.x = 10.6;
    small.piece.outline.nodes[7] = schnitt_kern::Node::corner(small.piece.outline.nodes[7].p);
    small.piece.outline.nodes[9] = schnitt_kern::Node::corner((10.4, 60.0));
    let refused = sleeve(&small.body(), &back().body(), Some(&arm().sleeve()), &more);
    assert_eq!(refused.map(|_| ()), Err(SleeveError::SmallDart));
}

#[test]
fn without_a_seam_along_the_arm_the_sleeve_is_one_piece() {
    for kind in [Kind::Raglan, Kind::LooseRaglan, Kind::HalfRaglan, Kind::CrossSeam, Kind::RoundYoke, Kind::PointedYoke] {
        let divided = made(&Measures::new(kind)).unwrap();
        let m = with(kind, &[(Key::Seam, 0.0)]);
        let one = made(&m).unwrap();
        holds(&one, &m);
        assert_eq!(one.parts.len() + 1, divided.parts.len());
        let halves = [Role::FrontSleeve, Role::BackSleeve].map(|r| area(&divided.part(r).unwrap().piece.outline));
        let whole = area(&one.part(Role::Sleeve).unwrap().piece.outline);
        // Only the bow of the two edges along the arm makes a difference.
        assert!((whole - halves[0] - halves[1]).abs() < 0.04 * whole, "{kind:?} {whole} {halves:?}");
        assert!(one.sewn.iter().all(|s| s.joint != Joint::UpperArm));
    }
    // A pleat in its place makes the sleeve wider by what it takes.
    let flat = made(&with(Kind::CrossSeam, &[(Key::Seam, 0.0)])).unwrap();
    let m = with(Kind::CrossSeam, &[(Key::Pleat, 10.0), (Key::PleatHem, 6.0)]);
    let pleated = made(&m).unwrap();
    holds(&pleated, &m);
    let [a, b] = [&flat, &pleated].map(|m| m.part(Role::Sleeve).unwrap().clone());
    let long = joint(&made(&Measures::new(Kind::CrossSeam)).unwrap(), Joint::UpperArm).0;
    let more = area(&b.piece.outline) - area(&a.piece.outline);
    assert!((more - 8.0 * long).abs() < 0.03 * 8.0 * long, "{more} {long}");
    assert_eq!(b.piece.inner.len(), a.piece.inner.len() + 3);
}

#[test]
fn gathers_lengthen_the_seams_below_the_yoke_only() {
    let plain = made(&Measures::new(Kind::RoundYoke)).unwrap();
    let gathered = made(&with(Kind::RoundYoke, &[(Key::Gather, 4.0)])).unwrap();
    for j in [Joint::FrontYoke, Joint::FrontYokeSleeve, Joint::BackYoke, Joint::BackYokeSleeve] {
        let (flat, new) = (joint(&plain, j), joint(&gathered, j));
        assert!((flat.0 - flat.1).abs() < 1e-6);
        let more = (new.0 - new.1).abs();
        assert!((3.0..5.0).contains(&more), "{j:?} {more}");
    }
    for j in [Joint::FrontArmhole, Joint::BackArmhole, Joint::UnderArm, Joint::Side, Joint::UpperArm] {
        let (a, b) = (joint(&plain, j), joint(&gathered, j));
        assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "{j:?}");
    }
    assert!((joint(&plain, Joint::Shoulder).1 - joint(&plain, Joint::Shoulder).0 - shoulders(&Measures::new(Kind::RoundYoke))).abs() < 1e-6);
}

#[test]
fn lines_drawn_on_the_pieces_come_along() {
    for kind in KINDS {
        let made = made(&Measures::new(kind)).unwrap();
        let mut total = 0.0;
        for part in &made.parts {
            let region = part.piece.outline.to_path();
            for line in &part.piece.inner {
                assert!(line.iter_segments().all(|s| inside(&region, kurbo::ParamCurve::eval(&s, 0.5))), "{kind:?} {:?}", part.role);
                total += length(line);
            }
        }
        // Two waistlines, the line on the shoulder and the one across the sleeve.
        let drawn: f64 = [front(), back(), arm()].iter().flat_map(|m| &m.piece.inner).map(length).sum();
        assert!((total - drawn).abs() < 1.5, "{kind:?} {total} {drawn}");
    }
}

#[test]
fn what_cannot_be_drawn_is_refused_with_a_reason() {
    let (f, b, a) = (front(), back(), arm());
    let m = Measures::default();
    let mut wrong = f.body();
    std::mem::swap(&mut wrong.notch, &mut wrong.underarm);
    assert_eq!(sleeve(&wrong, &b.body(), Some(&a.sleeve()), &m).map(|_| ()), Err(SleeveError::BodyMarks));
    assert_eq!(sleeve(&f.body(), &b.body(), None, &m).map(|_| ()), Err(SleeveError::NoSleeve));
    // The yoke is higher than the neckline is long.
    let high = with(Kind::Raglan, &[(Key::Neck, 8.0)]);
    let mut short = b.clone();
    short.piece.outline.nodes[0].p.x = 56.0;
    short.piece.outline.nodes[0] = schnitt_kern::Node::corner((56.0, 1.5));
    short.piece.outline.nodes[7] = schnitt_kern::Node::corner((56.0, 60.0));
    assert_eq!(sleeve(&f.body(), &short.body(), Some(&a.sleeve()), &high).map(|_| ()), Err(SleeveError::NoRoom));
}

#[test]
fn side_by_side_no_piece_lies_on_another() {
    let made = made(&Measures::new(Kind::Princess)).unwrap().side_by_side(2.0);
    holds(&made, &Measures::new(Kind::Princess));
    for (i, a) in made.parts.iter().enumerate() {
        for b in made.parts.iter().skip(i + 1) {
            assert_eq!(overlap(&a.piece.outline, &b.piece.outline).area, 0.0);
        }
    }
}

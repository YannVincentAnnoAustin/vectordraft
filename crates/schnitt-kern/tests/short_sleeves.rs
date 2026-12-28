//! Tulip sleeve and sleeve with an open cuff, and all forms at the ends of what is allowed, on invented
//! shapes.

#![allow(clippy::unwrap_used)]

mod laid;

use kurbo::{Affine, Point};
use laid::{Marked, arm, back, front, front_with_dart, holds, short_arm};
use schnitt_kern::lay_on::{Anchor, Joint, Key, Kind, LayError, Made, Measures, Role, Sleeve, SleeveError, Turn, alone, lay, overlap, sleeve};
use schnitt_kern::measure::{area, length};
use schnitt_kern::{Line, Node, Piece};

fn with(kind: Kind, changes: &[(Key, f64)]) -> Measures {
    changes.iter().fold(Measures::new(kind), |m, (key, value)| m.with(*key, *value).unwrap())
}

fn made(arm: &Marked, m: &Measures) -> Result<Made, SleeveError> {
    alone(&arm.whole(), m)
}

#[test]
fn both_parts_of_a_tulip_sleeve_share_the_top_of_the_cap() {
    for by in [Affine::IDENTITY, Affine::FLIP_X, Affine::rotate(1.1)] {
        let arm = short_arm().turned(by, by == Affine::IDENTITY);
        let m = Measures::new(Kind::Tulip);
        let made = made(&arm, &m).unwrap();
        holds(&made, &m);
        let [f, b] = [Role::FrontSleeve, Role::BackSleeve].map(|r| made.part(r).unwrap());
        // Together they are the sleeve but for the notch at the hem, and the top is on both.
        let [whole, f_area, b_area] = [&arm.piece, &f.piece, &b.piece].map(|p| area(&p.outline));
        let twice = overlap(&f.piece.outline, &b.piece.outline).area;
        let lost = whole - (f_area + b_area - twice);
        assert!(twice > 0.15 * whole && lost > 0.0 && lost < 0.25 * whole, "{whole} {twice} {lost}");
        for part in [f, b] {
            assert!(part.marks.iter().any(|p| p.distance(arm.at[0]) < 1e-6));
            assert!(part.marks.iter().all(|p| part.piece.outline.nearest(*p).unwrap().distance < 1e-6));
        }
        // They cross as far above the hem as typed.
        let (middle, up) = (arm.at[5].midpoint(arm.at[6]), arm.at[0] - arm.at[5].midpoint(arm.at[6]));
        let crossing = middle + up.normalize() * m.get(Key::Cross);
        assert!([f, b].iter().all(|p| p.piece.outline.nearest(crossing).unwrap().distance < 1e-6));
    }
}

#[test]
fn a_tulip_sleeve_can_be_one_piece() {
    let two = made(&short_arm(), &Measures::new(Kind::Tulip)).unwrap();
    let one = made(&short_arm(), &with(Kind::Tulip, &[(Key::Join, 1.0)])).unwrap();
    assert!(one.parts.len() == 1 && one.sewn.is_empty());
    let sizes: f64 = two.parts.iter().map(|p| area(&p.piece.outline)).sum();
    assert!((area(&one.parts[0].piece.outline) - sizes).abs() < 0.01 * sizes);
    assert_eq!(one.parts[0].marks.len(), 6);
}

#[test]
fn an_open_cuff_fits_on_the_hem() {
    let arm = short_arm();
    let m = Measures::new(Kind::Cuff);
    let made = made(&arm, &m).unwrap();
    let hem = arm.at[5].distance(arm.at[6]);
    let along = |joint: Joint| made.sewn.iter().find(|s| s.joint == joint).unwrap().lengths();
    let (f, b) = (along(Joint::FrontCuff), along(Joint::BackCuff));
    assert!((f.0 - f.1).abs() < 1e-9 && (b.0 - b.1).abs() < 1e-9 && (f.0 + b.0 - hem).abs() < 1e-9);
    // The sleeve stays as it is, and the halves lie over each other in the middle only.
    let whole = made.part(Role::Sleeve).unwrap();
    assert!((area(&whole.piece.outline) - area(&arm.piece.outline)).abs() < 1e-6);
    let [f, b] = [Role::FrontCuff, Role::BackCuff].map(|r| made.part(r).unwrap().piece.outline.clone());
    let lap = overlap(&f, &b).area;
    assert!(lap > 1.0 && lap < 0.2 * area(&f), "{lap}");
    // The highest corner is as high above the hem as typed.
    let high = |l: &Line| l.nodes.iter().map(|n: &Node| arm.at[5].y - n.p.y).fold(0.0, f64::max);
    assert!((high(&f) - m.get(Key::Middle)).abs() < 1e-6 && (high(&b) - m.get(Key::Middle)).abs() < 1e-6);
    assert!(length(&f) > hem);
}

#[test]
fn a_form_says_what_it_is_drawn_from() {
    for kind in Kind::ALL {
        let m = Measures::new(kind);
        assert_eq!(made(&short_arm(), &m).is_ok(), !kind.needs_body(), "{kind:?}");
        let arm = if kind.needs_body() { arm() } else { short_arm() };
        let of = |front: &Marked, arm: Option<&Sleeve>| sleeve(&front.body(), &back().body(), arm, &m);
        // Every form comes out as it starts, on one front or the other.
        assert!([front(), front_with_dart()].iter().any(|f| of(f, Some(&arm.sleeve())).is_ok()), "{kind:?}");
        assert_eq!(of(&front(), None).is_ok(), !kind.needs_sleeve(), "{kind:?}");
    }
}

#[test]
fn at_the_ends_of_what_is_allowed_it_is_right_or_refused() {
    let (mut right, mut refused) = (0, vec![]);
    for kind in Kind::ALL {
        for measure in kind.measures() {
            for value in [measure.range.0, measure.range.1] {
                let m = with(kind, &[(measure.key, value)]);
                let arm = if kind.needs_body() { arm() } else { short_arm() };
                for front in [front(), front_with_dart()] {
                    match sleeve(&front.body(), &back().body(), Some(&arm.sleeve()), &m) {
                        Ok(made) => {
                            right += 1;
                            for s in made.sewn.iter().filter(|s| !matches!(s.joint, Joint::UpperArm | Joint::Shoulder)) {
                                let gathers = m.get(Key::Gather) + 1.0;
                                let yoke = matches!(s.joint, Joint::FrontYoke | Joint::BackYoke | Joint::FrontYokeSleeve | Joint::BackYokeSleeve);
                                assert!(s.ease().abs() < if yoke { gathers } else { 1e-5 }, "{kind:?} {:?} {value}: {:?}", measure.key, s.joint);
                            }
                            for part in &made.parts {
                                let line = &part.piece.outline;
                                assert!(line.nodes.iter().all(|n| n.p.is_finite()) && !schnitt_kern::shape::crosses_itself(line));
                                assert!(line.nodes.iter().all(|n| n.p.distance(Point::ORIGIN) < 500.0), "{kind:?} {:?} {value}", measure.key);
                            }
                        }
                        Err(e) => refused.push(format!("{kind:?} {:?} {value} {}: {e}", measure.key, front.dart.is_some())),
                    }
                }
            }
        }
    }
    // What is refused needs more dart, a longer side or a longer neckline than these shapes have.
    assert!(right > 4 * refused.len(), "{right} right, refused: {}", refused.join("\n"));
}

#[test]
fn a_divided_sleeve_makes_the_same_as_a_whole_one() {
    let whole = short_arm();
    let nodes = &whole.piece.outline.nodes;
    let (top, middle) = (nodes[0], Point::new(nodes[0].p.x, 31.0));
    let half = |nodes: Vec<Node>, at: [Point; 5]| Marked {
        piece: Piece { outline: Line { nodes, closed: true }, inner: vec![] },
        at: at.to_vec(),
        dart: None,
    };
    let front = {
        let top = Node { h_out: top.p, smooth: false, ..top };
        half(vec![Node::corner(middle), nodes[4], nodes[5], nodes[6], top], [top.p, middle, nodes[6].p, nodes[5].p, nodes[4].p])
    };
    let back = {
        let top = Node { h_in: top.p, smooth: false, ..top };
        half(vec![top, nodes[1], nodes[2], nodes[3], Node::corner(middle)], [top.p, middle, nodes[1].p, nodes[2].p, nodes[3].p])
    };
    // The back half may lie the other way round.
    let back = back.turned(Affine::FLIP_X * Affine::rotate(0.7), true);
    let (f, b) = (laid::front(), laid::back());
    for kind in [Kind::Raglan, Kind::Square, Kind::Bat] {
        let m = Measures::new(kind);
        let [one, two] = [whole.sleeve(), Sleeve::Halves([front.half(), back.half()])]
            .map(|arm| sleeve(&f.body(), &b.body(), Some(&arm), &m).unwrap().parts.iter().map(|p| area(&p.piece.outline)).collect::<Vec<_>>());
        assert!(one.len() == two.len() && one.iter().zip(&two).all(|(a, b)| (a - b).abs() < 1e-6), "{kind:?} {one:?} {two:?}");
    }
    let m = Measures::new(Kind::Cuff);
    let refused = sleeve(&f.body(), &b.body(), Some(&Sleeve::Halves([front.half(), back.half()])), &m);
    assert_eq!(refused.map(|_| ()), Err(SleeveError::Divided));
}

#[test]
fn points_that_are_no_numbers_are_refused() {
    let (f, b, a) = (front(), back(), arm());
    for i in 0..5 {
        let mut wrong = f.clone();
        wrong.at[i] = Point::new(f64::NAN, 3.0);
        // The folded one is drawn from the back alone.
        for kind in Kind::ALL.into_iter().filter(|k| k.needs_body() && *k != Kind::FoldBat) {
            assert!(sleeve(&wrong.body(), &b.body(), Some(&a.sleeve()), &Measures::new(kind)).is_err(), "{kind:?} {i}");
        }
    }
    let mut wrong = front_with_dart();
    wrong.dart = Some(Point::new(f64::NAN, 20.0));
    assert!(sleeve(&wrong.body(), &b.body(), Some(&a.sleeve()), &Measures::new(Kind::LooseRaglan)).is_err());
    let nowhere = lay(&Anchor::new(Point::new(f64::NAN, 0.0), Point::ORIGIN), &Turn::Degrees(3.0));
    assert_eq!(nowhere, Err(LayError::OutOfReach));
}

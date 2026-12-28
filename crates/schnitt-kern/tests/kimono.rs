//! Kimono sleeves with their gussets, on invented shapes.

#![allow(clippy::unwrap_used)]

mod laid;

use kurbo::Point;
use laid::{all_ways, arm, back, front, front_with_dart, holds};
use schnitt_kern::Line;
use schnitt_kern::lay_on::{Joint, Key, Kind, Made, Measures, Note, Role, Sewn, SleeveError, sleeve};
use schnitt_kern::measure::area;

const KINDS: [Kind; 4] = [Kind::Kite, Kind::Underarm, Kind::SidePanel, Kind::SeamToCorner];
const EDGES: [Joint; 4] = [Joint::FrontGusset, Joint::BackGusset, Joint::FrontGussetSleeve, Joint::BackGussetSleeve];

fn seam(made: &Made, joint: Joint) -> &Sewn {
    made.sewn.iter().find(|s| s.joint == joint).unwrap()
}

fn with(kind: Kind, changes: &[(Key, f64)]) -> Measures {
    changes.iter().fold(Measures::new(kind), |m, (key, value)| m.with(*key, *value).unwrap())
}

fn ends(line: &Line) -> [Point; 2] {
    [line.nodes[0].p, line.nodes[line.nodes.len() - 1].p]
}

/// Kimonos need an armhole that is opened a little, so the front comes with its dart.
fn made(m: &Measures) -> Result<Made, SleeveError> {
    sleeve(&front_with_dart().body(), &back().body(), Some(&arm().sleeve()), m)
}

/// The corners of a kite in order: at the sleeve, at the front, at the side, at the back.
fn corners(made: &Made) -> Vec<Point> {
    made.part(Role::Gusset).unwrap().piece.outline.nodes.iter().map(|n| n.p).collect()
}

#[test]
fn sewn_seams_are_equally_long_whatever_way_the_pieces_lie() {
    let mut first: Vec<Vec<f64>> = vec![];
    for (i, [front, back, arm]) in all_ways(&front_with_dart()).iter().enumerate() {
        for (k, kind) in KINDS.into_iter().enumerate() {
            let m = Measures::new(kind);
            let made = sleeve(&front.body(), &back.body(), Some(&arm.sleeve()), &m).unwrap_or_else(|e| panic!("{i} {kind:?}: {e}"));
            holds(&made, &m);
            let areas: Vec<f64> = made.parts.iter().map(|p| area(&p.piece.outline)).collect();
            match first.get(k) {
                Some(old) => assert!(old.iter().zip(&areas).all(|(a, b)| (a - b).abs() < 1e-3), "{i} {kind:?}: {old:?} {areas:?}"),
                None => first.push(areas),
            }
        }
    }
}

#[test]
fn a_kite_is_as_long_as_typed_and_as_wide_as_what_the_pieces_lost() {
    let m = with(Kind::Kite, &[(Key::Side, 13.0), (Key::Under, 15.0)]);
    let made_of = made;
    let made = made_of(&m).unwrap();
    holds(&made, &m);
    // The side lost the gusset's length, over what the armhole went down.
    let (deep, whole) = (m.get(Key::Deepen), front().at[3].distance(front().at[4]));
    let side = seam(&made, Joint::Side).lengths().0;
    assert!((whole - deep - 13.0 - side).abs() < 0.3, "{whole} {side}");
    // All four edges meet at its corners, and the back's is told from the front's by a notch.
    assert_eq!(corners(&made).len(), 4);
    assert_eq!(made.part(Role::Gusset).unwrap().marks.len(), 1);
    // It is wider the farther the notches lie from the side.
    for joint in EDGES {
        for p in ends(&seam(&made, joint).second.1) {
            assert_eq!(corners(&made).iter().filter(|c| c.distance(p) < 1e-6).count(), 1);
        }
    }
    let wide = |m: &Made| area(&m.part(Role::Gusset).unwrap().piece.outline);
    let narrow = with(Kind::Kite, &[(Key::Side, 13.0), (Key::Under, 15.0), (Key::Corner, 2.0)]);
    let slim = made_of(&narrow).unwrap();
    assert!(wide(&made) > wide(&slim) + 5.0, "{} {}", wide(&made), wide(&slim));
}

#[test]
fn the_underside_of_the_sleeve_goes_with_its_gusset() {
    let m = Measures::new(Kind::Underarm);
    let whole = made(&m).unwrap();
    // What the two pieces lose at the hem of the sleeve is the gusset's.
    let hem = {
        let at = arm().at;
        at[5].distance(at[6])
    };
    let gusset = &whole.part(Role::Gusset).unwrap().piece.outline;
    let [a, b] = [Joint::FrontGussetSleeve, Joint::BackGussetSleeve].map(|j| ends(&seam(&whole, j).second.1));
    let lower = a.iter().flat_map(|p| b.iter().map(move |q| (p, q)));
    let width = lower
        .filter(|(p, q)| {
            (0..gusset.nodes.len()).any(|i| gusset.segment(i).is_some_and(|c| (c.p0 == **p && c.p3 == **q) || (c.p0 == **q && c.p3 == **p)))
        })
        .map(|(p, q)| p.distance(*q))
        .fold(0.0, f64::max);
    assert!(width > 2.0 && width < 0.6 * hem, "{width} {hem}");
    assert!(whole.sewn.iter().all(|s| s.joint != Joint::UnderArm), "the seam under the arm is gone");
    // Without a loss towards the hem it is wider there.
    let even = made(&with(Kind::Underarm, &[(Key::Narrow, 0.0)])).unwrap();
    assert!(area(&even.part(Role::Gusset).unwrap().piece.outline) > area(gusset) + 10.0);
}

#[test]
fn a_side_panel_takes_the_place_of_the_side_seam() {
    let made = made(&Measures::new(Kind::SidePanel)).unwrap();
    assert!(made.sewn.iter().all(|s| s.joint != Joint::Side));
    let from = front().at;
    for joint in [Joint::FrontGusset, Joint::BackGusset] {
        let long = seam(&made, joint).lengths().0;
        let side = from[3].distance(from[4]);
        assert!(long > side - 5.0 && long < side + 2.0, "{long} {side}");
    }
    let panel = &made.part(Role::Gusset).unwrap().piece.outline;
    assert!(area(panel) > 200.0);
}

#[test]
fn a_seam_to_the_corner_needs_no_gusset() {
    let m = Measures::new(Kind::SeamToCorner);
    let divided = made(&m).unwrap();
    assert!(divided.part(Role::Gusset).is_none() && divided.parts.len() == 4);
    assert!(divided.sewn.iter().all(|s| !EDGES.contains(&s.joint)));
    let bowed = with(Kind::SeamToCorner, &[(Key::Bow, 1.5), (Key::Seam, 0.0)]);
    let one = made(&bowed).unwrap();
    holds(&one, &bowed);
    assert_eq!(one.parts.len(), 3);
    assert!(seam(&one, Joint::FrontArmhole).lengths().0 > seam(&divided, Joint::FrontArmhole).lengths().0);
}

#[test]
fn a_higher_shoulder_lays_the_sleeve_flatter_or_steeper() {
    // Pushed in at the shoulder the upper arm gets shorter, with space there and a pad it gets longer.
    let long = |changes: &[(Key, f64)]| {
        let m = with(Kind::Underarm, changes);
        let made = made(&m).unwrap();
        holds(&made, &m);
        seam(&made, Joint::UpperArm).lengths().0
    };
    let (less, plain, more) = (long(&[(Key::Gap, -2.0)]), long(&[(Key::Gap, 0.0)]), long(&[(Key::Gap, 2.0), (Key::Raise, 1.5)]));
    assert!(less < plain - 1.0 && plain < more - 1.0, "{less} {plain} {more}");
}

#[test]
fn too_little_room_is_told_and_an_overlap_refused() {
    let tight = made(&Measures::new(Kind::Kite)).unwrap();
    assert!(tight.notes.iter().any(|n| matches!(n, Note::Narrow(cm) if *cm > 0.0 && *cm < 1.5)), "{:?}", tight.notes);
    // A longer gusset ends farther from the sleeve.
    let room = |m: &Made| m.notes.iter().filter_map(|n| if let Note::Narrow(cm) = n { Some(*cm) } else { None }).fold(9.0, f64::min);
    let longer = made(&with(Kind::Kite, &[(Key::Side, 13.0)])).unwrap();
    holds(&longer, &Measures::new(Kind::Kite));
    assert!(room(&longer) > room(&tight), "{:?} {:?}", longer.notes, tight.notes);
    let steep = with(Kind::Kite, &[(Key::Gap, 2.0), (Key::Raise, 1.5)]);
    assert_eq!(made(&steep).map(|_| ()), Err(SleeveError::Overlaps));
    // Without its dart the front's armhole stays as it is, which is too little here.
    let closed = sleeve(&front().body(), &back().body(), Some(&arm().sleeve()), &Measures::new(Kind::Kite));
    assert_eq!(closed.map(|_| ()), Err(SleeveError::Overlaps));
}

#[test]
fn the_gusset_fits_on_every_edge_it_is_sewn_to() {
    for kind in [Kind::Kite, Kind::Underarm, Kind::SidePanel] {
        let made = made(&Measures::new(kind)).unwrap();
        let gusset = made.parts.iter().position(|p| p.role == Role::Gusset).unwrap();
        for joint in EDGES {
            let s = seam(&made, joint);
            assert_eq!(s.second.0, gusset);
            assert_ne!(s.first.0, gusset);
            // The same line, laid elsewhere: its ends are as far from each other.
            let [a, b] = [&s.first.1, &s.second.1].map(|l| {
                let [a, b] = ends(l);
                a.distance(b)
            });
            assert!((a - b).abs() < 1.0, "{kind:?} {joint:?} {a} {b}");
        }
    }
}

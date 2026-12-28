//! The functions that compare seams and notch them, on invented pieces.

#![allow(clippy::unwrap_used, clippy::panic)]

use kurbo::Point;
use schnitt_kern::book::*;
use schnitt_kern::measure::{place_on, seams};
use schnitt_kern::{Line, Node, Piece};

#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/variants.rs"]
mod variants;
use bodies::{ARMHOLE, NECK, SIDE, back, front};
use variants::*;

fn group() -> &'static Group {
    Group::of("compare").unwrap()
}

fn length(p: &Piece, seam: usize) -> f64 {
    seams(&p.outline)[seam].length
}

/// Front and back side seam, both clicked near the underarm, the front with two notches.
fn sides(way: [Way; 2]) -> Input {
    let taken = vec![vec![click(0, &front(), SIDE, 0.1, way[0])], vec![click(1, &back(), SIDE, 0.1, way[1])]];
    let mut made = input(&[laid(&front(), way[0]), laid(&back(), way[1])], taken);
    let s = seams(&front().outline)[SIDE];
    made.pieces[0].notches = [6.0, 15.0].map(|cm| way[0].0 * place_on(&front().outline, &s, cm)).to_vec();
    made
}

#[test]
fn notches_go_over_as_far_from_the_clicked_end() {
    let g = group();
    let k = g.kind("seams").unwrap();
    for a in ways() {
        for b in ways() {
            let out = g.work(k, &set(k, &[("transfer", 1.0)]), &sides([a, b])).unwrap();
            let (one, two) = (said(&out, "Length of the first side"), said(&out, "Length of the second side"));
            assert!((one - length(&front(), SIDE)).abs() < 1e-3 && (two - length(&back(), SIDE)).abs() < 1e-3);
            assert_eq!(out.changes.len(), 1);
            let c = &out.changes[0];
            assert!(c.piece == 1 && c.outline.is_none() && c.notches.len() == 2);
            // On the back as far from the underarm as on the front.
            let start = b.0 * seams(&back().outline)[SIDE].start;
            let s = seams(&back().outline)[SIDE];
            for (notch, cm) in c.notches.iter().zip([6.0, 15.0]) {
                assert!(notch.distance(b.0 * place_on(&back().outline, &s, cm)) < 1e-3, "{notch:?} {start:?}");
            }
        }
    }
}

#[test]
fn notches_that_do_not_meet_are_told_by_how_much() {
    let g = group();
    let k = g.kind("seams").unwrap();
    let mut input = sides([ways()[0], ways()[0]]);
    let s = seams(&back().outline)[SIDE];
    input.pieces[1].notches = [6.0, 16.0].map(|cm| place_on(&back().outline, &s, cm)).to_vec();
    let out = g.work(k, &Values::default(), &input).unwrap();
    assert!((said(&out, "Notch 2 is off by") - 1.0).abs() < 1e-3, "{:?}", out.says);
    assert!(out.says.iter().all(|s| s.label != "Notch 1 is off by") && out.changes.is_empty());
    // Counted from the other end of the second side, neither meets.
    input.pieces[0].notches.truncate(1);
    input.pieces[1].notches.truncate(1);
    let out = g.work(k, &set(k, &[("flip", 1.0)]), &input).unwrap();
    assert!((said(&out, "Notch 1 is off by") - (s.length - 12.0)).abs() < 1e-3, "{:?}", out.says);
}

#[test]
fn the_same_number_of_notches_lands_evenly_on_both_sides() {
    let g = group();
    let k = g.kind("notches").unwrap();
    for way in ways() {
        let out = g.work(k, &set(k, &[("count", 3.0), ("match", 1.0)]), &sides([way, ways()[0]])).unwrap();
        for (change, piece) in out.changes.iter().zip([front(), back()]) {
            assert_eq!(change.notches.len(), 3);
            let step = length(&piece, SIDE) / 4.0;
            let s = seams(&piece.outline)[SIDE];
            let t = if change.piece == 0 { way.0 } else { kurbo::Affine::IDENTITY };
            for (i, n) in change.notches.iter().enumerate() {
                assert!(n.distance(t * place_on(&piece.outline, &s, step * (i + 1) as f64)) < 1e-3);
            }
        }
    }
}

#[test]
fn a_seam_is_notched_every_so_many_cm_or_in_equal_parts() {
    let g = group();
    let k = g.kind("spaced").unwrap();
    let input = input(&[front()], vec![vec![click(0, &front(), SIDE, 0.1, ways()[0])]]);
    let long = length(&front(), SIDE);
    let out = g.work(k, &Values::default(), &input).unwrap();
    assert_eq!(out.changes[0].notches.len(), (long / 10.0).floor() as usize);
    assert!((said(&out, "Left over at the end") - long % 10.0).abs() < 1e-3);
    let out = g.work(k, &set(k, &[("by", 1.0), ("parts", 5.0)]), &input).unwrap();
    assert_eq!(out.changes[0].notches.len(), 4);
    assert!(said(&out, "Left over at the end") - long / 5.0 < 1e-3);
}

/// A waist with a dart: clicking one part of it takes the whole seam, without the legs.
#[test]
fn a_waist_with_a_dart_is_one_seam() {
    let at = |x, y| Node::corner((x, y));
    let outline =
        Line { nodes: vec![at(0.0, 0.0), at(8.0, 0.0), at(10.0, 10.0), at(12.0, 0.0), at(22.0, 0.0), at(22.0, 40.0), at(0.0, 40.0)], closed: true };
    let skirt = Piece { outline, inner: vec![] };
    let g = group();
    let k = g.kind("round").unwrap();
    let t = Taken { piece: 0, seam: seam_at(&skirt.outline, Point::new(4.0, 0.0)), at: Point::new(1.0, 0.0), line: None };
    let out = g.work(k, &Values::default(), &input(&[skirt], vec![vec![t]])).unwrap();
    assert!((said(&out, "All seams clicked") - 18.0).abs() < 1e-3, "{:?}", out.says);
    assert!((said(&out, "Twice that, for the whole garment") - 36.0).abs() < 1e-3);
}

#[test]
fn neck_and_armhole_add_up_all_round() {
    let g = group();
    let k = g.kind("round").unwrap();
    for way in ways() {
        let taken = vec![vec![click(0, &front(), NECK, 0.2, way), click(1, &back(), NECK, 0.2, way)]];
        let out = g.work(k, &set(k, &[("target", 30.0)]), &input(&[laid(&front(), way), laid(&back(), way)], taken)).unwrap();
        let half = length(&front(), NECK) + length(&back(), NECK);
        assert!((said(&out, "All seams clicked") - half).abs() < 1e-3);
        assert!((said(&out, "Longer than it should be by") - (2.0 * half - 30.0)).abs() < 1e-3);
    }
    // Two seams of one piece run on from each other.
    let taken = vec![
        vec![click(0, &front(), ARMHOLE, 0.5, ways()[0])],
        vec![click(0, &front(), SIDE, 0.5, ways()[0]), click(0, &front(), ARMHOLE, 0.5, ways()[0])],
    ];
    let k = g.kind("seams").unwrap();
    let out = g.work(k, &Values::default(), &input(&[front()], taken)).unwrap();
    assert!((said(&out, "Length of the second side") - length(&front(), SIDE) - length(&front(), ARMHOLE)).abs() < 1e-3);
}

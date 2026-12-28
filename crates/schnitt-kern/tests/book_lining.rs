//! Lining, interfacing and facings in their common shape, on invented pieces.

#![allow(clippy::unwrap_used, clippy::panic)]

use kurbo::Point;
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/variants.rs"]
mod variants;
use bodies::{ARMHOLE, CENTRE, HEM, NECK, SHOULDER, SIDE, back, front};
use variants::*;

fn group() -> &'static Group {
    Group::of("lining").unwrap()
}

fn seam_length(p: &Piece, seam: usize) -> f64 {
    seams(&p.outline)[seam].length
}

fn sound(o: &Outcome) {
    for line in o.parts.iter().map(|p| &p.outline).chain(o.changes.iter().filter_map(|c| c.outline.as_ref())) {
        assert!(line.closed && !crosses_itself(line), "{line:?}");
    }
}

/// A straight skirt piece, its centre on the left: waist, side, hem, centre.
fn skirt() -> Piece {
    let at = |x, y| Node::corner((x, y));
    Piece { outline: Line { nodes: vec![at(0.0, 0.0), at(24.0, 0.0), at(26.0, 60.0), at(0.0, 60.0)], closed: true }, inner: vec![] }
}

fn work(kind: &str, values: &[(&str, f64)], pieces: &[(Piece, Way)], asks: &[&[(usize, usize, f64)]]) -> Outcome {
    let taken = asks.iter().map(|a| a.iter().map(|(p, s, t)| click(*p, &pieces[*p].0, *s, *t, pieces[*p].1)).collect()).collect();
    let laid: Vec<Piece> = pieces.iter().map(|(p, w)| laid(p, *w)).collect();
    let g = group();
    let k = g.kind(kind).unwrap();
    let out = g.work(k, &set(k, values), &input(&laid, taken)).unwrap_or_else(|e| panic!("{kind}: {e}"));
    sound(&out);
    out
}

#[test]
fn a_lining_is_shorter_at_the_hem_and_wider_at_the_pleat() {
    for way in ways() {
        let out = work("lining", &[], &[(front(), way)], &[&[(0, NECK, 0.5)], &[(0, CENTRE, 0.5)], &[(0, HEM, 0.5)], &[]]);
        let lining = &out.parts[0].outline;
        // The hem moved up by 2 and the centre out by 2.
        assert!((said(&out, "Hem of the lining") - said(&out, "Hem of the piece") - 2.0).abs() < 0.3, "{:?}", out.says);
        assert!((said(&out, "Centre of the piece") - said(&out, "Centre of the lining") - 2.0).abs() < 1e-3);
        assert!(area(lining) > area(&front().outline) && out.parts[0].from.is_some());
    }
}

#[test]
fn a_lining_leaves_out_what_the_facing_covers() {
    for way in ways() {
        let none = work("lining", &[], &[(front(), way)], &[&[(0, NECK, 0.5)], &[], &[], &[]]);
        assert!((area(&none.parts[0].outline) - area(&front().outline)).abs() < 1e-3);
        let out = work("lining", &[], &[(front(), way)], &[&[(0, NECK, 0.5)], &[], &[], &[(0, NECK, 0.5), (0, CENTRE, 0.5)]]);
        let facing = work("facing", &[], &[(front(), way)], &[&[(0, NECK, 0.5), (0, CENTRE, 0.5)], &[]]);
        let together = area(&out.parts[0].outline) + area(&facing.parts[0].outline);
        assert!((together - area(&front().outline)).abs() < 1e-2, "{together}");
    }
}

#[test]
fn a_lining_with_pleat_hem_and_neck_facing_at_once() {
    for way in ways() {
        let asks: [&[(usize, usize, f64)]; 4] = [&[(0, NECK, 0.5)], &[(0, CENTRE, 0.5)], &[(0, HEM, 0.5)], &[(0, NECK, 0.5)]];
        let out = work("lining", &[], &[(back(), way)], &asks);
        let all = work("lining", &[], &[(back(), way)], &[asks[0], asks[1], asks[2], &[]]);
        assert!(out.parts[0].fold && area(&out.parts[0].outline) < area(&all.parts[0].outline) - 30.0);
    }
}

#[test]
fn a_skirt_lining_rises_at_the_centre_back_only() {
    for way in ways() {
        let out = work("skirt", &[], &[(skirt(), way)], &[&[(0, 2, 0.5)], &[(0, 3, 0.5)]]);
        // 2 shorter at the hem, 1 higher at the waist.
        assert!((said(&out, "Centre back of the lining") - (60.0 - 2.0 + 1.0)).abs() < 1e-2, "{:?}", out.says);
        assert_eq!(out.parts[0].notches.len(), 1);
        let front = work("skirt", &[], &[(skirt(), way)], &[&[(0, 2, 0.5)], &[]]);
        assert!(area(&front.parts[0].outline) < area(&skirt().outline));
        assert!(area(&out.parts[0].outline) > area(&front.parts[0].outline));
    }
}

#[test]
fn several_linings_keep_front_and_back_sides_equal() {
    for way in ways() {
        let pieces = [(front(), way), (back(), way)];
        let out = work("linings", &[], &pieces, &[&[(0, NECK, 0.5), (1, NECK, 0.5)], &[(0, HEM, 0.5), (1, HEM, 0.5)], &[(1, CENTRE, 0.5)]]);
        assert_eq!(out.parts.len(), 2);
        let side = |i: usize| {
            let line = &out.parts[i].outline;
            let p = way.0 * Point::new(22.4, 31.0);
            seams(line)[seam_at(line, p)].length
        };
        assert!((side(0) - side(1)).abs() < 0.05 && side(0) < seam_length(&front(), SIDE), "{} {}", side(0), side(1));
    }
}

#[test]
fn interfacing_is_the_piece_made_smaller_but_not_at_the_fold() {
    for way in ways() {
        let out = work("interfacing", &[("inset", 1.0)], &[(front(), way)], &[&[(0, NECK, 0.5)], &[(0, CENTRE, 0.5)]]);
        assert!(area(&out.parts[0].outline) < area(&front().outline));
        assert!(length(&out.parts[0].outline) < length(&front().outline));
        assert!(out.parts[0].fold);
        let strip = work("strip", &[], &[(front(), way)], &[&[(0, HEM, 0.5)]]);
        assert!((said(&strip, "The same seams on the strip") - seam_length(&front(), HEM)).abs() < 1e-3);
        let less = work("strip", &[("inset", 0.3)], &[(front(), way)], &[&[(0, HEM, 0.5)]]);
        assert!(area(&less.parts[0].outline) < area(&strip.parts[0].outline));
    }
}

#[test]
fn a_facing_has_the_length_of_its_seams() {
    for way in ways() {
        for seams_clicked in [&[NECK][..], &[NECK, CENTRE], &[CENTRE, NECK, SHOULDER]] {
            let ask: Vec<_> = seams_clicked.iter().map(|s| (0, *s, 0.5)).collect();
            let out = work("facing", &[], &[(front(), way)], &[&ask, &[]]);
            let long: f64 = seams_clicked.iter().map(|s| seam_length(&front(), *s)).sum();
            assert!((said(&out, "The same seams on the facing") - long).abs() < 1e-3, "{:?}", out.says);
            assert!(area(&out.parts[0].outline) < area(&front().outline));
        }
        let folded = work("facing", &[], &[(back(), way)], &[&[(0, NECK, 0.5)], &[(0, CENTRE, 0.5)]]);
        assert!(folded.parts[0].fold);
    }
}

#[test]
fn an_all_in_one_facing_keeps_neck_shoulder_and_armhole() {
    for way in ways() {
        let out = work("allInOne", &[], &[(front(), way)], &[&[(0, NECK, 0.5)], &[(0, ARMHOLE, 0.5)]]);
        let long: f64 = [NECK, SHOULDER, ARMHOLE].iter().map(|s| seam_length(&front(), *s)).sum();
        assert!((said(&out, "The same seams on the facing") - long).abs() < 1e-3, "{:?}", out.says);
    }
}

#[test]
fn a_neck_facing_over_the_shoulder_is_as_long_as_both_necks() {
    for a in ways() {
        for b in ways() {
            let out = work("shoulder", &[], &[(front(), a), (back(), b)], &[&[(0, NECK, 0.5)], &[(1, NECK, 0.5)]]);
            let long = seam_length(&front(), NECK) + seam_length(&back(), NECK);
            assert!((said(&out, "Neck edge of the facing") - long).abs() < 0.05, "{:?}", out.says);
            assert!(out.parts.len() == 1 && out.parts[0].fold);
        }
    }
}

#[test]
fn a_turn_up_mirrors_the_side_so_that_it_fits_folded() {
    for way in ways() {
        let out = work("hem", &[], &[(skirt(), way)], &[&[(0, 2, 0.5)]]);
        let new = out.changes[0].outline.as_ref().unwrap();
        // The side leans out to the hem, so it leans in again below it.
        let strip = work("hem", &[("how", 1.0)], &[(skirt(), way)], &[&[(0, 2, 0.5)]]);
        assert!((area(new) - area(&skirt().outline) - area(&strip.parts[0].outline)).abs() < 1e-2);
        assert!((said(&out, "Hem of the piece") - 26.0).abs() < 1e-9);
        assert!(said(&out, "Lower edge of the turn-up") < 26.0);
        assert_eq!(out.changes[0].segments.len(), new.nodes.len());
    }
}

#[test]
fn a_bias_strip_is_as_long_as_the_edges_and_the_join() {
    let out = work("bias", &[], &[(front(), ways()[0])], &[&[(0, NECK, 0.5), (0, ARMHOLE, 0.5)]]);
    let long = seam_length(&front(), NECK) + seam_length(&front(), ARMHOLE);
    assert!((said(&out, "Cut the strip this long") - long - 4.0).abs() < 1e-3);
    assert!((area(&out.parts[0].outline) - (long + 4.0) * 4.0).abs() < 1e-2);
}

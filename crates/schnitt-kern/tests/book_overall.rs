//! Overalls, outdoor trousers and outdoor jackets, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
#[path = "book_overall/pieces.rs"]
mod pieces;
#[path = "book/show.rs"]
mod show;
use bodies::{back_trousers, front_trousers};
use pieces::*;

fn cases() -> Vec<Case> {
    let [f, b] = legs();
    let front = overall_front();
    let back = overall_back();
    let deep = after(&case("vFront", &[], &[&front], &[&[NECK]]));
    let both: &[&[Click]] = &[&INNER[..1], &INNER[1..]];
    vec![
        case("zipOff", &[], &[&f, &b], both),
        case("zipOff", &[("flap", 1.0), ("bowed", 0.0)], &[&f, &b], both),
        case("openTurnUp", &[], &[&f, &b], both),
        case("openTurnUp", &[("keepLong", 1.0), ("legHem", 44.0)], &[&f, &b], both),
        case("bentKnee", &[], &[&f, &b], both),
        case("bentKnee", &[("kneeForm", 1.0)], &[&f, &b], both),
        case("tabCuff", &[], &[&f, &b], both),
        case("tabCuff", &[("shorter", 0.0), ("studs", 2.0)], &[&f, &b], both),
        case("vFront", &[], &[&front], &[&[NECK]]),
        case("vFront", &[("sideLow", -6.0), ("strapFrom", 3.0)], &[&front], &[&[NECK]]),
        case("sidePanel", &[], &[&front, &back], &[&SIDES[..1], &SIDES[1..]]),
        case("sidePanel", &[], &[&deep], &[&[(0, (23.0, 60.0))]]),
    ]
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
}

/// What must hold of any result.
fn sound(name: &str, o: &Outcome, input: &Input) {
    assert!(!o.changes.is_empty() || !o.parts.is_empty(), "{name}");
    for l in outlines(o) {
        assert!(l.closed && !crosses_itself(l) && area(l) > 1.0, "{name}: {}", area(l));
        assert!(seams(l).iter().all(|s| s.length > 0.02), "{name}: {:?}", seams(l));
    }
    for c in &o.changes {
        let Some(l) = &c.outline else { continue };
        let old = &input.pieces[c.piece].piece;
        assert_eq!(c.segments.len(), l.segments(), "{name}");
        assert!(c.segments.iter().flatten().all(|s| *s < old.outline.segments()), "{name}");
        assert!(c.inner.iter().flatten().all(|i| i.from < old.inner.len()), "{name}");
        assert!(c.notches.iter().all(|n| l.nearest(*n).unwrap().distance < 0.02), "{name}");
    }
    for p in &o.parts {
        if let Some((piece, from)) = &p.from {
            assert_eq!(from.len(), p.outline.segments(), "{name} {}", p.name);
            assert!(from.iter().flatten().all(|s| *s < input.pieces[*piece].piece.outline.segments()), "{name} {}", p.name);
        }
        let (at, way) = p.grain.unwrap();
        assert!(at.is_finite() && way.hypot() > 0.1 && p.count > 0, "{name} {}", p.name);
        for n in &p.notches {
            assert!(p.outline.nearest(*n).unwrap().distance < 0.02, "{name} {}: {n:?}", p.name);
        }
    }
    assert!(o.says.iter().all(|s| s.value.is_finite()), "{name} {:?}", o.says);
}

/// The areas, how long everything drawn is, and what is told.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

/// Every case, however its pieces lie: the same comes out, whole and without crossing itself.
#[test]
fn every_case_comes_out_the_same_whichever_way_the_pieces_lie() {
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    let mut bad = vec![];
    for c in cases() {
        let nr = count.entry(c.kind).or_default();
        *nr += 1;
        let name = format!("{}{nr}", c.kind);
        let first = match tried(&c, ways()[0]) {
            Ok(o) => o,
            Err(e) => {
                bad.push(format!("{name}: {e}"));
                continue;
            }
        };
        show::show(&name, &input(&c, ways()[0]), &first);
        sound(&name, &first, &input(&c, ways()[0]));
        for way in ways().into_iter().skip(1) {
            let o = tried(&c, way).unwrap_or_else(|e| panic!("{name} {way:?}: {e}"));
            sound(&name, &o, &input(&c, way));
            for (a, b) in measures(&first).into_iter().zip(measures(&o)) {
                assert!((a - b).abs() < 0.02, "{name} {way:?}: {a} {b}\n{:?}\n{:?}", first.says, o.says);
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The smallest and the largest value of every field gives a sound piece or a sentence.
#[test]
fn the_ends_of_every_value_give_a_piece_or_a_sentence() {
    for c in cases() {
        let k = kind(c.kind).1;
        for f in &k.fields {
            let ends = match f.entry {
                Entry::Number { least, most, .. } => vec![least, most],
                Entry::Tick(_) => vec![0.0, 1.0],
                Entry::Choice(all) => (0..all.len()).map(|i| i as f64).collect(),
            };
            for v in ends {
                let mut c = c.clone();
                c.set.retain(|(key, _)| *key != f.key);
                c.set.push((f.key, v));
                match tried(&c, ways()[0]) {
                    Ok(o) => sound(&format!("{} {:?}", c.kind, c.set), &o, &input(&c, ways()[0])),
                    Err(e) => assert!(!e.is_empty()),
                }
            }
        }
    }
}

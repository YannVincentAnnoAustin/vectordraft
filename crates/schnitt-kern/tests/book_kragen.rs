//! Collars and hoods of the books that are more than a neck's length and a few heights. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams, segment_length};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bent.rs"]
mod bent;
#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/show.rs"]
mod show;
#[allow(dead_code)]
#[path = "book/variants.rs"]
mod variants;
use bodies::{NECK, back, front};
use variants::{Way, click, laid, said, set, ways};

/// The front and the back of a jacket.
fn jacket() -> [Piece; 2] {
    [front(), back()].map(|mut p| {
        p.outline.nodes.iter_mut().filter(|n| n.p.y > 42.0).for_each(|n| *n = Node::corner((n.p.x, n.p.y + 26.0)));
        p
    })
}

type Set = &'static [(&'static str, f64)];

fn cases() -> Vec<(&'static str, Set)> {
    vec![
        ("slipOn", &[]),
        ("slipOn", &[("facing", 1.0), ("upper", 0.0), ("round", 1.0)]),
        ("spade", &[]),
        ("spade", &[("facing", 0.0), ("begin", 38.0)]),
        ("wideShawl", &[]),
        ("standOnFront", &[]),
        ("standOnFront", &[("style", 1.0)]),
        ("standOnFront", &[("style", 2.0)]),
        ("standOnFront", &[("lowerFront", 9.0), ("overlap", 0.0), ("rise", 0.0)]),
        ("hoodDart", &[]),
        ("hoodDart", &[("fit", 1.0)]),
        ("hoodDart", &[("fit", 1.0), ("overlap", 4.0)]),
        ("hoodDart", &[("fit", 2.0), ("casing", 3.0)]),
        ("hoodDart", &[("fit", 2.0), ("overlap", 3.0), ("casing", 3.0), ("lined", 1.0), ("detach", 1.0)]),
        ("hoodDart", &[("lined", 1.0), ("detach", 1.0), ("over", 0.0)]),
        ("hoodSide", &[]),
        ("hoodSide", &[("fold", 0.0), ("shift", 0.0)]),
        ("flounceCollar", &[]),
        ("flounceCollar", &[("last", 0.0), ("fall", 6.0)]),
        ("yokeCollar", &[]),
        ("yokeCollar", &[("facing", 0.0), ("rise", 0.0), ("begin", 35.0)]),
        ("shortStand", &[]),
        ("shortStand", &[("form", 1.0)]),
        ("shortStand", &[("form", 1.0), ("upper", 0.0), ("open", 0.0), ("begins", 0.0)]),
        ("tongueStand", &[]),
        ("tongueStand", &[("other", 0.0), ("point", 0.0)]),
        ("shirtStand", &[("form", 1.0)]),
        ("shirtStand", &[("form", 2.0)]),
        ("shirtStand", &[("form", 3.0)]),
        ("shirtStand", &[("form", 4.0)]),
        ("shirtStand", &[("form", 5.0)]),
        ("shirtStand", &[("form", 6.0)]),
        ("shirtStand", &[("form", 7.0)]),
        ("shirtStand", &[("form", 8.0)]),
        ("shirtStand", &[("form", 9.0)]),
        ("standStraight", &[("form", 1.0), ("tunnel", 2.0), ("zip", 10.0)]),
        ("standStraight", &[("form", 2.0)]),
        ("cutOnFront", &[("behind", 1.0)]),
        ("cutOnFront", &[("behind", 1.0), ("height", 2.5), ("backOpen", 0.5), ("facing", 0.0)]),
        ("shawl", &[("under", 1.0)]),
        ("shawl", &[("second", 1.0), ("begin", 26.0), ("down", 10.0), ("width", 4.0), ("secondWidth", 4.0)]),
        ("shawl", &[("under", 1.0), ("second", 1.0), ("begin", 26.0), ("overlap", 6.0)]),
        ("splitStand", &[]),
        ("splitStand", &[("open", 1.2)]),
        ("splitStand", &[("end", 1.0)]),
        ("foldedPoints", &[]),
        ("doubleCollar", &[]),
        ("doubleCollar", &[("upper", 0.0), ("overlap", 0.0), ("wider", 1.0)]),
        ("plastron", &[]),
        ("plastron", &[("band", 0.0), ("long", 10.0)]),
        ("wideShawl", &[("facing", 0.0), ("under", 9.0), ("begin", 40.0)]),
    ]
}

fn group() -> &'static Group {
    Group::of("collar").unwrap()
}

/// Half a collar as it is finished, with its centre back at the right.
fn half_collar() -> Piece {
    let c = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| Node::new(Point::from(p), Point::from(a), Point::from(b));
    let nodes = vec![
        c((30.0, 14.0), (30.0, 14.0), (23.0, 14.0)),
        c((11.0, 20.5), (16.0, 19.0), (11.0, 20.5)),
        Node::corner((3.0, 9.5)),
        c((30.0, 5.0), (20.0, 5.0), (30.0, 5.0)),
    ];
    Piece { outline: Line { nodes, closed: true }, inner: vec![] }
}

/// The pieces and clicks a function wants.
fn clicked(key: &str, way: Way) -> Input {
    match key {
        "splitStand" => variants::input(&[laid(&half_collar(), way)], [0, 3].map(|s| vec![click(0, &half_collar(), s, 0.5, way)]).to_vec()),
        "foldedPoints" => {
            let mut taken = click(0, &half_collar(), 2, 0.5, way);
            taken.at = way.0 * Point::new(3.0, 9.5);
            variants::input(&[laid(&half_collar(), way)], vec![vec![taken]])
        }
        _ => {
            let pieces = jacket();
            let laid = [0, 1].map(|i| laid(&pieces[i], way));
            variants::input(&laid, [0, 1].map(|i| vec![click(i, &pieces[i], NECK, 0.5, way)]).to_vec())
        }
    }
}

fn made(key: &str, values: &[(&str, f64)], way: Way) -> (Input, Result<Outcome, String>) {
    let k = group().kind(key).unwrap();
    let input = clicked(key, way);
    let made = group().work(k, &set(k, values), &input);
    (input, made)
}

/// The same, and drawn to look at.
fn work(key: &str, values: &[(&str, f64)], way: Way) -> Result<Outcome, String> {
    let (input, made) = made(key, values, way);
    if let Some(made) = made.as_ref().ok().filter(|_| way.0 == Affine::IDENTITY && !way.1) {
        let name: String = values.iter().map(|(k, v)| format!("-{k}{v}")).collect();
        show::show(&format!("{key}{name}"), &input, made);
    }
    made
}

fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

/// Everything comes out whole, and the same however the pieces lie.
#[test]
fn the_same_comes_out_whole_in_all_ways() {
    let only = std::env::var("ONLY").ok();
    let mut bad = vec![];
    for (key, values) in cases().into_iter().filter(|(k, _)| only.as_deref().is_none_or(|o| o == *k)) {
        let mut first: Option<Vec<f64>> = None;
        for (i, way) in ways().into_iter().enumerate() {
            let made = match work(key, values, way) {
                Ok(made) => made,
                Err(e) => {
                    bad.push(format!("{key} {values:?} {i}: {e}"));
                    continue;
                }
            };
            assert!(!made.parts.is_empty() || !made.changes.is_empty(), "{key}");
            for l in made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline)) {
                assert!(l.closed && !crosses_itself(l), "{key} {values:?} {i}");
            }
            for c in made.changes.iter().filter(|c| c.outline.is_some()) {
                assert_eq!(c.outline.as_ref().unwrap().segments(), c.segments.len(), "{key}");
            }
            for p in &made.parts {
                assert!(p.from.as_ref().is_none_or(|(_, s)| s.len() == p.outline.segments()), "{key} {}", p.name);
                assert!(p.notches.iter().all(|n| p.outline.nearest(*n).unwrap().distance < 1e-3), "{key} {values:?} {}: {:?}", p.name, p.notches);
            }
            let all = measures(&made);
            let first = first.get_or_insert_with(|| all.clone());
            assert_eq!(first.len(), all.len(), "{key} {i}");
            for (a, b) in first.iter().zip(&all) {
                assert!((a - b).abs() < 1e-3, "{key} {values:?} {i}: {first:?} {all:?}");
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Lengths told that have to be the same.
const EQUAL: &[(&str, &str)] = &[
    ("Collar seam", "Neck that takes the collar, front and back"),
    ("Collar seam with overlap", "Neck with overlap"),
    ("Collar's seam to the stand", "Upper edge of the stand"),
    ("Neck seam", "Neck seam of stand and collar together"),
    ("Hood's neck seam without the dart", "Both necks"),
    ("Side seam, front", "Side seam, back"),
    ("Neck of the front with overlap", "Collar at the front neck"),
    ("Shoulder of the collar, front", "Shoulder of the collar, back"),
    ("Standing collar's seam behind", "Half the neck, back"),
    ("Under collar's neck seam", "Neck that takes the collar, front and back"),
];

#[test]
fn seams_that_meet_are_equally_long() {
    let way = ways()[0];
    let mut met = std::collections::BTreeSet::new();
    for (key, values) in cases() {
        let made = work(key, values, way).unwrap();
        let get = |label: &str| made.says.iter().find(|s| s.label == label).map(|s| s.value);
        // A stand split off with a stretched seam is meant to differ.
        let stretched = key == "splitStand" && values.contains(&("end", 1.0));
        for (a, b) in EQUAL.iter().filter(|(a, _)| !(stretched && *a == "Collar's seam to the stand")) {
            if let (Some(x), Some(y)) = (get(a), get(b)) {
                assert!((x - y).abs() < 1e-3, "{key} {values:?}: {a} {x}, {b} {y}");
                met.insert(*a);
            }
        }
    }
    assert_eq!(met.len(), EQUAL.len(), "{met:?}");
}

/// Is a seam of it this long?
fn has_seam(p: &Part, cm: f64) -> bool {
    seams(&p.outline).iter().any(|s| (s.length - cm).abs() < 2e-3)
}

fn named<'a>(made: &'a Outcome, name: &str) -> &'a Part {
    made.parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// What is told is measured on the pieces themselves here.
#[test]
fn the_pieces_themselves_have_these_seams() {
    let way = ways()[0];
    let get = |key: &str, values: Set| work(key, values, way).unwrap();
    let sides = get("hoodSide", &[]);
    for name in ["Kapuze vorne", "Kapuze hinten"] {
        assert!(has_seam(named(&sides, name), said(&sides, "Side seam, front")), "{name}");
    }
    let strip = get("hoodDart", &[("fit", 2.0)]);
    let seam = said(&strip, "Side's seam to the strip");
    assert!(has_seam(named(&strip, "Kapuze Seite"), seam) || has_seam(named(&strip, "Kapuze Mittelstreifen"), seam));
    let plastron = get("plastron", &[]);
    assert!(has_seam(named(&plastron, "Kragen"), 14.0) && has_seam(named(&plastron, "Kragen"), said(&plastron, "Upper edge of the stand")));
    let yoke = get("yokeCollar", &[]);
    assert!(has_seam(named(&yoke, "Stehkragen hinten"), said(&yoke, "Half the neck, back")));
    let flounce = get("flounceCollar", &[]);
    assert!(has_seam(named(&flounce, "Kragen rechts"), said(&flounce, "Flounce's edge along the front edge")));
    assert!(has_seam(named(&flounce, "Kragen links"), said(&flounce, "Neck of the front with overlap")));
}

/// The extra cloth at the points folds back onto the collar.
#[test]
fn folded_points_lie_inside_when_folded() {
    let made = work("foldedPoints", &[], ways()[0]).unwrap();
    let old = half_collar().outline;
    let new = made.changes[0].outline.clone().unwrap();
    let folds: Vec<(Point, Point)> =
        made.changes[0].lines.iter().filter(|l| l.look == Look::Fold).map(|l| (l.line.nodes[0].p, l.line.nodes[1].p)).collect();
    assert_eq!(folds.len(), 2);
    let added: Vec<Point> =
        new.nodes.iter().map(|n| n.p).filter(|p| old.to_path().winding(*p) == 0 && old.nearest(*p).unwrap().distance > 1.0).collect();
    assert_eq!(added.len(), 2);
    for p in added {
        assert!(folds.iter().any(|(a, b)| old.to_path().winding(Affine::reflect(*a, *b - *a) * p) != 0));
    }
}

/// A hood that comes off is longer at the neck than the garment, and only the strip and the side share the zip.
#[test]
fn a_hood_that_comes_off_is_longer_at_the_neck() {
    let of = |values: Set| work("hoodDart", values, ways()[0]).unwrap();
    let (fixed, loose) = (of(&[("fit", 2.0)]), of(&[("fit", 2.0), ("detach", 1.0), ("over", 1.5)]));
    let neck = |o: &Outcome| said(o, "Hood's neck seam without the dart");
    assert!((neck(&loose) - neck(&fixed) - 1.5).abs() < 1e-3);
    let zip = named(&loose, "Kapuze Seite").lines.iter().filter(|l| l.name == "Reißverschluss");
    let long: f64 = zip.map(|l| schnitt_kern::measure::length(&l.line)).sum();
    assert!((long + 4.5 - 10.0).abs() < 1e-3, "{long}");
}

/// Every new kind is tried, and the first shape of an old one leaves it as it was.
#[test]
fn every_kind_is_tried() {
    let new = [
        "slipOn",
        "spade",
        "wideShawl",
        "standOnFront",
        "splitStand",
        "hoodDart",
        "hoodSide",
        "plastron",
        "flounceCollar",
        "yokeCollar",
        "shortStand",
        "doubleCollar",
        "tongueStand",
        "foldedPoints",
    ];
    for key in new {
        assert!(cases().iter().any(|(k, v)| *k == key && v.is_empty()), "{key}");
    }
}

/// With a measure as small or as large as can be it comes out whole, or says why not.
#[test]
fn extreme_measures_never_make_nonsense() {
    let way = ways()[0];
    let (mut fine, mut refused) = (0, 0);
    let mut kinds: Vec<(&str, Set)> = cases();
    kinds.dedup_by_key(|(k, _)| *k);
    for (key, values) in kinds {
        let k = group().kind(key).unwrap();
        for f in &k.fields {
            let all = match f.entry {
                Entry::Number { least, most, start, .. } => vec![least, most, 0.5 * (least + start), 0.5 * (most + start)],
                _ => vec![0.0, 1.0],
            };
            for v in all {
                let mut set = values.to_vec();
                set.retain(|(k, _)| *k != f.key);
                set.push((f.key, v));
                let (_, Ok(made)) = made(key, &set, way) else {
                    refused += 1;
                    continue;
                };
                fine += 1;
                for l in made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline)) {
                    assert!(l.closed && !crosses_itself(l) && area(l).is_finite(), "{key} {} {v}", f.key);
                    assert!((0..l.segments()).all(|i| segment_length(l, i).is_finite()), "{key} {} {v}", f.key);
                    let b = l.to_path().bounding_box();
                    assert!(b.width() < 200.0 && b.height() < 200.0, "{key} {} {v}: {b:?}", f.key);
                }
            }
        }
    }
    assert!(fine > 2 * refused, "{fine} {refused}");
}

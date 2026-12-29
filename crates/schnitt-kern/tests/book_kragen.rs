//! Collars and hoods of the books that are more than a neck's length and a few heights. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams, segment_length};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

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

fn work(key: &str, values: &[(&str, f64)], way: Way) -> Result<Outcome, String> {
    let k = group().kind(key).unwrap();
    let input = clicked(key, way);
    let made = group().work(k, &set(k, values), &input);
    if let Ok(made) = &made {
        let way = ways().iter().position(|w| w.0 == way.0 && w.1 == way.1).unwrap();
        if way == 0 {
            let name: String = values.iter().map(|(k, v)| format!("-{k}{v}")).collect();
            show::show(&format!("{key}{name}"), &input, made);
        }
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

//! Caps, hems and the fitting of finished sleeves, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Piece};

mod laid;
#[path = "book_kugel/pieces.rs"]
mod pieces;
#[path = "book/show.rs"]
mod show;
use pieces::*;

fn cases() -> Vec<Case> {
    let (whole, darted, short) = (whole(), darted(), short());
    let [upper, under] = two();
    let [front, back] = [body(0), body(1)];
    let (cap, hem) = (on_cap(), on_hem());
    let holes = [on_hole(0), on_hole(1)];
    // The cap of the upper sleeve is its highest seam, and so is the curve of the under sleeve.
    let high = |p: Point| -p.y;
    let (cap2, curve2) = (seam_at(&upper, high), seam_at(&under, high));
    let hem2 = seam_at(&upper, |p| p.y);
    let [jacket, panel] = panelled();
    let (hole, side) = (Point::new(18.0, 10.0), Point::new(45.0, 21.0));
    vec![
        case("capEase", &[], &[&whole, &front, &back], &[&[(0, cap)], &[], &[(1, holes[0])], &[(2, holes[1])]]),
        case("capEase", &[], &[&darted], &[&[(0, cap)]]),
        case("capEase", &[("shorter", 1.5)], &[&upper, &under], &[&[(0, cap2)], &[(1, curve2)]]),
        case("capEase", &[("cap", 1.0)], &[&upper, &under], &[&[(0, cap2)], &[(1, curve2)]]),
        case("capEase", &[("cap", 2.0)], &[&whole, &front, &back], &[&[(0, cap)], &[], &[(1, holes[0])], &[(2, holes[1])]]),
        case("longerCap", &[], &[&darted, &front, &back], &[&[(0, cap)], &[(1, holes[0])], &[(2, holes[1])]]),
        case("longerCap", &[("side", 1.0), ("longer", 2.0)], &[&upper], &[&[(0, cap2)]]),
        case("clubSleeve", &[("gather", 1.0), ("cap", 9.0), ("hem", 3.0)], &[&darted], &[&[(0, cap)]]),
        case("puffSleeve", &[("gather", 1.0), ("cap", 9.0), ("hem", 6.0), ("apart", 3.0)], &[&short], &[&[(0, seam_at(&short, high))]]),
        case("armhole", &[("hem", 1.0)], &[&front, &back, &whole], &[&[(0, holes[0])], &[(1, holes[1])], &[(2, cap)]]),
        case("elbowDart", &[("to", 1.0)], &[&darted], &[&[(0, cap)]]),
        case("elbowDart", &[("to", 2.0)], &[&darted], &[&[(0, cap)]]),
        case("upperSeam", &[("fit", 1.0), ("ahead", 1.5)], &[&darted, &front, &back], &[&[(0, cap)], &[(1, holes[0])], &[(2, holes[1])]]),
        case("evenSeams", &[], &[&whole], &[&[(0, cap)]]),
        case("deepenSide", &[], &[&jacket, &panel], &[&[(0, hole)], &[(1, side)]]),
        case("deepenSide", &[("slim", 0.5)], &[&jacket, &panel, &upper, &under], &[&[(0, hole)], &[(1, side)], &[(2, cap2)], &[(3, curve2)]]),
        case("coneFolds", &[], &[&short], &[&[(0, seam_at(&short, high))]]),
        case("coneFolds", &[("cone", 1.0)], &[&short], &[&[(0, seam_at(&short, high))]]),
        case("coneFolds", &[("cone", 1.0)], &[&darted], &[&[(0, cap)]]),
        case("vFolds", &[], &[&short], &[&[(0, seam_at(&short, high))]]),
        case("vFolds", &[], &[&whole], &[&[(0, cap)]]),
        case("boxCap", &[], &[&whole], &[&[(0, cap)]]),
        case("boxCap", &[], &[&upper], &[&[(0, cap2)]]),
        case("openShoulder", &[], &[&whole, &front, &back], &[&[(0, cap)], &[(1, holes[0])], &[(2, holes[1])]]),
        case("openShoulder", &[], &[&upper], &[&[(0, cap2)]]),
        case("shoulderTab", &[], &[&front, &back, &whole], &[&[(0, holes[0])], &[(1, holes[1])], &[(2, cap)]]),
        case("hemDarts", &[], &[&whole], &[&[(0, hem)]]),
        case("hemDarts", &[], &[&darted], &[&[(0, cap)]]),
        case("blouson", &[], &[&whole], &[&[(0, hem)]]),
        case("flaredCuff", &[], &[&whole], &[&[(0, hem)]]),
        case("flaredCuff", &[], &[&upper, &under], &[&[(0, hem2)], &[(1, curve2)]]),
        case("tieCuff", &[], &[&whole], &[&[(0, hem)]]),
        case("tieCuff", &[], &[], &[&[]]),
        case("tabOverCuff", &[], &[&whole], &[&[(0, hem)]]),
        case("tabOverCuff", &[("tabWide", 3.0)], &[&upper], &[&[(0, hem2)]]),
        case("pointedCuff", &[], &[&whole], &[&[(0, hem)]]),
        case("pressing", &[], &[&jacket], &[&[(0, Point::new(18.6, 34.0))], &[(0, Point::new(18.6, 46.0))]]),
        case("pressing", &[("iron", 1.0)], &[&jacket], &[&[(0, Point::new(20.0, 58.0))], &[(0, Point::new(18.4, 43.0))]]),
        case("hemToCuff", &[], &[&whole, &cuff(24.0)], &[&[(0, hem)], &[(1, Point::new(210.0, 80.0))]]),
        case("hemToCuff", &[("way", 1.0)], &[&darted], &[&[(0, cap)]]),
        case("hemToCuff", &[("way", 2.0)], &[&whole], &[&[(0, hem)]]),
        case("hemToCuff", &[("cuffEdge", 36.0)], &[&whole], &[&[(0, hem)]]),
    ]
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
}

fn sound(name: &str, o: &Outcome) {
    assert!(o.changes.iter().any(|c| c.outline.is_some() || !c.lines.is_empty()) || !o.parts.is_empty(), "{name}");
    for l in outlines(o) {
        assert!(l.closed && !crosses_itself(l) && area(l) > 5.0, "{name}: {}", area(l));
    }
    for c in &o.changes {
        if let Some(l) = &c.outline {
            assert_eq!(c.segments.len(), l.segments(), "{name}");
            assert!(c.notches.iter().all(|n| l.nearest(*n).unwrap().distance < 0.02), "{name}");
        }
    }
    for p in &o.parts {
        if let Some((_, from)) = &p.from {
            assert_eq!(from.len(), p.outline.segments(), "{name} {}", p.name);
        }
        let (at, way) = p.grain.unwrap();
        assert!(at.is_finite() && way.hypot() > 0.1, "{name} {}", p.name);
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
    for c in cases() {
        let nr = count.entry(c.kind).or_default();
        *nr += 1;
        let name = format!("{}{nr}", c.kind);
        let first = made(&c);
        show::show(&name, &input(&c, ways()[0]), &first);
        sound(&name, &first);
        for way in ways().into_iter().skip(1) {
            let o = tried(&c, way).unwrap_or_else(|e| panic!("{name} {way:?}: {e}"));
            sound(&name, &o);
            for (a, b) in measures(&first).into_iter().zip(measures(&o)) {
                assert!((a - b).abs() < 0.02, "{name} {way:?}: {a} {b}\n{:?}\n{:?}", first.says, o.says);
            }
        }
    }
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
                c.set.push((f.key, v));
                match tried(&c, ways()[4]) {
                    Ok(o) => sound(&format!("{} {}={v} {:?}", c.kind, f.key, c.set), &o),
                    Err(e) => assert!(e.len() > 10 && !e.contains('\n'), "{e}"),
                }
            }
        }
    }
}


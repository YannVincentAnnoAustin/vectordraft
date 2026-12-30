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
    let [blouse, behind] = cut_on();
    let (pocket, dart) = (with_pocket(), in_shoulder());
    let [rough, rough_under] = by_hand();
    let (rough_cap, rough_curve) = (Point::new(13.0, 5.0), Point::new(47.0, 23.0));
    let (hole, side) = (Point::new(18.0, 10.0), Point::new(45.0, 21.0));
    vec![
        case("capEase", &[], &[&whole, &front, &back], &[&[(0, cap)], &[], &[(1, holes[0])], &[(2, holes[1])]]),
        case("capEase", &[], &[&darted], &[&[(0, cap)]]),
        case("capEase", &[("shorter", 1.5)], &[&upper, &under], &[&[(0, cap2)], &[(1, curve2)]]),
        case("capEase", &[("cap", 1.0)], &[&upper, &under], &[&[(0, cap2)], &[(1, curve2)]]),
        case("capEase", &[("cap", 2.0)], &[&whole, &front, &back], &[&[(0, cap)], &[], &[(1, holes[0])], &[(2, holes[1])]]),
        case("easeNotches", &[], &[&front, &back, &whole], &[&[(0, holes[0])], &[(1, holes[1])], &[(2, cap)]]),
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
        case("strapPuff", &[], &[&whole, &front], &[&[(0, cap)], &[(1, on_shoulder())]]),
        case("strapPuff", &[], &[&darted], &[&[(0, cap)]]),
        case("hemDarts", &[], &[&whole], &[&[(0, hem)]]),
        case("hemDarts", &[], &[&darted], &[&[(0, cap)]]),
        case("blouson", &[], &[&whole], &[&[(0, hem)]]),
        case("flaredCuff", &[], &[&whole], &[&[(0, hem)]]),
        case("flaredCuff", &[], &[&upper, &under], &[&[(0, hem2)], &[(1, curve2)]]),
        case("turnedCuff", &[], &[&blouse, &behind], &[&[(0, Point::new(37.5, 9.0))], &[(1, Point::new(157.5, 9.0))]]),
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
        case("deepenSide", &[], &[&pocket, &panel, &rough, &rough_under], &[&[(0, hole)], &[(1, side)], &[(2, rough_cap)], &[(3, rough_curve)]]),
        case("capEase", &[], &[&rough, &rough_under], &[&[(0, rough_cap)], &[(1, rough_curve)]]),
        case("longerCap", &[], &[&rough], &[&[(0, rough_cap)]]),
        case("boxCap", &[], &[&rough], &[&[(0, rough_cap)]]),
        case("openShoulder", &[], &[&rough, &dart], &[&[(0, rough_cap)], &[(1, holes[0])]]),
        case("flaredCuff", &[], &[&rough, &rough_under], &[&[(0, Point::new(9.0, 65.0))], &[(1, rough_curve)]]),
        case("strapPuff", &[], &[&whole, &dart], &[&[(0, cap)], &[(1, Point::new(9.0, 0.7))]]),
    ]
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
}

fn sound(name: &str, o: &Outcome) {
    assert!(o.changes.iter().any(|c| c.outline.is_some() || !c.lines.is_empty() || !c.notches.is_empty()) || !o.parts.is_empty(), "{name}");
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

const SAME: f64 = 1e-3;

/// What the first case of this function that has these values makes.
fn of(kind: &str, set: &[(&'static str, f64)]) -> Outcome {
    made(&with(kind, set))
}

/// That case with these values in place of its own.
fn with(kind: &str, set: &[(&'static str, f64)]) -> Case {
    let mut c = cases().into_iter().find(|c| c.kind == kind).unwrap();
    c.set = set.to_vec();
    c
}

/// How long the seams of a piece are.
fn sides(l: &Line) -> Vec<f64> {
    seams(l).iter().map(|s| s.length).collect()
}

fn has(l: &Line, cm: f64) -> bool {
    sides(l).iter().any(|s| (s - cm).abs() < SAME)
}

fn changed(o: &Outcome, i: usize) -> &Line {
    o.changes[i].outline.as_ref().unwrap()
}

/// These two are sewn together.
fn sewn(o: &Outcome, a: &str, b: &str) {
    assert!((say(o, a) - say(o, b)).abs() < SAME, "{a} {b}: {:?}", o.says);
}

#[test]
fn the_cap_alone_changes_by_what_was_asked_for() {
    let old = whole().piece.outline;
    for (set, by) in [(&[("shorter", 1.5)][..], -1.5), (&[("cap", 1.0), ("longer", 2.0)][..], 2.0)] {
        let o = of("capEase", set);
        let new = changed(&o, 0);
        let cap = say(&o, "Cap of the sleeve");
        assert!((cap - say(&o, "Cap before") - by).abs() < SAME && has(new, cap), "{:?}", o.says);
        assert_eq!(sides(&old).iter().filter(|s| has(new, **s)).count(), sides(&old).len() - 1, "hem and seams stay");
    }
    let o = of("capEase", &[("cap", 2.0), ("share", 5.0)]);
    assert!((say(&o, "Ease, part of the armhole") - 5.0).abs() < 0.01);
    let mut alone = with("capEase", &[("cap", 2.0)]);
    alone.clicks[2].clear();
    assert!(tried(&alone, ways()[0]).unwrap_err().contains("armholes"));
    // About as much longer as the armholes got.
    let o = of("longerCap", &[]);
    let grown = say(&o, "Cap of the sleeve") - say(&o, "Cap before");
    assert!((3.0..5.0).contains(&grown), "{grown}");
}

#[test]
fn the_ease_is_shared_out_without_a_rest() {
    let o = of("easeNotches", &[]);
    let parts =
        ["Ease from the front notch to the shoulder", "Ease from the shoulder to the back notch", "Ease from the back notch to the side seam"];
    assert!((parts.iter().map(|p| say(&o, p)).sum::<f64>() - say(&o, "Ease of the cap")).abs() < SAME);
    assert!(o.changes.iter().all(|c| c.outline.is_none() && !c.notches.is_empty()));
}

#[test]
fn the_seams_of_a_finished_sleeve_fit_together() {
    let o = of("evenSeams", &[]);
    let (hem, all) = (say(&o, "Hem"), sides(changed(&o, 0)));
    assert!(all.iter().any(|s| (s - hem).abs() < SAME));
    sewn(&o, "Sleeve seam, front edge", "Sleeve seam, back edge");
    let o = of("deepenSide", &[]);
    sewn(&o, "Seam of the front to the side panel", "The same seam on the side panel");
    let o = made(&cases().into_iter().filter(|c| c.kind == "deepenSide").nth(1).unwrap());
    let grown = |a: &str, b: &str| say(&o, a) - say(&o, b);
    let hole = grown("Armhole, front and side panel", "Armhole, front and side panel, before");
    assert!(hole > 1.0 && grown("Cap of both sleeve parts", "Cap of both sleeve parts before") > 0.3 * hole, "{:?}", o.says);
    // However the width is taken out, the hem fits the cuff with what is left for the placket.
    let less = say(&of("hemToCuff", &[]), "Edge of the cuff") - say(&of("hemToCuff", &[]), "Hem when it is sewn");
    for way in [1.0, 2.0] {
        let o = of("hemToCuff", &[("way", way)]);
        assert!((say(&o, "Edge of the cuff") - say(&o, "Hem when it is sewn") - less).abs() < SAME, "{:?}", o.says);
    }
}

#[test]
fn a_folded_cap_is_as_long_as_it_was() {
    let old = |b: &Bit| sides(&b.piece.outline).into_iter().fold(0.0, f64::max);
    for cone in [0.0, 1.0] {
        let o = of("coneFolds", &[("cone", cone)]);
        assert!((say(&o, "Cap when the folds are laid") - old(&short())).abs() < 0.1, "{:?} {}", o.says, old(&short()));
        assert!(length(changed(&o, 0)) > length(&short().piece.outline) + 10.0, "the folds are in it");
    }
    let o = of("vFolds", &[]);
    assert!((say(&o, "Cap when the pleats are laid") - old(&short())).abs() < 0.1, "{:?}", o.says);
}

#[test]
fn shaped_caps_have_edges_that_fit() {
    let o = of("boxCap", &[]);
    let tabs = say(&o, "Inner edge of the front tab") + say(&o, "Inner edge of the back tab");
    assert!((tabs - say(&o, "Lower cap")).abs() < SAME, "{:?}", o.says);
    let o = of("shoulderTab", &[]);
    sewn(&o, "Shoulder seam of the tab, front", "Shoulder seam of the tab, back");
    let o = of("strapPuff", &[]);
    sewn(&o, "New seam, front part", "New seam, back part");
    let halves: f64 = say(&o, "Gather the front cap to") + say(&o, "Gather the back cap to");
    assert!((8.0..13.0).contains(&halves) && say(&o, "Hem of both halves") > say(&o, "Gather the hem to"), "{:?}", o.says);
    let strap = o.parts.iter().find(|p| p.name == "Riegel").unwrap();
    assert!(has(&strap.outline, say(&o, "Strap on the sleeve") + say(&o, "Strap on the shoulder")));
}

#[test]
fn cuffs_fit_the_hems_they_are_sewn_to() {
    let o = of("flaredCuff", &[]);
    sewn(&o, "Upper edge of the cuff", "Lower edge of the sleeve, without the step");
    let o = of("tabOverCuff", &[]);
    sewn(&o, "Hem beside the tab", "Edge of the cuff");
    let o = of("pointedCuff", &[]);
    sewn(&o, "Hem without the fold", "Edge of the cuff");
    let o = of("turnedCuff", &[]);
    sewn(&o, "Cuff at the upper arm, front", "Cuff at the upper arm, back");
    let hem = say(&o, "Hem, front");
    assert!(has(&o.parts[0].outline, hem) && has(&cut_on()[0].piece.outline, hem));
    let o = of("hemDarts", &[("wrist", 16.0), ("meet", 1.5)]);
    assert!((say(&o, "Hem when it is sewn") - 17.5).abs() < SAME, "{:?}", o.says);
}

#[test]
fn an_elbow_dart_can_go_into_the_hem() {
    let sewn_hem = |to: f64| {
        let o = made(&case("elbowDart", &[("to", to)], &[&darted()], &[&[(0, on_cap())]]));
        (say(&o, "Hem before"), say(&o, "Hem"), say(&o, "Width of the dart"), o)
    };
    let (before, straight, wide, o) = sewn_hem(1.0);
    sewn(&o, "Sleeve seam, front edge", "Sleeve seam, back edge");
    assert!(before < straight && straight < before + wide, "taken in at the seams");
    let (before, out, wide, _) = sewn_hem(2.0);
    assert!((out - before - 2.0 * wide).abs() < 0.8, "{before} {out} {wide}");
}

#[test]
fn gathers_at_the_top_leave_the_rest_of_the_cap() {
    let o = made(&case("clubSleeve", &[("gather", 1.0)], &[&whole()], &[&[(0, on_cap())]]));
    let rest = say(&o, "Cap of the sleeve") - say(&o, "Gather between the new notches");
    assert!(say(&o, "Gathered to") > 9.0 && say(&o, "Gather between the new notches") > say(&o, "Gathered to") + 5.0);
    assert!((rest + say(&o, "Gathered to") - say(&o, "Cap before")).abs() < 0.3, "{:?}", o.says);
}

/// Some of the cuts would end on the dart in the hem, which falls away.
#[test]
fn a_sleeve_is_opened_at_the_top_beside_its_elbow_dart() {
    for (cuts, apart) in [(3.0, 5.0), (3.0, 7.0), (4.0, 3.0), (4.0, 4.0), (5.0, 3.0)] {
        for kind in ["clubSleeve", "puffSleeve"] {
            let c = case(kind, &[("gather", 1.0), ("cutsTop", cuts), ("apart", apart)], &[&darted()], &[&[(0, on_cap())]]);
            let o = made(&c);
            assert!(say(&o, "Cap longer by") > 8.0, "{kind} {cuts} {apart}: {:?}", o.says);
        }
    }
}

#[test]
fn a_strap_runs_over_the_dart_in_a_shoulder() {
    let with = |front: Bit| made(&case("strapPuff", &[], &[&whole(), &front], &[&[(0, on_cap())], &[(1, Point::new(9.0, 0.7))]]));
    let long = |o: &Outcome| say(o, "Strap on the shoulder");
    let (darted, plain) = (long(&with(in_shoulder())), long(&with(body(0))));
    assert!((darted - plain).abs() < SAME, "{darted} {plain}");
}

#[test]
fn the_upper_part_alone_is_not_taken_for_a_whole_sleeve() {
    let [upper, _] = by_hand();
    let cap = Point::new(13.0, 5.0);
    for kind in ["evenSeams", "hemDarts", "hemToCuff", "blouson"] {
        let e = tried(&case(kind, &[], &[&upper], &[&[(0, cap)]]), ways()[0]).unwrap_err();
        assert!(e.contains("in one piece"), "{kind}: {e}");
    }
    let holes = [on_hole(0), on_hole(1)];
    let raglan = case("raglanToCentre", &[], &[&body(0), &body(1), &upper], &[&[(0, holes[0])], &[(1, holes[1])], &[(2, cap)]]);
    let e = tried(&raglan, ways()[0]).unwrap_err();
    assert!(e.contains("upper part"), "{e}");
}

#[test]
fn a_wrong_click_is_told_in_a_sentence() {
    let front = body(0);
    let hem = Point::new(10.0, 60.0);
    for c in cases().iter().filter(|c| !["pressing", "tieCuff", "armhole", "turnedCuff"].contains(&c.kind) && !c.clicks[0].is_empty()) {
        let mut c = c.clone();
        let at = c.clicks[0][0].0;
        c.bits[at] = front.clone();
        c.clicks[0] = vec![(at, hem)];
        if let Err(e) = tried(&c, ways()[0]) {
            assert!(e.len() > 10 && !e.contains('\n'), "{} {e}", c.kind);
        } else {
            panic!("{} took the hem of a front", c.kind);
        }
    }
}

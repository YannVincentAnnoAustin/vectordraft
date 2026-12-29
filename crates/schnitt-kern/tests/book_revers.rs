//! Lapels: two one over the other, flat ones, flaps, notched edges, ones laid on and mock ones, and the shapes the
//! ones there were can be drawn in. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, place_on, seams, segment_length};
use schnitt_kern::shape::{backwards, crosses_itself};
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
use variants::{Way, said};

type Set = &'static [(&'static str, f64)];

/// What the front has at its waist.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Waist {
    Plain,
    /// A dart that is open at the hem.
    Open,
    /// A drawn dart with two tips.
    Drawn,
}
use Waist::{Drawn as Fish, Open, Plain};

fn jacket(waist: Waist) -> [Piece; 2] {
    let [mut f, b] = [front(), back()].map(|mut p| {
        p.outline.nodes.iter_mut().filter(|n| n.p.y > 42.0).for_each(|n| *n = Node::corner((n.p.x, n.p.y + 26.0)));
        p
    });
    match waist {
        Plain => {}
        Open => {
            let at = f.outline.nodes.len() - 1;
            f.outline.nodes.splice(at..at, [(12.5, 69.0), (11.0, 30.0), (9.5, 69.0)].map(Node::corner));
        }
        Fish => {
            f.inner.push(Line { closed: true, ..Line::polyline([(10.5, 26.0), (11.8, 42.0), (10.5, 58.0), (9.2, 42.0)]) });
        }
    }
    [f, b]
}

fn cases() -> Vec<(&'static str, Waist, Set)> {
    vec![
        ("doubleLapel", Plain, &[]),
        ("doubleLapel", Plain, &[("upper", 0.0), ("underBegin", 24.0)]),
        ("doubleLapel", Open, &[("style", 1.0)]),
        ("doubleLapel", Fish, &[("style", 1.0)]),
        ("doubleLapel", Plain, &[("style", 1.0), ("tuckDeep", 2.5)]),
        ("standingLapel", Plain, &[]),
        ("standingLapel", Plain, &[("facing", 0.0), ("rise", 0.0)]),
        ("openFlap", Plain, &[]),
        ("openFlap", Plain, &[("buttons", 0.0), ("facing", 0.0)]),
        ("notchedEdge", Plain, &[]),
        ("notchedEdge", Plain, &[("notch", 0.0), ("round", 0.0), ("facing", 0.0)]),
        ("notchedEdge", Fish, &[("buttons", 3.0)]),
        ("appliedLapel", Plain, &[]),
        ("appliedLapel", Plain, &[("cut", 1.0)]),
        ("mockLapel", Plain, &[]),
        ("mockLapel", Fish, &[("rise", 0.0)]),
        ("lapel", Plain, &[("cut", 1.0)]),
        ("lapel", Plain, &[("cut", 2.0)]),
        ("lapel", Plain, &[("cut", 3.0)]),
        ("lapel", Plain, &[("cut", 4.0)]),
        ("lapel", Plain, &[("cut", 5.0)]),
        ("lapel", Plain, &[("cut", 6.0)]),
        ("lapel", Plain, &[("cut", 7.0)]),
        ("lapel", Plain, &[("cut", 8.0)]),
        ("lapel", Plain, &[("cut", 4.0), ("facing", 0.0), ("upper", 0.0), ("round", 1.0)]),
        ("wideLapel", Plain, &[("cut", 1.0)]),
        ("hollowLapel", Plain, &[("cut", 1.0)]),
    ]
}

fn set(kind: &Kind, all: &[(&str, f64)]) -> Values {
    all.iter().for_each(|(key, _)| assert!(kind.field(key).is_some(), "{} has no {key}", kind.key));
    variants::set(kind, all)
}

fn group() -> &'static Group {
    Group::of("collar").unwrap()
}

/// Mirrored, run the other way, and turned far.
fn ways() -> Vec<Way> {
    let turned = [90.0_f64, 180.0, 74.0].map(|d| Way(Affine::rotate(d.to_radians()), false));
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Way(Affine::IDENTITY, false), Way(mirror, false), Way(Affine::IDENTITY, true), Way(mirror * Affine::rotate(2.0), true)]
        .into_iter()
        .chain(turned)
        .collect()
}

fn laid(p: &Piece, way: Way) -> Piece {
    let outline = p.outline.turned(way.0);
    let outline = if way.1 { Line { closed: true, ..backwards(&outline) } } else { outline };
    Piece { outline, inner: p.inner.iter().map(|l| l.turned(way.0)).collect() }
}

fn clicked(key: &str, waist: Waist, way: Way) -> Input {
    let pieces = jacket(waist);
    let taken = [0, 1].map(|i| vec![variants::click(i, &pieces[i], NECK, 0.5, way)]).to_vec();
    let given = pieces.each_ref().map(|p| laid(p, way));
    let one = key == "appliedLapel";
    let mut input = variants::input(&given[..if one { 1 } else { 2 }], taken[..if one { 1 } else { 2 }].to_vec());
    if key == "doubleLapel" {
        input.taken.push(vec![]);
    }
    input
}

fn made(key: &str, waist: Waist, values: &[(&str, f64)], way: Way) -> Result<Outcome, String> {
    let k = group().kind(key).unwrap();
    group().work(k, &set(k, values), &clicked(key, waist, way))
}

fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

fn outlines(o: &Outcome) -> impl Iterator<Item = &Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline))
}

/// Everything comes out whole, and the same however the pieces lie.
#[test]
fn the_same_comes_out_whole_in_all_ways() {
    let only = std::env::var("ONLY").ok();
    let mut bad = vec![];
    for (key, waist, values) in cases().into_iter().filter(|(k, ..)| only.as_deref().is_none_or(|o| o == *k)) {
        let mut first: Option<Vec<f64>> = None;
        for (i, way) in ways().into_iter().enumerate() {
            let made = match made(key, waist, values, way) {
                Ok(made) => made,
                Err(e) => {
                    bad.push(format!("{key} {waist:?} {values:?} {i}: {e}"));
                    continue;
                }
            };
            if i == 0 {
                let name: String = values.iter().map(|(k, v)| format!("-{k}{v}")).collect();
                show::show(&format!("{key}{name}-{waist:?}"), &clicked(key, waist, way), &made);
            }
            for l in outlines(&made) {
                assert!(l.closed && !crosses_itself(l), "{key} {values:?} {i}");
            }
            for c in made.changes.iter().filter(|c| c.outline.is_some()) {
                assert_eq!(c.outline.as_ref().unwrap().segments(), c.segments.len(), "{key}");
                assert!(c.segments.iter().all(Option::is_some), "{key} {values:?}: {:?}", c.segments);
            }
            for p in &made.parts {
                assert!(p.from.as_ref().is_none_or(|(_, s)| s.len() == p.outline.segments()), "{key} {}", p.name);
                assert!(p.notches.iter().all(|n| p.outline.nearest(*n).unwrap().distance < 1e-3), "{key} {values:?} {}: {:?}", p.name, p.notches);
            }
            let all = measures(&made);
            let first = first.get_or_insert_with(|| all.clone());
            assert_eq!(first.len(), all.len(), "{key} {values:?} {i}");
            for (a, b) in first.iter().zip(&all) {
                assert!((a - b).abs() < 2e-3, "{key} {values:?} {i}: {first:?} {all:?}");
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Lengths told that have to be the same.
const EQUAL: &[(&str, &str)] = &[
    ("Collar seam", "Neck that takes the collar, front and back"),
    ("Lower collar's seam", "Lower neck that takes the collar, front and back"),
    ("Tuck's inner edge, lower part", "Tuck's inner edge, upper part"),
    ("Standing collar's seam behind", "Half the neck, back"),
];

#[test]
fn seams_that_meet_are_equally_long() {
    let mut met = std::collections::BTreeSet::new();
    for (key, waist, values) in cases() {
        let made = made(key, waist, values, ways()[0]).unwrap();
        let get = |label: &str| made.says.iter().find(|s| s.label == label).map(|s| s.value);
        let k = group().kind(key).unwrap();
        let shorter = k.field("shorter").map_or(0.0, |f| set(k, values).get(f));
        let shorter =
            if get("Lower collar's seam").is_some() || k.field("shorter").is_some_and(|f| k.shows(f, &set(k, values))) { shorter } else { 0.0 };
        for (a, b) in EQUAL {
            if let (Some(x), Some(y)) = (get(a), get(b)) {
                let less = if a.contains("ollar") && !a.contains("Standing") { shorter } else { 0.0 };
                assert!((x + less - y).abs() < 1e-3, "{key} {values:?}: {a} {x}, {b} {y}");
                met.insert(*a);
            }
        }
    }
    assert_eq!(met.len(), EQUAL.len(), "{met:?}");
}

fn has_seam(p: &Part, cm: f64) -> bool {
    seams(&p.outline).iter().any(|s| (s.length - cm).abs() < 2e-3)
}

fn named<'a>(made: &'a Outcome, name: &str) -> &'a Part {
    made.parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// How long the parts of the outlines of `a` and `b` are that lie on each other.
fn shared(a: &Line, b: &Line) -> f64 {
    let on = |s: usize| {
        let c = a.segment(s).unwrap();
        [0.1, 0.3, 0.5, 0.7, 0.9].iter().all(|t| b.nearest(kurbo::ParamCurve::eval(&c, *t)).unwrap().distance < 1e-3)
    };
    (0..a.segments()).filter(|s| on(*s)).map(|s| segment_length(a, s)).sum()
}

#[test]
fn both_layers_of_a_double_lapel_meet_at_the_inner_edge_of_their_facings() {
    let made = made("doubleLapel", Plain, &[], ways()[0]).unwrap();
    let (upper, lower) = (named(&made, "Beleg vorne"), named(&made, "Beleg vorne unten"));
    assert!(shared(&upper.outline, &lower.outline) > 40.0);
    assert!(shared(&named(&made, "Revers unten").outline, &upper.outline) > 40.0);
    let behind = said(&made, "Inner edge of the facings behind");
    for name in ["Beleg hinten", "Beleg hinten unten"] {
        assert!(has_seam(named(&made, name), behind), "{name}");
    }
}

/// Folded at its slanted edge the cloth of the tuck lies on itself, and it goes nowhere past the fold of the lapel.
#[test]
fn the_tuck_is_the_same_on_both_parts() {
    for waist in [Plain, Open, Fish] {
        let made = made("doubleLapel", waist, &[("style", 1.0), ("tuckDeep", 2.5)], ways()[0]).unwrap();
        let [lower, upper] = ["Vorderteil unten", "Vorderteil oben"].map(|n| named(&made, n));
        let fold = lower.lines.iter().find(|l| l.name == "Umbruch").unwrap();
        let (a, b) = (fold.line.nodes[0].p, fold.line.nodes[1].p);
        let flipped = lower.outline.turned(Affine::reflect(a, b - a));
        let inner = said(&made, "Tuck's inner edge, lower part");
        let met = shared(&flipped, &upper.outline);
        assert!((met - inner).abs() < 1e-2, "{waist:?} {met} {inner}");
        let old = jacket(waist)[0].outline.clone();
        assert!(shared(&lower.outline, &old) + shared(&upper.outline, &old) > 0.5 * length(&old), "{waist:?}");
    }
}

#[test]
fn the_parts_of_a_mock_lapel_fit_each_other() {
    let made = made("mockLapel", Plain, &[], ways()[0]).unwrap();
    let get = |n: &str| &named(&made, n).outline;
    let (middle, yoke, side) = (get("Vorderteil Mitte"), get("Passe mit Stehkragen"), get("Vorderteil Seite"));
    let (lapel, collar) = (get("Besatz Revers"), get("Besatz Kragen"));
    assert!((shared(middle, yoke) - said(&made, "Seam between the yoke and the middle")).abs() < 1e-3);
    let shoulder = shared(collar, &jacket(Plain)[0].outline);
    let strips = shared(lapel, side) + shared(collar, side) - shoulder;
    let told = said(&made, "Inner edges of the strips, sewn to the side");
    assert!((strips - told).abs() < 1e-3, "{strips} {told}");
    assert!(shared(middle, side) > 20.0 && shared(lapel, middle) > 15.0 && shared(collar, yoke) > 10.0);
    // The side goes under the loose edges, so there is more cloth than before.
    let whole = area(middle) + area(yoke) + area(side);
    let old = area(&jacket(Plain)[0].outline);
    assert!(whole > old, "{whole} {old}");
}

/// Both fronts meet at a right angle in the neck of the flat lapel.
#[test]
fn flat_lapels_cross_at_a_right_angle() {
    let made = made("standingLapel", Plain, &[], ways()[0]).unwrap();
    let front = made.changes[0].outline.as_ref().unwrap();
    let at = front.nodes.iter().position(|n| n.p.distance(Point::new(0.0, 18.0)) < 1e-6).unwrap();
    let ways = [front.nodes[at].h_out - front.nodes[at].p, front.nodes[at].h_in - front.nodes[at].p];
    assert!(ways.iter().any(|v| v.hypot() > 0.1 && (v.x.abs() - v.y.abs()).abs() < 1e-6));
}

/// A slit in the slanted edge changes nothing beside it.
#[test]
fn a_notch_only_takes_cloth_at_the_edge() {
    let of = |notch: f64| made("notchedEdge", Plain, &[("notch", notch), ("bulge", 0.0)], ways()[0]).unwrap();
    let [with, without] = [of(1.0), of(0.0)].map(|m| m.changes[0].outline.clone().unwrap());
    assert!(area(&with) < area(&without));
    let box_of = |l: &Line| l.to_path().bounding_box();
    assert!((box_of(&with).x0 - box_of(&without).x0).abs() < 1e-6);
}

/// Neither shape of the ones there were is changed by the new choice.
#[test]
fn the_first_shape_is_the_old_one() {
    let mut bad = vec![];
    let all_of = |k: &Kind, f: &Field| set(k, &[("cut", 0.0)]).get(f);
    for key in ["lapel", "wideLapel", "hollowLapel"] {
        let k = group().kind(key).unwrap();
        let cut = k.field("cut").unwrap();
        let of = |v: f64| {
            let all = set(k, &[("cut", v)]);
            k.fields.iter().filter(|f| f.key != "cut").map(|f| all.get(f)).collect::<Vec<_>>()
        };
        let Entry::Choice { .. } = cut.entry else { panic!("{key}") };
        assert_eq!(of(0.0), k.fields.iter().filter(|f| f.key != "cut").map(|f| Values::default().get(f)).collect::<Vec<_>>());
        assert_ne!(of(0.0), of(1.0), "{key}");
        for f in k.fields.iter().filter(|f| f.starts.is_some_and(|(by, _)| by == "cut")) {
            let Entry::Number { start, .. } = f.entry else { continue };
            if (all_of(k, f) - start).abs() > 1e-9 {
                bad.push((key, f.key, start));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn every_new_kind_is_tried_as_it_starts() {
    for key in ["doubleLapel", "standingLapel", "openFlap", "notchedEdge", "appliedLapel", "mockLapel"] {
        assert!(cases().iter().any(|(k, _, v)| *k == key && v.is_empty()), "{key}");
    }
}

/// With a measure as small or as large as can be it comes out whole, or says why not.
#[test]
fn extreme_measures_never_make_nonsense() {
    let (mut fine, mut refused) = (0, 0);
    for (key, waist, values) in cases() {
        let k = group().kind(key).unwrap();
        let (mut good, mut bad) = (0, vec![]);
        for f in k.fields.iter().filter(|f| k.shows(f, &set(k, values))) {
            let was = set(k, values).get(f);
            let all = match f.entry {
                Entry::Number { least, most, .. } => vec![least, most, 0.5 * (least + was), 0.5 * (most + was)],
                _ => continue,
            };
            for v in all {
                let mut set = values.to_vec();
                set.retain(|(k, _)| *k != f.key);
                set.push((f.key, v));
                let made = match made(key, waist, &set, ways()[0]) {
                    Ok(made) => made,
                    Err(e) => {
                        assert!(!e.is_empty() && !e.contains("NaN"));
                        bad.push(format!("{} {v}: {e}", f.key));
                        continue;
                    }
                };
                good += 1;
                for l in outlines(&made) {
                    assert!(l.closed && !crosses_itself(l) && area(l).is_finite(), "{key} {} {v}", f.key);
                    let b = l.to_path().bounding_box();
                    assert!(b.width() < 200.0 && b.height() < 200.0, "{key} {} {v}: {b:?}", f.key);
                }
                assert!(made.says.iter().all(|s| s.value.is_finite()), "{key} {} {v}", f.key);
            }
        }
        if std::env::var("TELL").is_ok() {
            println!("{key} {values:?}: {good} fine, refused {bad:#?}");
        }
        fine += good;
        refused += bad.len();
    }
    assert!(fine > 2 * refused, "{fine} {refused}");
}

#[test]
fn wrong_clicks_are_told() {
    let way = ways()[0];
    let pieces = jacket(Plain);
    for key in ["doubleLapel", "standingLapel", "openFlap", "notchedEdge", "mockLapel"] {
        let k = group().kind(key).unwrap();
        let mut same = clicked(key, Plain, way);
        same.taken[1][0].piece = 0;
        assert!(group().work(k, &Values::default(), &same).unwrap_err().contains("two pieces"), "{key}");
    }
    // The tuck's seam can't end on the back.
    let k = group().kind("doubleLapel").unwrap();
    let mut far = clicked("doubleLapel", Plain, way);
    far.taken[2].push(variants::click(1, &pieces[1], bodies::HEM, 0.5, way));
    assert!(group().work(k, &set(k, &[("style", 1.0)]), &far).unwrap_err().contains("on the front"));
    let mut low = clicked("doubleLapel", Plain, way);
    low.taken[2].push(variants::click(0, &pieces[0], bodies::HEM, 0.4, way));
    let made = group().work(k, &set(k, &[("style", 1.0)]), &low).unwrap();
    let at = place_on(&pieces[0].outline, &seams(&pieces[0].outline)[bodies::HEM], 0.4 * seams(&pieces[0].outline)[bodies::HEM].length);
    assert!(named(&made, "Vorderteil unten").outline.nodes.iter().any(|n| n.p.distance(at) < 1e-3));
}

/// The interfacing of an under collar: its grain leads to the collar's point, and it is cut twice.
#[test]
fn interfacing_leads_its_grain_to_the_point_of_a_collar() {
    let lining = Group::of("lining").unwrap();
    let k = lining.kind("interfacing").unwrap();
    for way in ways() {
        let collar = Piece { outline: Line::polygon([(0.0, 0.0), (20.0, 2.0), (23.0, 9.0), (0.0, 7.0)]), inner: vec![] };
        let on = |seam: usize| vec![variants::click(0, &collar, seam, 0.5, way)];
        let mut point = variants::click(0, &collar, 2, 0.0, way);
        point.at = way.0 * Point::new(23.0, 9.0);
        let input = variants::input(&[laid(&collar, way)], vec![on(0), on(3), vec![point.clone()]]);
        let made = lining.work(k, &set(k, &[("inset", 0.2)]), &input).unwrap();
        let (at, grain) = made.parts[0].grain.unwrap();
        assert!((point.at - at).cross(grain).abs() < 1e-6 && !made.parts[0].fold && made.parts[0].count == 2);
        assert!(area(&made.parts[0].outline) < area(&collar.outline));
    }
}

/// On a front that has the neck already the pieces are the same.
#[test]
fn a_lapel_is_laid_on_a_neck_that_is_there() {
    let drawn = made("appliedLapel", Plain, &[], ways()[0]).unwrap();
    let front = Piece { outline: drawn.changes[0].outline.clone().unwrap(), inner: vec![] };
    let all = seams(&front.outline);
    let neck = all.iter().position(|s| (s.length - said(&drawn, "New neck of the front")).abs() < 1e-6).unwrap();
    let k = group().kind("appliedLapel").unwrap();
    for way in ways() {
        let input = variants::input(&[laid(&front, way)], vec![vec![variants::click(0, &front, neck, 0.5, way)]]);
        let made = group().work(k, &set(k, &[("neckline", 1.0)]), &input).unwrap();
        assert!(made.changes[0].outline.is_none() && !made.changes[0].lines.is_empty());
        for (a, b) in drawn.parts.iter().zip(&made.parts) {
            assert!((area(&a.outline) - area(&b.outline)).abs() < 1e-3, "{}", a.name);
        }
    }
}

//! Jackets, waistcoats and shirts: what is sewn together is equally long, and it works whichever way a piece lies.
//! The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::Affine;
use schnitt_kern::book::{Entry, Group, Outcome};
use schnitt_kern::measure::{area, length};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Piece};

#[path = "book_sakko/pieces.rs"]
mod pieces;
#[path = "book_formdart/shapes.rs"]
mod shapes;
#[path = "book/show.rs"]
mod show;
use pieces::*;
use shapes::{Click, input, work};

struct Case {
    kind: &'static str,
    name: &'static str,
    set: &'static [(&'static str, f64)],
    pieces: Vec<Piece>,
    clicks: Vec<Vec<Click>>,
}

fn case(kind: &'static str, name: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[Click]]) -> Case {
    Case { kind, name, set, pieces, clicks: clicks.iter().map(|c| c.to_vec()).collect() }
}

fn made(c: &Case, way: (Affine, bool)) -> Result<Outcome, String> {
    made_with(c, c.set, way)
}

fn made_with(c: &Case, set: &[(&str, f64)], way: (Affine, bool)) -> Result<Outcome, String> {
    let clicks: Vec<&[Click]> = c.clicks.iter().map(Vec::as_slice).collect();
    let input = input(&c.pieces, &clicks, &[], way);
    let out = work("tailored", c.kind, set, &input)?;
    if way == (Affine::IDENTITY, false) && set == c.set {
        show::show(&format!("{}_{}", c.kind, c.name), &input, &out);
    }
    Ok(out)
}

const CENTRE: &[&[Click]] = &[&[(0, (0.5, 40.0))]];

const NECKS: &[&[Click]] = &[&[(0, (5.0, 10.0))], &[(1, (5.0, 1.7))]];

fn cases() -> Vec<Case> {
    let suit = || vec![jacket(), back(), panel_of(&jacket())];
    let holes: &[&[Click]] = &[&[(0, (20.5, 21.0))], &[(1, (22.3, 16.0))], &[(2, (35.0, 26.8))]];
    let shoulders: &[&[Click]] = &[&[(0, (18.0, 3.6))], &[(1, (16.0, 2.5))]];
    let vests: &[&[Click]] = &[&[(0, (18.0, 21.0))], &[(1, (19.0, 20.0))]];
    vec![
        case("sleeveless", "start", &[], suit(), holes),
        case("sleeveless", "wide", &[("form", 1.0)], suit(), holes),
        case("sleeveless", "belly", &[], vec![belly(), back(), panel_of(&belly())], holes),
        case("sleeveless", "no_panel", &[], vec![vest(), vest_back()], vests),
        case("sleeveless", "no_panel_wide", &[("form", 1.0)], vec![shirt(), shirt_back()], &[&[(0, (21.5, 22.0))], &[(1, (23.6, 22.0))]]),
        case("sleeveless", "slanted_back", &[], vec![jacket(), slanted_back(), panel_of(&jacket())], holes),
        case("noSidePanel", "start", &[], suit(), holes),
        case(
            "noSidePanel",
            "plain",
            &[("holeDeeper", 0.0), ("holeFront", 0.0), ("holeBack", 0.0), ("backLength", 0.0), ("bladeDart", 0.0)],
            suit(),
            holes,
        ),
        case("noSidePanel", "belly", &[], vec![belly(), back(), panel_of(&belly())], holes),
        case("dartSquare", "start", &[], vec![jacket()], &[&[(0, (12.6, 45.0))]]),
        case("slitLower", "start", &[], vec![jacket()], &[&[(0, (17.0, 54.1))]]),
        case("slitLower", "dart", &[("slitBy", 2.0)], vec![jacket()], &[&[(0, (12.6, 45.0))]]),
        case("slitLower", "belly", &[], vec![belly()], &[&[(0, (17.0, 53.3))]]),
        case("pointEdge", "start", &[], vec![vest()], CENTRE),
        case("pointEdge", "six", &[("row", 1.0)], vec![vest()], CENTRE),
        case("pointEdge", "side_dart", &[("above", 2.0), ("gap", 6.0)], vec![vest_side_dart()], &[&[(0, (0.0, 34.0))], &[(0, (26.0, 46.0))]]),
        case("slantedStep", "start", &[], vec![vest()], CENTRE),
        case("wrapVest", "start", &[], vec![vest()], CENTRE),
        case("wrapVest", "wide", &[("band", 5.0), ("bandLong", 12.0), ("holeLess", 0.0)], vec![vest()], CENTRE),
        case("dartByTwoPoints", "start", &[], vec![vest()], &[&[(0, (12.9, 50.0))]]),
        case("dartByTwoPoints", "points", &[], vec![vest()], &[&[(0, (12.9, 50.0))], &[(0, (0.4, 40.0))], &[(0, (23.5, 38.0))]]),
        case("pleatedBand", "start", &[], vec![vest(), vest_back()], &[&[(0, (6.0, 67.0)), (0, (19.0, 63.4)), (1, (15.0, 60.3))]]),
        case("cornerYoke", "start", &[], vec![shirt(), shirt_back()], &[&[(0, (15.0, 5.3)), (1, (16.0, 2.5))]]),
        case("cornerYoke", "one", &[("inside", 0.0), ("corner", 0.0)], vec![shirt()], &[&[(0, (15.0, 5.3))]]),
        case("zipYoke", "start", &[], vec![shirt()], CENTRE),
        case("crossedYoke", "start", &[], vec![shirt_back()], &[&[(0, (23.5, 22.0))]]),
        case("crossedYoke", "with_yoke", &[], vec![below_yoke(), yoke()], &[&[(0, (23.5, 22.0))], &[(1, (12.0, 10.0))]]),
        case("pleatPlacket", "start", &[], vec![shirt()], CENTRE),
        case("slipShirt", "start", &[], vec![shirt(), shirt_back()], NECKS),
        case("slipShirt", "yoke", &[], vec![shirt(), yoke()], NECKS),
        case("noPad", "start", &[], suit(), shoulders),
        case("noPad", "dropped", &[("padForm", 1.0)], suit(), shoulders),
        case("noPad", "vest", &[], vec![vest_side_dart(), vest_back()], &[&[(0, (18.0, 5.0))], &[(1, (13.0, 1.8))]]),
    ]
}

/// Straight, mirrored, turned and drawn the other way round.
fn ways() -> Vec<(Affine, bool)> {
    let mirrored = Affine::new([-1.0, 0.0, 0.0, 1.0, 90.0, 5.0]);
    let quarter = Affine::translate((5.0, 9.0)) * Affine::rotate(std::f64::consts::FRAC_PI_2);
    let aslant = Affine::translate((-40.0, 9.0)) * Affine::rotate(74f64.to_radians());
    let round = Affine::rotate(std::f64::consts::PI);
    vec![(Affine::IDENTITY, false), (mirrored, false), (Affine::IDENTITY, true), (quarter, false), (round, true), (aslant * mirrored, true)]
}

/// Every length and area of what was made.
fn measures(o: &Outcome) -> Vec<f64> {
    let outlines = o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline));
    let lines = o.changes.iter().flat_map(|c| &c.lines).chain(o.parts.iter().flat_map(|p| &p.lines)).map(|d| length(&d.line));
    let inner = o.changes.iter().flat_map(|c| c.inner.iter().flatten()).map(|i| length(&i.line));
    outlines.flat_map(|l| [length(l), area(l).abs()]).chain(o.says.iter().map(|s| s.value)).chain(lines).chain(inner).collect()
}

fn whole(o: &Outcome) -> bool {
    let all = || o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline));
    all().all(|l| l.closed && l.nodes.iter().all(|n| n.p.is_finite()) && !crosses_itself(l) && area(l).abs() > 1.0)
}

/// What is sewn together, or has to stay as it was.
const EQUAL: &[(&str, &str)] = &[
    ("Seam of the front to the side piece", "Seam of the side piece to the front"),
    ("Seam of the back to the side piece", "Seam of the side piece to the back"),
    ("Side seam of the front", "Side seam of the back"),
    ("Upper edge of the slit", "Lower edge of the slit"),
    ("New seam, middle part", "New seam, side part"),
    ("Front edge before", "Front edge after"),
    ("Side seam before", "Side seam after"),
    ("Lower edges with their darts closed, half", "Band when finished, half"),
    ("Shoulder before", "Shoulder with the pleat laid"),
    ("Hem before", "Hem with the pleat laid"),
    ("Collar from the step to the centre of the back", "Neck from the step to the centre of the back"),
    ("Armhole of the back above the lower edge of the yoke", "Armhole of the loose yoke"),
    ("Whole shoulder of the front", "Whole shoulder of the back"),
    ("New side seam of the front", "New side seam of the back without the slit's extra length"),
];

#[test]
fn what_is_sewn_together_is_equally_long() {
    let mut met = std::collections::BTreeSet::new();
    for c in cases() {
        let out = made(&c, (Affine::IDENTITY, false)).unwrap_or_else(|e| panic!("{} {}: {e}", c.kind, c.name));
        let said = |label: &str| out.says.iter().find(|s| s.label == label).map(|s| s.value);
        for (a, b) in EQUAL {
            if let (Some(x), Some(y)) = (said(a), said(b)) {
                assert!((x - y).abs() < 1e-3 && x > 1.0, "{} {}: {a} {x}, {b} {y}", c.kind, c.name);
                met.insert(a);
            }
        }
    }
    assert_eq!(met.len(), EQUAL.len());
}

#[test]
fn the_ends_of_every_value_give_a_whole_piece_or_say_why_not() {
    let mut wrong = vec![];
    for c in cases() {
        let g = Group::of("tailored").unwrap();
        let ends: Vec<(&str, [f64; 2])> = g.kind(c.kind).unwrap().fields.iter().map(|f| (f.key, ends(&f.entry))).collect();
        let one = ends.iter().flat_map(|(k, e)| e.map(|v| vec![(*k, v)]));
        let all = [0, 1].map(|i| ends.iter().map(|(k, e)| (*k, e[i])).collect::<Vec<_>>());
        for set in one.chain(all) {
            let set: Vec<(&str, f64)> = c.set.iter().copied().chain(set).collect();
            match made_with(&c, &set, (Affine::IDENTITY, false)) {
                Ok(out) if !whole(&out) => wrong.push(format!("{} {} {set:?}", c.kind, c.name)),
                Err(e) if e.len() < 10 => wrong.push(format!("{} {} {set:?}: {e}", c.kind, c.name)),
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn ends(entry: &Entry) -> [f64; 2] {
    match entry {
        Entry::Number { least, most, .. } => [*least, *most],
        Entry::Tick(_) => [0.0, 1.0],
        Entry::Choice(all) => [0.0, (all.len() - 1) as f64],
    }
}

#[test]
fn a_piece_that_is_no_garment_is_refused() {
    let plate = Piece { outline: Line::polygon([(0.0, 0.0), (30.0, 0.0), (30.0, 12.0), (0.0, 12.0)]), inner: vec![] };
    for mut c in cases().into_iter().filter(|c| c.kind != "pleatedBand") {
        c.pieces = vec![plate.clone(); c.pieces.len()];
        let out = made_with(&c, &[], (Affine::translate((1.0, 0.0)), false));
        assert!(out.is_err_and(|e| e.len() > 10), "{} {}", c.kind, c.name);
    }
}

#[test]
fn the_same_comes_out_mirrored_turned_and_drawn_backwards() {
    let mut wrong = vec![];
    for c in cases() {
        let id = format!("{} {}", c.kind, c.name);
        let mut plain: Option<Vec<f64>> = None;
        for way in ways() {
            let out = match made(&c, way) {
                Ok(out) => out,
                Err(e) => {
                    wrong.push(format!("{id} {way:?}: {e}"));
                    continue;
                }
            };
            if !whole(&out) {
                wrong.push(format!("{id} {way:?}: not whole"));
            }
            for change in &out.changes {
                if let Some(o) = &change.outline {
                    assert_eq!(change.segments.len(), o.segments(), "{id}");
                }
            }
            for p in &out.parts {
                assert!(p.from.as_ref().is_none_or(|f| f.1.len() == p.outline.segments()), "{id} {}", p.name);
            }
            let now = measures(&out);
            let plain = plain.get_or_insert_with(|| now.clone());
            let off = now.iter().zip(plain.iter()).position(|(a, b)| (a - b).abs() > 2e-3);
            if now.len() != plain.len() || off.is_some() {
                wrong.push(format!("{id} {way:?} {off:?}: {now:?} {plain:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The pieces of a draft have no grain yet: upside down or on their side they give the same, and aslant nearly that.
#[test]
fn without_a_grain_it_works_whichever_way_a_piece_lies() {
    let mut wrong = vec![];
    for c in cases() {
        let clicks: Vec<&[Click]> = c.clicks.iter().map(Vec::as_slice).collect();
        let mut plain: Option<Vec<f64>> = None;
        for way in ways() {
            let mut input = input(&c.pieces, &clicks, &[], way);
            input.pieces.iter_mut().for_each(|p| p.up = None);
            let sizes = work("tailored", c.kind, c.set, &input).map(|o| {
                let changed = o.changes.iter().filter_map(|c| c.outline.as_ref());
                changed.chain(o.parts.iter().map(|p| &p.outline)).map(|l| area(l).abs()).collect::<Vec<_>>()
            });
            let Ok(now) = sizes else {
                wrong.push(format!("{} {} {way:?}: {sizes:?}", c.kind, c.name));
                continue;
            };
            let plain = plain.get_or_insert_with(|| now.clone());
            let turned = way.0.as_coeffs()[0].abs();
            let most = if (0.01..0.99).contains(&turned) { 0.08 } else { 0.005 };
            if now.len() != plain.len() || now.iter().zip(plain.iter()).any(|(a, b)| (a - b).abs() > most * b.max(100.0)) {
                wrong.push(format!("{} {} {way:?}: {now:?} {plain:?}", c.kind, c.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

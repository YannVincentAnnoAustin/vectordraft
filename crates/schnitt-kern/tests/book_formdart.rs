//! Necks, lengths, centres and darts that go: what is sewn together stays equal, and it works whichever way
//! a piece lies. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::Affine;
use schnitt_kern::book::{Drawn, Group, Outcome};
use schnitt_kern::measure::{area, length};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Piece};

#[path = "book_formdart/shapes.rs"]
mod shapes;
#[path = "book/show.rs"]
mod show;
use shapes::*;

struct Case {
    group: &'static str,
    kind: &'static str,
    name: &'static str,
    set: &'static [(&'static str, f64)],
    pieces: Vec<Piece>,
    clicks: Vec<Vec<Click>>,
    lines: Vec<(usize, Line)>,
}

fn case(
    group: &'static str,
    (kind, name): (&'static str, &'static str),
    set: &'static [(&'static str, f64)],
    pieces: Vec<Piece>,
    clicks: &[&[Click]],
) -> Case {
    Case { group, kind, name, set, pieces, clicks: clicks.iter().map(|c| c.to_vec()).collect(), lines: vec![] }
}

fn made(c: &Case, way: (Affine, bool)) -> Result<Outcome, String> {
    let clicks: Vec<&[Click]> = c.clicks.iter().map(Vec::as_slice).collect();
    let input = input(&c.pieces, &clicks, &c.lines, way);
    let out = work(c.group, c.kind, c.set, &input)?;
    if way == (Affine::IDENTITY, false) {
        show::show(&format!("{}_{}", c.kind, c.name), &input, &out);
    }
    Ok(out)
}

const NECK: Click = (0, (6.0, 7.0));
const NECK_BACK: Click = (1, (5.0, 2.3));
const DART: Click = (0, (10.2, 9.0));
const ON: Click = (0, (6.0, 30.0));
const ON_BACK: Click = (1, (6.0, 30.0));

fn cases() -> Vec<Case> {
    let both = || vec![front(), back()];
    let both_loose = || vec![loose_front(), loose_back()];
    let three = || vec![front(), back(), side()];
    vec![
        case("shape", ("neck", "both"), &[], both(), &[&[NECK], &[NECK_BACK]]),
        case("shape", ("neck", "deep"), &[("wide", 2.0), ("front", 8.0), ("back", 1.5)], both(), &[&[NECK], &[NECK_BACK]]),
        case("shape", ("neck", "wide_over_dart"), &[("wide", 2.9), ("front", 2.0)], both(), &[&[NECK], &[NECK_BACK]]),
        case("shape", ("neck", "smaller"), &[("wide", -1.0), ("front", -1.5), ("back", -0.5)], both(), &[&[NECK], &[NECK_BACK]]),
        case("shape", ("neck", "pointed"), &[("wide", 0.8), ("front", 14.0), ("shape", 1.0)], vec![plain_front()], &[&[NECK]]),
        case("shape", ("backLonger", "own"), &[], vec![back()], &[&[ON]]),
        case("shape", ("backLonger", "over"), &[("over", 0.5), ("by", 1.0)], vec![back()], &[&[ON]]),
        case("shape", ("backLonger", "pinch"), &[("dart", 1.0)], vec![plain_back()], &[&[ON]]),
        case("shape", ("backLonger", "none"), &[("rest", 1.0)], vec![plain_back()], &[&[ON]]),
        case("shape", ("backLonger", "none_armhole"), &[("rest", 2.0)], vec![plain_back()], &[&[ON]]),
        case("shape", ("frontShorter", "start"), &[], vec![loose_front()], &[&[DART]]),
        case("shape", ("frontShorter", "wider"), &[("by", 0.5), ("arm", 1.2), ("hem", 1.5), ("rest", 1.0)], vec![loose_front()], &[&[DART]]),
        case("shape", ("frontShorter", "armhole"), &[("by", 1.0), ("arm", 1.8), ("rest", 2.0)], vec![loose_front()], &[&[DART]]),
        case("shape", ("centreSlant", "start"), &[], vec![front()], &[&[DART]]),
        case("shape", ("centreSlant", "more"), &[("tilt", 2.0), ("arm", 1.2), ("rest", 2.0)], vec![front()], &[&[DART]]),
        case("shape", ("longer", "start"), &[], three(), &[&[(0, (3.0, 64.4))], &[(1, (12.0, 64.0)), (2, (28.0, 64.0))]]),
        case(
            "shape",
            ("longer", "shorter"),
            &[("by", -6.0), ("lean", 0.0)],
            three(),
            &[&[(0, (3.0, 64.4))], &[(1, (12.0, 64.0)), (2, (28.0, 64.0))]],
        ),
        case("shape", ("flareSeams", "waist"), &[], three(), &[FLARED]),
        case("shape", ("flareSeams", "hip"), &[("from", 1.0), ("hip", 8.0), ("by", 3.0)], three(), &[FLARED, &[(2, (22.6, WAIST))]]),
        case(
            "shape",
            ("flareSeams", "above"),
            &[("from", 2.0), ("above", 30.0), ("by", 8.0)],
            vec![loose_front(), loose_back()],
            &[&[(0, (28.8, 50.0)), (1, (25.9, 50.0))]],
        ),
        case("shape", ("noCentreSeam", "start"), &[], vec![side(), back()], &[&[(1, (0.6, 30.0))], &[(0, (21.0, 60.0))]]),
        case("shape", ("noCentreSeam", "whole"), &[("by", 0.0), ("off", 1.0)], vec![side(), back()], &[&[(1, (0.6, 30.0))], &[(0, (21.0, 60.0))]]),
        case("shape", ("noCentreSeam", "panel"), &[("by", 0.0), ("off", 1.0)], vec![middle_back()], &[&[(0, (0.6, 30.0))]]),
        case("shape", ("noCentreSeam", "panel_none"), &[("by", 3.0), ("off", 2.0)], vec![middle_back()], &[&[(0, (0.6, 30.0))]]),
        case("shape", ("backSeam", "armhole"), &[], vec![back()], &[&[(0, (20.6, 14.0))]]),
        case("shape", ("backSeam", "shoulder"), &[("cross", 12.0)], vec![plain_back()], &[&[(0, (12.6, 1.7))]]),
        case(
            "shape",
            ("backSeam", "loose"),
            &[("place", 1.0), ("waist", 1.5), ("wide", 5.0), ("pinch", 0.5), ("meet", -4.0)],
            vec![loose_back()],
            &[&[(0, (20.6, 14.0))], &[(0, (25.55, WAIST))]],
        ),
        case("shape", ("backSeam", "front"), &[("pinch", 0.5), ("waist", 2.0), ("cross", 40.0)], vec![plain_front()], &[&[(0, (19.0, 15.0))]]),
        case("darts", ("noBustDart", "start"), &[], both_loose(), &[&[DART], &[ON_BACK]]),
        case("darts", ("noBustDart", "all_kept"), &[("arm", 1.0), ("stay", 0.0), ("side", 0.0)], both_loose(), &[&[DART], &[ON_BACK]]),
        case("darts", ("noBustDart", "smaller"), &[("dart", 1.0), ("side", 100.0)], vec![front()], &[&[DART]]),
        case("darts", ("noBladeDart", "start"), &[], vec![plain_front(), back()], &[&[(1, (11.6, 5.0))], &[(0, (12.0, 1.7))]]),
        case("darts", ("noBladeDart", "wider"), &[("centre", 0.4), ("ease", 0.3)], vec![back()], &[&[(0, (11.6, 5.0))]]),
        case("darts", ("pocketDart", "start"), &[], vec![soft_front()], &[&[DART]]),
        case("darts", ("pocketDart", "slanted"), &[("depth", 8.0), ("fall", 4.0), ("short", 0.0)], vec![front()], &[&[DART]]),
        case("darts", ("diamondDart", "back"), &[], vec![back()], &[&[ON]]),
        case(
            "darts",
            ("diamondDart", "loose"),
            &[("place", 1.0), ("more", 0.0), ("wide", 3.0)],
            vec![loose_front()],
            &[&[ON], &[(0, (28.55, WAIST))]],
        ),
        case("darts", ("looseYoke", "back"), &[], vec![back()], &[&[ON]]),
        case("darts", ("looseYoke", "front"), &[("begin", 1.0), ("over", 1.0)], vec![plain_front()], &[&[ON]]),
        Case {
            lines: vec![(1, Line::polyline([(0.2, 12.0), (12.0, 13.5), (20.4, 11.0)]))],
            ..case("darts", ("looseYoke", "drawn"), &[], vec![plain_back()], &[&[ON]])
        },
        case("darts", ("looseYoke", "pointed"), &[("bow", 0.0), ("deep", 18.0), ("over", 5.0), ("below", 1.0)], vec![plain_back()], &[&[ON]]),
        case("darts", ("looseYoke", "shared"), &[("lower", 1.0), ("higher", 0.5)], vec![plain_back()], &[&[ON]]),
        case("darts", ("several", "moved"), &[("make", 2.0)], vec![soft_front()], &[&[DART]]),
        case("darts", ("several", "moved_along"), &[("make", 2.0), ("aside", -1.0), ("along", 1.0)], vec![back()], &[&[(0, (11.6, 5.0))]]),
        case("darts", ("several", "outer"), &[("tips", 3.0), ("mouths", 3.0), ("short", 0.0), ("outer", 1.4)], vec![front()], &[&[DART]]),
        case("darts", ("princess", "wide"), &[("wide", 3.0)], vec![soft_front()], &[&[DART], &[(0, (20.6, 14.5))]]),
        case("darts", ("princess", "wide_shoulder"), &[("wide", 3.0)], vec![soft_front()], &[&[DART], &[(0, (11.0, 1.4))]]),
        case(
            "darts",
            ("sideSeam", "wedge"),
            &[("by", 0.0), ("slanted", 1.0)],
            vec![curved(back()), curved(plain_front())],
            &[&[SIDE_BACK], &[(1, (23.6, 40.0))]],
        ),
        case(
            "darts",
            ("sideSeam", "even"),
            &[("by", 3.0), ("slanted", 1.0), ("low", 2.0), ("even", 22.5)],
            vec![curved(side()), curved(back())],
            &[&[(0, (34.8, 60.0))], &[(1, (23.6, 40.0))]],
        ),
        case(
            "darts",
            ("raise", "outside"),
            &[("from", 66.7), ("wide", 0.0), ("front", 0.5), ("back", 1.0)],
            vec![front(), back()],
            &[&[(0, (18.0, 4.0))], &[(1, (16.0, 2.6))]],
        ),
        case("details", ("yoke", "short_run_out"), &[("dart", 1.5), ("over", 67.0)], vec![plain_back()], &[&[(0, (12.0, 1.4))]]),
    ]
}

const SIDE_BACK: Click = (0, (23.6, 40.0));
const FLARED: &[Click] = &[(0, (28.8, 58.0)), (1, (26.2, 58.0)), (2, (21.0, 60.0)), (2, (35.0, 60.0))];

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let inner = |c: &schnitt_kern::book::Change| c.inner.iter().flatten().map(|i| length(&i.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64, inner(c)]);
    // Some functions name the parts in the order of the outline.
    let mut parts: Vec<[f64; 4]> = o.parts.iter().map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]).collect();
    parts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    changes.chain(parts.into_iter().flatten()).chain(o.says.iter().map(|s| s.value)).collect()
}

#[test]
fn every_kind_is_tried() {
    let tried: std::collections::BTreeSet<_> = cases().iter().map(|c| c.kind).collect();
    for k in &Group::of("shape").unwrap().kinds {
        assert!(tried.contains(k.key), "{}", k.key);
    }
    for key in ["noBustDart", "noBladeDart", "pocketDart", "diamondDart", "looseYoke"] {
        assert!(tried.contains(key), "{key}");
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
            for l in out.changes.iter().filter_map(|c| c.outline.as_ref()).chain(out.parts.iter().map(|p| &p.outline)) {
                if !l.closed || crosses_itself(l) || area(l) < 1.0 {
                    wrong.push(format!("{id} {way:?}: not whole"));
                }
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

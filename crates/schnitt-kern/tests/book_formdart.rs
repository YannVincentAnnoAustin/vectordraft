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
    ]
}

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let inner = |c: &schnitt_kern::book::Change| c.inner.iter().flatten().map(|i| length(&i.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64, inner(c)]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

#[test]
fn every_kind_is_tried() {
    let tried: std::collections::BTreeSet<_> = cases().iter().map(|c| c.kind).collect();
    for k in &Group::of("shape").unwrap().kinds {
        assert!(tried.contains(k.key), "{}", k.key);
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

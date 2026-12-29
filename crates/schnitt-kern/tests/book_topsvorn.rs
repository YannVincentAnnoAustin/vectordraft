//! Fronts with gathers, wraps, insets and drapes at the bust. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bust_cases.rs"]
mod bust_cases;
#[allow(dead_code)]
#[path = "book/garments.rs"]
mod garments;
#[path = "book/show.rs"]
mod show;
use bust_cases::*;
use garments::*;

fn input(c: &Case, by: Affine, back: bool) -> Input {
    let mut input = clicked(&c.pieces, &c.clicks, by, back);
    if let Some((ask, line)) = c.line {
        let line = input.pieces[0].piece.inner[line].clone();
        input.taken[ask] = vec![Taken { line: Some(line), ..Taken::default() }];
    }
    input
}

fn tried(c: &Case, by: Affine, back: bool) -> Result<Outcome, String> {
    let g = Group::of("tops").unwrap();
    let k = g.kind(c.kind).unwrap();
    let mut values = Values::default();
    c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
    g.work(k, &values, &input(c, by, back))
}

fn work(c: &Case, by: Affine, back: bool) -> Outcome {
    tried(c, by, back).map_err(|e| format!("{} {:?}: {e}", c.kind, c.set)).unwrap()
}

fn plain(c: &Case) -> Outcome {
    work(c, Affine::IDENTITY, false)
}

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| {
        let inner = c.inner.iter().flatten().map(|i| length(&i.line)).sum::<f64>();
        [c.outline.as_ref().map_or(0.0, area), c.outline.as_ref().map_or(0.0, length), sum(&c.lines) + inner, c.notches.len() as f64]
    });
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

#[test]
fn look_at_them() {
    for (i, c) in cases().iter().enumerate() {
        match tried(c, Affine::IDENTITY, false) {
            Ok(made) => {
                show::show(&format!("{i:02}_{}", c.kind), &input(c, Affine::IDENTITY, false), &made);
                println!("{i} {} {:?}\n   {:?}", c.kind, c.set, made.says.iter().map(|s| (&s.label, s.value)).collect::<Vec<_>>());
            }
            Err(e) => println!("{i} {} {:?} ERR {e}", c.kind, c.set),
        }
    }
}

/// Whichever way round the piece is drawn, and wherever it lies, the same comes out, whole.
#[test]
fn the_same_comes_out_mirrored_turned_and_drawn_backwards() {
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 70.0, 3.0]);
    let turn = |deg: f64| Affine::rotate(deg.to_radians());
    let ways = [
        (Affine::IDENTITY, false),
        (Affine::IDENTITY, true),
        (mirror, false),
        (mirror, true),
        (turn(7.0), false),
        (turn(74.0), true),
        (turn(90.0), false),
        (turn(180.0), true),
        (turn(-90.0) * mirror, true),
    ];
    for c in cases() {
        let plain = measures(&plain(&c));
        for (by, back) in ways {
            let made = work(&c, by, back);
            let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
            for l in outlines {
                assert!(l.closed && !crosses_itself(l) && area(l) > 1.0, "{} {:?}", c.kind, c.set);
            }
            for change in made.changes.iter().filter(|c| c.outline.is_some()) {
                assert_eq!(change.segments.len(), change.outline.as_ref().unwrap().segments(), "{}", c.kind);
            }
            for (_, from, p) in made.parts.iter().filter_map(|p| p.from.as_ref().map(|(i, f)| (i, f, p))) {
                assert_eq!(from.len(), p.outline.segments(), "{} {}", c.kind, p.name);
            }
            let now = measures(&made);
            assert_eq!(now.len(), plain.len());
            for (i, (a, b)) in now.iter().zip(&plain).enumerate() {
                assert!((a - b).abs() < 2e-3, "{} {:?} {i}: {a} {b} {by:?} {back}\n{:?}", c.kind, c.set, made.says);
            }
        }
    }
}

/// Every value at both of its limits: whole pieces, or a sentence.
#[test]
fn values_at_their_limits_give_whole_pieces_or_a_sentence() {
    for c in cases() {
        let g = Group::of("tops").unwrap();
        let k = g.kind(c.kind).unwrap();
        for f in &k.fields {
            for v in [-1e9, 1e9] {
                let mut values = Values::default();
                c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
                values.set(f, v);
                match g.work(k, &values, &input(&c, Affine::IDENTITY, false)) {
                    Ok(made) => {
                        let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
                        for l in outlines {
                            assert!(l.closed && area(l) > 0.1 && !crosses_itself(l), "{} {:?} {} {v}", c.kind, c.set, f.key);
                        }
                    }
                    Err(e) => assert!(!e.is_empty() && !e.ends_with('.'), "{} {}: {e}", c.kind, f.key),
                }
            }
        }
    }
}

//! Sleeves cut in one with the body, from clicks, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, seam_line, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Piece};

mod laid;
#[path = "book/show.rs"]
mod show;
use laid::{Marked, all_ways, arm, back, front, front_with_dart};

fn kind(key: &str) -> &'static Kind {
    Group::of("arms").unwrap().kind(key).unwrap()
}

fn click(piece: usize, of: &Piece, at: Point) -> Taken {
    let all = seams(&of.outline);
    let far = |i: &usize| seam_line(&of.outline, &all[*i]).nearest(at).unwrap().distance;
    let seam = (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    Taken { piece, seam, at, line: None }
}

/// A click on the armhole of a body or on the cap of a sleeve.
fn hole(piece: usize, m: &Marked) -> Taken {
    let at = if m.at.len() == 5 { m.at[2].lerp(m.at[1], 0.2) } else { m.at[0].lerp(m.at[1], 0.2) };
    click(piece, &m.piece, m.piece.outline.nearest(at).unwrap().p)
}

/// Front, back and, where it is asked for, the sleeve.
fn input(k: &Kind, set: &[Marked; 3]) -> Input {
    let mut out = Input::default();
    for (i, m) in set.iter().take(k.asks.len()).enumerate() {
        out.taken.push(vec![hole(i, m)]);
        let notches = if m.at.len() == 5 { vec![m.at[2]] } else { vec![m.at[1], m.at[0], m.at[2]] };
        out.pieces.push(Given { piece: m.piece.clone(), notches, up: None });
    }
    out
}

fn values(k: &Kind, set: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    set.iter().for_each(|(key, x)| v.set(k.field(key).unwrap(), *x));
    v
}

fn made(key: &str, set: &[(&str, f64)], pieces: &[Marked; 3]) -> Result<Outcome, String> {
    let k = kind(key);
    Group::of("arms").unwrap().work(k, &values(k, set), &input(k, pieces))
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}: {:?}", o.parts.iter().map(|p| &p.name).collect::<Vec<_>>()))
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn sound(what: &str, o: &Outcome) {
    assert!(!o.parts.is_empty(), "{what}");
    for p in &o.parts {
        let l: &Line = &p.outline;
        assert!(l.closed && !crosses_itself(l) && area(l) > 5.0, "{what} {}", p.name);
        assert!(p.notches.iter().all(|n| l.nearest(*n).unwrap().distance < 0.02), "{what} {}", p.name);
        assert!(p.from.as_ref().is_none_or(|(_, f)| f.len() == l.segments()), "{what} {}", p.name);
    }
    // What is sewn together is as long, but for the shoulders of front and back.
    for s in o.says.iter().filter(|s| s.label.contains("longer on") || s.label.contains("difference")) {
        panic!("{what}: {} {}", s.label, s.value);
    }
}

/// The new functions with their choices, and what the older ones can be made for.
const CASES: &[(&str, &[(&str, f64)])] = &[
    ("raglanToCentre", &[]),
    ("raglanToCentre", &[("seam", 0.0)]),
    ("squareKimono", &[]),
    ("squareKimono", &[("deepen", 0.0), ("seam", 0.0)]),
    ("halfKimono", &[]),
    ("halfKimono", &[("on", 1.0)]),
    ("looseYokes", &[]),
    ("looseYokes", &[("form", 1.0)]),
    ("looseYokes", &[("form", 2.0)]),
    ("looseYokes", &[("form", 2.0), ("folds", 0.0), ("seam", 1.0)]),
    ("squareBat", &[]),
    ("squareBat", &[("seam", 0.0)]),
    ("bustBat", &[]),
    ("floatingYoke", &[]),
    ("pleatRaglan", &[]),
    ("pleatRaglan", &[("extend", 0.0), ("open", 0.0)]),
    ("floatingYoke", &[("seam", 1.0)]),
    ("raglan", &[("line", 1.0), ("seam", 0.0)]),
    ("raglan", &[("line", 2.0)]),
    ("raglan", &[("divide", 17.0), ("seam", 0.0)]),
    ("raglan", &[("divide", 17.0), ("backMore", 1.0)]),
    ("looseRaglan", &[("wear", 1.0)]),
    ("looseRaglan", &[("wear", 2.0)]),
    ("halfRaglan", &[("wear", 1.0)]),
    ("princess", &[("wear", 1.0)]),
    ("yokeSleeve", &[("wear", 1.0)]),
    ("yokeSleeve", &[("line", 1.0), ("yoke", 3.0)]),
    ("crossSeam", &[("wear", 1.0)]),
    ("roundYoke", &[("wear", 1.0)]),
    ("kite", &[("wear", 1.0)]),
    ("kite", &[("wear", 2.0)]),
    ("kite", &[("wear", 3.0)]),
    ("underarm", &[("wear", 1.0)]),
    ("sidePanel", &[("wear", 1.0)]),
    ("seamToCorner", &[("wear", 1.0)]),
    ("looseYoke", &[("wear", 1.0)]),
    ("looseInside", &[("wear", 1.0)]),
    ("looseInside", &[("wear", 2.0)]),
    ("looseInside", &[("wear", 3.0)]),
    ("looseOutside", &[("wear", 1.0)]),
    ("looseOutside", &[("wear", 2.0)]),
    ("looseOutside", &[("wear", 3.0)]),
    ("square", &[("wear", 1.0)]),
    ("bat", &[("wear", 1.0)]),
    ("bat", &[("wear", 2.0)]),
    ("bat", &[("wear", 3.0)]),
    ("batRaglan", &[("wear", 1.0)]),
    ("drawnBat", &[("wear", 1.0)]),
    ("drawnBat", &[("wear", 2.0)]),
    ("drawnBat", &[("wear", 3.0)]),
];

#[test]
fn every_way_comes_out_whole_however_the_pieces_lie() {
    let mut failed = vec![];
    for (i, (key, set)) in CASES.iter().enumerate() {
        let mut first: Option<Vec<f64>> = None;
        for (f, shown) in [(front_with_dart(), true), (front(), false)] {
            let mut ways = all_ways(&f);
            for by in [90.0_f64, 180.0, 74.0] {
                ways.push([&f, &back(), &arm()].map(|m| m.turned(Affine::rotate(by.to_radians()), by > 100.0)));
            }
            for (w, pieces) in ways.iter().enumerate() {
                // A deep gusset needs the bust dart for room, and a seam through a dart at the hem has none.
                let only = match (*key, set.first()) {
                    ("kite", Some((_, way))) if *way > 1.5 => shown,
                    ("princess", _) => !shown,
                    _ => true,
                };
                if !only {
                    assert!(made(key, set, pieces).is_err(), "{key} {set:?}");
                    continue;
                }
                let o = match made(key, set, pieces) {
                    Ok(o) => o,
                    Err(e) => {
                        failed.push(format!("{key} {set:?} {w} {shown}: {e}"));
                        continue;
                    }
                };
                if w == 0 && (shown || first.is_none()) {
                    show::show(&format!("{i:02}-{key}"), &input(kind(key), pieces), &o);
                }
                sound(&format!("{key} {set:?} {w}"), &o);
                if shown || *key == "princess" {
                    let areas: Vec<f64> = o.parts.iter().map(|p| area(&p.outline)).collect();
                    let old = first.get_or_insert_with(|| areas.clone());
                    assert!(old.iter().zip(&areas).all(|(p, q)| (p - q).abs() < 0.02), "{key} {w}: {old:?} {areas:?}");
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn zz_dump() {
    for (key, set) in CASES {
        let f = if *key == "princess" { front() } else { front_with_dart() };
        let o = made(key, set, &[f, back(), arm()]).unwrap();
        println!("== {key} {set:?}");
        for p in &o.parts {
            println!("  part {} x{} area {:.1} lines {:?}", p.name, p.count, area(&p.outline), p.lines.iter().map(|l| (&l.name, l.line.segments())).collect::<Vec<_>>());
        }
        for s in &o.says { println!("  say {} = {:.3}", s.label, s.value); }
        for n in &o.notes { println!("  note {n:?}"); }
    }
}

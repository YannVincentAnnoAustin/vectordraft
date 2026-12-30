//! Sleeves cut in one with the body, from clicks, on invented shapes.

#![allow(clippy::unwrap_used, clippy::panic)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, seam_line, seams};
use schnitt_kern::shape::{Node, crosses_itself};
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
    let differs = o.says.iter().find(|s| s.label.contains(": ") && !s.label.starts_with("Shoulder seam") && !s.label.contains("upper arm"));
    assert!(differs.is_none(), "{what}: {differs:?}");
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

fn pieces() -> [Marked; 3] {
    [front_with_dart(), back(), arm()]
}

fn plain(key: &str, set: &[(&str, f64)]) -> Outcome {
    made(key, set, &pieces()).unwrap_or_else(|e| panic!("{key} {set:?}: {e}"))
}

fn areas(o: &Outcome) -> Vec<f64> {
    o.parts.iter().map(|p| area(&p.outline)).collect()
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-3)
}

/// The length of the outline at `x`, where the centre of a body runs down.
fn centre(p: &Part, x: f64) -> f64 {
    let on = |a: &Point| (a.x - x).abs() < 1e-6;
    p.outline.iter_segments().filter(|s| on(&s.p0) && on(&s.p3)).map(|s| s.p0.distance(s.p3)).sum()
}

#[test]
fn what_it_is_made_for_only_decides_where_the_values_start() {
    for k in &Group::of("arms").unwrap().kinds {
        let Some(wear) = k.field("wear") else { continue };
        let Entry::Choice(ways) = wear.entry else { panic!("{}", k.key) };
        let set = |key: &str| if key == "princess" { [front(), back(), arm()] } else { pieces() };
        let work = |v: &Values| Group::of("arms").unwrap().work(k, v, &input(k, &set(k.key)));
        let first = areas(&work(&Values::default()).unwrap());
        for way in 0..ways.len() {
            let mut v = Values::default();
            v.set(wear, way as f64);
            let own = areas(&work(&v).unwrap());
            assert_eq!(way == 0, same(&own, &first), "{} {way}", k.key);
            for f in k.fields.iter().filter(|f| f.key != "wear") {
                v.set(f, Values::default().get(f));
            }
            assert!(same(&areas(&work(&v).unwrap()), &first), "{} {way}", k.key);
        }
    }
}

#[test]
fn a_raglan_to_the_centre_takes_the_top_of_the_back_away() {
    let (to_neck, to_centre) = (plain("raglan", &[]), plain("raglanToCentre", &[]));
    let long = |o: &Outcome| centre(part(o, "Rückenteil"), 60.0);
    let lower = kind("raglanToCentre").field("centre").unwrap().start();
    assert!((long(&to_neck) - long(&to_centre) - lower).abs() < 1e-3);
    assert!(same(&[area(&part(&to_neck, "Vorderteil").outline)], &[area(&part(&to_centre, "Vorderteil").outline)]));
    // What the back loses, the sleeve gets.
    let of = |name: &str| area(&part(&to_centre, name).outline) - area(&part(&to_neck, name).outline);
    assert!(of("Rückenteil") < -10.0 && (of("Rückenteil") + of("Ärmel hinten")).abs() < 0.05, "{} {}", of("Rückenteil"), of("Ärmel hinten"));
}

#[test]
fn more_room_in_a_sleeve_leaves_its_seams_as_they_are() {
    let seams = ["Sleeve seam, front", "Sleeve seam, back"];
    for (key, less, more) in [
        ("pleatRaglan", &[("extend", 0.0), ("open", 0.0)][..], &[("extend", 6.0), ("open", 7.0)][..]),
        ("looseYokes", &[("form", 2.0), ("folds", 0.0)], &[("form", 2.0), ("folds", 6.0)]),
    ] {
        let (less, more) = (plain(key, less), plain(key, more));
        assert!(seams.iter().all(|s| (say(&less, s) - say(&more, s)).abs() < 1e-3), "{key}");
        assert!(area(&part(&more, "Ärmel").outline) > area(&part(&less, "Ärmel").outline) + 50.0, "{key}");
    }
}

#[test]
fn the_gusset_of_a_half_kimono_has_the_edges_it_is_sewn_to() {
    for on in [0.0, 1.0] {
        let o = plain("halfKimono", &[("on", on)]);
        let gusset = part(&o, "Keil");
        let edges: Vec<f64> = (0..gusset.outline.segments()).map(|i| schnitt_kern::measure::segment_length(&gusset.outline, i)).collect();
        for s in ["Gusset at the front of the sleeve", "Gusset at the front", "Gusset at the back of the sleeve", "Gusset at the back"] {
            assert!(edges.iter().any(|e| (e - say(&o, s)).abs() < 1e-3), "{s}: {} {edges:?}", say(&o, s));
        }
        // The sleeve hangs on the one body and is gone from the other.
        let (with, without) = if on == 0.0 { ("Vorderteil", "Ärmel hinten") } else { ("Rückenteil", "Ärmel vorne") };
        assert!(area(&part(&o, with).outline) > area(&part(&o, without).outline) + 500.0);
        assert!(!o.parts.iter().any(|p| p.name.starts_with("Ärmel") && p.name != without));
    }
}

#[test]
fn a_fuller_bust_makes_only_the_centre_of_the_front_longer() {
    let few = plain("bustBat", &[("fuller", 1.0)]);
    let many = plain("bustBat", &[("fuller", 3.0)]);
    for (o, by) in [(&few, 1.0), (&many, 3.0)] {
        assert!((say(o, "Centre of the front, longer than the back by") - by).abs() < 1e-3);
    }
    for s in ["Seam under the arm", "Side seam", "Seam along the upper arm", "Shoulder seam"] {
        assert!((say(&few, s) - say(&many, s)).abs() < 1e-3, "{s}");
    }
    assert!(area(&part(&many, "Vorderteil").outline) > area(&part(&few, "Vorderteil").outline));
    assert!(same(&[area(&part(&many, "Rückenteil").outline)], &[area(&part(&few, "Rückenteil").outline)]));
}

#[test]
fn a_divided_raglan_and_a_square_seam_keep_what_they_are_cut_from() {
    let (whole, cut) = (plain("raglan", &[]), plain("raglan", &[("divide", 17.0)]));
    for (yoke, half) in [("Passe vorne", "Ärmel vorne"), ("Passe hinten", "Ärmel hinten")] {
        let sum = area(&part(&cut, yoke).outline) + area(&part(&cut, half).outline);
        assert!((sum - area(&part(&whole, half).outline)).abs() < 0.05, "{half}");
    }
    // One piece for the whole sleeve is as large as its two halves.
    for key in ["floatingYoke", "raglanToCentre"] {
        let (one, two) = (plain(key, &[("seam", 0.0)]), plain(key, &[("seam", 1.0)]));
        let halves = area(&part(&two, "Ärmel vorne").outline) + area(&part(&two, "Ärmel hinten").outline);
        let one = area(&part(&one, "Ärmel").outline);
        assert!((one - halves).abs() < 0.02 * halves, "{key} {one} {halves}");
    }
}

#[test]
fn the_new_values_change_only_what_they_say() {
    let of = |o: &Outcome, name: &str| area(&part(o, name).outline);
    // Opened less at the back, which needs a dart for that, the front stays.
    let mut darted = pieces();
    darted[1].piece.outline.nodes.splice(7..7, [(43.0, 60.0), (47.0, 24.0), (51.0, 60.0)].map(schnitt_kern::Node::corner));
    let loose = |less: f64| made("looseInside", &[("lessBack", less)], &darted).unwrap();
    let (all, less) = (loose(0.0), loose(1.0));
    assert!((of(&all, "Vorderteil") - of(&less, "Vorderteil")).abs() < 1e-3);
    assert!(say(&all, "Sleeve seam, back") > say(&less, "Sleeve seam, back") + 0.1);
    // A wider hem makes both bodies larger, and their sides still fit.
    for key in ["looseInside", "looseOutside", "square", "bat", "kite", "raglan"] {
        let (old, wide) = (plain(key, &[("widenHem", 0.0)]), plain(key, &[("widenHem", 3.0)]));
        for name in ["Vorderteil", "Rückenteil"] {
            assert!(of(&wide, name) > of(&old, name) + 10.0, "{key} {name}");
        }
    }
    // Taken in at the waist, the bodies of a princess sleeve get smaller.
    let straight = |waist: f64| made("princess", &[("waist", waist)], &[front(), back(), arm()]).unwrap();
    let sum = |o: &Outcome| areas(o).iter().sum::<f64>();
    assert!(sum(&straight(2.0)) < sum(&straight(0.0)) - 10.0);
}

/// A back whose yoke is a piece of its own has no shoulder: say to lay the two together.
#[test]
fn a_back_without_its_yoke_is_sent_to_be_put_together() {
    let mut pieces = [front(), back(), arm()];
    // Neck, shoulder and the top of the armhole are on the yoke.
    pieces[1].piece.outline.nodes.splice(0..3, [Node::corner((60.0, 7.5)), Node::corner((41.0, 7.5))]);
    for key in ["raglan", "raglanToCentre", "bat"] {
        assert!(made(key, &[], &pieces).unwrap_err().contains("yoke"), "{key}");
    }
}

#[test]
fn what_cannot_be_is_said_and_every_value_goes_to_its_ends() {
    let group = Group::of("arms").unwrap();
    for key in ["raglanToCentre", "pleatRaglan", "squareKimono", "halfKimono", "looseYokes", "squareBat", "bustBat", "floatingYoke"] {
        let k = kind(key);
        let whole = input(k, &pieces());
        // The front clicked for the back, too; and nothing clicked at all.
        let mut twice = whole.clone();
        twice.taken[1] = twice.taken[0].clone();
        assert!(group.work(k, &Values::default(), &twice).is_err(), "{key}");
        assert!(group.work(k, &Values::default(), &Input::default()).is_err(), "{key}");
        let (mut good, mut bad) = (0, vec![]);
        for f in &k.fields {
            let ends = match f.entry {
                Entry::Number { least, most, .. } => vec![least, most],
                Entry::Tick(_) => vec![0.0, 1.0],
                Entry::Choice(all) => (0..all.len()).map(|i| i as f64).collect(),
            };
            for v in ends {
                match made(key, &[(f.key, v)], &pieces()) {
                    Ok(o) => {
                        good += 1;
                        sound(&format!("{key} {} {v}", f.key), &o);
                    }
                    Err(e) => bad.push(format!("{} {v}: {e}", f.key)),
                }
            }
        }
        assert!(good > 2 * bad.len(), "{key} {good} {bad:?}");
    }
}

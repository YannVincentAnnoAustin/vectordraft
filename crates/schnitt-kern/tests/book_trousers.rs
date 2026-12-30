//! Trousers: the functions of the group "trousers" on invented pieces.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{length, seams};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::trousers::Leg;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/overalls.rs"]
mod overalls;
use bodies::*;
use overalls::*;

const NEAR: f64 = 1e-3;

/// How the pieces lie on the page: turned or mirrored, and drawn round the other way.
type Lie = (Affine, bool);

fn lies() -> [Lie; 4] {
    let mirrored = Affine::scale_non_uniform(-1.0, 1.0);
    [
        (Affine::IDENTITY, false),
        (Affine::IDENTITY, true),
        (Affine::translate((70.0, 9.0)) * mirrored, false),
        (Affine::translate((-20.0, 40.0)) * Affine::rotate(2.0) * mirrored, true),
    ]
}

fn laid(p: &Piece, (by, against): Lie) -> Piece {
    let mut outline = p.outline.turned(by);
    if against {
        outline = backwards(&outline);
    }
    Piece { outline, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
}

/// The functions that work on a whole overall, not on trousers.
const WHOLE: [&str; 3] = ["vFront", "sidePanel", "lengthSeam"];

/// The front and the back of an overall, clicked at the neck or at the side.
fn overalls(k: &Kind, lie: Lie) -> Input {
    let side = k.key == "sidePanel";
    let all = [
        (overall_front(), [(0.0, 0.0), (6.5, -6.7)], [(23.7, 17.4), (18.0, 135.5)]),
        (overall_back(), [(0.0, 0.0), (7.6, -1.5)], [(21.1, 25.1), (7.5, 142.6)]),
    ];
    let picked = all.map(|(p, neck, low)| {
        let p = laid(&p, lie);
        let [a, b] = if side { low } else { neck }.map(|(x, y)| lie.0 * Point::new(x, y));
        let seam = seam_between(&p, (a.x, a.y), (b.x, b.y));
        (p, [seam])
    });
    let refs: Vec<(&Piece, &[usize])> = picked.iter().take(k.asks.len()).map(|(p, s)| (p, &s[..])).collect();
    input(&refs)
}

/// The front, the back and the bodice, and the clicks for as many as `k` asks for.
fn clicked(k: &Kind, lie: Lie, change: impl Fn(Piece) -> Piece) -> Input {
    if WHOLE.contains(&k.key) {
        return overalls(k, lie);
    }
    let legs = [(front_trousers(), (16.0, 26.5), (10.5, 104.0)), (back_trousers(), (21.0, 27.3), (12.0, 104.0))];
    let bodies = [front(), back()].map(|p| (p, (22.0, 43.0), (0.0, 43.0)));
    let shoulders = [back(), front()].map(|p| (p, (7.0, 0.0), (19.0, 4.0)));
    let straps = k.asks.first().is_some_and(|a| a.label.starts_with("Shoulder"));
    let first = usize::from(!straps && k.asks.first().is_some_and(|a| a.label.contains("back")));
    let all: Vec<(Piece, usize)> = legs
        .into_iter()
        .map(|(p, a, b)| (change(p), a, b))
        .chain(bodies)
        .filter(|_| !straps)
        .chain(straps.then_some(shoulders).into_iter().flatten())
        .skip(first)
        .take(k.asks.len())
        .map(|(p, a, b)| {
            let p = laid(&p, lie);
            let on = |(x, y): (f64, f64)| lie.0 * Point::new(x, y);
            let (a, b) = (on(a), on(b));
            let seam = seam_between(&p, (a.x, a.y), (b.x, b.y));
            (p, seam)
        })
        .collect();
    let picked: Vec<[usize; 1]> = all.iter().map(|(_, s)| [*s]).collect();
    let refs: Vec<(&Piece, &[usize])> = all.iter().zip(&picked).map(|((p, _), s)| (p, &s[..])).collect();
    input(&refs)
}

fn group() -> &'static Group {
    Group::of("trousers").unwrap()
}

fn work(key: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let k = group().kind(key).unwrap();
    let mut values = Values::default();
    set.iter().for_each(|(name, v)| values.set(k.field(name).unwrap(), *v));
    group().work(k, &values, input)
}

/// The kind `key` on the pieces as they are.
fn made(key: &str, set: &[(&str, f64)]) -> Outcome {
    work(key, set, &clicked(group().kind(key).unwrap(), lies()[0], |p| p)).map_err(|e| format!("{key}: {e}")).unwrap()
}

fn said(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).ok_or_else(|| format!("{label} in {:?}", o.says)).unwrap().value
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < NEAR, "{a} is not {b}");
}

/// The changed piece `i`, read as a leg again.
fn leg(o: &Outcome, i: usize) -> Leg {
    let c = &o.changes[i];
    let outline = c.outline.clone().unwrap();
    let old = [front_trousers(), back_trousers()];
    let tip = if o.changes.len() == 2 && i == 1 { (21.0, 27.3) } else { (16.0, 26.5) };
    let hem = old[i].outline.bounding();
    let p = Piece { outline, inner: c.inner.iter().flatten().map(|i| i.line.clone()).collect() };
    let seam = seam_between(&p, tip, (11.0, hem));
    Leg::read(&p, seam).unwrap()
}

trait Low {
    fn bounding(&self) -> f64;
}

impl Low for Line {
    fn bounding(&self) -> f64 {
        self.to_path().bounding_box().y1
    }
}

/// Everything that must hold of any result.
fn whole(key: &str, o: &Outcome, input: &Input) {
    assert!(!o.changes.is_empty() || !o.parts.is_empty(), "{key}");
    for c in &o.changes {
        let old = &input.pieces[c.piece].piece;
        // Without an outline of its own the piece only gets lines.
        assert!(c.outline.is_some() || !c.lines.is_empty() || !c.notches.is_empty(), "{key}");
        let line = c.outline.as_ref().unwrap_or(&old.outline);
        assert!(line.closed && !crosses_itself(line), "{key}");
        assert_eq!(c.segments.len(), if c.outline.is_some() { line.segments() } else { 0 }, "{key}");
        assert!(c.segments.iter().flatten().all(|s| *s < old.outline.segments()), "{key}");
        assert!(line.nodes.iter().all(|n| n.p.is_finite()), "{key}");
        let short = seams(line).iter().map(|s| s.length).fold(f64::INFINITY, f64::min);
        assert!(short > 0.05, "{key} has a seam of {short}");
        let edge = |p: Point| line.nearest(p).is_some_and(|n| n.distance < 0.05) || schnitt_kern::shape::inside(&line.to_path(), p);
        for i in c.inner.iter().flatten() {
            assert!(i.from < old.inner.len() && i.line.nodes.iter().all(|n| edge(n.p)), "{key} {i:?}");
        }
    }
    for p in &o.parts {
        assert!(p.outline.closed && !crosses_itself(&p.outline) && p.count > 0, "{key} {}", p.name);
        assert!(p.from.as_ref().is_none_or(|(_, f)| f.len() == p.outline.segments()), "{key} {}", p.name);
    }
    assert!(o.says.iter().all(|s| s.value.is_finite()), "{key}");
}

/// The same numbers however the pieces lie, and always a whole piece.
#[test]
fn every_kind_works_with_its_start_values_however_the_pieces_lie() {
    for k in &group().kinds {
        let first = work(k.key, &[], &clicked(k, lies()[0], |p| p)).unwrap_or_else(|e| panic!("{}: {e}", k.key));
        for lie in lies() {
            let input = clicked(k, lie, |p| p);
            let o = work(k.key, &[], &input).unwrap_or_else(|e| panic!("{}: {e}", k.key));
            whole(k.key, &o, &input);
            for (a, b) in first.says.iter().zip(&o.says) {
                assert!((a.value - b.value).abs() < NEAR, "{} {}: {} {}", k.key, a.label, a.value, b.value);
            }
            for (a, b) in first.changes.iter().zip(&o.changes) {
                let area = |c: &Change| c.outline.as_ref().map_or(0.0, |l| l.signed_area().abs());
                assert!((area(a) - area(b)).abs() < 0.01, "{}", k.key);
            }
        }
    }
}

/// At the ends of every value there is a whole piece or an error, and never a broken piece.
#[test]
fn no_value_breaks_a_piece() {
    for k in &group().kinds {
        let input = clicked(k, lies()[0], |p| p);
        for f in &k.fields {
            let ends = match f.entry {
                Entry::Number { start, least, most, .. } => vec![least, 0.5 * (least + start), 0.5 * (start + most), most],
                Entry::Tick(_) => vec![0.0, 1.0],
                Entry::Choice(all) => (0..all.len()).map(|i| i as f64).collect(),
            };
            for v in ends {
                let mut set = vec![(f.key, v)];
                set.extend(f.with.map(|(key, at)| (key, at as f64)));
                if let Ok(o) = work(k.key, &set, &input) {
                    whole(&format!("{} {}={v}", k.key, f.key), &o, &input);
                }
            }
        }
    }
}

/// A dart drawn as a line does what one cut out of the edge does.
#[test]
fn a_drawn_dart_counts_like_one_that_is_cut_out() {
    for key in ["hipster", "noDart", "highWaist", "yoke", "pleats", "dungarees", "fullSeat", "flatSeatDart", "belly"] {
        let k = group().kind(key).unwrap();
        let input = clicked(k, lies()[0], dart_drawn);
        let (a, b) = (made(key, &[]), work(key, &[], &input).unwrap_or_else(|e| panic!("{key}: {e}")));
        whole(key, &b, &input);
        a.says.iter().zip(&b.says).for_each(|(a, b)| assert!((a.value - b.value).abs() < 0.02, "{key} {} {} {}", a.label, a.value, b.value));
    }
}

/// What the back's seams are longer than the front's stays, whatever is done to the legs.
#[test]
fn the_seams_of_front_and_back_stay_as_long_beside_each_other() {
    let part = |p: &Piece, a, b| seams(&p.outline)[seam_between(p, a, b)].length;
    let (f, b) = (front_trousers(), back_trousers());
    let side = part(&b, (-12.0, -0.5), (-12.0, 104.0)) - part(&f, (-11.0, 0.0), (-10.5, 104.0));
    let inner = part(&b, (21.0, 27.3), (12.0, 104.0)) - part(&f, (16.0, 26.5), (10.5, 104.0));
    let keys =
        ["legWidth", "cigarette", "straight", "flared", "wide", "legLength", "legTurnUp", "slantedHem", "crotch", "moveSeams", "bowedLegs", "rise"];
    for key in keys {
        let o = made(key, &[]);
        near(said(&o, "Side seam, back") - said(&o, "Side seam, front"), side);
        near(said(&o, "Inner seam, back") - said(&o, "Inner seam, front"), inner);
        for (i, name) in ["front", "back"].iter().enumerate() {
            let l = leg(&o, i);
            near(l.side.length(), said(&o, &format!("Side seam, {name}")));
            near(l.inseam.length(), said(&o, &format!("Inner seam, {name}")));
        }
    }
}

#[test]
fn a_leg_gets_the_widths_asked_for() {
    for (knee, hem) in [(38.0, 32.0), (44.0, 40.0), (60.0, 70.0)] {
        let o = made("legWidth", &[("knee", knee), ("hem", hem)]);
        near(said(&o, "Leg at the knee"), knee);
        near(said(&o, "Leg at the hem"), hem);
        near(leg(&o, 0).hem_width() + leg(&o, 1).hem_width(), hem);
    }
    near(said(&made("wide", &[("hem", 70.0)]), "Leg at the hem"), 70.0);
    let o = made("flared", &[]);
    assert!(said(&o, "Leg at the knee") < said(&made("moveSeams", &[]), "Leg at the knee"));
    assert!(said(&o, "Leg at the hem") > said(&o, "Leg at the hem before"));
}

#[test]
fn a_shorter_leg_ends_where_it_was_asked_to() {
    let before = made("slantedHem", &[("front", 0.0), ("back", 0.0)]);
    let inner = said(&before, "Inner seam, front");
    near(said(&made("legLength", &[("to", 3.0), ("inner", 8.0)]), "Inner seam, front"), 8.0);
    let level = |set: &[(&str, f64)]| leg(&made("legLength", set), 0).inseam.length();
    let (capri, calf, bermuda) = (level(&[]), level(&[("to", 1.0)]), level(&[("to", 2.0)]));
    assert!(bermuda < capri && capri < calf && calf < inner);
    assert!(level(&[("to", 4.0)]) > inner);
    let o = made("legLength", &[("narrow", 1.0), ("hem", 36.0), ("slit", 6.0)]);
    near(said(&o, "Leg at the hem"), 36.0);
    assert!(o.changes.iter().all(|c| c.notches.iter().all(|p| c.outline.as_ref().unwrap().nearest(*p).unwrap().distance < NEAR)));
    assert_eq!(o.changes.iter().map(|c| c.notches.len()).sum::<usize>(), 2);
}

/// The turn-up lies on the leg: what is cut on mirrors what is above it.
#[test]
fn a_turn_up_is_as_wide_as_the_leg_it_lies_on() {
    let o = made("legTurnUp", &[]);
    for c in &o.changes {
        assert_eq!(c.lines.len(), 3);
        let wide: Vec<f64> = c.lines.iter().map(|d| length(&d.line)).collect();
        assert!(wide.iter().all(|w| (w - wide[0]).abs() < 0.3), "{wide:?}");
    }
    near(said(&o, "Added below the hem"), 2.0 * 4.0 + 2.5);
}

#[test]
fn the_waist_stays_what_it_was_without_a_dart_and_with_a_yoke() {
    let o = made("noDart", &[]);
    near(said(&o, "Upper edge, front"), said(&o, "Waist before, front"));
    assert!(leg(&o, 0).darts().is_empty());
    let low = made("hipster", &[]);
    assert!(leg(&low, 0).darts().is_empty() && leg(&low, 0).side.length() < leg(&o, 0).side.length());
    let yoke = made("yoke", &[]);
    near(said(&yoke, "Lower edge of the yoke"), said(&yoke, "Edge of the back it is sewn to"));
    near(said(&yoke, "Side seam before"), said(&yoke, "Side seam of back and yoke"));
    let of = seams(&yoke.parts[0].outline);
    assert!(of.iter().any(|s| (s.length - said(&yoke, "Lower edge of the yoke")).abs() < NEAR));
}

/// Laying the pleats gives the waist back, and the leg only gets wider below when it is opened evenly.
#[test]
fn pleats_take_what_the_front_was_opened_by() {
    let before = made("noDart", &[]);
    for (hem, count) in [(0.0, 2.0), (1.0, 2.0), (0.0, 3.0), (0.0, 1.0)] {
        let o = made("pleats", &[("hem", hem), ("count", count)]);
        near(said(&o, "Waist before, front"), said(&before, "Waist before, front"));
        let wide = said(&o, "Leg at the hem, front");
        assert!(if hem > 0.0 { wide > 21.0 + 1.0 } else { (wide - 21.0).abs() < NEAR });
        let line = o.changes[0].outline.as_ref().unwrap();
        let hems = seams(line).iter().map(|s| s.length).filter(|l| (l - wide).abs() < 0.05).count();
        assert!(hems == 1, "{wide} {:?}", seams(line));
        let cloth = said(&o, "Upper edge before the pleats are laid") - said(&o, "Waist before, front");
        near(cloth, said(&o, "Width in the pleats"));
    }
}

#[test]
fn a_bib_is_as_long_as_the_waist_it_is_sewn_to() {
    let o = made("dungarees", &[]);
    for (p, label) in o.parts.iter().zip(["Waist, front", "Waist, back"]) {
        assert!(p.fold && seams(&p.outline).iter().any(|s| (s.length - said(&o, label)).abs() < NEAR), "{label}");
    }
    assert_eq!(o.parts[2].count, 2);
}

/// Neck, shoulder and armhole of the bodice and the hem and inner seam of the trousers come through.
#[test]
fn an_overall_keeps_the_seams_of_both() {
    let o = made("overall", &[("deeper", 0.0)]);
    let old = [(front(), front_trousers(), (16.0, 26.5), (10.5, 104.0)), (back(), back_trousers(), (21.0, 27.3), (12.0, 104.0))];
    for (p, (bodice, legs, a, b)) in o.parts.iter().zip(old) {
        let new: Vec<f64> = seams(&p.outline).iter().map(|s| s.length).collect();
        let has = |long: f64| assert!(new.iter().any(|l| (l - long).abs() < NEAR), "{} {long} {new:?}", p.name);
        [NECK, SHOULDER].iter().for_each(|s| has(seams(&bodice.outline)[*s].length));
        has(seams(&legs.outline)[seam_between(&legs, a, b)].length);
    }
    let longer = made("overall", &[("deeper", 0.0), ("longer", 2.0)]);
    for side in ["front", "back"] {
        let label = format!("From neck to crotch, {side}");
        assert!(said(&longer, &label) > said(&o, &label) + 1.5);
    }
}

/// The waist and the side of a piece that is fitted stay as long; only the centre changes.
#[test]
fn fitting_the_seat_or_the_belly_changes_the_centre_alone() {
    for (key, by) in [("fullSeat", 1.0), ("flatSeat", -1.0), ("belly", 1.0), ("flatSeatDart", -0.75)] {
        let o = made(key, &[]);
        near(said(&o, "Waist"), said(&o, "Waist before"));
        near(said(&o, "Side seam"), said(&o, "Side seam before"));
        let centre = said(&o, "Centre seam") - said(&o, "Centre seam before");
        assert!((centre - by).abs() < 0.15, "{key} {centre}");
    }
    assert!(said(&made("flatSeatDart", &[]), "Darts").abs() < NEAR);
    let o = made("maternity", &[]);
    near(said(&o, "Upper edge, front").max(said(&o, "Waist before, front") + 5.0), said(&o, "Upper edge, front"));
}

#[test]
fn bowed_legs_and_knock_knees_are_opposites() {
    let change = |form: f64| {
        let o = made("bowedLegs", &[("form", form)]);
        [said(&o, "Side seam, front") - said(&o, "Side seam before"), said(&o, "Inner seam, front") - said(&o, "Inner seam before")]
    };
    let (bow, knock) = (change(1.0), change(2.0));
    assert!(bow[0] > 0.0 && bow[1] < 0.0);
    near(bow[0], -knock[0]);
    near(bow[1], -knock[1]);
}

/// Front and back of every block have the waist and hem that were asked for, and seams that fit.
#[test]
fn a_block_from_measures_fits_together() {
    for k in group().kinds.iter().filter(|k| k.asks.is_empty() && k.key != "leggings") {
        let o = made(k.key, &[]);
        near(said(&o, "Side seam, front"), said(&o, "Side seam, back"));
        let less = said(&o, "Inner seam, front") - said(&o, "Inner seam, back");
        assert!((0.0..=0.5).contains(&less), "{} {less}", k.key);
        let hem = k.field("hem").map(|f| f.start());
        assert!(hem.is_none_or(|h| (h - said(&o, "Leg at the hem")).abs() < NEAR), "{}", k.key);
    }
    let o = made("leggings", &[]);
    near(said(&o, "Inner seam, front"), said(&o, "Inner seam, back"));
}

#[test]
fn a_wrong_click_is_told() {
    let k = group().kind("legWidth").unwrap();
    let mut input = clicked(k, lies()[0], |p| p);
    let hem = seam_between(&input.pieces[0].piece, (10.5, 104.0), (-10.5, 104.0));
    let good = input.taken[0][0].seam;
    input.taken[0][0].seam = hem;
    assert!(work("legWidth", &[], &input).unwrap_err().contains("inner leg seam"));
    input.taken[0][0].seam = good;
    input.taken[1] = input.taken[0].clone();
    assert!(work("legWidth", &[], &input).unwrap_err().contains("two pieces"));
}

/// The blocks from measures are bases like any other: every function takes them too.
#[test]
fn every_kind_works_on_the_blocks_from_measures() {
    for base in ["block", "blockLarge", "blockJeans", "blockPleated", "blockWide", "blockShort"] {
        let parts = made(base, &[]).parts;
        let pieces: Vec<Piece> =
            parts.iter().map(|p| Piece { outline: p.outline.clone(), inner: p.lines.iter().map(|d| d.line.clone()).collect() }).collect();
        // Only one seam of a leg can be read as the inner one.
        let inner = |p: &Piece| {
            let all: Vec<usize> = (0..seams(&p.outline).len()).filter(|s| Leg::read(p, *s).is_ok()).collect();
            assert_eq!(all.len(), 1, "{base}");
            all[0]
        };
        // Straps are made from a bodice alone.
        let on_legs = |k: &&Kind| !WHOLE.contains(&k.key) && k.asks.first().is_some_and(|a| !a.label.starts_with("Shoulder"));
        for k in group().kinds.iter().filter(on_legs) {
            let first = usize::from(k.asks[0].label.contains("back"));
            let bodies = [front(), back()];
            let of = |i: usize| {
                if i < 2 { (&pieces[i], inner(&pieces[i])) } else { (&bodies[i - 2], seam_between(&bodies[i - 2], (22.0, 43.0), (0.0, 43.0))) }
            };
            let all: Vec<(&Piece, [usize; 1])> = (first..first + k.asks.len()).map(of).map(|(p, s)| (p, [s])).collect();
            let refs: Vec<(&Piece, &[usize])> = all.iter().map(|(p, s)| (*p, &s[..])).collect();
            let input = input(&refs);
            match work(k.key, &[], &input) {
                Ok(o) => whole(&format!("{} on {base}", k.key), &o, &input),
                // Shorts have no knee, no leg below a zip or a pocket, and no room for a high turn-up.
                Err(_) if base == "blockShort" && ["hemPleats", "foldPocket", "sideInset", "zipOff", "bentKnee", "openTurnUp"].contains(&k.key) => {}
                // No dart to take away, or no knee.
                Err(e) => assert!(["noDart", "flared", "legLength"].contains(&k.key), "{} on {base}: {e}", k.key),
            }
        }
    }
}

/// A notch goes along with the edge it is on.
#[test]
fn a_notch_stays_on_its_seam() {
    let k = group().kind("legWidth").unwrap();
    let mut input = clicked(k, lies()[0], |p| p);
    let notch = Point::new(-11.5, 60.0);
    input.pieces[0].notches = vec![notch];
    let o = work("legWidth", &[], &input).unwrap();
    let c = &o.changes[0];
    let by = c.moved.iter().find(|(l, by)| schnitt_kern::shape::inside(&l.turned(by.inverse()).to_path(), notch)).unwrap().1;
    let line = c.outline.as_ref().unwrap();
    assert!(line.nearest(by * notch).unwrap().distance < NEAR && (by * notch).distance(notch) > 0.5);
    near((by * notch).y, notch.y);
}

//! Folds, waistbands, straps and pockets of trousers on invented pieces.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::allowance::keep::{Given as Seamed, by_segment, first};
use schnitt_kern::book::*;
use schnitt_kern::measure::{length, seams};
use schnitt_kern::shape::{backwards, crosses_itself, inside};
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
use bodies::*;
#[path = "book/show.rs"]
mod show;

const NEAR: f64 = 1e-3;
type Seam = ((f64, f64), (f64, f64));
const FRONT_INNER: Seam = ((16.0, 26.5), (10.5, 104.0));
const BACK_INNER: Seam = ((21.0, 27.3), (12.0, 104.0));

/// Unturned, mirrored, a quarter, a half and an odd turn, each also with its outline the other way round.
fn lies() -> Vec<(Affine, bool)> {
    let mirrored = Affine::scale_non_uniform(-1.0, 1.0);
    let turned = |d: f64| Affine::translate((31.0, -12.0)) * Affine::rotate(d.to_radians());
    [Affine::IDENTITY, mirrored, turned(90.0), turned(180.0), turned(74.0), turned(74.0) * mirrored]
        .into_iter()
        .flat_map(|a| [(a, false), (a, true)])
        .collect()
}

fn laid(p: &Piece, (by, against): (Affine, bool)) -> Piece {
    let outline = p.outline.turned(by);
    let outline = if against { backwards(&outline) } else { outline };
    Piece { outline, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
}

fn clicked(all: &[(Piece, Seam)], lie: (Affine, bool)) -> Input {
    let laid: Vec<(Piece, [usize; 1])> = all
        .iter()
        .map(|(p, (a, b))| {
            let p = laid(p, lie);
            let on = |(x, y): (f64, f64)| {
                let q = lie.0 * Point::new(x, y);
                (q.x, q.y)
            };
            let seam = seam_between(&p, on(*a), on(*b));
            (p, [seam])
        })
        .collect();
    let refs: Vec<(&Piece, &[usize])> = laid.iter().map(|(p, s)| (p, &s[..])).collect();
    let mut i = input(&refs);
    i.pieces.iter_mut().for_each(|g| g.up = Some(lie.0 * Point::new(0.0, -1.0) - lie.0 * Point::ZERO));
    i
}

fn work(key: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let group = Group::of("trousers").unwrap();
    let k = group.kind(key).unwrap();
    let mut values = Values::default();
    set.iter().for_each(|(name, v)| values.set(k.field(name).unwrap_or_else(|| panic!("{name}")), *v));
    group.work(k, &values, input)
}

fn said(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).ok_or_else(|| format!("{label} in {:?}", o.says)).unwrap().value
}

#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < NEAR, "{a} is not {b}");
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts
        .iter()
        .find(|p| p.name.contains(name))
        .ok_or_else(|| format!("{name} in {:?}", o.parts.iter().map(|p| &p.name).collect::<Vec<_>>()))
        .unwrap()
}

/// A whole outline with its segments accounted for, and all its lines and notches on it.
fn sound(what: &str, line: &Line, from: Option<&[Option<usize>]>, lines: &[&Line], notches: &[Point]) {
    assert!(line.closed && !crosses_itself(line), "{what} crosses itself");
    assert!(line.nodes.iter().all(|n| n.p.is_finite()), "{what}");
    assert!(from.is_none_or(|f| f.len() == line.segments()), "{what}");
    let short = seams(line).iter().map(|s| s.length).fold(f64::INFINITY, f64::min);
    assert!(short > 0.05, "{what} has a seam of {short}");
    let edge = |p: Point| line.nearest(p).is_some_and(|n| n.distance < 0.06) || inside(&line.to_path(), p);
    for l in lines {
        assert!(l.nodes.iter().all(|n| edge(n.p)), "{what} {l:?}");
    }
    assert!(notches.iter().all(|p| line.nearest(*p).is_some_and(|n| n.distance < 0.05)), "{what} {notches:?}");
}

fn whole(key: &str, o: &Outcome, input: &Input) {
    assert!(!o.changes.is_empty() || !o.parts.is_empty(), "{key}");
    for c in &o.changes {
        let old = &input.pieces[c.piece].piece;
        let line = c.outline.as_ref().unwrap_or(&old.outline);
        let from = c.outline.as_ref().map(|_| &c.segments[..]);
        let mut lines: Vec<&Line> = c.inner.iter().flatten().map(|i| &i.line).collect();
        lines.extend(c.lines.iter().map(|d| &d.line));
        sound(&format!("{key}, piece {}", c.piece), line, from, &lines, &c.notches);
        assert!(c.segments.iter().flatten().all(|s| *s < old.outline.segments()), "{key}");
    }
    for p in &o.parts {
        let what = format!("{key} {}", p.name);
        assert!(p.count > 0 && p.grain.is_some_and(|(at, way)| way.hypot() > 0.5 && inside(&p.outline.to_path(), at)), "{what}");
        let lines: Vec<&Line> = p.lines.iter().map(|d| &d.line).collect();
        sound(&what, &p.outline, p.from.as_ref().map(|(_, f)| &f[..]), &lines, &p.notches);
    }
    assert!(o.says.iter().all(|s| s.value.is_finite()), "{key}");
}

/// The outcome for unturned pieces, after a look at all the ways they can lie: the numbers and sizes are the same.
#[track_caller]
fn everywhere(key: &str, set: &[(&str, f64)], all: &[(Piece, Seam)]) -> Outcome {
    let sizes = |o: &Outcome| -> Vec<f64> {
        let lines = o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline));
        lines.flat_map(|l| [l.signed_area().abs(), length(l)]).chain(o.says.iter().map(|s| s.value)).collect()
    };
    let mut first: Option<Outcome> = None;
    for lie in lies() {
        let input = clicked(all, lie);
        let o = work(key, set, &input).unwrap_or_else(|e| panic!("{key} {set:?}: {e}"));
        whole(key, &o, &input);
        if let Some(f) = &first {
            let (a, b) = (sizes(f), sizes(&o));
            assert_eq!(a.len(), b.len(), "{key}");
            a.iter().zip(&b).for_each(|(a, b)| assert!((a - b).abs() < 0.01, "{key} {set:?} {a} {b}"));
        } else {
            let name = set.iter().fold(key.to_owned(), |n, (k, v)| format!("{n}_{k}{v}"));
            show::show(&name, &input, &o);
            first = Some(o);
        }
    }
    first.unwrap()
}

fn fronts() -> Vec<(Piece, Seam)> {
    vec![(front_trousers(), FRONT_INNER)]
}

fn backs() -> Vec<(Piece, Seam)> {
    vec![(back_trousers(), BACK_INNER)]
}

fn both() -> Vec<(Piece, Seam)> {
    vec![(front_trousers(), FRONT_INNER), (back_trousers(), BACK_INNER)]
}

#[test]
fn the_front_reaches_over_the_centre() {
    let o = everywhere("diagonalFold", &[], &fronts());
    near(said(&o, "Slanted edge"), said(&o, "Slanted edge of the piece under it"));
    near(said(&o, "Waist over the centre"), 7.5);
}

#[test]
fn a_fold_runs_from_the_waist_to_the_side() {
    for band in [4.0, 0.0] {
        let o = everywhere("diagonalFold", &[("run", 1.0), ("band", band)], &fronts());
        near(said(&o, "Waist before, front"), said(&o, "Waist with the fold laid"));
        near(said(&o, "Side seam before"), said(&o, "Side seam up to the waist"));
    }
}

#[test]
fn pleats_open_at_the_hem_and_keep_the_seams() {
    let o = everywhere("hemPleats", &[], &both());
    for side in ["front", "back"] {
        near(said(&o, &format!("Hem before, {side}")), said(&o, &format!("Hem with the pleat laid, {side}")));
    }
    for shift in [0.0, 1.0] {
        let o = everywhere("hemPleats", &[("pleat", 1.0), ("shift", shift)], &both());
        let [f, b] = ["front", "back"].map(|s| said(&o, &format!("Seam below the top of the fan, {s}")));
        near(f, b);
        let open = ["front", "back"].map(|s| said(&o, &format!("Hem with the fan open, {s}")));
        assert!((open[0] + open[1] - 21.0 - 24.0 - 20.0).abs() < 0.05, "{open:?}");
    }
    everywhere("hemPleats", &[], &fronts());
}

#[test]
fn pockets_across_the_darts_are_straight_once_they_are_sewn() {
    let o = everywhere("dartPocket", &[], &backs());
    near(said(&o, "Opening once the darts are sewn"), said(&o, "Length of the welts"));
    let o = everywhere("bentWelt", &[], &backs());
    near(said(&o, "Opening once the darts are sewn"), said(&o, "Length of the welt"));
}

#[test]
fn pockets_in_a_fold_or_a_dart_leave_the_waist_as_it_was() {
    let o = everywhere("foldPocket", &[], &fronts());
    near(said(&o, "Waist before, front"), said(&o, "Waist of the front and the hip piece"));
    near(said(&o, "Opening on the front"), said(&o, "Length of the welt"));
    let o = everywhere("levelPocket", &[], &fronts());
    near(said(&o, "Waist before, front"), said(&o, "Waist of the front and the side piece"));
    assert!(said(&o, "Opening on the front") > said(&o, "Opening on the side piece"));
}

#[test]
fn a_band_below_the_waist_fits_the_trousers_under_it() {
    let o = everywhere("doubleBand", &[], &both());
    for side in ["front", "back"] {
        near(said(&o, &format!("Lower edge of the band, {side}")), said(&o, &format!("Trousers under it, {side}")));
    }
}

#[test]
fn the_elastic_is_as_long_as_the_band_it_stands_for() {
    let o = everywhere("sideElastic", &[], &both());
    near(said(&o, "Casing, each side"), 2.0 * said(&o, "Elastic, each side"));
    near(said(&o, "Lower edge of the back band"), said(&o, "Edge of the back it is sewn to"));
}

#[test]
fn the_side_piece_joins_both_sides_without_a_seam() {
    let o = everywhere("sideInset", &[], &both());
    for side in ["front", "back"] {
        let stretch = said(&o, &format!("Stretch the side piece at the knee, {side}"));
        near(said(&o, &format!("Curved seam, {side}")), said(&o, &format!("Side piece along it, {side}")) + stretch);
        assert!(stretch > 0.0 && stretch < 2.0, "{side} {stretch}");
    }
    // Both legs of the dart at its top are without an allowance, as those of every dart.
    let p = part(&o, "Seitenteil ohne Seitennaht");
    let (piece, from) = p.from.clone().unwrap();
    let was = [front_trousers(), back_trousers()][piece].outline.clone();
    let given: Vec<Seamed> = seams(&was).iter().map(|s| Seamed::new(1.0, false, s.length)).collect();
    let from: Vec<usize> = from.iter().map(|f| f.unwrap_or(usize::MAX)).collect();
    let bare = |g: &[Seamed]| g.iter().filter(|g| g.width == 0.0).count();
    assert_eq!((bare(&first(&p.outline)), bare(&by_segment((&was, &given), &p.outline, &from))), (2, 2));
}

#[test]
fn a_strip_is_as_long_as_its_seam() {
    for set in [&[][..], &[("other", 1.0), ("straight", 0.0)], &[("high", 3.0)]] {
        let o = everywhere("trimStrip", set, &fronts());
        near(said(&o, "Seam on the piece"), said(&o, "Edge of the strip that is sewn in"));
        let long = seams(&part(&o, "Zierstreifen").outline).iter().filter(|s| (s.length - said(&o, "Seam on the piece")).abs() < NEAR).count();
        assert!(long > 0);
    }
}

#[test]
fn one_front_gets_more_room_and_keeps_its_inner_seam() {
    let o = everywhere("roomierFront", &[], &fronts());
    near(said(&o, "Inner seam before"), said(&o, "Inner seam of the roomier front"));
    let area = part(&o, "Vorderhose links").outline.signed_area().abs() - front_trousers().outline.signed_area().abs();
    assert!(area > 20.0 && o.changes.is_empty(), "{area}");
}

#[test]
fn a_buttoned_strip_fills_its_opening() {
    let o = everywhere("buttonStrip", &[], &fronts());
    near(said(&o, "Waist before, front"), said(&o, "Waist with the strip in place"));
    near(said(&o, "Edge of the opening"), said(&o, "Length of the strip"));
}

fn bodies() -> Vec<(Piece, Seam)> {
    let shoulder = ((7.0, 0.0), (19.0, 4.0));
    vec![(back(), shoulder), (front(), shoulder)]
}

#[test]
fn straps_meet_at_the_back() {
    let o = everywhere("backStraps", &[], &bodies());
    near(said(&o, "End of the strap at the back"), said(&o, "Edge of the triangle"));
    near(said(&o, "Strap at the shoulder, front"), said(&o, "Strap at the shoulder, back"));
    let o = everywhere("backStraps", &[("ends", 1.0)], &bodies());
    near(said(&o, "Strap at the shoulder, front"), said(&o, "Strap at the shoulder, back"));
}

#[test]
fn the_hammer_loop_is_one_straight_strap_when_it_is_laid_open() {
    let o = everywhere("hammerLoop", &[], &backs());
    near(said(&o, "Length of the finished loop along its outer edge") + 2.0, said(&o, "Length of the piece along its fold"));
}

#[test]
fn a_draped_front_fits_its_yoke_and_the_back() {
    let o = everywhere("drapedYoke", &[], &both());
    near(said(&o, "Waist before, front and back"), said(&o, "Waist now, front and back"));
    near(said(&o, "Lower edge of the yoke"), said(&o, "Edge under it with the folds laid"));
    let seam = |p: &Piece, a, b| seams(&p.outline)[seam_between(p, a, b)].length;
    let before = seam(&back_trousers(), (-12.0, -0.5), (-12.0, 104.0)) - seam(&front_trousers(), (-11.0, 0.0), (-10.5, 104.0));
    near(said(&o, "Side seam, back") - said(&o, "Side seam, front"), before);
}

/// The lengths of the seams front and back have in common.
fn seams_of(o: &Outcome) -> [f64; 4] {
    ["Side seam, front", "Side seam, back", "Inner seam, front", "Inner seam, back"].map(|l| said(o, l))
}

fn legs(o: &Outcome) -> [schnitt_kern::trousers::Leg; 2] {
    [0, 1].map(|i| leg_of(o, i))
}

/// The leg that a change leaves, read by the only seam that can be its inner one.
fn leg_of(o: &Outcome, i: usize) -> schnitt_kern::trousers::Leg {
    let c = &o.changes[i];
    let p = Piece { outline: c.outline.clone().unwrap(), inner: c.inner.iter().flatten().map(|i| i.line.clone()).collect() };
    (0..seams(&p.outline).len()).find_map(|s| schnitt_kern::trousers::Leg::read(&p, s).ok()).unwrap()
}

#[test]
fn a_leg_that_flares_on_a_circle_keeps_its_seams() {
    let before = everywhere("flared", &[("takenIn", 0.0), ("out", 0.5), ("even", 1.0)], &both());
    let o = everywhere("flared", &[("takenIn", 1.5), ("out", 4.0), ("even", 1.0)], &both());
    seams_of(&before).iter().zip(seams_of(&o)).for_each(|(a, b)| near(*a, b));
    assert!(said(&o, "Leg at the hem") > said(&o, "Leg at the hem before") + 14.0);
}

#[test]
fn a_slanted_side_seam_leaves_the_leg_as_wide() {
    let even = everywhere("moveSeams", &[("side", 0.0)], &both());
    let o = everywhere("moveSeams", &[("how", 1.0)], &both());
    near(said(&o, "Waist before, front and back"), said(&o, "Waist now, front and back"));
    let [f, b, ..] = seams_of(&o);
    let [f0, b0, ..] = seams_of(&even);
    near(b - f, b0 - f0);
    let (old, new) = (legs(&even), legs(&o));
    for y in [15.0, 22.0, 30.0, 60.0] {
        let wide = |l: &[schnitt_kern::trousers::Leg; 2]| l[0].wide(y) + l[1].wide(y);
        assert!((wide(&old) - wide(&new)).abs() < 0.15, "{y}: {} {}", wide(&old), wide(&new));
    }
}

#[test]
fn a_dart_goes_into_the_long_seams() {
    let even = everywhere("moveSeams", &[("side", 0.0)], &both());
    let o = everywhere("noDart", &[("how", 1.0)], &both());
    let sum = |what: &str| said(&o, &format!("{what}, front")) + said(&o, &format!("{what}, back"));
    near(sum("Waist before"), sum("Upper edge"));
    seams_of(&even).iter().zip(seams_of(&o)).for_each(|(a, b)| near(*a, b));
    assert!(legs(&o)[0].darts().is_empty() && said(&o, "Hip, front and back") < said(&o, "Hip before, front and back"));
}

#[test]
fn a_pleat_beside_the_crease_leaves_the_dart_behind() {
    let set = [("count", 1.0), ("dart", 0.0), ("hem", 1.0), ("deep", 4.0), ("beside", 4.0), ("stitched", 35.0)];
    let o = everywhere("pleats", &set, &backs());
    near(said(&o, "Leg at the hem, front") - 24.0, 4.0);
    let stitched = o.changes[0].lines.iter().filter(|d| d.name == "Steppnaht").map(|d| length(&d.line));
    stitched.for_each(|l| assert!((l - 35.0).abs() < 0.5, "{l}"));
}

#[test]
fn a_turn_up_can_be_a_strip_of_its_own() {
    let o = everywhere("legTurnUp", &[("own", 1.0)], &both());
    for side in ["front", "back"] {
        near(said(&o, &format!("Hem, {side}")), said(&o, &format!("Turn-up, {side}")));
    }
    assert!(o.changes.is_empty() && o.parts.len() == 2);
}

#[test]
fn a_curved_yoke_takes_its_dart_off_at_both_seams() {
    let set = [("side", 9.0), ("centre", 3.0), ("bow", 1.5), ("share", 50.0)];
    let o = everywhere("yoke", &set, &backs());
    near(said(&o, "Lower edge of the yoke"), said(&o, "Edge of the back it is sewn to"));
    assert!((said(&o, "Waist before, back") - said(&o, "Upper edge of the yoke")).abs() < 0.1);
    near(said(&o, "Side seam before"), said(&o, "Side seam of back and yoke"));
    near(said(&o, "Taken off at the side"), said(&o, "Taken off at the centre"));
}

#[test]
fn a_seat_gets_longer_or_shorter_below_the_dart() {
    let dart = |o: &Outcome| said(o, "Darts") - said(o, "Darts before");
    let full = everywhere("fullSeat", &[("cut", 1.0)], &backs());
    let flat = everywhere("flatSeat", &[("cut", 1.0)], &backs());
    for o in [&full, &flat] {
        near(said(o, "Side seam before"), said(o, "Side seam"));
        near(said(o, "Waist before"), said(o, "Waist"));
    }
    assert!(dart(&full) > 0.0 && dart(&flat) < -0.5, "{} {}", dart(&full), dart(&flat));
    assert!((said(&full, "Centre seam") - said(&full, "Centre seam before") - 1.0).abs() < 0.05);
    let less = said(&flat, "Centre seam before") - said(&flat, "Centre seam");
    assert!(less > 0.05 && less < 1.0, "{less}");
}

#[test]
fn a_yoke_all_around_fits_what_is_under_it() {
    let around = [("before", 5.0), ("behind", 5.0)];
    for set in [&around[..], &[("before", 0.0), ("behind", 0.0)], &[("before", 0.0)], &[("behind", 0.0)]] {
        let o = everywhere("yokeAround", set, &both());
        for side in ["front", "back"] {
            near(said(&o, &format!("Lower edge of the yoke, {side}")), said(&o, &format!("Trousers under it, {side}")));
        }
        assert!(legs(&o).iter().all(|l| l.darts().is_empty()));
        assert_eq!(o.parts.len(), if set[0].1 + set.get(1).map_or(5.0, |s| s.1) > 0.0 { 3 } else { 2 });
        if o.parts.len() == 3 {
            let wide: f64 = set.iter().map(|s| s.1).sum::<f64>() + if set.len() == 1 { 5.0 } else { 0.0 };
            near(said(&o, "Lower edge of the side piece"), wide);
        }
    }
}

#[test]
fn leggings_get_room_for_a_belly() {
    let made = |set: &[(&str, f64)]| everywhere("leggings", set, &[]);
    let body = [("hip", 122.0), ("calf", 42.5), ("ankle", 28.5), ("rise", 28.5), ("stretch", 15.0)];
    let plain = made(&body);
    let under = made(&[("figure", 2.0)]);
    let wide = [100.0, 124.0, 134.0].map(|w| made(&[("figure", 1.0), ("waist", w)]));
    let edge = |o: &Outcome| said(o, "Upper edge of one leg");
    assert!(edge(&under) < edge(&wide[0]) && edge(&wide[0]) < edge(&wide[1]) && edge(&wide[1]) < edge(&wide[2]));
    assert!(said(&wide[1], "Centre seam, front") > said(&under, "Centre seam, front") + 2.0);
    for o in wide.iter().chain([&plain, &under]) {
        near(said(o, "Inner seam, front"), said(o, "Inner seam, back"));
    }
}

/// A dart that is drawn as a line does what one cut out of the edge does.
#[test]
fn a_drawn_dart_counts_like_one_that_is_cut_out() {
    let sets: [(&str, &[(&str, f64)]); 15] = [
        ("diagonalFold", &[]),
        ("diagonalFold", &[("run", 1.0)]),
        ("drapedYoke", &[]),
        ("dartPocket", &[]),
        ("bentWelt", &[]),
        ("foldPocket", &[]),
        ("levelPocket", &[]),
        ("doubleBand", &[]),
        ("sideElastic", &[]),
        ("yokeAround", &[]),
        ("moveSeams", &[("how", 1.0)]),
        ("noDart", &[("how", 1.0)]),
        ("fullSeat", &[("cut", 1.0)]),
        ("flatSeat", &[("cut", 1.0), ("over", 0.5)]),
        ("yoke", &[("bow", 1.0), ("centre", 5.0)]),
    ];
    let lie = lies()[0];
    for (key, set) in sets {
        let asks = &Group::of("trousers").unwrap().kind(key).unwrap().asks;
        let all = if asks.len() == 2 {
            both()
        } else if asks[0].label.contains("back") {
            backs()
        } else {
            fronts()
        };
        let drawn: Vec<(Piece, Seam)> = all.iter().map(|(p, s)| (dart_drawn(p.clone()), *s)).collect();
        let made = |all: &[(Piece, Seam)]| {
            let input = clicked(all, lie);
            let o = work(key, set, &input).unwrap_or_else(|e| panic!("{key} {set:?}: {e}"));
            whole(key, &o, &input);
            o.says.iter().map(|s| s.value).collect::<Vec<_>>()
        };
        made(&all).iter().zip(made(&drawn)).for_each(|(a, b)| assert!((a - b).abs() < 0.02, "{key} {set:?}: {a} {b}"));
    }
}

#[test]
fn straps_are_told_from_the_shoulder_alone() {
    let (b, f) = (back(), front());
    let clicked = |seam: usize| input(&[(&b, &[seam]), (&f, &[SHOULDER])]);
    assert!(work("backStraps", &[], &clicked(SHOULDER)).is_ok());
    assert!(work("backStraps", &[], &clicked(NECK)).is_err());
}

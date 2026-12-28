//! The skirts: every function with every choice, on the block from measures and on an invented skirt, each
//! as it lies, mirrored, turned and drawn the other way round.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurveArclen, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{length, place_on, seams};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Node, Piece};

const SAME: f64 = 1e-3;

fn group() -> &'static Group {
    Group::of("skirts").unwrap()
}

fn values(k: &Kind, set: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    for (key, to) in set {
        v.set(k.field(key).unwrap(), *to);
    }
    v
}

/// Front and back of the block, with two darts behind.
fn block() -> [Piece; 2] {
    let k = group().kind("block").unwrap();
    let made = group().work(k, &values(k, &[("darts", 2.0)]), &Input::default()).unwrap();
    let piece = |p: &Part| Piece { outline: p.outline.clone(), inner: p.lines.iter().map(|d| d.line.clone()).collect() };
    [piece(&made.parts[0]), piece(&made.parts[1])]
}

/// An invented flared skirt without darts.
fn flared() -> [Piece; 2] {
    let one = |low: f64| {
        let nodes = vec![
            Node::new((0.0, low), (0.0, low), (7.0, low)),
            Node::new((20.0, -1.5), (14.0, low - 0.5), (22.5, 4.0)),
            Node::new((26.0, 19.0), (24.5, 12.0), (26.0, 19.0)),
            Node::new((33.0, 58.0), (33.0, 58.0), (22.0, 60.5)),
            Node::new((0.0, 61.5), (12.0, 61.5), (0.0, 61.5)),
        ];
        Piece { outline: Line { nodes, closed: true }, inner: vec![Line::polyline([(0.0, 21.0), (26.3, 21.0)])] }
    };
    [one(1.5), one(0.5)]
}

/// How the pieces lie: as drawn, or turned, mirrored, and with their points the other way round.
const POSES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

fn posed((flip, back): (bool, bool)) -> Affine {
    let turn = if flip || back { Affine::translate((30.0, -12.0)) * Affine::rotate(0.7) } else { Affine::IDENTITY };
    if flip { turn * Affine::FLIP_X } else { turn }
}

/// The skirt lying in `pose`, with the waists the function asks for clicked at the centre.
fn input(k: &Kind, skirt: &[Piece; 2], pose: (bool, bool)) -> Input {
    let to = posed(pose);
    let lie = |p: &Piece| {
        let outline = p.outline.turned(to);
        Piece { outline: if pose.1 { backwards(&outline) } else { outline }, inner: p.inner.iter().map(|l| l.turned(to)).collect() }
    };
    let pieces: Vec<Given> = skirt.iter().map(|p| Given { piece: lie(p), notches: vec![], up: None }).collect();
    let waist = |a: &Ask| {
        let piece = usize::from(a.label.contains("back"));
        let (of, near) = (&pieces[piece].piece.outline, to * Point::new(4.0, -20.0));
        let all = seams(of);
        // The one whose middle is nearest to a place above the waist.
        let off = |i: usize| place_on(of, &all[i], 0.5 * all[i].length).distance(near);
        let seam = (0..all.len()).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
        vec![Taken { piece, seam, at: near, line: None }]
    };
    let taken = k.asks.iter().map(waist).collect();
    Input { pieces, taken }
}

/// What a function makes of the skirt, once it is sure that every piece is whole, and the same in every pose.
fn made(key: &str, skirt: &[Piece; 2], set: &[(&str, f64)]) -> Result<Outcome, String> {
    let k = group().kind(key).unwrap();
    let v = values(k, set);
    let results = POSES.map(|pose| group().work(k, &v, &input(k, skirt, pose)));
    let [first, others @ ..] = results;
    for (other, pose) in others.iter().zip(&POSES[1..]) {
        match (&first, other) {
            (Err(a), Err(b)) => assert_eq!(a, b),
            (Ok(a), Ok(b)) => alike(a, b, &format!("{key} {set:?} {pose:?}")),
            (a, b) => assert!(a.is_ok() == b.is_ok(), "{key} {set:?} {pose:?}: {:?} {:?}", a.as_ref().err(), b.as_ref().err()),
        }
    }
    if let Ok(o) = &first {
        whole(o, skirt, &format!("{key} {set:?}"));
    }
    first
}

fn alike(a: &Outcome, b: &Outcome, told: &str) {
    assert_eq!(a.notes, b.notes, "{told}");
    assert_eq!(a.says.len(), b.says.len(), "{told}");
    for (x, y) in a.says.iter().zip(&b.says) {
        assert!(x.label == y.label && (x.value - y.value).abs() < SAME, "{told}: {} {} {}", x.label, x.value, y.value);
    }
    let sizes = |o: &Outcome| outlines(o).iter().map(|(n, l, _)| (n.clone(), area(l), length(l))).collect::<Vec<_>>();
    let (x, y) = (sizes(a), sizes(b));
    assert_eq!(x.len(), y.len(), "{told}");
    for (x, y) in x.iter().zip(&y) {
        assert!(x.0 == y.0 && (x.1 - y.1).abs() < 0.05 && (x.2 - y.2).abs() < 0.01, "{told}: {x:?} {y:?}");
    }
}

type Shown = (String, Line, Option<(usize, Vec<Option<usize>>)>);

fn outlines(o: &Outcome) -> Vec<Shown> {
    let changed = o.changes.iter().filter_map(|c| Some((format!("piece {}", c.piece), c.outline.clone()?, Some((c.piece, c.segments.clone())))));
    changed.chain(o.parts.iter().map(|p| (p.name.clone(), p.outline.clone(), p.from.clone()))).collect()
}

fn whole(o: &Outcome, skirt: &[Piece; 2], told: &str) {
    assert!(!o.says.is_empty(), "{told}");
    assert!(o.says.iter().all(|s| s.value.is_finite()), "{told}");
    for (name, l, from) in outlines(o) {
        assert!(l.closed && area(&l) > 1.0 && !crosses_itself(&l), "{told} {name}");
        if let Some((piece, segments)) = from {
            assert_eq!(segments.len(), l.segments(), "{told} {name}");
            assert!(segments.iter().flatten().all(|s| *s < skirt[piece].outline.segments()), "{told} {name}");
        }
    }
    assert!(o.parts.iter().all(|p| p.count > 0), "{told}");
}

fn area(l: &Line) -> f64 {
    l.to_path().area().abs()
}

fn said(o: &Outcome, label: &str) -> f64 {
    let found = o.says.iter().find(|s| s.label == label);
    assert!(found.is_some(), "{label}: {:?}", o.says);
    found.unwrap().value
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    let found = o.parts.iter().find(|p| p.name == name);
    assert!(found.is_some(), "{name}");
    found.unwrap()
}

/// The outline of the clicked piece as the function leaves it.
fn changed(o: &Outcome, piece: usize) -> &Line {
    o.changes.iter().find(|c| c.piece == piece).unwrap().outline.as_ref().unwrap()
}

/// How long the edges of a part are that the piece did not have.
fn fresh(p: &Part) -> f64 {
    let from = &p.from.as_ref().unwrap().1;
    p.outline.iter_segments().zip(from).filter(|(_, f)| f.is_none()).map(|(s, _)| s.arclen(1e-7)).sum()
}

fn same(a: f64, b: f64, told: &str) {
    assert!((a - b).abs() < SAME, "{told}: {a} {b}");
}

/// Waist all round and side seams of the skirt before anything is done to it.
fn before(skirt: &[Piece; 2]) -> [f64; 3] {
    let o = made("length", skirt, &[("longer", 0.0), ("out", 0.0)]).unwrap();
    ["Waist, all round", "Side seam, front", "Side seam, back"].map(|l| said(&o, l))
}

fn sides(o: &Outcome) -> [f64; 2] {
    ["Side seam, front", "Side seam, back"].map(|l| said(o, l))
}

/// Everything, with each of its choices and otherwise the values it starts with.
#[test]
fn every_function_makes_whole_pieces_in_every_pose() {
    let skirt = block();
    for k in &group().kinds {
        let mut runs: Vec<Vec<(&str, f64)>> = vec![vec![]];
        for f in &k.fields {
            let n = match &f.entry {
                Entry::Choice(c) => c.len(),
                Entry::Tick(_) => 2,
                _ => continue,
            };
            runs = runs.iter().flat_map(|r| (0..n).map(|c| [r.as_slice(), &[(f.key, c as f64)]].concat())).collect();
        }
        for r in runs {
            let o = made(k.key, &skirt, &r).unwrap_or_else(|e| panic!("{} {r:?}: {e}", k.key));
            assert!(!o.parts.is_empty() || !o.changes.is_empty(), "{}", k.key);
        }
    }
}

/// A skirt without darts can be worked on too, or it is said what is missing.
#[test]
fn a_flared_skirt_without_darts_is_read_as_well() {
    let skirt = flared();
    let [waist, front, back] = before(&skirt);
    for key in ["length", "flare", "gores", "corselet", "yoke", "highWaist", "faced", "wrap", "wrapLook", "vent", "lining", "gathered", "hem"] {
        let o = made(key, &skirt, &[]).unwrap_or_else(|e| panic!("{key}: {e}"));
        if key == "flare" || key == "gores" {
            same(said(&o, "Waist, all round"), waist, key);
        }
        if key == "flare" || key == "gathered" {
            sides(&o).into_iter().zip([front, back]).for_each(|(a, b)| same(a, b, key));
        }
    }
    assert!(made("tulip", &skirt, &[]).unwrap_err().contains("no dart"));
    assert!(made("flare", &skirt, &[("how", 1.0)]).unwrap_err().contains("no dart"));
}

#[test]
fn the_block_has_the_measures_it_was_drawn_from() {
    let k = group().kind("block").unwrap();
    for (waist, hip) in [(60.0, 86.0), (62.0, 96.0), (76.0, 100.0), (84.0, 98.0), (104.0, 124.0), (130.0, 142.0)] {
        for shaped in [0.0, 1.0] {
            let set = [("waist", waist), ("hip", hip), ("shaped", shaped), ("waistEase", 1.5), ("hipEase", 2.0)];
            let o = made("block", &block(), &set).unwrap();
            same(said(&o, "Waist, all round"), waist + 3.0, "waist");
            same(said(&o, "Hip, all round"), hip + 4.0, "hip");
            let [a, b] = sides(&o);
            same(a, b, "sides");
        }
    }
    assert!(group().work(k, &values(k, &[("waist", 120.0), ("hip", 100.0)]), &Input::default()).is_err());
}

#[test]
fn closing_darts_flares_the_hem_and_leaves_waist_side_and_centre() {
    let skirt = block();
    let [waist, side, _] = before(&skirt);
    for set in [vec![], vec![("cuts", 1.0)], vec![("how", 1.0)], vec![("how", 1.0), ("cuts", 1.0)]] {
        let o = made("flare", &skirt, &set).unwrap();
        same(said(&o, "Waist, all round"), waist, "waist");
        sides(&o).into_iter().for_each(|s| same(s, side, "side"));
        for (i, p) in skirt.iter().enumerate() {
            assert!(area(changed(&o, i)) > area(&p.outline));
            // The centre stays where it is.
            let ends = [Point::new(0.0, 61.5), p.outline.nodes[0].p];
            assert!(ends.iter().all(|e| changed(&o, i).nodes.iter().any(|n| n.p.distance(*e) < SAME)), "{set:?} {i}");
        }
        if set.contains(&("how", 1.0)) {
            same(said(&o, "Left of the darts, front"), 0.0, "front dart");
        }
    }
    // Every cut opens the hem by so much, on four halves.
    let hem = |open: f64| said(&made("flare", &skirt, &[("open", open)]).unwrap(), "Hem, all round");
    assert!(hem(6.0) > hem(3.0) + 4.0 * 2.0);
}

#[test]
fn a_gathered_skirt_is_wider_at_the_waist_and_fits_the_old_one() {
    let skirt = block();
    let [waist, side, _] = before(&skirt);
    for cuts in [0.0, 1.0] {
        let o = made("gathered", &skirt, &[("cuts", cuts)]).unwrap();
        same(said(&o, "Gather the waist to"), waist, "gathers");
        assert!(said(&o, "Waist, all round") > waist + 4.0 * 7.0 * (cuts + 1.0) - 1.0);
        sides(&o).into_iter().for_each(|s| same(s, side, "side"));
    }
}

#[test]
fn a_tulip_has_its_folds_at_the_waist_and_sides_that_match() {
    let skirt = block();
    let o = made("tulip", &skirt, &[]).unwrap();
    let front = part(&o, "Vorderrock");
    assert!(area(&front.outline) > area(&skirt[0].outline));
    assert_eq!(front.lines.iter().filter(|l| l.look == Look::Arrow).count(), 2);
    let [a, b] = sides(&o);
    same(a, b, "sides");
    same(said(&o, "Waist, all round"), before(&skirt)[0], "waist");
}

#[test]
fn length_and_hem_change_only_what_they_name() {
    let skirt = block();
    let [waist, side, _] = before(&skirt);
    let o = made("length", &skirt, &[("longer", 12.0), ("out", 3.0)]).unwrap();
    same(said(&o, "Waist, all round"), waist, "waist");
    same(said(&o, "Length at the centre"), said(&made("length", &skirt, &[("longer", 0.0)]).unwrap(), "Length at the centre") + 12.0, "length");
    let [a, b] = sides(&o);
    same(a, b, "sides");
    same(a, side + 12.0, "side");
    for form in 0..2 {
        let o = made("hem", &skirt, &[("form", f64::from(form))]).unwrap();
        same(said(&o, "Waist, all round"), waist, "waist");
        sides(&o).into_iter().for_each(|s| same(s, side + 15.0 * f64::from(form), "side"));
    }
    let o = made("hem", &skirt, &[("form", 2.0)]).unwrap();
    same(said(&o, "Longer side seam, front"), said(&o, "Longer side seam, back"), "long side");
    same(said(&o, "Shorter side seam, front"), said(&o, "Shorter side seam, back"), "short side");
}

/// Two whole pieces seen from outside, put side to side: the long side of the front is on the page's right,
/// the one of the back on its left, however the halves lay.
#[test]
fn a_slanting_hem_is_long_on_the_same_side_of_the_body() {
    let k = group().kind("hem").unwrap();
    for flip in [false, true] {
        let o = group().work(k, &values(k, &[("form", 2.0)]), &input(k, &block(), (flip, false))).unwrap();
        let back = posed((flip, false)).inverse();
        for (name, right) in [("Vorderrock ganz", true), ("Rückenrock ganz", false)] {
            // As it would lie if the piece had only been mirrored, not turned.
            let up = if flip { Affine::FLIP_X * back } else { back };
            let l = part(&o, name).outline.turned(up);
            let low = l.nodes.iter().max_by(|a, b| a.p.y.total_cmp(&b.p.y)).unwrap().p.x;
            let mid = l.to_path().bounding_box().center().x;
            assert_eq!(low > mid, right, "{name} {flip}");
        }
    }
}

#[test]
fn panels_take_in_the_darts_and_their_seams_match() {
    let skirt = block();
    let [waist, ..] = before(&skirt);
    for gores in 0..5 {
        for form in 0..3 {
            let set = [("gores", f64::from(gores)), ("form", f64::from(form))];
            let o = made("gores", &skirt, &set).unwrap();
            same(said(&o, "Waist, all round"), waist, "waist");
            for name in ["Vorderbahn", "Hinterbahn"] {
                let panels: Vec<&Part> = o.parts.iter().filter(|p| p.name.starts_with(name)).collect();
                // From the centre to the side: what a panel has new is shared with its neighbours.
                let over = panels.iter().fold(0.0, |left, p| fresh(p) - left);
                assert!(over.abs() < SAME, "{set:?} {name}: {over}");
            }
            let [a, b] = sides(&o);
            same(a, b, "sides");
            if form == 2 {
                same(said(&o, "Edge of a godet"), 25.0, "godet");
                assert_eq!(part(&o, "Godet").count, [6, 4, 8, 10, 12][gores as usize]);
            }
        }
    }
}

#[test]
fn a_yoke_and_the_skirt_below_it_have_one_seam() {
    let skirt = block();
    let [_, side, _] = before(&skirt);
    for below in 0..4 {
        let o = made("yoke", &skirt, &[("below", f64::from(below))]).unwrap();
        for (i, (end, yoke, rest)) in [("front", "Passe vorne", "Vorderrock"), ("back", "Passe hinten", "Rückenrock")].into_iter().enumerate() {
            let [low, top] = [format!("Lower edge of the yoke, {end}"), format!("Upper edge of the skirt, {end}")].map(|l| said(&o, &l));
            if below == 2 {
                assert!(top > low + 4.0);
            } else {
                same(low, top, "yoke");
            }
            same(said(&o, &format!("Side seam of the yoke, {end}")) + said(&o, &format!("Side seam, {end}")), side, "side");
            let sum = area(&part(&o, yoke).outline) + area(&part(&o, rest).outline);
            // The yoke is without the darts, and nothing else is lost.
            let all = area(&skirt[i].outline);
            assert!(below > 0 || (sum - all).abs() < 0.03 * all, "{end}: {sum} {all}");
        }
    }
}

#[test]
fn a_corselet_meets_its_skirt_and_a_high_waist_its_facing() {
    let skirt = block();
    let [waist, side, _] = before(&skirt);
    let o = made("corselet", &skirt, &[]).unwrap();
    same(said(&o, "Lower edge of the yoke, both halves"), said(&o, "Upper edge of the skirt, both halves"), "corselet");
    let [a, b] = sides(&o);
    same(a, b, "sides");
    for top in 0..3 {
        let o = made("highWaist", &skirt, &[("top", f64::from(top)), ("high", 7.0)]).unwrap();
        for end in ["front", "back"] {
            same(said(&o, &format!("Upper edge of the skirt, {end}")), said(&o, &format!("Upper edge of the facing, {end}")), end);
        }
        same(2.0 * (said(&o, "Waist, front") + said(&o, "Waist, back")), waist, "waist");
        let [a, b] = sides(&o);
        same(a, b, "sides");
        assert!(a > side + 6.9 && a < side + 7.5, "{a} {side}");
    }
}

#[test]
fn a_facing_is_as_long_as_the_waist_also_when_that_is_lowered() {
    let skirt = block();
    let [_, side, _] = before(&skirt);
    for lower in [0.0, 4.0] {
        let o = made("faced", &skirt, &[("lower", lower)]).unwrap();
        assert_eq!(o.changes.is_empty(), lower == 0.0);
        for end in ["front", "back"] {
            same(said(&o, &format!("Waist of the skirt, {end}")), said(&o, &format!("Upper edge of the facing, {end}")), end);
        }
        sides(&o).into_iter().for_each(|s| same(s, side - lower, "side"));
    }
}

#[test]
fn wrap_fronts_keep_the_side_and_go_past_the_centre() {
    let skirt = block();
    let [_, side, _] = before(&skirt);
    for round in [0.0, 1.0] {
        let o = made("wrap", &skirt, &[("round", round), ("over", 9.0)]).unwrap();
        same(said(&o, "Side seam on both"), side, "side");
        same(said(&o, "Overlap at the waist"), 18.0, "overlap");
        same(
            said(&o, "Waist of the part on top") + said(&o, "Waist of the part below"),
            said(&o, "Waist of the skirt's front, whole") + 18.0,
            "waist",
        );
        let [right, left] = ["Vorderrock rechts", "Vorderrock links"].map(|n| area(&part(&o, n).outline));
        assert!(if round > 0.0 { right < left } else { (right - left).abs() < SAME });
        assert!(right > area(&skirt[0].outline));
    }
    let o = made("wrapLook", &skirt, &[]).unwrap();
    same(said(&o, "Side seam on both"), side, "side");
    assert!(said(&o, "Waist of the wrap part") < said(&o, "Waist of the skirt's front, whole"));
    for count in 1..4 {
        let o = made("drape", &skirt, &[("count", f64::from(count))]).unwrap();
        same(said(&o, "Side seam on both"), side, "side");
        let top = &part(&o, "Vorderrock rechts").lines;
        assert_eq!(top.iter().filter(|l| l.look == Look::Arrow).count(), count as usize);
        assert!(area(&part(&o, "Vorderrock rechts").outline) > area(&part(&o, "Vorderrock links").outline));
    }
}

#[test]
fn a_kilt_goes_round_the_body_with_its_plain_parts_over_each_other() {
    for (hip, count, panels) in [(100.0, 22.0, 2.0), (92.0, 18.0, 2.0), (112.0, 24.0, 3.0)] {
        let o = made("kilt", &block(), &[("hip", hip), ("waist", hip - 24.0), ("count", count), ("panels", panels)]).unwrap();
        let [laid, over] = ["Pleats and both plain parts at the hip", "One plain part over the other"].map(|l| said(&o, l));
        same(laid - over, said(&o, "Hip, all round"), "hip");
        same(said(&o, "Hip, all round"), hip + 5.0, "hip");
        same(said(&o, "Width of a pleat at the hip") * count + 2.0 * over, laid, "pleats");
        assert_eq!(o.parts.len(), panels as usize);
        assert!(o.parts.iter().all(|p| p.outline.to_path().bounding_box().width() < 140.0));
    }
}

#[test]
fn a_vent_adds_its_cloth_and_the_lining_follows() {
    let skirt = block();
    let [_, side, _] = before(&skirt);
    let o = made("vent", &skirt, &[("slope", 0.0)]).unwrap();
    same(area(changed(&o, 1)) - area(&skirt[1].outline), 16.0 * 5.0, "vent");
    same(said(&o, "Side seam, back"), side, "side");
    let o = made("lining", &skirt, &[]).unwrap();
    same(said(&o, "Side seam of the skirt, back"), side, "side");
    same(said(&o, "Side seam of the lining, back"), said(&o, "Side seam of the lining, front"), "lining");
    same(said(&o, "Side seam of the lining, back"), side - 2.0, "lining");
    let [under, over] = ["Futter Rückenrock rechts", "Futter Rückenrock links"].map(|n| area(&part(&o, n).outline));
    assert!(under > over);
    assert_eq!(made("lining", &skirt, &[("vent", 0.0)]).unwrap().parts.len(), 2);
}

#[test]
fn a_fitted_skirt_keeps_its_waist_and_sides_that_match() {
    let skirt = block();
    let [waist, ..] = before(&skirt);
    for figure in 0..7 {
        let o = made("figure", &skirt, &[("figure", f64::from(figure))]).unwrap();
        if figure == 6 {
            same(said(&o, "Waist, front") + said(&o, "Waist, back"), waist, "waist");
            same(said(&o, "Side seam at the higher hip, front"), said(&o, "Side seam at the higher hip, back"), "sides");
        } else {
            same(said(&o, "Waist, all round"), waist, &format!("{figure}"));
            let [a, b] = sides(&o);
            same(a, b, &format!("sides {figure}"));
        }
    }
}

#[test]
fn a_click_that_is_no_waist_is_said() {
    let skirt = block();
    for k in group().kinds.iter().filter(|k| !k.asks.is_empty()) {
        let mut wrong = input(k, &skirt, (false, false));
        let of = &wrong.pieces[wrong.taken[0][0].piece].piece.outline;
        let hem = seams(of).iter().position(|s| s.start.y > 60.0 && s.end.y > 60.0).unwrap();
        wrong.taken[0][0].seam = hem;
        assert!(group().work(k, &Values::default(), &wrong).is_err(), "{}", k.key);
        if k.asks.len() > 1 {
            let mut twice = input(k, &skirt, (false, false));
            twice.taken[1] = twice.taken[0].clone();
            assert!(group().work(k, &Values::default(), &twice).unwrap_err().contains("two pieces"), "{}", k.key);
        }
    }
}

/// What one function made can go into the next: the side seams stay a pair, and a vent is no part of the back.
#[test]
fn functions_follow_each_other() {
    for first in ["flare", "length", "gathered", "vent", "figure", "highWaist"] {
        let mut skirt = block();
        for c in made(first, &skirt, &[]).unwrap().changes {
            skirt[c.piece].outline = c.outline.unwrap();
        }
        for next in ["length", "flare", "yoke", "gores", "faced", "hem"] {
            let o = made(next, &skirt, &[]);
            assert!(o.is_ok(), "{first} {next}: {:?}", o.err());
            let o = o.unwrap();
            let [a, b] = sides(&o);
            same(a, b, &format!("{first} {next}"));
            assert_eq!(o.notes.iter().any(|n| n.contains("beyond the centre")), first == "vent", "{first} {next}");
        }
        assert!(made("wrap", &skirt, &[]).is_ok() && made("lining", &skirt, &[]).is_ok(), "{first}");
    }
}

/// Every number at both ends of its range: whole pieces, or a sentence that says why not.
#[test]
fn the_ends_of_every_range_are_whole_or_refused() {
    let skirt = block();
    for k in &group().kinds {
        for f in &k.fields {
            for v in [f.clamped(-1e9), f.clamped(1e9)] {
                let own = f.with.map(|(key, at)| (key, at as f64));
                let set: Vec<(&str, f64)> = own.into_iter().chain([(f.key, v)]).collect();
                if let Err(e) = made(k.key, &skirt, &set) {
                    assert!(!e.is_empty());
                }
            }
        }
    }
}

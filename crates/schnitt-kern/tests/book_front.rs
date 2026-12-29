//! Front edges, and what the closures and details can do besides. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/front_cases.rs"]
mod front_cases;
#[path = "book/garments.rs"]
mod garments;
#[path = "book/show.rs"]
mod show;
use bodies::{CENTRE, SIDE, back, front};
use front_cases::*;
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
    let g = Group::of(c.group).unwrap();
    let k = g.kind(c.kind).unwrap();
    let mut values = Values::default();
    c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
    // A pocket is put down level on the page; here it turns with the pieces that it lies across.
    if c.clicks.get(1).is_some_and(|all| !all.is_empty()) && k.key == "pleatPocket" {
        let [_, _, x, y, ..] = by.as_coeffs();
        values.set(k.field("tilt").unwrap(), (-x).atan2(y).to_degrees());
    }
    g.work(k, &values, &input(c, by, back))
}

fn work(c: &Case, by: Affine, back: bool) -> Outcome {
    tried(c, by, back).map_err(|e| format!("{} {:?}: {e}", c.kind, c.set)).unwrap()
}

fn plain(c: &Case) -> Outcome {
    work(c, Affine::IDENTITY, false)
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts.iter().find(|p| p.name == name).ok_or(name).unwrap()
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).ok_or(label).unwrap().value
}

/// Does the outline have this many seams of this length?
fn has(l: &Line, long: f64, count: usize) {
    let all: Vec<f64> = seams(l).iter().map(|s| s.length).collect();
    assert_eq!(all.iter().filter(|a| (**a - long).abs() < 1e-3).count(), count, "{long}: {all:?}");
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} {b}");
}

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

#[test]
fn look_at_them() {
    for (i, c) in cases().iter().enumerate() {
        show::show(&format!("{i:02}_{}", c.kind), &input(c, Affine::IDENTITY, false), &plain(c));
    }
}

/// Whichever way round the piece is drawn, and wherever it lies, the same comes out, whole.
#[test]
fn the_same_comes_out_mirrored_turned_and_drawn_backwards() {
    for c in cases() {
        let plain = measures(&plain(&c));
        let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 70.0, 3.0]);
        let turn = Affine::rotate(0.12);
        for (by, back) in [(Affine::IDENTITY, false), (Affine::IDENTITY, true), (mirror, false), (mirror, true), (turn, false), (turn * mirror, true)]
        {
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
        let g = Group::of(c.group).unwrap();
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

/// The case that is tried with these values too.
fn made(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Outcome {
    plain(&case(kind, set, pieces, clicks))
}

fn named(lines: &[Drawn], name: &str) -> Vec<Line> {
    lines.iter().filter(|d| d.name == name).map(|d| d.line.clone()).collect()
}

fn middle(l: &Line) -> Point {
    l.nodes[0].p.midpoint(l.nodes.last().unwrap().p)
}

const MID: &[&[(usize, usize, f64)]] = &[&[(0, CENTRE, 0.4)]];
const SIDES: &[&[(usize, usize, f64)]] = &[&[(0, 4, 0.6)], &[(1, 4, 0.6)]];

#[test]
fn a_round_front_edge_leaves_the_centre_upright_and_ends_level_with_the_hem() {
    let o = made("frontEdge", &[], vec![jacket()], MID);
    let l = o.changes[0].outline.clone().unwrap();
    // Nothing of the round edge has a corner in it, and it stays on this side of the overlap.
    let left = l.nodes.iter().map(|n| n.p.x).fold(f64::INFINITY, f64::min);
    near(left, -1.3);
    let low = seams(&l).into_iter().map(|s| s.start.y.max(s.end.y)).fold(0.0, f64::max);
    assert!(low <= 77.0 + 1e-6, "{low}");
    assert!(say(&o, "Hem that is left") < say(&o, "Hem, before"));
    let slanted = made("frontEdge", &[("shape", 2.0), ("over", 1.8)], vec![jacket()], MID);
    assert!(area(slanted.changes[0].outline.as_ref().unwrap()) > area(&l));
}

#[test]
fn both_rows_of_a_double_breasted_front_lie_equally_far_from_the_centre() {
    let c = Case { line: Some((1, 0)), ..case("doubleBreasted", &[("lean", 0.0), ("fasten", 3.0)], vec![jacket()], &[MID[0], &[]]) };
    let o = plain(&c);
    let change = &o.changes[0];
    let far = say(&o, "Button and buttonhole from the centre front");
    let buttons = named(&change.lines, "Knöpfe");
    assert_eq!(buttons.len(), 6);
    buttons.iter().for_each(|b| near(middle(b).x, far));
    let holes = named(&change.lines, "Knopflöcher");
    // Each hole reaches a little beyond the place where its button sits, towards the edge.
    for h in &holes {
        let (a, b) = (h.nodes[0].p.x, h.nodes[1].p.x);
        assert!(a.min(b) < -far && -far < a.max(b), "{a} {b} {far}");
    }
    // The dart turned as one, so that its middle is square to the new hem.
    let dart = &change.inner.as_ref().unwrap()[0].line;
    let hem = change.outline.as_ref().unwrap().clone();
    let axis = dart.nodes[2].p - dart.nodes[0].p.midpoint(dart.nodes[4].p);
    let on = hem.nearest(dart.nodes[0].p.midpoint(dart.nodes[4].p) - axis).unwrap();
    let c = hem.segment(on.seg).unwrap();
    let along = (c.p3 - c.p0).normalize();
    assert!(along.dot(axis.normalize()).abs() < 0.05, "{}", along.dot(axis.normalize()));
}

#[test]
fn the_strip_behind_a_zip_is_as_long_as_the_front_and_the_collar() {
    let o = made("zipEdge", &[("whole", 1.0), ("collar", 7.0)], vec![jacket()], MID);
    let edge = say(&o, "Edge that the zip is sewn to");
    has(o.changes[0].outline.as_ref().unwrap(), edge, 1);
    has(&part(&o, "Untertritt Reißverschluss").outline, edge + 7.0, 2);
    assert!(o.changes[0].outline.as_ref().unwrap().nodes.iter().all(|n| n.p.x > 0.5));
}

#[test]
fn a_row_of_buttons_is_mirrored_at_the_centre_front() {
    let o = made("buttons", &[("centre", 6.0), ("beside", 1.5), ("set", 1.0)], vec![jacket()], MID);
    let lines = &o.changes[0].lines;
    let holes = named(lines, "Knopflöcher");
    let buttons = named(lines, "Knöpfe");
    assert_eq!(buttons.len(), 2 * holes.len());
    buttons.iter().for_each(|b| near(middle(b).x - 6.0, 6.0 - 1.5));
}

#[test]
fn a_placket_of_its_own_and_the_front_share_their_seam() {
    let set = &[("apart", 1.0), ("buttons", 4.0)];
    let o = made("hiddenPlacket", set, vec![jacket()], MID);
    let seam = say(&o, "Seam of the placket");
    let placket = part(&o, "Verdeckte Knopfleiste");
    has(&placket.outline, seam, 1);
    has(o.changes[0].outline.as_ref().unwrap(), seam, 1);
    // Together they are the front with the placket cut on.
    let whole = made("hiddenPlacket", &[("buttons", 4.0)], vec![jacket()], MID);
    near(area(&placket.outline) + area(o.changes[0].outline.as_ref().unwrap()), area(whole.changes[0].outline.as_ref().unwrap()));
}

#[test]
fn a_placket_turned_in_twice_shows_its_holes_on_the_centre() {
    let o = made("hiddenPlacket", &[("way", 2.0), ("less", 0.0), ("stop", 10.0)], vec![jacket()], MID);
    let lines = &o.changes[0].lines;
    named(lines, "Knopflöcher").iter().flat_map(|l| &l.nodes).for_each(|n| near(n.p.x, 0.0));
    let folds = named(lines, "Umbruch");
    near(folds[0].nodes[0].p.x - folds[1].nodes[0].p.x, 3.0);
    // The stitching ends at the edge, above the hem.
    let stitch = &named(lines, "Stepplinie")[0];
    let end = stitch.nodes.last().unwrap().p;
    near(end.x, folds[0].nodes[0].p.x);
    near(end.y, 77.0 - 10.0);
}

#[test]
fn a_sleeve_slit_in_one_piece_is_both_parts_and_the_cut_between_them() {
    let two = made("sleeveSlit", &[], vec![sleeve()], &[&[(0, 2, 0.8)]]);
    let one = made("sleeveSlit", &[("whole", 1.0)], vec![sleeve()], &[&[(0, 2, 0.8)]]);
    let (band, strip) = (part(&two, "Übertritt Ärmelschlitz"), part(&two, "Untertritt Ärmelschlitz"));
    let whole = part(&one, "Besatz Ärmelschlitz");
    let gap = area(&whole.outline) - area(&band.outline) - area(&strip.outline);
    near(gap, length(&named(&whole.lines, "Schlitz")[0]));
    // The cut lies on the slit of the sleeve.
    near(middle(&named(&whole.lines, "Schlitz")[0]).distance(middle(&named(&one.changes[0].lines, "Schlitz")[0])), 0.0);
}

#[test]
fn a_slanted_placket_has_its_buttons_under_the_holes_of_the_other_side() {
    let o = made("neckSlit", &[("edge", 1.0), ("pleat", 6.0), ("width", 6.0), ("length", 30.0), ("pointed", 0.0)], vec![jacket()], MID);
    let over = part(&o, "Blende oben");
    let opening = say(&o, "Edge of the opening");
    has(&over.outline, opening, 2);
    has(&part(&o, "Blende unten").outline, opening, 1);
    near(area(&over.outline), 2.0 * area(&part(&o, "Blende unten").outline));
    // Half the pleat goes on beyond the centre.
    let left = o.changes[0].outline.as_ref().unwrap().nodes.iter().map(|n| n.p.x).fold(f64::INFINITY, f64::min);
    near(left, -3.0);
}

#[test]
fn a_band_goes_on_over_the_collar() {
    let set = &[("way", 1.0), ("collar", 7.0), ("closed", 1.0), ("round", 1.0), ("beside", 1.0)];
    let o = made("frontBand", set, vec![jacket()], MID);
    let band = part(&o, "Blende");
    near(say(&o, "Edge of the band"), say(&o, "Edge of the front") + 7.0);
    has(&band.outline, say(&o, "Edge of the band"), 1);
    assert_eq!(band.count, 2);
    // Every press stud is as far from the free edge, and all but its middle row is gone.
    let edge = band.outline.nodes.iter().map(|n| n.p.x).fold(f64::INFINITY, f64::min);
    let studs = named(&band.lines, "Knöpfe");
    assert_eq!(studs.len(), 2 * (6 + 2));
    studs.iter().for_each(|s| near(middle(s).x - edge, 1.0));
}

#[test]
fn both_sides_of_a_vent_open_equally_long_and_a_doubled_one_folds_onto_itself() {
    // At the straight centre nothing but the cloth of the vent is added.
    let centre: &[&[(usize, usize, f64)]] = &[&[(0, 6, 0.6)], &[(1, 6, 0.6)]];
    let old = area(&skirt().outline);
    let added = |set| area(made("vent", set, vec![skirt(), skirt()], centre).changes[1].outline.as_ref().unwrap()) - old;
    near(added(&[("mitre", 0.0), ("under", 1.0)]), 2.0 * added(&[("mitre", 0.0)]));
    // Both seams end as far beside the old corner as was asked, and open equally long.
    let o = made("vent", &[("flare", 0.6), ("flareOther", 0.8), ("mitre", 0.0)], vec![skirt(), skirt()], SIDES);
    let corner = seams(&skirt().outline)[4];
    let corner = if corner.start.y > corner.end.y { corner.start } else { corner.end };
    for (i, (name, by)) in [("Umbruch", 0.6), ("Nahtlinie", 0.8)].into_iter().enumerate() {
        let l = &named(&o.changes[i].lines, name)[0];
        near(l.nodes[0].p.distance(corner), by);
        assert!((length(l) - 19.0).abs() < 0.05);
    }
    // The holes lie on the buttons when both seams lie on each other.
    let closed = made("vent", &[("closed", 1.0), ("mitre", 0.0)], vec![skirt(), skirt()], SIDES);
    let seam = |p: Point| skirt().outline.nearest(p).unwrap().distance;
    let buttons = named(&closed.changes[1].lines, "Knöpfe");
    assert_eq!(buttons.len(), 8);
    buttons.iter().for_each(|b| near(seam(middle(b)), 1.0));
    let holes = named(&closed.changes[0].lines, "Knopflöcher");
    assert_eq!(holes.len(), 4);
    for h in holes {
        let (a, b) = (seam(h.nodes[0].p), seam(h.nodes[1].p));
        assert!(a.min(b) < 1.0 && 1.0 < a.max(b));
    }
}

#[test]
fn a_gusset_at_the_sides_only_is_as_long_as_the_pocket_there() {
    let o = plain(&spot("cargo", &[("sides", 3.0), ("hem", 0.0)], (14.0, 40.0)));
    near(say(&o, "Side of the pocket"), say(&o, "Edge of the gusset"));
    let flat = plain(&spot("cargo", &[("sides", 3.0), ("hem", 0.0), ("narrower", 0.0)], (14.0, 40.0)));
    // Twice the gusset on either side.
    near(area(&part(&flat, "Blasebalgtasche").outline), (20.0 + 4.0 * 3.0) * 21.0);
}

#[test]
fn a_pocket_across_the_side_seam_is_whole_on_both_pieces_together() {
    let set = &[("width", 19.0), ("depth", 12.0), ("point", 0.0), ("flap", 0.0)];
    let o = plain(&across("pleatPocket", set));
    let sum: f64 = o.changes.iter().flat_map(|c| &c.lines).map(|d| length(&d.line)).sum();
    assert_eq!(o.changes.len(), 2);
    assert!((sum - 2.0 * (19.0 + 12.0)).abs() < 0.2, "{sum}");
}

#[test]
fn halves_of_a_back_belt_close_shorter_than_the_back() {
    let clicks: &[&[(usize, usize, f64)]] = &[&[(0, SIDE, 0.6)], &[(0, CENTRE, 0.5)]];
    let belt = |set| say(&made("backBelt", set, vec![back()], clicks), "Whole belt from side to side");
    near(belt(&[("way", 1.0)]) - belt(&[("way", 1.0), ("less", 1.5)]), 3.0);
    let two = made("backBelt", &[("way", 1.0), ("less", 1.5), ("buttons", 1.0), ("end", 1.0)], vec![back()], clicks);
    // Hole and button lie equally far on either side of the middle.
    let p = part(&two, "Rückenriegel");
    let (hole, button) = (&named(&p.lines, "Knopflöcher")[0], &named(&p.lines, "Knöpfe")[0]);
    let axis = middle(&named(&p.lines, "Mitte Riegel")[0]).x;
    let (a, b) = (hole.nodes[0].p.x, hole.nodes[1].p.x);
    let there = 2.0 * axis - middle(button).x;
    assert!(a.min(b) < there && there < a.max(b));
}

#[test]
fn ribbing_leaves_the_corner_and_its_ends_meet_on_the_centre() {
    let edges: &[&[(usize, usize, f64)]] = &[&[(0, 4, 0.8), (1, 4, 0.8)]];
    let whole = made("ribbing", &[("shorten", 1.0)], vec![front(), back()], edges);
    let left = made("ribbing", &[("shorten", 1.0), ("corner", 5.0)], vec![front(), back()], edges);
    near(area(left.changes[0].outline.as_ref().unwrap()) - area(whole.changes[0].outline.as_ref().unwrap()), 5.0 * 6.0);
    near(say(&whole, "Edges together") - say(&left, "Edges together"), 2.0 * 5.0);
    // Laid to the neck, the slanted end lies on the centre: as steep as the neck is there.
    let o = made("ribbing", &[("ends", 1.0), ("height", 2.0)], vec![vee_neck(), back()], &[&[(0, 0, 0.5), (1, 0, 0.5)]]);
    let ends: Vec<f64> = seams(&part(&o, "Bündchen").outline).iter().filter(|s| (s.start.y - s.end.y).abs() > 1.0).map(|s| s.length).collect();
    let n = vee_neck().outline.nodes[0];
    let away = (n.h_out - n.p).normalize();
    assert_eq!(ends.len(), 4);
    ends.iter().for_each(|l| near(l * away.x, 2.0));
}

#[test]
fn a_facing_carries_an_inner_pocket_and_is_as_wide_all_along() {
    let one = plain(&lined("facing", &[("width", 8.0)], jacket(), &[(0, CENTRE, 0.4)]));
    let two = plain(&lined("facing", &[("width", 8.0), ("pocket", 1.0)], jacket(), &[(0, CENTRE, 0.4)]));
    near(area(&two.parts[0].outline) - area(&one.parts[0].outline), 9.0 * 10.0);
    let c = Case { group: "lining", ..case("allInOne", &[("form", 1.0), ("round", 0.0)], vec![bib()], &[&[(0, 0, 0.5)], &[(0, 2, 0.5)]]) };
    let o = plain(&c);
    let l = &o.parts[0].outline;
    // No place of the facing is farther than its width from both edges, but for the corner they form.
    let bib = bib();
    let edge = |i: usize| schnitt_kern::measure::seam_line(&bib.outline, &seams(&bib.outline)[i]);
    let (neck, arm) = (edge(0), edge(2));
    for n in &l.nodes {
        let d = neck.nearest(n.p).unwrap().distance.min(arm.nearest(n.p).unwrap().distance);
        assert!(d < 2.5 + 0.02, "{:?} {d}", n.p);
    }
}

#[test]
fn a_cuff_loses_only_its_corners() {
    let hem: &[&[(usize, usize, f64)]] = &[&[(0, 2, 0.5)]];
    let cuff = |set| plain(&measured("cuff", set, vec![sleeve()], hem));
    let (plain_one, cut) = (cuff(&[("folded", 0.0)]), cuff(&[("folded", 0.0), ("corner", 2.0), ("buttons", 2.0)]));
    let area_of = |o: &Outcome| area(&part(o, "Manschette").outline);
    near(area_of(&plain_one) - area_of(&cut), 2.0 * 2.0);
    near(area_of(&cuff(&[])) - area_of(&cuff(&[("corner", 2.0)])), 2.0 * 2.0 * 2.0);
    assert_eq!(named(&part(&cut, "Manschette").lines, "Knopflöcher").len(), 2);
    // Turned up along the fold and closed, the holes for the cuff links lie on each other.
    let o = plain(&measured("cuffTurned", &[("links", 1.0), ("width", 6.0), ("back", 6.0)], vec![sleeve()], hem));
    let p = part(&o, "Manschette");
    let holes = named(&p.lines, "Knopflöcher");
    let fold = middle(&named(&p.lines, "Umbruch")[0]).y;
    assert_eq!(holes.len(), 4);
    let ups: Vec<f64> = holes.iter().map(|h| (middle(h).y - fold).abs()).collect();
    ups.iter().for_each(|u| near(*u, ups[0]));
}

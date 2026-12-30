//! Open backs, peplums, seams that overlap, and pleats over a whole piece. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Vec2};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/back_cases.rs"]
mod back_cases;
#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[allow(dead_code)]
#[path = "book/garments.rs"]
mod garments;
#[path = "book/show.rs"]
mod show;
use back_cases::*;
use bodies::back;
use garments::*;

/// The case with its pieces moved `by`; a piece that was turned knows which way is up.
fn input(c: &Case, by: Affine, back: bool) -> Input {
    let mut input = clicked(&c.pieces, &c.clicks, by, back);
    let up = by * Point::new(0.0, -1.0) - by * Point::ZERO;
    if up.dot(Vec2::new(0.0, -1.0)) < 0.999 {
        input.pieces.iter_mut().for_each(|g| g.up = Some(up));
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

/// The first case of a kind with these values.
fn made(kind: &str, set: &[(&'static str, f64)]) -> (Case, Outcome) {
    let mut c = cases().into_iter().find(|c| c.kind == kind).unwrap();
    c.set = Box::leak(set.to_vec().into_boxed_slice());
    let o = plain(&c);
    (c, o)
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts.iter().find(|p| p.name == name).ok_or(name).unwrap()
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).ok_or(label).unwrap().value
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} {b}");
}

/// Does the outline have this many seams of this length?
fn has(l: &Line, long: f64, count: usize) {
    let all: Vec<f64> = seams(l).iter().map(|s| s.length).collect();
    assert_eq!(all.iter().filter(|a| (**a - long).abs() < 1e-3).count(), count, "{long}: {all:?}");
}

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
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
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 70.0, 3.0]);
    let turn = |degrees: f64| Affine::rotate(degrees.to_radians());
    let ways = [
        (Affine::IDENTITY, false),
        (Affine::IDENTITY, true),
        (mirror, false),
        (mirror, true),
        (turn(7.0), false),
        (turn(90.0), true),
        (turn(180.0), false),
        (turn(74.0) * mirror, true),
        (turn(-90.0) * mirror, false),
    ];
    for c in cases() {
        let plain = measures(&plain(&c));
        for (by, back) in ways {
            let made = work(&c, by, back);
            for l in outlines(&made) {
                assert!(l.closed && !crosses_itself(l) && area(l) > 1.0, "{} {:?}", c.kind, c.set);
            }
            for change in made.changes.iter().filter(|c| c.outline.is_some()) {
                assert_eq!(change.segments.len(), change.outline.as_ref().unwrap().segments(), "{}", c.kind);
            }
            for (from, p) in made.parts.iter().filter_map(|p| p.from.as_ref().map(|(_, f)| (f, p))) {
                assert_eq!(from.len(), p.outline.segments(), "{} {}", c.kind, p.name);
            }
            let now = measures(&made);
            assert_eq!(now.len(), plain.len());
            for (i, (a, b)) in now.iter().zip(&plain).enumerate() {
                assert!((a - b).abs() < 3e-3, "{} {:?} {i}: {a} {b} {by:?} {back}\n{:?}", c.kind, c.set, made.says);
            }
        }
    }
}

/// Every value at both of its limits: whole pieces, or a sentence.
#[test]
fn values_at_their_limits_give_whole_pieces_or_a_sentence() {
    let g = Group::of("tops").unwrap();
    for c in cases() {
        let k = g.kind(c.kind).unwrap();
        for f in &k.fields {
            for v in [-1e9, 1e9] {
                let mut values = Values::default();
                c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
                values.set(f, v);
                match g.work(k, &values, &input(&c, Affine::IDENTITY, false)) {
                    Ok(made) => {
                        for l in outlines(&made) {
                            assert!(l.closed && area(l) > 0.1 && !crosses_itself(l), "{} {:?} {} {v}", c.kind, c.set, f.key);
                        }
                    }
                    Err(e) => assert!(!e.is_empty() && !e.ends_with('.'), "{} {}: {e}", c.kind, f.key),
                }
            }
        }
    }
}

/// Clicks on a piece that is no garment piece give a sentence and no panic.
#[test]
fn a_piece_that_does_not_fit_gives_a_sentence() {
    let square = || Piece { outline: Line::polygon([(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)]), inner: vec![] };
    let g = Group::of("tops").unwrap();
    for c in cases() {
        let k = g.kind(c.kind).unwrap();
        for seam in 0..4 {
            let pieces: Vec<Piece> = c.pieces.iter().map(|_| square()).collect();
            let clicks: Clicks = c.clicks.iter().map(|all| all.iter().map(|(i, _)| (*i, on(&pieces[*i], seam, 0.5))).collect()).collect();
            if let Err(e) = g.work(k, &Values::default(), &clicked(&pieces, &clicks, Affine::IDENTITY, false)) {
                assert!(!e.is_empty() && !e.ends_with('.'), "{}: {e}", c.kind);
            }
        }
    }
}

#[test]
fn an_open_back_keeps_its_seams() {
    let sewn = |p: &Piece| [1, 2, 3].map(|i| seams(&p.outline)[i].length);
    let old = sewn(&long_back());
    for form in 0..3 {
        let (_, o) = made("openBack", &[("form", f64::from(form)), ("facing", 3.0)]);
        for line in outlines(&o).into_iter().filter(|l| area(l) > 300.0) {
            old.iter().for_each(|cm| has(line, *cm, 1));
        }
        // The facing has the edge it is sewn to.
        let edge = say(&o, if form == 0 { "Edge of the slit" } else { "Open edge" });
        assert!(seams(&part(&o, "Beleg").outline).iter().any(|s| s.length > edge - 1e-3));
    }
}

#[test]
fn the_band_is_as_long_as_both_armholes_above_the_clicks() {
    let (c, o) = made("armholeBand", &[]);
    let part_of = |i: usize| seams(&c.pieces[i].outline)[2].length * 0.6;
    has(&part(&o, "Blende Armloch").outline, part_of(0) + part_of(1), 2);
}

/// Both parts have the slanted edge in the same length, on what lies below it is only marked, and the seams
/// around are as long as they were.
#[test]
fn a_seam_that_lies_over_fits_on_both_parts() {
    for c in cases().iter().filter(|c| c.kind == "overlapSeam") {
        let o = plain(c);
        let edge = say(&o, "Edge of the part on top");
        has(&part(&o, "Obere Lage").outline, edge, 1);
        has(&part(&o, "Beleg").outline, edge, 1);
        let marked: f64 = part(&o, "Untere Lage").lines.iter().filter(|l| l.name == "Anlegelinie").map(|l| length(&l.line)).sum();
        near(marked, edge);
        // The lower part has more cloth than the piece had there.
        let all: f64 = ["Obere Lage", "Untere Lage"].iter().map(|n| area(&part(&o, n).outline)).sum();
        assert!(all > area(&c.pieces[0].outline) + 5.0);
    }
}

/// Where two darts end at the seam, the one across from it goes on as the seam and the other one is closed.
#[test]
fn the_other_dart_at_the_end_of_the_seam_is_closed() {
    let c = cases().into_iter().find(|c| c.kind == "overlapSeam").unwrap();
    let o = plain(&c);
    let old = seams(&c.pieces[0].outline);
    let whole = &part(&o, "Obere Lage").outline;
    assert!(whole.nodes.iter().filter(|n| n.p.distance(TIP) < 1e-6).count() == 1);
    has(whole, TIP.distance(Point::new(12.0, 44.0)), 1);
    // Its armhole is one again.
    let arm = old[2].length + old[5].length;
    let long: f64 = seams(whole).iter().map(|s| s.length).filter(|l| *l < arm + 1e-3).fold(0.0, f64::max);
    assert!(long > 12.0, "{long} {arm}");
}

/// The round seam is as long on both pieces, no waist gets longer, and the hem wins at least what each cut opens.
#[test]
fn a_peplum_keeps_its_waist_and_widens_its_hem() {
    for c in cases().iter().filter(|c| c.kind == "peplum") {
        let o = plain(c);
        if c.set.iter().any(|s| *s == ("form", 1.0)) {
            for (change, piece) in o.changes.iter().zip(&c.pieces) {
                let l = change.outline.as_ref().unwrap();
                // Above the waist nothing moved, and side seam and centre are as long as they were.
                for i in [0, 1, 2] {
                    has(l, seams(&piece.outline)[i].length, 1);
                }
            }
            assert!(say(&o, "Hem of the front now") > say(&o, "Hem of the front before") + 4.0);
            continue;
        }
        let long = say(&o, "Round seam, front");
        near(long, say(&o, "Round seam, back"));
        has(&part(&o, "Schößchen vorn").outline, long, 1);
        has(&part(&o, "Schößchen hinten").outline, long, 1);
        near(say(&o, "Waist of both pieces"), say(&o, "Waist of both pieces before"));
        assert!(say(&o, "Hem of both pieces") > say(&o, "Hem of both pieces before") + 6.0);
    }
}

/// Laid, every edge is as long as it was, and the folds meet at the seams.
#[test]
fn diamond_pleats_meet_at_the_seams() {
    let (c, o) = made("diamondPleats", &[]);
    assert_eq!(o.changes.len(), c.pieces.len());
    near(say(&o, "Lower edge of the front yoke"), say(&o, "The same with its pleats laid"));
    near(say(&o, "Lower edge of the front yoke"), say(&o, "Upper edges of front and sleeve"));
    for (i, count) in [6, 4, 5].into_iter().cycle().take(6).enumerate() {
        let arrows = o.changes[i].lines.iter().filter(|l| l.look == Look::Arrow).count();
        assert_eq!(arrows, count, "{i}");
        // Each pleat takes the same cloth along its whole length.
        assert!(area(o.changes[i].outline.as_ref().unwrap()) > area(&c.pieces[i].outline) + 100.0);
    }
}

/// Below a small yoke a long rest of the armhole is left, and of a short sleeve the seam under the arm is the shortest one:
/// the pleats run towards the side seam all the same, and end in the armhole where it lies in between.
#[test]
fn diamond_pleats_find_the_side_seam_and_the_top_of_a_short_sleeve() {
    let mut c = cases().into_iter().find(|c| c.kind == "diamondPleats").unwrap();
    c.pieces[1].outline.nodes[2] = Node::new((28.0, 19.0), (17.0, 18.0), (28.0, 19.0));
    let sleeve = &mut c.pieces[2].outline.nodes;
    (sleeve[1], sleeve[2], sleeve[3]) = (Node::corner((16.0, 24.0)), Node::corner((2.0, 23.5)), Node::corner((0.0, 18.0)));
    c.set = &[("downArm", 1.0)];
    c.clicks[2] = vec![(2, Point::new(16.0, 12.0))];
    let o = plain(&c);
    near(say(&o, "Lower edge of the front yoke"), say(&o, "Upper edges of front and sleeve"));
    assert!(o.notes.iter().any(|n| n.contains("end in the armhole")));
}

/// Every pattern lies wholly on its cloth, which is as much larger than the field as was asked for.
#[test]
fn a_smocking_pattern_fits_its_cloth() {
    for smock in 0..4 {
        let (_, o) = made("smocking", &[("smock", f64::from(smock)), ("moreWide", 2.5)]);
        let cloth = part(&o, "Stoff zum Smoken");
        near(area(&cloth.outline), 2.5 * say(&o, "Width of the field when it is smocked") * say(&o, "Height of the cloth before"));
        let region = cloth.outline.to_path();
        let on = |p: Point| kurbo::Shape::contains(&region, p) || cloth.outline.nearest(p).unwrap().distance < 1e-6;
        assert!(cloth.lines.len() > 30 && cloth.lines.iter().filter(|l| l.name == "Smoken").flat_map(|l| &l.line.nodes).all(|n| on(n.p)));
    }
}

/// With the darts sewn the pocket has the marked shape again: its upper edge is as long as before.
#[test]
fn a_bouncy_pocket_shrinks_to_its_marked_shape() {
    let (_, o) = made("puffPocket", &[]);
    let bag = &part(&o, "Aufgesetzte Tasche").outline;
    has(bag, 14.0, 1);
    has(&part(&o, "Klappe").outline, 14.5, 1);
    // Both legs of each dart are as long as each other.
    for name in ["Aufgesetzte Tasche", "Klappe"] {
        assert_eq!(schnitt_kern::closed::open_darts(&part(&o, name).outline).len(), 2, "{name}");
    }
    let marked = &o.changes[0].lines[0].line;
    assert!(area(bag) > area(marked) + 40.0);
    // What is left of the edge around it without the darts is as long as the marked one.
    let darts: f64 = schnitt_kern::closed::open_darts(bag).iter().map(|d| d.ends.iter().map(|e| e.distance(d.tip)).sum::<f64>()).sum();
    near(length(bag) - darts, length(marked));
}

/// Across a seam both pieces get their part of the slit.
#[test]
fn a_welt_pocket_goes_on_over_a_seam() {
    let c = cases().into_iter().rfind(|c| c.kind == "weltU").unwrap();
    let o = plain(&c);
    let slit = |i: usize| o.changes[i].lines.iter().filter(|l| l.name == "Einschnitt").map(|l| length(&l.line)).sum::<f64>();
    assert!(slit(0) > 1.0 && slit(1) > 1.0);
    near(slit(0) + slit(1), say(&o, "Length of the slit"));
}

/// Both backs are as long as each other where they are sewn together, and the seams of the skirt stay.
#[test]
fn the_slanted_backs_fit_on_each_other() {
    let (c, o) = made("slantSkirt", &[]);
    near(say(&o, "Seam above the pleat, left"), say(&o, "Seam above the pleat, right"));
    near(say(&o, "Outer edge of the pleat, left"), say(&o, "Outer edge of the pleat, right"));
    let side = seams(&c.pieces[0].outline)[4].length;
    for name in ["Hinterrock links", "Hinterrock rechts"] {
        has(&part(&o, name).outline, side, 1);
    }
    // What one back gives beside the centre the other one gets, but for the slope of the waist.
    let wide = |name: &str| area(&part(&o, name).outline);
    assert!(wide("Hinterrock links") > wide("Hinterrock rechts") + 2.0 * 7.0 * 40.0);
}

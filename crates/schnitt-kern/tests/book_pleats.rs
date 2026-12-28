//! The pleats of the books. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams, segment_length};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Node, Piece};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-3, "{what}: {a} is not {b}");
}

/// Half a skirt: curved waist, flared side, centre on the left.
fn skirt() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 1.5), (0.0, 1.5), (9.0, 1.7)),
            Node::new((24.0, 0.0), (17.0, 1.2), (24.0, 0.0)),
            Node::corner((28.0, 60.0)),
            Node::corner((0.0, 60.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![Line::polyline([(0.0, 20.0), (25.3, 20.0)])] }
}

/// A skirt with a dart in its level waist, 3 cm wide and 12 long.
fn darted() -> Piece {
    Piece { outline: Line::polygon([(0.0, 0.0), (10.5, 0.0), (12.0, 12.0), (13.5, 0.0), (26.0, 0.0), (28.0, 60.0), (0.0, 60.0)]), inner: vec![] }
}

/// The waist and hem of the skirt at `x`.
fn down(piece: &Piece, x: f64) -> [Point; 2] {
    let top = (0..piece.outline.segments()).find_map(|i| {
        let s = piece.outline.segment(i)?;
        schnitt_kern::meet::hits(&s, kurbo::Line::new((x, -10.0), (x, 10.0))).first().map(|h| s.eval(h.on_curve))
    });
    [top.unwrap(), pt(x, 60.0)]
}

/// The ways a piece may lie: as drawn, mirrored, turned, and run through the other way.
fn ways() -> Vec<(Affine, bool)> {
    let mirrored = Affine::new([-1.0, 0.0, 0.0, 1.0, 80.0, 0.0]);
    [Affine::IDENTITY, mirrored, Affine::rotate(0.25)].into_iter().flat_map(|by| [(by, false), (by, true)]).collect()
}

fn lie(p: &Piece, (by, back): (Affine, bool)) -> Piece {
    let outline = p.outline.turned(by);
    Piece { outline: if back { backwards(&outline) } else { outline }, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
}

fn given(p: &Piece) -> Given {
    Given { piece: p.clone(), notches: vec![], up: None }
}

/// A click at `at`, on the seam of `p` nearest to it.
fn click(piece: usize, p: &Piece, at: Point) -> Taken {
    let all = seams(&p.outline);
    let away = |i: &usize| {
        let s = &all[*i];
        schnitt_kern::measure::seam_line(&p.outline, s).nearest(at).unwrap().distance
    };
    let seam = (0..all.len()).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap();
    Taken { piece, seam, at, line: None }
}

fn clicks(p: &Piece, way: (Affine, bool), at: &[Point]) -> (Piece, Input) {
    let piece = lie(p, way);
    let taken = at.iter().map(|at| vec![click(0, &piece, way.0 * *at)]).collect();
    let input = Input { pieces: vec![given(&piece)], taken };
    (piece, input)
}

fn group() -> &'static Group {
    Group::of("pleats").unwrap()
}

fn work(kind: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let k = group().kind(kind).unwrap();
    let mut values = Values::default();
    set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
    group().work(k, &values, input)
}

fn whole(out: &Outcome) {
    let lines = out.changes.iter().filter_map(|c| c.outline.as_ref()).chain(out.parts.iter().map(|p| &p.outline));
    for l in lines {
        assert!(l.closed && !crosses_itself(l), "{l:?}");
    }
    for c in &out.changes {
        if let Some(o) = &c.outline {
            assert_eq!(c.segments.len(), o.segments());
        }
    }
}

fn said(out: &Outcome, label: &str) -> f64 {
    let found = out.says.iter().find(|s| s.label == label);
    assert!(found.is_some(), "{label}: {:?}", out.says);
    found.unwrap().value
}

/// Both clicked seams are as long with the pleats laid as before.
fn same_edges(out: &Outcome) {
    let pairs = [("first", "second")];
    for (a, b) in pairs {
        for which in [a, b] {
            let before = said(out, &format!("Edge at the {which} click, before"));
            near(said(out, &format!("Edge at the {which} click, pleats laid")), before, which);
        }
    }
}

fn added(piece: &Piece, out: &Outcome) -> f64 {
    area(out.changes[0].outline.as_ref().unwrap()) - area(&piece.outline)
}

#[test]
fn a_pleat_of_every_kind_leaves_the_edges_as_long_as_before() {
    let p = skirt();
    for way in ways() {
        for kind in 0..3 {
            for toward in [0.0, 1.0] {
                let (piece, input) = clicks(&p, way, &down(&p, 12.0));
                let out = work("pleat", &[("way", f64::from(kind)), ("toward", toward)], &input).unwrap();
                whole(&out);
                same_edges(&out);
                near(said(&out, "Cloth in one pleat at the start"), 8.0, "depth");
                assert!(added(&piece, &out) > 8.0 * 55.0);
                let c = &out.changes[0];
                assert!(c.notches.len() >= 4 && c.lines.iter().any(|l| l.look == Look::Arrow));
                assert_eq!(c.inner.as_ref().unwrap().iter().filter(|i| i.from == 0).count(), c.inner.as_ref().unwrap().len());
                // What moved covers what lies on it.
                assert!(!c.moved.is_empty());
            }
        }
    }
}

#[test]
fn the_arrow_of_a_pleat_points_to_the_side_chosen() {
    let p = skirt();
    for way in ways() {
        for toward in [0.0, 1.0] {
            let (_, input) = clicks(&p, way, &down(&p, 12.0));
            for kind in ["pleat", "tuck"] {
                let out = work(kind, &[("toward", toward)], &input).unwrap();
                let arrow = &out.changes[0].lines.iter().find(|l| l.look == Look::Arrow).unwrap().line;
                let v = arrow.nodes[1].p - arrow.nodes[0].p;
                let right = if v.x.abs() >= v.y.abs() { v.x > 0.0 } else { v.y > 0.0 };
                assert_eq!(right, toward > 0.5, "{kind} {way:?} {v:?}");
            }
        }
    }
}

#[test]
fn rows_and_spread_pleats_add_the_cloth_of_each_pleat() {
    let p = skirt();
    for way in ways() {
        let (piece, input) = clicks(&p, way, &down(&p, 6.0));
        for kind in ["row", "tucks"] {
            let out = work(kind, &[], &input).unwrap();
            whole(&out);
            same_edges(&out);
            assert!(out.shown.len() >= 3);
            assert!(added(&piece, &out) > 0.0);
        }
        let [a, b] = down(&p, 6.0);
        let [c, d] = down(&p, 18.0);
        // The last line clicked from either end.
        for at in [[a, b, c, d], [a, b, d, c]] {
            let (piece, input) = clicks(&p, way, &at);
            let out = work("between", &[("count", 4.0)], &input).unwrap();
            whole(&out);
            same_edges(&out);
            near(said(&out, "Width added by all pleats, on average"), 4.0 * 6.0, "all");
            assert!(added(&piece, &out) > 4.0 * 6.0 * 55.0);
        }
    }
}

#[test]
fn a_row_can_take_in_the_waist_and_flare_the_hem() {
    let p = skirt();
    let (_, input) = clicks(&p, ways()[0], &down(&p, 6.0));
    let out = work("row", &[("takeIn", 1.0), ("flare", 0.8)], &input).unwrap();
    whole(&out);
    near(said(&out, "Edge at the first click, pleats laid"), said(&out, "Edge at the first click, before") - 3.0, "waist");
    near(said(&out, "Edge at the second click, pleats laid"), said(&out, "Edge at the second click, before") + 2.4, "hem");
}

#[test]
fn a_rough_piece_holds_the_tucks_and_gathers_widen_the_edge() {
    let p = skirt();
    for way in ways() {
        let (_, input) = clicks(&p, way, &down(&p, 8.0));
        let out = work("tucks", &[("rough", 1.0)], &input).unwrap();
        let tucked = out.changes[0].outline.as_ref().unwrap();
        assert!(area(&out.parts[0].outline) > area(tucked));
        let out = work("gather", &[], &input).unwrap();
        whole(&out);
        near(said(&out, "Edge at the second click, pleats laid"), said(&out, "Edge at the second click, before"), "hem");
        assert!(said(&out, "Edge at the first click, pleats laid") > said(&out, "Edge at the first click, before") + 5.9);
    }
}

#[test]
fn waist_pleats_of_trousers_run_out_at_the_hem() {
    let p = skirt();
    for way in ways() {
        let (piece, input) = clicks(&p, way, &down(&p, 8.0));
        let out = work("waistPleats", &[], &input).unwrap();
        whole(&out);
        same_edges(&out);
        near(said(&out, "Cloth in one pleat at the start"), 3.5, "depth");
        near(said(&out, "Cloth in one pleat at the end"), 0.0, "hem");
        near(area(&piece.outline) + added(&piece, &out), area(out.changes[0].outline.as_ref().unwrap()), "area");
    }
}

#[test]
fn a_dart_becomes_a_pleat_or_is_shared_out() {
    let p = darted();
    let leg = pt(11.0, 4.0);
    let top = |x: f64| pt(x, 0.0);
    for way in ways() {
        let (piece, input) = clicks(&p, way, &[leg]);
        for kind in 0..4 {
            let out = work("dartPleat", &[("way", f64::from(kind))], &input).unwrap();
            whole(&out);
            near(said(&out, "Width in each pleat"), 3.0, "dart");
            if kind < 3 {
                // Laid, only the waist is as wide as with the dart sewn: the two sides of the dart are gone.
                let legs = 2.0 * 12.0f64.hypot(1.5);
                near(said(&out, "Outline with the pleats laid"), length(&piece.outline) - legs, "outline");
            }
        }
        let mut shared = input.clone();
        shared.taken.push([top(5.0), top(17.0), top(22.0)].map(|at| click(0, &piece, way.0 * at)).to_vec());
        for kind in 0..4 {
            let out = work("dartShare", &[("way", f64::from(kind))], &shared).unwrap();
            whole(&out);
            let each = said(&out, "Width in each pleat");
            assert!(each > 0.3 && each < 3.0, "{each}");
        }
    }
    let (_, none) = clicks(&p, ways()[0], &[pt(28.0, 60.0)]);
    assert!(work("dartPleat", &[], &none).is_err());
}

#[test]
fn a_pleat_below_a_dart_takes_it_in() {
    let p = darted();
    for way in ways() {
        let (piece, input) = clicks(&p, way, &[pt(12.0, 12.0), pt(12.0, 60.0)]);
        let out = work("belowDart", &[], &input).unwrap();
        whole(&out);
        near(said(&out, "Cloth in one pleat at the start"), 7.0, "depth and dart");
        near(said(&out, "Cloth in one pleat at the end"), 4.0, "depth");
        near(said(&out, "Outline with the pleats laid"), length(&piece.outline) - 2.0 * 12.0f64.hypot(1.5), "outline");
        assert!(added(&piece, &out) > 4.0 * 48.0);
    }
}

#[test]
fn half_a_pleat_at_the_fold_keeps_waist_and_hem() {
    let p = skirt();
    for way in ways() {
        let (piece, input) = clicks(&p, way, &[pt(0.0, 30.0)]);
        for kind in [0.0, 1.0] {
            let out = work("centre", &[("way", kind), ("stitched", 24.0)], &input).unwrap();
            whole(&out);
            // Turned, the upper of the two ends is still the waist.
            near(said(&out, "Edge at the top, pleat laid"), said(&out, "Edge at the top, before"), "waist");
            near(said(&out, "Edge at the bottom, pleat laid"), said(&out, "Edge at the bottom, before"), "hem");
            let half = added(&piece, &out);
            assert!(half > 0.45 * 16.0 * 55.0 && half < 0.55 * 16.0 * 61.0, "{half}");
            let stitch = out.changes[0].lines.iter().find(|l| l.name == "Steppnaht").unwrap();
            near(length(&stitch.line), 24.0, "stitched");
        }
    }
}

#[test]
fn a_walking_pleat_gets_extensions_on_both_pieces_and_an_underlay() {
    let p = skirt();
    let centre = pt(0.0, 55.0);
    for way in ways() {
        let (piece, _) = clicks(&p, way, &[]);
        let other = lie(&p, (Affine::translate((100.0, 0.0)) * way.0, way.1));
        let second = click(1, &other, Affine::translate((100.0, 0.0)) * way.0 * centre);
        let input = Input { pieces: vec![given(&piece), given(&other)], taken: vec![vec![click(0, &piece, way.0 * centre), second]] };
        for kind in [0.0, 1.0] {
            let out = work("seamPleat", &[("way", kind)], &input).unwrap();
            whole(&out);
            assert_eq!((out.changes.len(), out.parts.len()), (2, usize::from(kind < 0.5)));
            near(said(&out, "Seam of the first piece"), said(&out, "Seam of the second piece"), "both");
            for c in &out.changes {
                // The extension lies at the hem end, which was clicked.
                let new = c.outline.as_ref().unwrap();
                assert!(area(new) > area(&piece.outline) + 35.0 * 6.0);
                let hem = way.0 * pt(14.0, 60.0);
                assert!(new.nearest(hem).unwrap().distance < 1e-6 || new.nearest(hem + kurbo::Vec2::new(100.0, 0.0)).unwrap().distance < 1e-6);
            }
        }
    }
}

#[test]
fn a_scissor_pleat_is_laid_from_four_clicks() {
    let p = skirt();
    let [a, _] = down(&p, 11.0);
    let [c, _] = down(&p, 13.5);
    let at = [a, pt(16.0, 60.0), c, pt(8.5, 60.0)];
    for way in ways() {
        let (piece, input) = clicks(&p, way, &at);
        let out = work("scissor", &[], &input).unwrap();
        whole(&out);
        near(said(&out, "Depth of each pleat at the top"), 9.0, "depth");
        assert!(added(&piece, &out) > 100.0 && !out.changes[0].moved.is_empty());
    }
}

#[test]
fn folded_strips_stand_out_by_their_widths() {
    let p = skirt();
    for way in ways() {
        let (piece, input) = clicks(&p, way, &[pt(0.0, 30.0)]);
        let out = work("folds", &[], &input).unwrap();
        whole(&out);
        let sum = 3.0 + 2.7 + 2.7 + 3.0;
        near(said(&out, "Width added at this edge"), sum, "sum");
        let more = added(&piece, &out);
        assert!(more > sum * 58.0 && more < sum * 61.0, "{more}");
    }
}

#[test]
fn skirts_and_kilts_come_out_at_waist_and_hip() {
    let input = Input::default();
    for kind in ["skirt", "kilt"] {
        let k = group().kind(kind).unwrap();
        let start = |key: &str| k.field(key).unwrap().start();
        for way in [0.0, 1.0] {
            let out = work(kind, &[("way", way)], &input).unwrap();
            whole(&out);
            near(said(&out, "Waist with the pleats laid"), start("waist") + if kind == "kilt" { 2.0 * start("plain") } else { 0.0 }, "waist");
            near(said(&out, "Hip with the pleats laid"), start("width") + if kind == "kilt" { 2.0 * start("plain") } else { 0.0 }, "hip");
            assert!(out.parts.iter().all(|p| p.grain.is_some()));
            let hem: f64 = out
                .parts
                .iter()
                .flat_map(|p| {
                    p.outline.iter_segments().enumerate().filter(|(_, s)| s.p0.y > 59.0 && s.p3.y > 59.0).map(|(i, _)| segment_length(&p.outline, i))
                })
                .sum();
            assert!(hem > start("width"), "{hem}");
        }
    }
    let out = work("skirt", &[("auto", 0.0), ("depth", 6.0)], &input).unwrap();
    near(said(&out, "Depth of each pleat"), 6.0, "depth");
    assert!(work("skirt", &[("cloth", 40.0)], &input).is_err());
}

#[test]
fn clicks_that_make_no_sense_are_said() {
    let p = skirt();
    let (piece, mut input) = clicks(&p, ways()[0], &down(&p, 12.0));
    input.pieces.push(given(&piece));
    input.taken[1][0].piece = 1;
    assert!(work("pleat", &[], &input).unwrap_err().contains("same piece"));
    let (_, input) = clicks(&p, ways()[0], &down(&p, 12.0));
    assert!(work("pleat", &[("depth", 0.0), ("depthEnd", 0.0)], &input).is_err());
    assert!(work("pleat", &[("depth", 60.0), ("depthEnd", 60.0)], &input).is_err());
}

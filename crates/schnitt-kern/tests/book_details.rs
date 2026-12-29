//! Closures and details in the shape of the books' functions. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/garments.rs"]
mod garments;
use bodies::{CENTRE, HEM, NECK, SHOULDER, SIDE, back, front};
use garments::*;

struct Case {
    kind: &'static str,
    set: &'static [(&'static str, f64)],
    pieces: Vec<Piece>,
    clicks: Clicks,
}

fn case(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Case {
    let at = |all: &&[(usize, usize, f64)]| all.iter().map(|(p, s, share)| (*p, garments::on(&pieces[*p], *s, *share))).collect();
    Case { kind, set, clicks: clicks.iter().map(at).collect(), pieces }
}

/// The same with a place on the first piece as the only click.
fn placed(kind: &'static str, set: &'static [(&'static str, f64)]) -> Case {
    Case { kind, set, pieces: vec![trousers()], clicks: vec![vec![(0, Point::new(10.0, 45.0))]] }
}

fn cases() -> Vec<Case> {
    let bodice = || vec![front(), back()];
    let lone = || vec![front()];
    let halves = || vec![skirt(), skirt()];
    vec![
        case("sleeveSlit", &[], vec![sleeve()], &[&[(0, 2, 0.8)]]),
        case("sleeveSlit", &[("style", 1.0)], vec![sleeve()], &[&[(0, 2, 0.8)]]),
        case("neckSlit", &[], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("neckSlit", &[("pointed", 0.0), ("shut", 0.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("frontBand", &[], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("frontBand", &[("way", 1.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("hiddenPlacket", &[("buttons", 4.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("hiddenPlacket", &[("way", 1.0), ("buttons", 3.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("fly", &[], vec![trousers()], &[&[(0, 1, 0.3)]]),
        case("fly", &[("shape", 1.0)], vec![trousers()], &[&[(0, 1, 0.3)]]),
        case("fly", &[("facing", 1.0)], vec![skirt()], &[&[(0, 6, 0.6)]]),
        case("zip", &[], halves(), &[&[(0, 6, 0.6)], &[(1, 6, 0.6)]]),
        case("zip", &[("facing", 1.0)], halves(), &[&[(0, 4, 0.4)], &[(1, 4, 0.4)]]),
        case("zip", &[("begin", 6.0), ("facing", 1.0), ("under", 0.0)], halves(), &[&[(0, 4, 0.4)], &[]]),
        case("frontEdge", &[("begin", 12.0), ("runs", 4.0), ("over", 6.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("doubleBreasted", &[("low", 6.0), ("fasten", 2.0), ("lean", 2.0)], lone(), &[&[(0, CENTRE, 0.4)], &[]]),
        case("zipEdge", &[("whole", 1.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("vent", &[], halves(), &[&[(0, 6, 0.6)], &[(1, 6, 0.6)]]),
        case("vent", &[("way", 1.0), ("width", 3.0), ("slant", 0.0)], halves(), &[&[(0, 4, 0.6)], &[(1, 4, 0.6)]]),
        case("vent", &[("mitre", 0.0)], vec![back()], &[&[(0, CENTRE, 0.6)], &[]]),
        placed("cargo", &[("width", 12.0), ("depth", 14.0)]),
        placed("cargo", &[("sides", 1.0), ("shape", 1.0), ("tilt", 8.0), ("pleat", 4.0)]),
        placed("cargo", &[("sides", 2.0), ("shape", 2.0), ("pleat", 4.0)]),
        placed("pleatPocket", &[]),
        placed("pleatPocket", &[("pleats", 1.0), ("fold", 1.0), ("pleat", 3.0)]),
        case("tab", &[], vec![sleeve()], &[&[(0, 3, 0.4)]]),
        case("tab", &[("end", 1.0), ("closing", 1.0)], vec![back()], &[&[(0, SIDE, 0.5)]]),
        case("epaulette", &[("loop", 1.0)], bodice(), &[&[(0, SHOULDER, 0.4)], &[(1, SHOULDER, 0.4)]]),
        case("backBelt", &[], vec![back()], &[&[(0, SIDE, 0.6)], &[(0, CENTRE, 0.5)]]),
        case("backBelt", &[("way", 1.0)], vec![back()], &[&[(0, SIDE, 0.6)], &[(0, CENTRE, 0.5)]]),
        case("loops", &[], halves(), &[&[(0, 0, 0.3)], &[(1, 0, 0.3)]]),
        case("casing", &[], lone(), &[&[(0, HEM, 0.8)]]),
        case("casing", &[("way", 1.0), ("eyelets", 1.0)], lone(), &[&[(0, NECK, 0.2)]]),
        case("casing", &[("way", 2.0)], lone(), &[&[(0, NECK, 0.2)]]),
        case("ribbing", &[], bodice(), &[&[(0, HEM, 0.4), (1, HEM, 0.4)]]),
        case("ribbing", &[("shorten", 1.0), ("doubled", 0.0)], bodice(), &[&[(0, HEM, 0.4), (1, HEM, 0.4)]]),
        case("yoke", &[], bodice(), &[&[(1, SHOULDER, 0.4)], &[(0, SHOULDER, 0.4)]]),
        case("yoke", &[("joined", 0.0), ("pleat", 1.0), ("rise", 1.0)], bodice(), &[&[(1, SHOULDER, 0.4)], &[(0, SHOULDER, 0.4)]]),
        case("yoke", &[("depth", 0.0)], bodice(), &[&[(1, SHOULDER, 0.4)], &[(0, SHOULDER, 0.4)]]),
        case("buttons", &[], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("buttons", &[("spread", 1.0), ("lie", 1.0), ("second", 6.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("drill", &[], vec![skirt()], &[&[(0, 5, 0.5)], &[]]),
        case("drill", &[], vec![trousers()], &[&[(0, 3, 0.5)], &[]]),
        case("ease", &[], vec![sleeve()], &[&[(0, 3, 0.5)]]),
        case("ease", &[("what", 2.0)], vec![back()], &[&[(0, SHOULDER, 0.5)]]),
        case("pressing", &[], vec![sleeve()], &[&[(0, 3, 0.2)], &[(0, 3, 0.7)]]),
        case("pressing", &[("iron", 1.0)], vec![back()], &[&[(0, SIDE, 0.2)], &[(0, SIDE, 0.8)]]),
    ]
}

fn work(c: &Case, by: Affine, back: bool) -> Outcome {
    let g = Group::of("details").unwrap();
    let k = g.kind(c.kind).unwrap();
    let mut values = Values::default();
    c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
    g.work(k, &values, &clicked(&c.pieces, &c.clicks, by, back)).map_err(|e| format!("{} {:?}: {e}", c.kind, c.set)).unwrap()
}

fn made(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Outcome {
    work(&case(kind, set, pieces, clicks), Affine::IDENTITY, false)
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts.iter().find(|p| p.name == name).ok_or(name).unwrap()
}

/// Does the outline have this many seams of this length?
fn has(l: &Line, long: f64, count: usize) {
    let all: Vec<f64> = seams(l).iter().map(|s| s.length).collect();
    assert_eq!(all.iter().filter(|a| (**a - long).abs() < 1e-3).count(), count, "{long}: {all:?}");
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} {b}");
}

/// The segments of a part that come from the seam `seam` of its piece, together.
fn from_seam(p: &Part, old: &Piece, seam: usize) -> f64 {
    let s = seams(&old.outline)[seam];
    let n = old.outline.segments();
    let on = |i: usize| (i + n - s.from) % n < (s.to + n - s.from) % n;
    let from = &p.from.as_ref().unwrap().1;
    from.iter().enumerate().filter(|(_, f)| f.is_some_and(on)).map(|(i, _)| schnitt_kern::measure::segment_length(&p.outline, i)).sum()
}

/// Areas of the pieces and parts, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

#[test]
fn every_kind_is_tried() {
    let tried: std::collections::BTreeSet<_> = cases().iter().map(|c| c.kind).collect();
    for k in &Group::of("details").unwrap().kinds {
        assert!(tried.contains(k.key), "{}", k.key);
    }
}

/// Whichever way round the piece is drawn, and wherever it lies, the same comes out, whole.
#[test]
fn the_same_comes_out_mirrored_turned_and_drawn_backwards() {
    for c in cases() {
        let plain = measures(&work(&c, Affine::IDENTITY, false));
        let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 70.0, 3.0]);
        let turn = Affine::rotate(0.12);
        for (by, back) in [(Affine::IDENTITY, false), (Affine::IDENTITY, true), (mirror, false), (mirror, true), (turn, false), (turn * mirror, true)]
        {
            let made = work(&c, by, back);
            for (name, l) in made
                .changes
                .iter()
                .filter_map(|c| Some(("change", c.outline.as_ref()?)))
                .chain(made.parts.iter().map(|p| (p.name.as_str(), &p.outline)))
            {
                assert!(l.closed && !crosses_itself(l) && area(l) > 1.0, "{} {:?} {name}", c.kind, c.set);
            }
            for change in made.changes.iter().filter(|c| c.outline.is_some()) {
                assert_eq!(change.segments.len(), change.outline.as_ref().unwrap().segments(), "{}", c.kind);
            }
            for (_, from, p) in made.parts.iter().filter_map(|p| p.from.as_ref().map(|(i, f)| (i, f, p))) {
                assert_eq!(from.len(), p.outline.segments(), "{} {}", c.kind, p.name);
            }
            let now = measures(&made);
            // A place on the cloth has no direction of its own, so a pocket is not turned with the piece.
            assert_eq!(now.len(), plain.len());
            for (i, (a, b)) in now.iter().zip(&plain).enumerate() {
                assert!((a - b).abs() < 2e-3, "{} {:?} {i}: {a} {b} {by:?} {back}\n{:?}", c.kind, c.set, made.says);
            }
        }
    }
}

#[test]
fn a_placket_and_a_binding_are_as_long_as_the_slit() {
    let slit = |o: &Outcome| length(&o.changes[0].lines.iter().find(|d| d.look == Look::Cut).unwrap().line);
    let shirt = made("sleeveSlit", &[("length", 12.0)], vec![sleeve()], &[&[(0, 2, 0.8)]]);
    near(slit(&shirt), 12.0);
    has(&part(&shirt, "Übertritt Ärmelschlitz").outline, 12.0, 1);
    has(&part(&shirt, "Untertritt Ärmelschlitz").outline, 12.0, 2);
    let bound = made("sleeveSlit", &[("style", 1.0), ("length", 12.0)], vec![sleeve()], &[&[(0, 2, 0.8)]]);
    has(&part(&bound, "Einfassung Ärmelschlitz").outline, 2.0 * slit(&bound), 2);
}

#[test]
fn the_bands_are_as_long_as_the_edges_they_are_sewn_to() {
    let polo = made("neckSlit", &[], vec![front()], &[&[(0, CENTRE, 0.4)]]);
    let edge = polo.changes[0].outline.as_ref().unwrap();
    // The edge of the opening is parallel to the centre front, half the placket inside.
    let long = seams(edge).iter().find(|s| (s.start.x - 1.9).abs() < 1e-6 && (s.end.x - 1.9).abs() < 1e-6).unwrap().length;
    for name in ["Blende oben", "Blende unten"] {
        has(&part(&polo, name).outline, long, 2);
    }
    let band = made("frontBand", &[], vec![front()], &[&[(0, CENTRE, 0.4)]]);
    let edge = band.changes[0].outline.as_ref().unwrap();
    let long = seams(edge).iter().find(|s| (s.start.x - 1.9).abs() < 1e-6 && (s.end.x - 1.9).abs() < 1e-6).unwrap().length;
    has(&part(&band, "Blende").outline, long, 2);
}

/// Folded up twice, the hidden buttonholes lie on the centre front.
#[test]
fn hidden_buttonholes_come_to_lie_on_the_buttons() {
    let o = made("hiddenPlacket", &[("buttons", 4.0)], vec![front()], &[&[(0, CENTRE, 0.4)]]);
    let lines = |name: &str| o.changes[0].lines.iter().filter(|d| d.name == name).map(|d| d.line.clone()).collect::<Vec<_>>();
    let folds: Vec<f64> = lines("Umbruch").iter().map(|l| l.nodes[0].p.x).collect();
    let holes = lines("Knopflöcher");
    assert_eq!(holes.len(), 4);
    for l in holes {
        let x = l.nodes[0].p.x;
        near(2.0 * folds[0] - (2.0 * folds[1] - x), 0.0);
    }
}

#[test]
fn a_fly_and_a_zip_open_as_far_as_the_zip_is_long() {
    let trouser = trousers();
    let fly = made("fly", &[], vec![trouser.clone()], &[&[(0, 1, 0.3)]]);
    near(from_seam(part(&fly, "Schlitzbeleg"), &trouser, 1), 18.6);
    has(&part(&fly, "Schlitzuntertritt").outline, 20.0, 2);
    let zip = made("zip", &[("facing", 1.0)], vec![skirt(), skirt()], &[&[(0, 4, 0.4)], &[(1, 4, 0.4)]]);
    near(from_seam(&zip.parts[0], &skirt(), 4), 22.0);
    // The seam goes on below the zip as it was.
    let whole = seams(&skirt().outline)[4].length;
    for c in &zip.changes {
        has(c.outline.as_ref().unwrap(), whole - 20.0, 1);
    }
}

#[test]
fn the_edges_of_a_mitred_corner_are_equally_long_and_the_openings_too() {
    let o = made("vent", &[("way", 1.0)], vec![skirt(), skirt()], &[&[(0, 6, 0.6)], &[(1, 6, 0.6)]]);
    let corner = Point::new(0.0, 60.0);
    for c in &o.changes {
        let l = c.outline.as_ref().unwrap();
        let mitre: Vec<Point> = l
            .iter_segments()
            .filter_map(|s| if s.p0.distance(corner) < 1e-6 { Some(s.p3) } else { (s.p3.distance(corner) < 1e-6).then_some(s.p0) })
            .collect();
        // Here both lie on one line, as the corner is square and its edges are straight.
        let ends = if mitre.len() == 2 {
            mitre
        } else {
            l.iter_segments().find(|s| s.p0.x < 0.0 && s.p3.y > 60.0 || s.p3.x < 0.0 && s.p0.y > 60.0).map(|s| vec![s.p0, s.p3]).unwrap()
        };
        near(ends[0].distance(corner), ends[1].distance(corner));
        near(c.notches[0].distance(corner), 19.0);
    }
}

#[test]
fn a_gusset_is_as_long_as_the_pocket_is_round() {
    let o = work(&placed("cargo", &[("pleat", 4.0), ("hem", 0.0)]), Affine::IDENTITY, false);
    let on = o.changes[0].lines.iter().find(|d| d.line.closed).unwrap();
    let all = seams(&on.line);
    let round = length(&on.line) - all.iter().map(|s| s.length).fold(f64::INFINITY, f64::min);
    has(&part(&o, "Blasebalgstreifen").outline, round, 2);
    // With its pleat laid the pocket is as wide as its place.
    let pocket = &part(&o, "Blasebalgtasche").outline;
    near(area(pocket), area(&on.line) * 24.0 / 20.0);
}

#[test]
fn a_yoke_loses_nothing_and_joins_front_and_back() {
    let clicks: &[&[(usize, usize, f64)]] = &[&[(1, SHOULDER, 0.4)], &[(0, SHOULDER, 0.4)]];
    let both = || vec![front(), back()];
    let all = area(&front().outline) + area(&back().outline);
    for set in [&[("dart", 0.0)] as &[_], &[("dart", 0.0), ("joined", 0.0)], &[("depth", 0.0)]] {
        let o = made("yoke", set, both(), clicks);
        near(o.parts.iter().map(|p| area(&p.outline)).sum(), all);
    }
    let pleat = made("yoke", &[("dart", 0.0), ("pleat", 1.0), ("deep", 3.0)], both(), clicks);
    let long = seams(&back().outline)[CENTRE].length - 11.0;
    near(pleat.parts.iter().map(|p| area(&p.outline)).sum::<f64>() - all, 6.0 * long);
}

#[test]
fn ribbing_is_shorter_than_its_edges_and_takes_its_height_off_them() {
    let clicks: &[&[(usize, usize, f64)]] = &[&[(0, HEM, 0.4), (1, HEM, 0.4)]];
    let o = made("ribbing", &[("share", 80.0), ("shorten", 1.0), ("height", 5.0)], vec![front(), back()], clicks);
    let hems: f64 = o.changes.iter().map(|c| seams(c.outline.as_ref().unwrap()).iter().find(|s| s.start.y == s.end.y).unwrap().length).sum();
    has(&part(&o, "Bündchen").outline, 0.8 * 2.0 * hems, 2);
    near(o.changes[0].outline.as_ref().unwrap().to_path().area().abs(), area(&front().outline) - 5.0 * 0.5 * (22.0 + hems / 2.0));
}

#[test]
fn what_does_not_fit_is_said_in_a_sentence() {
    let g = Group::of("details").unwrap();
    for (kind, set, p, seam, says) in [
        ("sleeveSlit", ("length", 40.0), sleeve(), 2, None),
        ("neckSlit", ("length", 60.0), front(), CENTRE, Some("longer than the centre front")),
        ("fly", ("zip", 40.0), trousers(), 1, Some("longer than this seam")),
        ("zip", ("zip", 100.0), skirt(), 6, Some("longer than this seam")),
        ("vent", ("length", 90.0), skirt(), 6, Some("longer than this seam")),
        ("frontBand", ("width", 3.0), trousers(), 1, Some("straight")),
        ("tab", ("width", 20.0), front(), SHOULDER, Some("wider")),
    ] {
        let k = g.kind(kind).unwrap();
        let mut values = Values::default();
        values.set(k.field(set.0).unwrap(), set.1);
        let clicks = k.asks.iter().enumerate().map(|(i, _)| if i == 0 { vec![(0, on(&p, seam, 0.6))] } else { vec![] }).collect();
        let made = g.work(k, &values, &clicked(&[p], &clicks, Affine::IDENTITY, false));
        match says {
            Some(says) => assert!(made.as_ref().is_err_and(|e| e.contains(says)), "{kind}: {made:?}"),
            None => assert!(made.is_ok(), "{kind}: {made:?}"),
        }
    }
}

/// Every value at both of its limits: whole pieces, or a sentence.
#[test]
fn values_at_their_limits_give_whole_pieces_or_a_sentence() {
    let g = Group::of("details").unwrap();
    for c in cases() {
        let k = g.kind(c.kind).unwrap();
        for f in &k.fields {
            for v in [-1e9, 1e9] {
                let mut values = Values::default();
                c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
                values.set(f, v);
                match g.work(k, &values, &clicked(&c.pieces, &c.clicks, Affine::IDENTITY, false)) {
                    Ok(made) => assert!(made.parts.iter().all(|p| p.outline.closed && area(&p.outline) > 0.1), "{} {}", c.kind, f.key),
                    Err(e) => assert!(!e.is_empty() && !e.ends_with('.'), "{} {}: {e}", c.kind, f.key),
                }
            }
        }
    }
}

#[test]
fn a_vent_has_its_mitred_corner_where_points_lie_close_to_the_hem() {
    let mut p = skirt();
    // The side ends straight for the last bit, and the hem is bent towards the side.
    let last = p.outline.nodes.iter().position(|n| n.p.distance(Point::new(25.0, 60.0)) < 1e-9).unwrap();
    p.outline.nodes[last] = Node { smooth: true, ..Node::new((25.0, 58.0), (25.0, 25.0), (25.0, 58.0)) };
    p.outline.nodes.splice(
        last + 1..=last,
        [Node::new((25.0, 59.5), (25.0, 59.5), (22.0, 59.5)), Node { smooth: true, ..Node::new((12.0, 60.0), (16.0, 60.0), (12.0, 60.0)) }],
    );
    let side = seams(&p.outline).iter().position(|s| s.start.distance(Point::new(21.0, 0.0)) < 1e-9).unwrap();
    for set in [&[][..], &[("way", 1.0)]] {
        let o = made("vent", set, vec![p.clone()], &[&[(0, side, 0.7)], &[]]);
        assert!(!crosses_itself(o.changes[0].outline.as_ref().unwrap()));
    }
}

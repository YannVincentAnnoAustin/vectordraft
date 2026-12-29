//! What was still missing of the books: knickerbockers and stirrup pants, trousers opened at the crease, the
//! sleeve for shoulder pads and the back without a waist dart, on invented pieces.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::closed::open_darts;
use schnitt_kern::measure::{length, seam_line, seams};
use schnitt_kern::shape::{backwards, crosses_itself, inside};
use schnitt_kern::trousers::Leg;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
mod laid;
use bodies::{back_trousers, front_trousers, seam_between};
use laid::{Marked, arm, arm_with_dart};

const NEAR: f64 = 1e-3;

fn work(group: &str, key: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let g = Group::of(group).unwrap();
    let k = g.kind(key).unwrap();
    let mut values = Values::default();
    set.iter().for_each(|(name, v)| values.set(k.field(name).unwrap(), *v));
    g.work(k, &values, input)
}

fn said(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).ok_or_else(|| format!("{label} in {:?}", o.says)).unwrap().value
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < NEAR, "{a} is not {b}");
}

fn sound(o: &Outcome, input: &Input) {
    for c in &o.changes {
        let (line, old) = (c.outline.as_ref().unwrap(), &input.pieces[c.piece].piece);
        assert!(line.closed && !crosses_itself(line));
        assert_eq!(c.segments.len(), line.segments());
        assert!(c.segments.iter().all(|s| s.is_some_and(|s| s < old.outline.segments())), "{:?}", c.segments);
        for i in c.inner.iter().flatten() {
            let on = |p: Point| inside(&line.to_path(), p) || line.nearest(p).unwrap().distance < 0.05;
            assert!(
                i.from < old.inner.len() && i.line.nodes.iter().all(|n| on(n.p)),
                "{:?} {:?}",
                i.from,
                i.line.nodes.iter().map(|n| (n.p, line.nearest(n.p).unwrap().distance)).collect::<Vec<_>>()
            );
        }
    }
    for p in &o.parts {
        assert!(p.outline.closed && !crosses_itself(&p.outline) && p.count > 0, "{}", p.name);
    }
}

/// How pieces lie on the page: turned or mirrored, and drawn round the other way.
fn lies() -> [(Affine, bool); 4] {
    let mirrored = Affine::scale_non_uniform(-1.0, 1.0);
    [
        (Affine::IDENTITY, false),
        (Affine::IDENTITY, true),
        (Affine::translate((70.0, 9.0)) * mirrored, false),
        (Affine::translate((-20.0, 40.0)) * Affine::rotate(0.4) * mirrored, true),
    ]
}

fn laid_down(p: &Piece, (by, against): (Affine, bool)) -> Piece {
    let outline = p.outline.turned(by);
    Piece { outline: if against { backwards(&outline) } else { outline }, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
}

fn none() -> Input {
    Input::default()
}

// Knickerbockers and stirrup pants.

/// How long the seams of `line` are.
fn seams_of(line: &Line) -> Vec<f64> {
    seams(line).iter().map(|s| s.length).collect()
}

#[test]
fn knickerbockers_fit_their_band() {
    for (set, open) in [(vec![], 6.0), (vec![("full", 1.0), ("gather", 5.0)], 10.0), (vec![("band", 42.0), ("below", 7.0), ("dart", 0.0)], 0.0)] {
        let o = work("trousers", "blockKnickers", &set, &none()).unwrap();
        sound(&o, &none());
        let band = said(&o, "Band from notch to notch");
        let closed = said(&o, "Leg at the hem") - open;
        near(closed, band);
        near(said(&o, "Side seam, front"), said(&o, "Side seam, back"));
        assert!((said(&o, "Inner seam, front") - said(&o, "Inner seam, back")).abs() < 0.5);
        // The notches on the band are as far apart as the hem is long, and the hems are on the pieces.
        let [front, back, strip] = &o.parts[..] else { panic!() };
        near(strip.notches[0].distance(strip.notches[1]), band);
        let hem = |p: &Part| {
            let low = p.outline.to_path().bounding_box().y1;
            seams(&p.outline).into_iter().filter(|s| s.start.y > low - 3.0 && s.end.y > low - 3.0).map(|s| s.length).sum::<f64>()
        };
        near(hem(front) + hem(back), said(&o, "Leg at the hem"));
        // Each dart is on the hem with both legs alike.
        for (p, d) in [front, back].iter().flat_map(|p| p.lines.iter().filter(|d| d.name == "Abnäher").map(move |d| (p, d))) {
            let [a, tip, b] = [0, 1, 2].map(|i| d.line.nodes[i].p);
            assert!((a.distance(tip) - b.distance(tip)).abs() < NEAR && inside(&p.outline.to_path(), tip));
            assert!([a, b].iter().all(|q| p.outline.nearest(*q).unwrap().distance < NEAR));
        }
        assert!([front, back].iter().all(|p| p.outline.nearest(p.notches[0]).unwrap().distance < NEAR));
    }
}

/// Every other function for trousers takes them, too, and the underlap at the side is cut on with the one for vents.
#[test]
fn knickerbockers_are_a_base_like_any_other() {
    let o = work("trousers", "blockKnickers", &[], &none()).unwrap();
    let pieces: Vec<Given> = o.parts[..2]
        .iter()
        .map(|p| Given { piece: Piece { outline: p.outline.clone(), inner: p.lines.iter().map(|d| d.line.clone()).collect() }, ..Given::default() })
        .collect();
    let click = |piece: usize, test: &dyn Fn(usize) -> bool| {
        let line = &pieces[piece].piece.outline;
        let all = seams(line);
        let seam = (0..all.len()).find(|s| test(*s)).unwrap();
        vec![Taken { piece, seam, at: all[seam].start.midpoint(all[seam].end), line: None }]
    };
    let inner = |i: usize| click(i, &|s| Leg::read(&pieces[i].piece, s).is_ok());
    let input = Input { pieces: pieces.clone(), taken: vec![inner(0), inner(1)] };
    for key in ["hipster", "crotch", "rise"] {
        assert_eq!(work("trousers", key, &[], &input).unwrap().changes.len(), 2, "{key}");
    }
    // The side seam runs from the lower corner on the left up to the waist.
    let side = |i: usize| {
        let all = seams(&pieces[i].piece.outline);
        let long = said(&o, if i == 0 { "Side seam, front" } else { "Side seam, back" });
        click(i, &|s| (all[s].length - long).abs() < NEAR)
    };
    let input = Input { pieces: pieces.clone(), taken: vec![side(0), side(1)] };
    let made = work("details", "vent", &[("length", 7.0), ("width", 2.5), ("slant", 0.0), ("mitre", 0.0)], &input).unwrap();
    for c in &made.changes {
        let (new, old) = (c.outline.as_ref().unwrap(), &pieces[c.piece].piece.outline);
        let more = new.signed_area().abs() - old.signed_area().abs();
        assert!((more - 7.0 * 2.5).abs() < 1.0, "{more}");
    }
}

#[test]
fn stirrup_pants_have_seams_that_fit_and_a_stirrup() {
    let o = work("trousers", "blockStirrup", &[], &none()).unwrap();
    sound(&o, &none());
    near(said(&o, "Side seam, front"), said(&o, "Side seam, back"));
    assert!((said(&o, "Inner seam, front") - said(&o, "Inner seam, back")).abs() < 0.5);
    // The leg ends where the shortened side does, and the stirrup goes on from there.
    let [front, back] = &o.parts[..] else { panic!() };
    let side = said(&o, "Side with the stretch, without the stirrup");
    for p in [front, back] {
        near(p.outline.to_path().bounding_box().y1, side + 0.5 * said(&o, "Stirrup under the sole"));
        let low = p.outline.to_path().bounding_box().y1;
        let feet: Vec<f64> =
            seams(&p.outline).iter().filter(|s| s.start.y > low - NEAR && s.end.y > low - NEAR && s.length < 10.0).map(|s| s.length).collect();
        assert_eq!(feet.len(), 2, "{feet:?}");
        feet.iter().for_each(|f| near(*f, 3.0));
    }
    assert!(said(&o, "Leg at the ankle") < 26.0);
    let less = work("trousers", "blockStirrup", &[("shorter", 0.0)], &none()).unwrap();
    assert!(said(&less, "Side seam, front") > said(&o, "Side seam, front") + 3.0);
}

// Trousers opened at the crease.

fn legs(lie: (Affine, bool)) -> Input {
    let of = |p: Piece, a: (f64, f64), b: (f64, f64)| {
        let p = laid_down(&p, lie);
        let on = |(x, y): (f64, f64)| {
            let q = lie.0 * Point::new(x, y);
            (q.x, q.y)
        };
        let seam = seam_between(&p, on(a), on(b));
        (p, seam)
    };
    let all = [of(front_trousers(), (16.0, 26.5), (10.5, 104.0)), of(back_trousers(), (21.0, 27.3), (12.0, 104.0))];
    let taken = all.iter().enumerate().map(|(piece, (p, seam))| vec![Taken { piece, seam: *seam, at: seams(&p.outline)[*seam].start, line: None }]);
    Input { taken: taken.collect(), pieces: all.iter().map(|(p, _)| Given { piece: p.clone(), ..Given::default() }).collect() }
}

#[test]
fn trousers_opened_at_the_crease_keep_waist_and_seams() {
    let mut areas: Vec<f64> = vec![];
    for lie in lies() {
        let input = legs(lie);
        let o = work("trousers", "openedCrease", &[], &input).unwrap();
        sound(&o, &input);
        near(said(&o, "Waist, front"), said(&o, "Waist before, front"));
        near(said(&o, "Waist, back"), said(&o, "Waist before, back"));
        let long = |p: Piece, a, b| seams(&p.outline)[seam_between(&p, a, b)].length;
        let side = long(back_trousers(), (-12.0, -0.5), (-12.0, 104.0)) - long(front_trousers(), (-11.0, 0.0), (-10.5, 104.0));
        let inner = long(back_trousers(), (21.0, 27.3), (12.0, 104.0)) - long(front_trousers(), (16.0, 26.5), (10.5, 104.0));
        near(said(&o, "Side seam, back") - said(&o, "Side seam, front"), side);
        near(said(&o, "Inner seam, back") - said(&o, "Inner seam, front"), inner);
        // Four seams and two creases give their width.
        let wider = said(&o, "Leg at the hem") - said(&o, "Leg at the hem before");
        assert!((wider - 40.0).abs() < 2.0, "{wider}");
        assert!(o.changes.iter().all(|c| open_darts(c.outline.as_ref().unwrap()).is_empty()));
        areas.push(o.changes.iter().map(|c| c.outline.as_ref().unwrap().signed_area().abs()).sum());
    }
    areas.iter().for_each(|a| assert!((a - areas[0]).abs() < 0.01, "{areas:?}"));
}

#[test]
fn nothing_opened_leaves_the_leg_and_only_closes_the_dart() {
    let input = legs(lies()[0]);
    let o = work("trousers", "openedCrease", &[("crease", 0.0), ("seams", 0.0), ("over", 0.0), ("deeper", 0.0)], &input).unwrap();
    assert!((said(&o, "Leg at the hem") - said(&o, "Leg at the hem before")).abs() < 0.3);
    let half = work("trousers", "openedCrease", &[("crease", 4.0), ("seams", 0.0)], &input).unwrap();
    assert!(said(&half, "Leg at the hem") > said(&o, "Leg at the hem") + 7.0);
}

/// A notch on a seam that swings out is on it afterwards, and the grain at the crease stays upright.
#[test]
fn notches_and_grain_go_along_when_the_crease_opens() {
    let mut input = legs(lies()[0]);
    let old = &input.pieces[0].piece.outline;
    let notches: Vec<Point> = [(-30.0, 10.0), (-30.0, 45.0), (-30.0, 90.0), (30.0, 60.0)].map(|p| old.nearest(Point::from(p)).unwrap().p).to_vec();
    input.pieces[0].notches.clone_from(&notches);
    let o = work("trousers", "openedCrease", &[], &input).unwrap();
    let c = &o.changes[0];
    let by = |p: Point| c.moved.iter().find(|(l, by)| inside(&l.turned(by.inverse()).to_path(), p)).unwrap().1;
    for n in notches {
        assert!(c.outline.as_ref().unwrap().nearest(by(n) * n).unwrap().distance < NEAR, "{n:?}");
    }
    assert_eq!(by(Point::new(0.2, 62.0)), Affine::IDENTITY);
}

// The sleeve for shoulder pads.

/// The sleeve, and the armholes when they are clicked as well.
fn sleeve(s: &Marked, bodies: bool) -> Input {
    let click = |piece: usize, m: &Marked, at: Point| {
        let line = &m.piece.outline;
        let at = line.nearest(at).unwrap().p;
        let all = seams(line);
        let far = |i: &usize| seam_line(line, &all[*i]).nearest(at).unwrap().distance;
        vec![Taken { piece, seam: (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap(), at, line: None }]
    };
    let given = |m: &Marked| Given { piece: m.piece.clone(), ..Given::default() };
    let (f, b) = (laid::front(), laid::back());
    let mut out = Input { pieces: vec![given(s)], taken: vec![click(0, s, s.at[0].lerp(s.at[1], 0.2)), vec![], vec![]] };
    if bodies {
        out.pieces.extend([given(&f), given(&b)]);
        out.taken[1] = click(1, &f, f.at[2].lerp(f.at[1], 0.2));
        out.taken[2] = click(2, &b, b.at[2].lerp(b.at[1], 0.2));
    }
    out
}

#[test]
fn a_sleeve_for_pads_gets_a_higher_and_longer_cap() {
    for s in [arm(), arm_with_dart()] {
        for by in [(Affine::IDENTITY, false), (Affine::FLIP_X, true), (Affine::rotate(1.4), false)] {
            let input = sleeve(&s.turned(by.0, by.1), true);
            let o = work("arms", "padSleeve", &[], &input).unwrap();
            sound(&o, &input);
            let (cap, before) = (said(&o, "Cap of the sleeve"), said(&o, "Cap before"));
            assert!(cap > before + 1.0, "{cap} {before}");
            near(said(&o, "Ease of the cap") - said(&o, "Ease of the cap before"), cap - before);
            // The cap that is told is on the piece, and the seams of the sleeve stay.
            let line = o.changes[0].outline.as_ref().unwrap();
            assert!(seams_of(line).iter().any(|l| (l - cap).abs() < NEAR), "{cap} {:?}", seams_of(line));
            let old = &input.pieces[0].piece.outline;
            for label in ["Sleeve seam, front edge", "Sleeve seam, back edge"] {
                assert!(seams_of(old).iter().any(|l| (l - said(&o, label)).abs() < NEAR), "{label}");
            }
            let more = work("arms", "padSleeve", &[("pad", 4.0), ("front", 1.0), ("back", 1.0)], &input).unwrap();
            assert!(said(&more, "Cap of the sleeve") > cap + 1.0);
        }
    }
}

#[test]
fn a_cap_for_pads_gets_the_ease_that_is_asked_for() {
    let input = sleeve(&arm(), true);
    let ease = said(&work("arms", "padSleeve", &[], &input).unwrap(), "Ease of the cap before");
    for more in [2.5, 4.0] {
        let o = work("arms", "padSleeve", &[("fit", 1.0), ("ease", ease + more)], &input).unwrap();
        near(said(&o, "Ease of the cap"), ease + more);
        assert!(said(&o, "Opened behind") > said(&o, "Opened in front"));
    }
    let alone = sleeve(&arm(), false);
    assert!(work("arms", "padSleeve", &[("fit", 1.0)], &alone).unwrap_err().contains("armholes"));
    let nothing = work("arms", "padSleeve", &[("pad", 0.0)], &alone).unwrap();
    near(said(&nothing, "Cap of the sleeve"), said(&nothing, "Cap before"));
}

/// Front and back raised for the same pad get about as much longer round the armhole as the cap does, and the neck stays.
#[test]
fn the_cap_grows_with_armholes_raised_for_the_same_pad() {
    let clicked = bodies::input(&[(&bodies::front(), &[bodies::SHOULDER]), (&bodies::back(), &[bodies::SHOULDER])]);
    let o = work("darts", "raise", &[], &clicked).unwrap();
    let mut longer = 0.0;
    for c in &o.changes {
        let (new, old) = (c.outline.as_ref().unwrap(), &clicked.pieces[c.piece].piece.outline);
        let neck = seams(old)[bodies::NECK].length;
        assert!(seams_of(new).iter().any(|l| (l - neck).abs() < NEAR));
        longer += length(new) - length(old);
    }
    for piece in ["first", "second"] {
        let of = |when: &str| said(&o, &format!("Shoulder of the {piece} piece {when}"));
        longer -= of("after") - of("before");
    }
    let cap = work("arms", "padSleeve", &[], &sleeve(&arm(), false)).unwrap();
    let grown = said(&cap, "Cap of the sleeve") - said(&cap, "Cap before");
    assert!((grown - longer).abs() < 0.5, "{grown} {longer}");
}

// The back without a waist dart.

/// A back with its centre on the right and a dart at the waist; `drawn` as a line on it. The notch is at (22.5, 14.6) or so.
fn back(drawn: bool) -> Piece {
    let dart = [(30.5, 42.8), (29.3, 26.0), (28.0, 42.9)].map(|p| Node::corner(Point::from(p)));
    let mut nodes = vec![
        Node::new((40.0, 2.0), (40.0, 2.0), (36.0, 2.0)),
        Node::new((33.0, 0.0), (33.6, 1.6), (33.0, 0.0)),
        Node::new((20.2, 4.0), (20.2, 4.0), (23.4, 11.0)),
        Node::new((17.0, 22.5), (23.0, 21.5), (17.0, 22.5)),
        Node::corner((18.0, 43.2)),
    ];
    let mut inner = vec![Line::polyline([(40.0, 22.5), (17.0, 22.5)])];
    if drawn {
        nodes.extend([dart[2], dart[0]]);
        inner.push(Line { nodes: dart.to_vec(), closed: false });
    } else {
        nodes.extend([dart[2], dart[1], dart[0]]);
    }
    nodes.push(Node::corner((40.0, 43.0)));
    Piece { outline: Line { nodes, closed: true }, inner }
}

fn without(p: &Piece, by: Affine, set: &[(&str, f64)]) -> (Input, Result<Outcome, String>) {
    let at = |x, y| vec![Taken { piece: 0, seam: 0, at: by * Point::new(x, y), line: None }];
    let up = Some(by * Point::new(0.0, -1.0) - by * Point::ZERO);
    let input = Input { pieces: vec![Given { piece: p.clone(), notches: vec![], up }], taken: vec![at(29.2, 42.0), at(22.0, 15.0)] };
    let o = work("darts", "noWaistDart", set, &input);
    (input, o)
}

#[test]
fn a_back_without_its_dart_keeps_waist_and_side_seam() {
    let side = Point::new(17.0, 22.5).distance(Point::new(18.0, 43.2));
    for set in [vec![], vec![("way", 1.0)], vec![("share", 50.0)], vec![("share", 0.0)], vec![("way", 1.0), ("share", 30.0)]] {
        for drawn in [false, true] {
            let mut waists = vec![];
            for lie in lies() {
                let (input, o) = without(&laid_down(&back(drawn), lie), lie.0, &set);
                let o = o.map_err(|e| format!("{set:?} {drawn}: {e}")).unwrap();
                sound(&o, &input);
                near(said(&o, "Waist"), said(&o, "Waist before, with the dart sewn"));
                let line = o.changes[0].outline.as_ref().unwrap();
                assert!(open_darts(line).is_empty());
                let has = |l: f64| seams_of(line).iter().any(|s| (s - l).abs() < NEAR);
                assert!(has(side), "{set:?} {:?}", seams_of(line));
                assert!(has(said(&o, "Waist")), "{set:?} {:?} {}", seams_of(line), said(&o, "Waist"));
                assert!((said(&o, "Armhole") - said(&o, "Armhole before")).abs() < 0.15);
                waists.push(said(&o, "Closed to the armhole"));
            }
            waists.iter().for_each(|v| near(*v, waists[0]));
        }
    }
}

/// The other dart of two stays as it is.
#[test]
fn only_the_dart_that_was_clicked_goes() {
    let mut p = back(false);
    let i = p.outline.nodes.len() - 1;
    p.outline.nodes.splice(i..i, [(35.0, 42.9), (34.4, 30.0), (33.8, 42.9)].into_iter().rev().map(|q| Node::corner(Point::from(q))));
    for set in [vec![], vec![("way", 1.0)], vec![("share", 40.0)]] {
        let (input, o) = without(&p, Affine::IDENTITY, &set);
        let o = o.unwrap();
        sound(&o, &input);
        near(said(&o, "Waist"), said(&o, "Waist before, with the dart sewn"));
        let left = open_darts(o.changes[0].outline.as_ref().unwrap());
        assert_eq!(left.len(), 1);
        near(left[0].mouth(), 1.2);
    }
}

/// At the ends of every value there is a whole piece or an error.
#[test]
fn no_value_breaks_the_sleeve_or_the_back() {
    let (sleeve, (back, _)) = (sleeve(&arm_with_dart(), true), without(&back(false), Affine::IDENTITY, &[]));
    for (group, key, input) in [("arms", "padSleeve", &sleeve), ("darts", "noWaistDart", &back)] {
        for f in &Group::of(group).unwrap().kind(key).unwrap().fields {
            let ends = match f.entry {
                Entry::Number { start, least, most, .. } => vec![least, 0.5 * (start + most), most],
                Entry::Tick(_) => vec![0.0, 1.0],
                Entry::Choice(all) => (0..all.len()).map(|i| i as f64).collect(),
            };
            for v in ends {
                let mut set = vec![(f.key, v)];
                set.extend(f.with.map(|(key, at)| (key, at as f64)));
                match work(group, key, &set, input) {
                    Ok(o) => sound(&o, input),
                    Err(e) => assert!(!e.is_empty() && f.key != "way", "{key} {set:?}"),
                }
            }
        }
    }
}

#[test]
fn the_places_for_the_waist_dart_are_checked() {
    let p = back(false);
    let (mut input, _) = without(&p, Affine::IDENTITY, &[]);
    input.taken[1][0].at = Point::new(40.0, 20.0);
    assert!(work("darts", "noWaistDart", &[], &input).unwrap_err().contains("armhole"));
    input.taken[0][0].at = Point::new(26.0, 2.0);
    assert!(work("darts", "noWaistDart", &[], &input).is_err());
}

//! Culottes, pockets and flounces cut from a skirt, and the pinafore dress. Every one of them runs through all
//! poses and to the ends of its ranges in `book_skirts.rs`; here is what must fit together, measured on the
//! outlines themselves.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{Seam, length, place_on, seam_line, seams, segment_length};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Piece};

const SAME: f64 = 1e-3;

fn work(group: &str, key: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let g = Group::of(group).unwrap();
    let k = g.kind(key).unwrap();
    let mut v = Values::default();
    set.iter().for_each(|(f, to)| v.set(k.field(f).unwrap(), *to));
    let o = g.work(k, &v, input)?;
    for (l, from) in o.parts.iter().map(|p| (&p.outline, &p.from)) {
        assert!(l.closed && !crosses_itself(l) && l.to_path().area().abs() > 20.0, "{key} {set:?}");
        assert!(from.as_ref().is_none_or(|(_, s)| s.len() == l.segments()), "{key} {set:?}");
    }
    Ok(o)
}

fn piece(p: &Part) -> Piece {
    Piece { outline: p.outline.clone(), inner: vec![] }
}

/// The skirt block of this length, straight down the page.
fn block(long: f64) -> [Piece; 2] {
    let o = work("skirts", "block", &[("long", long)], &Input::default()).unwrap();
    [piece(&o.parts[0]), piece(&o.parts[1])]
}

/// A skirt from a part of a circle, brought upright by reading it as a skirt once.
fn bell() -> [Piece; 2] {
    let o = work("parts", "skirtFlared", &[], &Input { pieces: vec![], taken: vec![vec![]; 1] }).unwrap();
    [piece(&o.parts[0]), piece(o.parts.last().unwrap())]
}

/// Both waists clicked; `to` lays the pieces somewhere else, and `back` draws them the other way round.
fn clicked(skirt: &[Piece; 2], to: Affine, back: bool) -> Input {
    let lie = |p: &Piece| {
        let l = p.outline.turned(to);
        Given { piece: Piece { outline: if back { backwards(&l) } else { l }, inner: vec![] }, ..Given::default() }
    };
    let pieces: Vec<Given> = skirt.iter().map(lie).collect();
    // The waist is the seam that the function takes: the one with the smallest number that works.
    let waist = |i: usize| {
        let all = seams(&pieces[i].piece.outline);
        let one = |s: &usize| {
            let taken = Taken { seam: *s, at: place_on(&pieces[i].piece.outline, &all[*s], 0.5 * all[*s].length), ..Taken::default() };
            let input = Input { pieces: vec![pieces[i].clone()], taken: vec![vec![taken], vec![]] };
            let hem = work("skirts", "length", &[("longer", 1.0), ("out", 0.0)], &input);
            // Only from the waist does the side seam get longer where the hem is, away from the darts.
            hem.is_ok_and(|o| o.says.iter().any(|s| s.label.starts_with("Waist") && s.value < 45.0))
        };
        (0..all.len()).find(one).unwrap()
    };
    let taken = (0..2).map(|i| vec![Taken { piece: i, seam: waist(i), ..Taken::default() }]).collect();
    Input { pieces, taken }
}

fn upright(skirt: &[Piece; 2]) -> Input {
    clicked(skirt, Affine::IDENTITY, false)
}

fn said(o: &Outcome, label: &str) -> f64 {
    let found = o.says.iter().find(|s| s.label == label);
    assert!(found.is_some(), "{label}: {:?}", o.says);
    found.unwrap().value
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    let found = o.parts.iter().find(|p| p.name == name);
    assert!(found.is_some(), "{name}: {:?}", o.parts.iter().map(|p| &p.name).collect::<Vec<_>>());
    found.unwrap()
}

fn same(a: f64, b: f64, told: &str) {
    assert!((a - b).abs() < SAME, "{told}: {a} {b}");
}

/// The seam whose middle is nearest to `p`.
fn seam_at(l: &Line, p: Point) -> Seam {
    let far = |s: &Seam| seam_line(l, s).nearest(p).map_or(f64::MAX, |n| n.distance);
    seams(l).into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
}

fn area(p: &Part) -> f64 {
    p.outline.to_path().area().abs()
}

/// The inner leg lies farthest from the side: on an upright piece with its centre on the left it is the seam
/// on its left edge.
fn inner_leg(p: &Part) -> f64 {
    let b = p.outline.to_path().bounding_box();
    seam_at(&p.outline, Point::new(b.x0 - 0.5, b.y1 - 3.0)).length
}

#[test]
fn culottes_have_legs_that_fit_and_keep_waist_and_sides() {
    let skirt = block(50.0);
    let old = work("skirts", "length", &[("longer", 0.0), ("out", 0.0)], &upright(&skirt)).unwrap();
    for set in [vec![], vec![("how", 1.0), ("open", 6.0)], vec![("hip", 120.0), ("rise", 29.0)]] {
        let o = work("skirts", "culottesFlared", &set, &upright(&skirt)).unwrap();
        same(said(&o, "Waist, all round"), said(&old, "Waist, all round"), "waist");
        same(said(&o, "Side seam, front"), said(&old, "Side seam, front"), "side");
        same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "sides");
        let legs = ["Hosenrock vorne", "Hosenrock hinten"].map(|n| inner_leg(part(&o, n)));
        same(legs[0], legs[1], "inner legs");
        same(legs[0], said(&o, "Inner leg, front"), "inner leg as said");
        // The hem gets wider by the cuts, not only by the legs.
        let legs = 2.0 * (2.0 * 12.5 + 0.5);
        assert!(said(&o, "Hem, all round") > said(&old, "Hem, all round") + legs + 4.0 * 3.0);
        assert!(said(&o, "Crotch seam, back") > said(&o, "Crotch seam, front"));
    }
    assert!(work("skirts", "culottesFlared", &[("rise", 50.0)], &upright(&skirt)).unwrap_err().contains("above the crotch"));
}

#[test]
fn a_leg_on_a_circle_skirt_swings_out_and_stays_as_long() {
    let skirt = bell();
    let hem = |open: f64| {
        let o = work("skirts", "culottesBell", &[("open", open)], &upright(&skirt)).unwrap();
        same(said(&o, "Inner leg, front"), said(&o, "Inner leg, back"), "inner legs");
        same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "sides");
        said(&o, "Hem, all round")
    };
    let (plain, open) = (hem(0.0), hem(4.0));
    // An arc of 4 cm across in each of four legs.
    assert!((open - plain - 16.0).abs() < 0.1, "{plain} {open}");
}

#[test]
fn pleats_hide_the_crotch_and_leave_the_waist_as_long() {
    let skirt = block(75.0);
    for count in 0..3 {
        for toward in 0..2 {
            let set = [("count", f64::from(count)), ("toward", f64::from(toward))];
            let o = work("skirts", "culottesPleats", &set, &upright(&skirt)).unwrap();
            same(said(&o, "Waist before"), said(&o, "Waist with the pleats laid"), &format!("{set:?}"));
            same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "sides");
            for (name, old) in ["Hosenrock vorne", "Hosenrock hinten"].into_iter().zip(&skirt) {
                let p = part(&o, name);
                same(inner_leg(p), said(&o, "Inner leg, front"), name);
                assert_eq!(p.lines.iter().filter(|l| l.look == Look::Arrow).count(), 3 - count as usize);
                // The cloth of the pleats, 16 cm at the centre and 9 in each other, down the whole length.
                let more = area(p) - old.outline.to_path().area().abs();
                assert!(more > 73.0 * (16.0 + 7.0 * f64::from(2 - count)), "{name} {more}");
            }
        }
    }
    assert!(work("skirts", "culottesPleats", &[("first", 7.0)], &upright(&skirt)).unwrap_err().contains("too deep"));
}

#[test]
fn a_band_with_points_is_as_long_as_the_waist() {
    let skirt = block(50.0);
    let waist = said(&work("skirts", "length", &[("longer", 0.0), ("out", 0.0)], &upright(&skirt)).unwrap(), "Waist, all round");
    let o = work("skirts", "culottesBand", &[("lap", 3.0)], &upright(&skirt)).unwrap();
    let band = part(&o, "Bund mit Spitzen");
    same(2.0 * seam_at(&band.outline, Point::new(5.0, 0.5)).length, waist, "band");
    let b = band.outline.to_path().bounding_box();
    same(b.width(), 0.5 * waist + 3.0, "underlap");
    same(b.height(), 12.0, "points");
}

#[test]
fn a_pocket_that_stands_away_keeps_waist_and_side() {
    let skirt = block(61.5);
    let mut wide = 0.0;
    for out in [3.0, 6.0, 9.0] {
        let o = work("skirts", "conePocket", &[("out", out)], &upright(&skirt)).unwrap();
        same(said(&o, "Waist of the front before"), said(&o, "Waist of the front, pleat laid"), "waist");
        same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "side");
        let away = said(&o, "Pocket opening that stands away");
        assert!(away > said(&o, "Pocket opening before") && away > wide);
        wide = away;
        // The bag folds in its middle: both its ends lie on each other, across that fold.
        let p = part(&o, "Vorderrock mit Tütentasche");
        let fold = p.lines.iter().find(|l| l.name == "Umbruch Beutel").unwrap();
        let (a, b) = (fold.line.nodes[0].p, fold.line.nodes[1].p);
        let over = |q: Point| {
            let n = (b - a).normalize();
            a + 2.0 * (q - a).dot(n) * n - (q - a)
        };
        let bag = seams(&p.outline).into_iter().find(|s| seam_line(&p.outline, s).nearest(b).is_some_and(|n| n.distance < 1e-3)).unwrap();
        assert!(over(bag.start).distance(bag.end) < SAME, "{out}");
    }
}

#[test]
fn a_level_pocket_takes_the_side_part_out_of_the_front() {
    let skirt = block(61.5);
    let mut sizes = vec![];
    for (count, rise) in [(0.0, 0.5), (0.0, -4.0), (2.0, 0.5), (3.0, 0.5)] {
        let o = work("skirts", "levelPocket", &[("count", count), ("rise", rise)], &upright(&skirt)).unwrap();
        same(said(&o, "Pocket opening"), 13.0, "opening");
        same(said(&o, "Waist of the front before"), said(&o, "Waist of the skirt and of the side part"), "waist");
        same(said(&o, "Seam on the skirt beside the pocket"), said(&o, "Seam on the side part, pleats laid"), "seam");
        same(said(&o, "Side seam before"), said(&o, "Side seam of the skirt and of the side part"), "side");
        let [main, side] = ["Vorderrock", "Seitenteil am Eingriff"].map(|n| area(part(&o, n)));
        if count == 0.0 {
            let all = skirt[0].outline.to_path().area().abs();
            assert!((main + side - all).abs() < 0.02 * all, "{main} {side} {all}");
        }
        sizes.push(side);
    }
    assert!(sizes[2] > sizes[0] + 20.0 && sizes[3] > sizes[2]);
}

#[test]
fn a_flounce_is_as_long_as_the_edge_it_was_cut_from() {
    let skirt = block(50.0);
    let side = said(&work("skirts", "length", &[("longer", 0.0), ("out", 0.0)], &upright(&skirt)).unwrap(), "Side seam, front");
    let mut wide = 0.0;
    for round in [45.0, 90.0, 180.0, 300.0] {
        let o = work("skirts", "hemFlounce", &[("round", round)], &upright(&skirt)).unwrap();
        let l = &part(&o, "Volant").outline;
        let half = o.changes[0].outline.as_ref().unwrap();
        let hem = seam_at(half, Point::new(5.0, 50.0));
        same(seam_at(l, part(&o, "Volant").notches[0]).length, 2.0 * hem.length, "flounce");
        same(said(&o, "Side seam, front"), side, "side");
        let low = said(&o, "Hem of the flounce, all round");
        assert!(low > wide);
        wide = low;
    }
    // On a skirt whose front and back differ, each gets its own.
    let [front, mut back] = block(50.0);
    back.outline = back.outline.turned(Affine::scale_non_uniform(1.1, 1.0));
    let o = work("skirts", "hemFlounce", &[], &upright(&[front, back])).unwrap();
    assert!(area(part(&o, "Volant hinten")) > area(part(&o, "Volant vorne")));
}

#[test]
fn a_waterfall_lies_along_the_waist_when_it_is_turned_back() {
    let skirt = block(95.0);
    for count in [1.0, 5.0, 7.0] {
        let o = work("skirts", "waterfall", &[("count", count), ("top", 3.0)], &upright(&skirt)).unwrap();
        same(said(&o, "Waist of the front"), said(&o, "Upper edge of the flounce, pleats laid"), "waist");
        same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "side");
        let p = part(&o, "Überrock vorne");
        // The pleats end on the outer edge, also where that was evened out.
        for l in p.lines.iter().filter(|l| l.name.starts_with("Faltenbruch") || l.name == "Anlegelinie") {
            assert!(l.line.nodes.iter().all(|n| p.outline.nearest(n.p).unwrap().distance < 0.01), "{count} {}", l.name);
        }
    }
}

/// Mirrored, turned and drawn the other way round, the pieces come out as large and where the skirt lies.
#[test]
fn it_does_not_matter_how_the_skirt_lies() {
    let skirt = block(80.0);
    let to = Affine::translate((40.0, 15.0)) * Affine::rotate(2.1) * Affine::FLIP_X;
    for key in ["culottesFlared", "culottesPleats", "conePocket", "levelPocket", "hemFlounce", "waterfall"] {
        let plain = work("skirts", key, &[], &upright(&skirt)).unwrap();
        let other = work("skirts", key, &[], &clicked(&skirt, to, true)).unwrap();
        for (a, b) in plain.parts.iter().zip(&other.parts) {
            assert!((area(a) - area(b)).abs() < 0.01 && (length(&a.outline) - length(&b.outline)).abs() < 0.01, "{key} {}", a.name);
            // A segment that takes the place of an old one is the same old seam in both.
            let kept = |p: &Part, given: &Given| -> f64 {
                let Some((_, from)) = &p.from else { return 0.0 };
                assert!(from.iter().flatten().all(|s| *s < given.piece.outline.segments()));
                from.iter().enumerate().filter(|(_, f)| f.is_some()).map(|(i, _)| segment_length(&p.outline, i)).sum()
            };
            let input = [upright(&skirt), clicked(&skirt, to, true)];
            let i = a.from.as_ref().map_or(0, |f| f.0);
            assert!((kept(a, &input[0].pieces[i]) - kept(b, &input[1].pieces[i])).abs() < 0.01, "{key} {}", a.name);
        }
    }
}

const FIGURES: [&[(&str, f64)]; 3] = [
    &[],
    &[
        ("bust", 80.0),
        ("waist", 62.0),
        ("hip", 88.0),
        ("backWide", 15.5),
        ("armWide", 8.4),
        ("bustWide", 16.1),
        ("backLong", 40.5),
        ("frontLong", 43.0),
        ("bustDeep", 25.5),
        ("shoulder", 11.8),
    ],
    &[
        ("bust", 116.0),
        ("waist", 100.0),
        ("hip", 122.0),
        ("backWide", 20.2),
        ("armWide", 14.0),
        ("bustWide", 23.8),
        ("backHigh", 22.5),
        ("backLong", 43.0),
        ("frontLong", 49.5),
        ("bustDeep", 33.0),
        ("neck", 7.6),
        ("shoulder", 13.0),
    ],
];

#[test]
fn the_dress_has_its_measures_and_seams_that_fit() {
    for figure in FIGURES {
        let of = |key: &str, start: f64| figure.iter().find(|(k, _)| *k == key).map_or(start, |(_, v)| *v);
        let o = work("skirts", "dress", figure, &Input::default()).unwrap();
        same(said(&o, "Side seam, front"), said(&o, "Side seam, back"), "sides");
        same(said(&o, "Hip, all round"), of("hip", 100.0) + 6.0, "hip");
        same(said(&o, "Waist, all round, darts closed"), of("waist", 76.0) + 10.0, "waist");
        let ease = said(&o, "Shoulder, back") - said(&o, "Shoulder, front, dart closed");
        assert!((0.0..1.6).contains(&ease), "{figure:?}: {ease}");
        // Across at the hip, front and back together.
        let wide: f64 = o.parts.iter().map(|p| length(&p.lines.iter().find(|l| l.name == "Hüftlinie").unwrap().line)).sum();
        same(2.0 * wide, said(&o, "Hip, all round"), "hip line");
    }
}

#[test]
fn a_dress_with_princess_seams_fits_piece_by_piece() {
    for figure in FIGURES {
        let whole = work("skirts", "dress", figure, &Input::default()).unwrap();
        let mut hems = vec![];
        for flare in [0.0, 4.0] {
            let set = [figure, &[("cut", 1.0), ("flare", flare), ("side", flare)]].concat();
            let o = work("skirts", "dress", &set, &Input::default()).unwrap();
            assert_eq!(o.parts.len(), 4);
            for at in ["in front", "at the back"] {
                same(said(&o, &format!("Seam {at}, middle piece")), said(&o, &format!("Seam {at}, side piece")), at);
            }
            // The side seams of the pieces themselves.
            let side = |n: &str| {
                let l = &part(&o, n).outline;
                let b = l.to_path().bounding_box();
                seam_at(l, Point::new(b.x1, b.y1 - 5.0)).length
            };
            same(side("Vorderteil Seite"), side("Rückenteil Seite"), "sides");
            same(side("Vorderteil Seite"), said(&whole, "Side seam, front"), "side");
            hems.push(o.parts.iter().map(|p| p.outline.to_path().bounding_box().width()).sum::<f64>());
            let points = |p: &Part| p.outline.iter_segments().map(|s| s.eval(0.5)).all(Point::is_finite);
            assert!(o.parts.iter().all(points));
        }
        assert!(hems[1] > hems[0] + 8.0, "{hems:?}");
    }
}

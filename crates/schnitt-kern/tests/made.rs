//! Pieces made from measures and from other pieces, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::allowance::darts;
use schnitt_kern::made::lining::{Lining, LiningError, facing_edge, interfacing, lining};
use schnitt_kern::made::{Base, Input, Kind, Made, MadeError, Role, Unit, Values, make};
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::shape::{crosses_itself, inside};
use schnitt_kern::{Amount, Cut, Line, Piece, Side};

#[path = "made/shapes.rs"]
mod shapes;
use shapes::{back, bodice, centre_only, front, others, skirt, sleeve};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} is not {b}");
}

fn lengths(l: &[f64]) -> Input {
    Input { lengths: l.to_vec(), pieces: vec![] }
}

fn from(pieces: Vec<Base>) -> Input {
    Input { lengths: vec![], pieces }
}

fn sewn(m: &Made) -> f64 {
    m.sewn.iter().map(length).sum()
}

/// What `kind` needs, the usual way.
fn usual(kind: Kind) -> Input {
    match kind {
        Kind::Fitted => bodice(62.0, true),
        Kind::Dirndl | Kind::Corset => bodice(43.0, true),
        Kind::Culottes => from(vec![centre_only(skirt(1)), centre_only(skirt(2))]),
        Kind::BandContour => from(vec![skirt(1), skirt(2)]),
        Kind::TurnUp => from(vec![sleeve()]),
        _ => Input::default(),
    }
}

/// Everything about a piece that has to be so whatever its measures.
fn sound(m: &Made) {
    assert!(m.outline.closed && area(&m.outline) > 1.0 && !crosses_itself(&m.outline), "{}", m.name);
    let on = |p: Point| m.outline.nearest(p).unwrap().distance < 1e-3;
    assert!(m.notches.iter().all(|p| on(*p)), "a notch of {} is off the edge", m.name);
    assert!(m.grain.is_some(), "{} has no grain", m.name);
    let grain = m.grain.as_ref().unwrap();
    let path = m.outline.to_path();
    assert!(inside(&path, grain.nodes[1].p) && inside(&path, grain.nodes[4].p), "the grain of {} leaves it", m.name);
    if let Some((a, b)) = m.cutting.fold {
        assert!(a.distance(b) > 1.0 && [0.0, 0.3, 0.7, 1.0].iter().all(|t| on(a.lerp(b, *t))), "the fold of {}", m.name);
    }
    assert!(m.cutting.count > 0);
}

#[test]
fn every_kind_makes_sound_pieces_that_lie_apart() {
    for kind in Kind::ALL {
        let made = make(kind, &Values::default(), &usual(kind)).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        made.iter().for_each(sound);
        for (i, a) in made.iter().enumerate() {
            assert!(made.iter().skip(i + 1).all(|b| a.bounds().intersect(b.bounds()).area() < 1e-9), "{kind:?}");
        }
        assert_eq!(Kind::from_key(kind.key()), Some(kind));
        for m in kind.measures() {
            assert!((m.least..=m.most).contains(&m.start), "{kind:?} {}", m.key);
        }
    }
}

#[test]
fn any_measure_at_the_end_of_its_range_makes_a_sound_piece_or_says_why_not() {
    for kind in Kind::ALL {
        for m in kind.measures() {
            for v in [m.least, m.most, if m.unit == Unit::Cm { 0.3 * m.least + 0.7 * m.start } else { m.start }] {
                if let Ok(made) = make(kind, &Values::default().with(m.key, v), &usual(kind)) {
                    for piece in &made {
                        assert!(area(&piece.outline) > 0.0 && !crosses_itself(&piece.outline), "{kind:?} {} {v}", m.key);
                        assert!(piece.outline.nodes.iter().all(|n| n.p.is_finite()));
                    }
                }
            }
        }
    }
}

#[test]
fn a_value_out_of_range_or_a_missing_piece_is_refused() {
    let with = |k: &str, v: f64| make(Kind::Godet, &Values::default().with(k, v), &Input::default());
    assert!(matches!(with("half", -1.0), Err(MadeError::Range { .. })));
    assert!(matches!(with("half", f64::NAN), Err(MadeError::Range { .. })));
    assert!(matches!(with("pieces", 1.5), Err(MadeError::Range { .. })));
    assert_eq!(with("nothing", 1.0), Err(MadeError::Unknown));
    assert_eq!(make(Kind::Dirndl, &Values::default(), &Input::default()), Err(MadeError::Missing("Front")));
    let mut no_hole = bodice(43.0, false);
    no_hole.pieces[0].seams.pop();
    assert_eq!(make(Kind::Dirndl, &Values::default(), &no_hole), Err(MadeError::NoSeam("Armhole")));
    assert_eq!(make(Kind::Band, &Values::default(), &lengths(&[0.0])), Err(MadeError::NoLength));
}

#[test]
fn flounces_are_as_long_as_the_seam_and_marked_where_its_parts_meet() {
    let input = lengths(&[22.0, 31.0, 27.0]);
    for kind in [Kind::FlounceCircle, Kind::FlounceHalf, Kind::FlounceSpiral] {
        for gather in [1.0, 1.6] {
            let made = make(kind, &Values::default().with("gather", gather).with("width", 12.0), &input).unwrap();
            let whole: f64 = made.iter().map(|m| sewn(m) * m.cutting.count as f64).sum();
            near(whole, 80.0 * gather);
            for m in &made {
                // As wide everywhere.
                let (edge, seam) = (&m.sewn[0], seams(&m.outline));
                let longest = seam.iter().max_by(|a, b| a.length.total_cmp(&b.length)).unwrap();
                let outer = seam_line(&m.outline, longest);
                assert_eq!(outer.nodes.len(), edge.nodes.len());
                for (n, k) in outer.nodes.iter().rev().zip(&edge.nodes) {
                    near(n.p.distance(k.p), 12.0);
                }
            }
            if kind != Kind::FlounceHalf {
                let m = &made[0];
                let at: Vec<f64> = m.notches.iter().map(|p| along(&m.sewn[0], *p)).collect();
                assert_eq!(at.len(), 2);
                near(at[0], 22.0 * gather);
                near(at[1], 53.0 * gather);
            }
        }
    }
}

/// How far `p` is along an open line.
fn along(line: &Line, p: Point) -> f64 {
    let at = line.nearest(p).unwrap();
    (0..at.seg).map(|i| schnitt_kern::measure::segment_length(line, i)).sum::<f64>() + line.into_segment(&at)
}

#[test]
fn a_godet_is_as_long_as_its_slit_and_as_wide_on_its_round_hem_as_wanted() {
    for (slit, edges) in [(vec![30.0], [30.0, 30.0]), (vec![30.0, 32.0], [30.0, 32.0])] {
        let made = make(Kind::Godet, &Values::default().with("half", 13.0), &lengths(&slit)).unwrap();
        let m = &made[0];
        near(length(&m.sewn[0]), edges[0]);
        near(length(&m.sewn[1]), edges[1]);
        let hem = seams(&m.outline).iter().map(|s| s.length).sum::<f64>() - edges[0] - edges[1];
        assert!((hem - 26.0).abs() < 0.2, "{hem}");
        assert!(m.outline.nodes.iter().skip(1).all(|n| {
            let d = n.p.distance(Point::ORIGIN);
            d > edges[0] - 1e-9 && d < edges[1] + 1e-9
        }));
    }
}

#[test]
fn every_tier_is_a_number_of_times_as_long_as_what_it_is_sewn_to() {
    let v = Values::default().with("tiers", 3.0).with("gather", 1.5).with("gatherNext", 2.0).with("taller", 4.0).with("panels", 2.0);
    for (chained, factors) in [(1.0, [1.5, 3.0, 6.0]), (0.0, [1.5, 2.0, 2.0])] {
        let made = make(Kind::Tiers, &v.clone().with("chain", chained), &lengths(&[40.0, 44.0])).unwrap();
        for (m, f) in made.iter().zip(factors) {
            near(sewn(m) * m.cutting.count as f64, 84.0 * f);
        }
        assert!(made.windows(2).all(|w| (w[1].bounds().height() - w[0].bounds().height() - 4.0).abs() < 1e-9));
    }
}

#[test]
fn cuffs_and_bands_fit_the_seam_between_their_laps() {
    for kind in [Kind::Cuff, Kind::CuffTurned, Kind::CuffShaped, Kind::Band, Kind::BandPointed] {
        for lap in [0.0, 2.0] {
            let made = make(kind, &Values::default().with("lap", lap), &lengths(&[13.0, 17.5])).unwrap();
            let m = &made[0];
            near(sewn(m), 30.5);
            // The seams meet where the notch is.
            assert!(
                m.notches.iter().any(|p| (along(&m.sewn[0], *p) - 13.0).abs() < 1e-3 && m.sewn[0].nearest(*p).unwrap().distance < 1e-3),
                "{kind:?}"
            );
        }
    }
    // A typed length of the shaped cuff is its lower edge.
    let made = make(Kind::CuffShaped, &Values::default().with("length", 21.0).with("wider", 3.0).with("lap", 0.0), &Input::default()).unwrap();
    near(sewn(&made[0]), 24.0);
    assert!(seams(&made[0].outline).iter().any(|s| (s.length - 21.0).abs() < 1e-3));
}

#[test]
fn a_waistband_with_its_point_down_keeps_its_seam_line() {
    let m = make(Kind::BandPointed, &Values::default().with("point", -4.0).with("width", 4.0), &lengths(&[70.0])).unwrap().remove(0);
    let line = &m.lines.iter().find(|l| l.1 == Role::Seam).unwrap().0;
    near(length(line), 70.0);
    near(m.bounds().height(), 8.0);
}

#[test]
fn bias_strips_joined_are_as_long_as_the_edge() {
    let made = make(Kind::Bias, &Values::default().with("extra", 1.5).with("longest", 60.0), &lengths(&[90.0, 45.0])).unwrap();
    let m = &made[0];
    assert!(sewn(m) <= 60.0 && m.cutting.count > 1);
    near(sewn(m) * m.cutting.count as f64, 136.5);
    // The grain runs along the slanting ends.
    let g = m.grain.as_ref().unwrap();
    let v = g.nodes[4].p - g.nodes[1].p;
    near(v.x.abs(), v.y.abs());
}

#[test]
fn circle_skirts_have_the_waist_and_the_length_wanted() {
    let v = Values::default().with("length", 70.0).with("long", 50.0);
    for (kind, pieces) in [(Kind::SkirtHalf, 2.0), (Kind::SkirtCircle, 4.0)] {
        let m = make(kind, &v.clone().with("stretch", 2.0), &Input::default()).unwrap().remove(0);
        near(sewn(&m) * pieces, 68.0);
        let straight: Vec<f64> = seams(&m.outline).iter().filter(|s| (s.length - s.start.distance(s.end)).abs() < 1e-9).map(|s| s.length).collect();
        assert_eq!(straight.len(), 2);
        straight.iter().for_each(|l| near(*l, 50.0));
    }
    let made = make(Kind::SkirtFlared, &v.clone().with("ease", 1.0), &Input::default()).unwrap();
    near(2.0 * made.iter().map(sewn).sum::<f64>(), 72.0);
    // A smaller radius makes a wider hem.
    let hem = |less: f64| area(&make(Kind::SkirtFlared, &v.clone().with("less", less), &Input::default()).unwrap()[0].outline);
    assert!(hem(12.0) > hem(4.0));
}

#[test]
fn the_plain_sleeve_has_its_hem_and_equal_seams() {
    for dart in [0.0, 1.0] {
        let m = make(Kind::Sleeve, &Values::default().with("dart", dart).with("hem", 24.0), &Input::default()).unwrap().remove(0);
        let found = darts(&m.outline);
        assert_eq!(found.len(), dart as usize);
        if let Some(d) = found.first() {
            near(d.legs.0, d.legs.1);
        }
        let low = m.bounds().y1;
        let ends: Vec<Point> = m.outline.nodes.iter().map(|n| n.p).filter(|p| p.y > low - 0.6).collect();
        let xs = |f: fn(f64, f64) -> f64| ends.iter().map(|p| p.x).reduce(f).unwrap();
        let mouth = found.first().map_or(0.0, |_| {
            let all = seams(&m.outline);
            all[found[0].corner].start.distance(all[found[0].corner + 1].end)
        });
        near(xs(f64::max) - xs(f64::min) - mouth, 24.0);
    }
}

#[test]
fn culottes_have_inner_legs_of_one_length_and_keep_the_skirt() {
    let of = |i: usize| centre_only(skirt(i));
    for front in others(&of(1)) {
        let made = make(Kind::Culottes, &Values::default(), &from(vec![front, of(2)])).unwrap();
        near(sewn(&made[0]), sewn(&made[1]));
        assert!(area(&made[1].outline) - area(&of(2).piece.outline) > area(&made[0].outline) - area(&of(1).piece.outline));
        // The waist is as it was.
        for (m, old) in made.iter().zip([of(1), of(2)]) {
            assert_eq!(darts(&m.outline).len(), darts(&old.piece.outline).len());
            let straight = |l: &Line| seams(l).iter().map(|s| s.length).collect::<Vec<_>>();
            let new = straight(&m.outline);
            let kept = straight(&old.piece.outline).into_iter().filter(|l| new.iter().any(|n| (n - l).abs() < 1e-6)).count();
            assert!(kept + 2 >= seams(&old.piece.outline).len(), "{kept}");
        }
    }
}

#[test]
fn a_turn_up_folds_onto_the_sleeve() {
    for base in others(&sleeve()) {
        let made = make(Kind::TurnUp, &Values::default().with("width", 4.0), &from(vec![base.clone()])).unwrap();
        let m = &made[0];
        let folds: Vec<&Line> = m.lines.iter().filter(|l| l.1 == Role::Fold).map(|l| &l.0).collect();
        assert_eq!(folds.len(), 3);
        // The hem and the last fold lie on each other, so they are equally long, and the one between them lies
        // higher on the sleeve, which is wider there.
        near(length(folds[0]), length(folds[2]));
        assert!(length(folds[1]) > length(folds[0]));
        // Folded up, the outer edge of the turn-up lies on the sleeve's seams.
        let (a, b) = (folds[0].nodes[0].p, folds[0].nodes[1].p);
        let up = Affine::reflect(a, b - a);
        for n in &folds[1].nodes {
            near(m.outline.nearest(up * n.p).unwrap().distance, 0.0);
        }
        // In two pieces, both have the same edge.
        let two = make(Kind::TurnUp, &Values::default().with("width", 4.0).with("faced", 1.0), &from(vec![base])).unwrap();
        near(sewn(&two[0]), sewn(&two[1]));
        near(area(&two[0].outline) + area(&two[1].outline), area(&m.outline));
    }
}

#[test]
fn the_contour_band_fits_the_skirt_it_was_cut_from() {
    for count in [0, 1, 2] {
        for base in others(&skirt(count)) {
            let made = make(Kind::BandContour, &Values::default(), &from(vec![base.clone(), skirt(1)])).unwrap();
            let (band, rest) = (&made[0], &made[1]);
            sound(band);
            sound(rest);
            near(sewn(band), sewn(rest));
            assert_eq!(rest.sewn.len(), count + 1);
            assert_eq!((darts(&band.outline).len(), darts(&rest.outline).len()), (0, count));
            // The band is as wide everywhere.
            let edge = &band.sewn[0];
            let all = seams(&band.outline);
            let top = all.iter().filter(|s| edge.nearest(s.start).unwrap().distance > 4.0 && edge.nearest(s.end).unwrap().distance > 4.0);
            for s in top {
                let line = seam_line(&band.outline, s);
                assert!(line.nodes.iter().all(|n| (edge.nearest(n.p).unwrap().distance - 5.0).abs() < 0.3));
            }
        }
    }
}

/// How wide a panel is at height `y`.
fn width_at(line: &Line, y: f64) -> f64 {
    let b = kurbo::Shape::bounding_box(&line.to_path());
    let level = kurbo::Line::new((b.x0 - 1.0, y), (b.x1 + 1.0, y));
    let xs: Vec<f64> =
        line.iter_segments().flat_map(|c| kurbo::PathSeg::Cubic(c).intersect_line(level)).map(|h| level.p0.lerp(level.p1, h.line_t).x).collect();
    xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
}

/// A seam of a part: the numbers of both.
type At = (usize, usize);

/// Both edges of the seams between panels, which follow each other from the centre.
fn seams_match(made: &[Made], pairs: &[(At, At)]) {
    for ((a, i), (b, k)) in pairs {
        near(length(&made[*a].sewn[*i]), length(&made[*b].sewn[*k]));
        let at = |m: &Made, i: usize| {
            let line = &m.sewn[i];
            let mut on: Vec<f64> = m.notches.iter().filter(|p| line.nearest(**p).unwrap().distance < 1e-6).map(|p| along(line, *p)).collect();
            on.sort_by(f64::total_cmp);
            on
        };
        let (one, two) = (at(&made[*a], *i), at(&made[*b], *k));
        assert!(!one.is_empty() && one.len() == two.len());
        one.iter().zip(&two).for_each(|(x, y)| near(*x, *y));
    }
}

#[test]
fn the_close_fitting_lining_has_the_waist_wanted_and_seams_that_match() {
    for dart in [false, true] {
        for front in others(&front(62.0)) {
            let v = Values::default().with("waist", 72.0).with("waistEase", 1.0).with("sideDart", 1.0);
            let made = make(Kind::Fitted, &v, &from(vec![front, back(62.0, dart)])).unwrap();
            assert_eq!(made.len(), 5);
            made.iter().for_each(sound);
            // The front's waist, its dart closed.
            let centre = made[0].outline.nodes.iter().map(|n| n.p).fold(f64::MIN, |y, p| y.max(p.y));
            let one = width_at(&made[0].outline, centre - 20.0);
            let dart_line = &made[1].lines.iter().find(|l| l.1 == Role::Dart).unwrap().0;
            let two = width_at(&made[1].outline, dart_line.nodes[1].p.y) - width_at(dart_line, dart_line.nodes[1].p.y);
            near(one + two, 72.0 / 4.0 - 1.0);
            seams_match(&made, &[((0, 0), (1, 0)), ((2, 0), (3, 0)), ((3, 1), (4, 0)), ((1, 1), (4, 1))]);
        }
    }
}

/// The lower edge of a panel: the last lower corner to the first.
fn waist(m: &Made) -> f64 {
    let all = seams(&m.outline);
    let legs: Vec<usize> = darts(&m.outline).iter().flat_map(|d| [d.corner, d.corner + 1]).collect();
    // Level enough, below everything that is sewn, and no leg of a dart.
    let low = |i: usize| {
        let s = all[i];
        let v = s.end - s.start;
        let middle = s.start.midpoint(s.end);
        v.y.abs() < 0.5 * v.x.abs() && middle.y > m.bounds().y0 + 0.75 * m.bounds().height() && !legs.contains(&i)
    };
    (0..all.len()).filter(|i| low(*i)).map(|i| all[i].length).sum()
}

#[test]
fn the_dirndl_has_the_waist_wanted_and_seams_that_match() {
    for (dart, seam, round) in [(false, 0.0, 0.0), (true, 0.0, 1.0), (false, 1.0, 1.0), (true, 1.0, 0.0)] {
        for front in others(&front(43.0)) {
            let v = Values::default().with("waist", 70.0).with("seam", seam).with("round", round);
            let made = make(Kind::Dirndl, &v, &from(vec![front, back(43.0, dart)])).unwrap();
            made.iter().for_each(sound);
            near(made.iter().map(waist).sum(), 35.0 + 1.25);
            if seam > 0.0 {
                assert_eq!(made.len(), 4);
                seams_match(&made, &[((0, 0), (1, 0)), ((2, 0), (3, 0)), ((1, 1), (3, 1))]);
            } else {
                assert_eq!((made.len(), darts(&made[0].outline).len()), (3, 2));
                for d in darts(&made[0].outline) {
                    near(d.legs.0, d.legs.1);
                }
                seams_match(&made, &[((1, 0), (2, 0)), ((0, 0), (2, 1))]);
            }
        }
    }
}

/// The front with its bust dart turned from the shoulder to `start` on its edge.
fn dart_at(base: &Base, start: Point, hole: Point) -> Base {
    let cut = Cut::plan(&base.piece, start, shapes::TIP, 0.01).unwrap();
    let side = if cut.contains(Side::A, Point::new(0.1, 42.9)) { Side::B } else { Side::A };
    let made = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    let on = |p: &Point| made.outline.nearest(*p).unwrap().distance < 1e-3;
    let hole = [hole, made.by * hole].into_iter().find(on).unwrap();
    let seams = vec![shapes::seam_at(&made.outline, (0.0, 20.0)), shapes::seam_at(&made.outline, (hole.x, hole.y))];
    Base { piece: Piece { outline: made.outline, inner: vec![] }, seams }
}

#[test]
fn the_bust_dart_may_lie_anywhere() {
    let base = front(43.0);
    let o = &base.piece.outline;
    let hole = |t: f64| kurbo::ParamCurve::eval(&o.segment(5).unwrap(), t);
    let area_of = |m: &[Made]| m.iter().map(|m| area(&m.outline)).sum::<f64>();
    let make = |front: Base, kind| make(kind, &Values::default(), &from(vec![front, back(43.0, false)])).unwrap();
    for start in [o.nodes[6].p + (0.0, 4.0), hole(0.6), Point::new(10.0, 43.0)] {
        for part in [0.2, 0.9] {
            let turned = dart_at(&base, start, hole(part));
            // Where the seams are divided on the shoulder differs a little, but not how much cloth there is.
            assert!((area_of(&make(turned.clone(), Kind::Dirndl)) - area_of(&make(base.clone(), Kind::Dirndl))).abs() < 2.0);
            near(make(turned, Kind::Corset).iter().map(waist).sum(), 34.5);
        }
    }
}

#[test]
fn a_bodice_cut_to_the_hip_ends_at_the_waist_as_a_dirndl() {
    let v = Values::default();
    let short = make(Kind::Dirndl, &v, &bodice(43.0, false)).unwrap();
    let long = make(Kind::Dirndl, &v.clone().with("below", 19.0), &bodice(62.0, false)).unwrap();
    // The side seam has no taper to the hip, so both come out the same.
    for (a, b) in short.iter().zip(&long) {
        near(area(&a.outline), area(&b.outline));
    }
}

/// Measured at a lower edge far below the waist, the piece is too wide, not too narrow.
#[test]
fn a_waist_out_of_reach_is_told_the_right_way_round() {
    let made = |waist: f64| make(Kind::Dirndl, &Values::default().with("waist", waist), &bodice(43.0, false));
    assert_eq!(made(40.0), Err(MadeError::Wide));
    assert_eq!(made(200.0), Err(MadeError::Narrow));
}

#[test]
fn the_corset_has_the_waist_wanted_and_an_edge_that_runs_on_over_its_seams() {
    for front in others(&front(43.0)) {
        let v = Values::default().with("waist", 66.0);
        let made = make(Kind::Corset, &v, &from(vec![front, back(43.0, true)])).unwrap();
        assert_eq!(made.len(), 4);
        made.iter().for_each(sound);
        near(made.iter().map(waist).sum(), 33.5);
        seams_match(&made, &[((0, 0), (1, 0)), ((2, 0), (3, 0)), ((1, 1), (3, 1))]);
        // The angles beside a seam at the upper edge make a straight line together.
        let angle = |m: &Made, i: usize| {
            let edge = &m.sewn[i];
            let top = edge.nodes.last().unwrap().p;
            let k = m.outline.nodes.iter().position(|n| n.p.distance(top) < 1e-6).unwrap();
            let n = m.outline.nodes.len();
            let (before, node, after) = (m.outline.nodes[(k + n - 1) % n], m.outline.nodes[k], m.outline.nodes[(k + 1) % n]);
            let toward = |h: Point, far: Point| if h == node.p { far - node.p } else { h - node.p };
            let (a, b) = (toward(node.h_in, before.p), toward(node.h_out, after.p));
            a.cross(b).atan2(a.dot(b)).abs()
        };
        for ((a, i), (b, k)) in [((0, 0), (1, 0)), ((2, 0), (3, 0)), ((1, 1), (3, 1))] {
            let whole = angle(&made[a], i) + angle(&made[b], k);
            assert!((whole - std::f64::consts::PI).abs() < 0.02, "{whole}");
        }
    }
}

#[test]
fn the_peplum_is_as_long_as_the_waist_without_its_pleats() {
    let made = make(Kind::Peplum, &Values::default(), &lengths(&[17.0, 16.0])).unwrap();
    let m = &made[0];
    near(sewn(m), 33.0);
    let side = m.notches[0];
    near(along(&m.sewn[0], side), 17.0);
}

#[test]
fn a_bodice_without_a_bust_dart_is_refused() {
    let mut input = bodice(43.0, false);
    input.pieces[0] = input.pieces[1].clone();
    assert_eq!(make(Kind::Corset, &Values::default(), &input), Err(MadeError::NoDart));
    assert_eq!(make(Kind::Corset, &Values::default().with("waist", 120.0), &bodice(43.0, false)), Err(MadeError::Narrow));
}

#[test]
fn a_lining_is_wider_at_its_seams_and_shorter_with_a_pleat_at_the_centre() {
    for base in others(&skirt(1)) {
        let (piece, centre) = (&base.piece, base.seams[1]);
        let old = seams(&piece.outline);
        let mid = |s: &schnitt_kern::measure::Seam| s.start.midpoint(s.end);
        // The hem is the straight seam beside the centre that is not the waist.
        let n = old.len();
        let hem = [(centre + 1) % n, (centre + n - 1) % n].into_iter().find(|i| old[*i].length > 20.0).unwrap();
        let plain = Lining { pleat: 0.0, shorter: 0.0, ..Lining::default() };
        near(area(&lining(piece, &plain).unwrap().outline), area(&piece.outline));
        let made = lining(piece, &Lining { centre: Some(centre), pleat: 1.5, hem: Some(hem), shorter: 3.0, at: vec![], ease: 0.0, without: vec![] })
            .unwrap();
        // Two strips: the pleat's is added along the centre, the hem's falls away.
        let c = old[centre].length;
        let change = 1.5 * (c - 3.0) - 3.0 * old[hem].length;
        assert!((area(&made.outline) - area(&piece.outline) - change).abs() < 0.2, "{}", area(&made.outline) - area(&piece.outline) - change);
        sound(&made);
        assert!(made.lines.iter().any(|l| l.1 == Role::Fold) && made.cutting.fold.is_some());
        assert_eq!(darts(&made.outline).len(), 1);
        // One seam moved out by its own amount lies that far from the old one.
        let side = (0..n).find(|i| old[*i].length > 50.0 && *i != centre).unwrap();
        let on_side = schnitt_kern::measure::place_on(&piece.outline, &old[side], 0.5 * old[side].length);
        let eased = lining(piece, &Lining { at: vec![(side, 0.7)], ..plain.clone() }).unwrap();
        near(eased.outline.nearest(on_side).unwrap().distance, 0.7);
        near(eased.outline.nearest(mid(&old[hem])).unwrap().distance, 0.0);
    }
}

#[test]
fn a_lining_leaves_out_what_the_facing_covers() {
    let base = skirt(1);
    let piece = &base.piece;
    let edge = facing_edge(piece, base.seams[1], 6.0).unwrap();
    let plain = Lining { pleat: 0.0, shorter: 0.0, without: vec![edge.clone()], ..Lining::default() };
    let made = lining(piece, &plain).unwrap();
    let strip = schnitt_kern::facing::facing(piece, base.seams[1], 6.0).unwrap();
    near(area(&made.outline) + area(&strip.piece.outline), area(&piece.outline));
    // With ease the edge of the facing stays where it is.
    let wide = lining(piece, &Lining { ease: 0.5, ..plain }).unwrap();
    let middle = edge.nodes[0].p.midpoint(edge.nodes.last().unwrap().p);
    near(wide.outline.nearest(middle).unwrap().distance, 0.0);
    sound(&wide);
    assert_eq!(lining(piece, &Lining { ease: 9.0, ..Lining::default() }), Err(LiningError::Range));
}

#[test]
fn interfacing_is_the_piece_less_what_it_is_smaller() {
    for base in [front(43.0), back(43.0, false), skirt(2)].iter().flat_map(others) {
        let piece: &Piece = &base.piece;
        let made = interfacing(piece, 1.0, None).unwrap();
        assert!(area(&made.outline) < area(&piece.outline));
        let legs: Vec<Line> = {
            let all = seams(&piece.outline);
            darts(&piece.outline).iter().flat_map(|d| [d.corner, (d.corner + 1) % all.len()]).map(|i| seam_line(&piece.outline, &all[i])).collect()
        };
        let path = piece.outline.to_path();
        for p in made.outline.iter_segments().flat_map(|c| [0.0, 0.25, 0.5, 0.75].map(|t| kurbo::ParamCurve::eval(&c, t))) {
            if legs.iter().any(|l| l.nearest(p).unwrap().distance < 1e-3) {
                continue;
            }
            assert!(inside(&path, p));
            let other: f64 = seams(&piece.outline)
                .iter()
                .map(|s| seam_line(&piece.outline, s))
                .filter(|l| !legs.contains(l))
                .map(|l| l.nearest(p).unwrap().distance)
                .fold(f64::MAX, f64::min);
            assert!(other > 1.0 - 0.005, "{other}");
        }
    }
    // The fold stays where it is.
    let base = skirt(0);
    let made = interfacing(&base.piece, 1.0, Some(base.seams[1])).unwrap();
    let (a, b) = made.cutting.fold.unwrap();
    assert!(a.distance(b) < 59.0 && [a, b].iter().all(|p| p.x.abs() < 1e-9));
}

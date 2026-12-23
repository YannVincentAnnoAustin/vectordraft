//! Facings and the button stand, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point};
use schnitt_kern::facing::{FacingError, facing};
use schnitt_kern::measure::{area, length, place_on, seams};
use schnitt_kern::placket::{Measures, PlacketError, placket};
use schnitt_kern::{Line, Node, Piece, sample};

/// A front without a dart: neck, shoulder, armhole, side, waist, centre front.
fn front() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::new((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
            Node::new((23.0, 21.0), (17.0, 20.0), (23.0, 21.0)),
            Node::corner((22.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![] }
}

fn seam_near(line: &Line, p: (f64, f64)) -> usize {
    let near = |s: &schnitt_kern::measure::Seam| place_on(line, s, 0.5 * s.length).distance(Point::from(p));
    let all = seams(line);
    (0..all.len()).min_by(|a, b| near(&all[*a]).total_cmp(&near(&all[*b]))).unwrap()
}

/// The same piece the other way round, and turned over.
fn others(piece: &Piece) -> Vec<Piece> {
    let back = |l: &Line| Line { nodes: l.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect(), closed: l.closed };
    let turned = Piece { outline: piece.outline.turned(Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0])), inner: vec![] };
    vec![piece.clone(), Piece { outline: back(&piece.outline), inner: vec![] }, Piece { outline: back(&turned.outline), inner: vec![] }, turned]
}

#[test]
fn a_facing_is_as_wide_everywhere_and_its_seam_as_long() {
    for piece in others(&front()) {
        let line = &piece.outline;
        for (i, s) in seams(line).iter().enumerate() {
            for width in [2.0, 4.0] {
                let f = facing(&piece, i, width).unwrap_or_else(|e| panic!("{i} {width} {e}"));
                let new = &f.piece.outline;
                // The seam is there with its length.
                let own = |k: &usize| f.segments[*k].is_some_and(|old| schnitt_kern::allowance::keep::holds(line, s, old));
                let long: f64 = (0..new.segments()).filter(own).map(|k| schnitt_kern::measure::segment_length(new, k)).sum();
                assert!((long - s.length).abs() < 1e-4, "{i}: {long} {}", s.length);
                // Every place of the new edge is that far from the seam, or from its end's prolongation.
                let old_seam = Line { nodes: along(line, s), closed: false };
                for (k, c) in new.iter_segments().enumerate().filter(|(k, _)| f.segments[*k].is_none()) {
                    for t in [0.05, 0.3, 0.5, 0.7, 0.95] {
                        let n = old_seam.nearest(c.eval(t)).unwrap();
                        let at_end = n.p.distance(s.start) < 1e-6 || n.p.distance(s.end) < 1e-6;
                        assert!(if at_end { n.distance > width - 1e-3 } else { (n.distance - width).abs() < 1e-3 }, "{i} {k}: {}", n.distance);
                    }
                }
                assert!(area(new) < area(line));
            }
        }
    }
}

fn along(line: &Line, s: &schnitt_kern::measure::Seam) -> Vec<Node> {
    let n = line.nodes.len();
    let steps = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
    (0..=steps).map(|k| line.nodes[(s.from + k) % n]).collect()
}

#[test]
fn a_facing_too_wide_is_refused() {
    let p = front();
    let cf = seam_near(&p.outline, (0.0, 25.0));
    assert_eq!(facing(&p, cf, 60.0), Err(FacingError::TooWide));
    assert_eq!(facing(&p, cf, 0.0), Err(FacingError::TooWide));
    assert_eq!(facing(&p, 99, 3.0), Err(FacingError::NoOutline));
}

#[test]
fn the_button_stand_has_its_measures() {
    for piece in others(&front()) {
        let line = &piece.outline;
        let mirrored = line.nodes.iter().any(|n| n.p.x > 40.0);
        // How far a place is from the centre front, towards the piece.
        let x = |p: Point| if mirrored { 60.0 - p.x } else { p.x };
        let cf = seam_near(line, if mirrored { (60.0, 25.0) } else { (0.0, 25.0) });
        for attached in [true, false] {
            let m = Measures { attached, ..Measures::default() };
            let made = placket(&piece, cf, &m).unwrap();
            assert_eq!(made.segments.len(), made.outline.segments());
            let left = made.outline.nodes.iter().map(|n| x(n.p)).fold(f64::MAX, f64::min);
            let strip = 1.5 * 35.0;
            if attached {
                // The fold is 1.5 from the centre front. The shoulder's 2 cm lie mirrored beyond it.
                let fold = made.fold.as_ref().unwrap();
                assert!(fold.nodes.iter().all(|n| (x(n.p) + 1.5).abs() < 1e-9));
                assert!(
                    (made.outline.nodes.iter().filter(|n| (x(n.p) - (-1.5 - 1.5 - 7.0)).abs() < 1e-6 && (n.p.y - 43.0).abs() < 1e-6).count()) == 1
                );
                assert!(made.facing.is_none());
                // The neck and the 2 cm of the shoulder are there twice.
                let of = |old: usize| {
                    (0..made.outline.segments())
                        .filter(|k| made.segments[*k] == Some(old))
                        .map(|k| schnitt_kern::measure::segment_length(&made.outline, k))
                        .sum::<f64>()
                };
                let shoulder = line
                    .iter_segments()
                    .position(|c| (x(c.p0) - 7.0).abs() < 1e-9 && c.p3.y == 4.0 || (x(c.p3) - 7.0).abs() < 1e-9 && c.p0.y == 4.0)
                    .unwrap();
                let whole = schnitt_kern::measure::segment_length(line, shoulder);
                assert!((of(shoulder) - whole - 2.0).abs() < 1e-4, "{}", of(shoulder));
                // The piece, the strip, and the facing, whose area is mirrored with the strip.
                let own = placket(&piece, cf, &Measures { attached: false, ..m }).unwrap().facing.unwrap();
                assert!((area(&made.outline) - area(line) - strip - area(&own.piece.outline)).abs() < 1e-6);
            } else {
                assert!((left + 1.5).abs() < 1e-9 && made.fold.is_none());
                assert!((area(&made.outline) - area(line) - strip).abs() < 1e-6);
                let f = made.facing.unwrap();
                assert!((f.piece.outline.nodes.iter().map(|n| x(n.p)).fold(f64::MAX, f64::min) + 1.5).abs() < 1e-9);
            }
            // The first button is 1.5 from the neck, the others 8 apart, all on the centre front.
            assert_eq!((made.crosses.len(), made.holes.len()), (10, 5));
            for (k, pair) in made.crosses.chunks(2).enumerate() {
                let p = pair[0].nodes[0].p.midpoint(pair[0].nodes[1].p);
                assert!(x(p).abs() < 1e-9 && (p.y - 8.0 - 1.5 - 8.0 * k as f64).abs() < 1e-9);
            }
            assert!(made.holes.iter().all(|h| (length(h) - 2.0).abs() < 1e-9 && (x(h.nodes[0].p) + 0.2).abs() < 1e-9));
        }
    }
}

#[test]
fn a_facing_at_the_centre_front_goes_on_in_its_mirror_image() {
    let p = front();
    let cf = seam_near(&p.outline, (0.0, 25.0));
    let made = placket(&p, cf, &Measures { overlap: 0.0, shoulder: 0.0, buttons: 0, facing: 5.0, ..Measures::default() }).unwrap();
    let left = made.outline.nodes.iter().map(|n| n.p.x).fold(f64::MAX, f64::min);
    assert!((left + 5.0).abs() < 1e-6 && made.fold.is_none() && made.crosses.is_empty());
    // The neck runs over the centre front without a corner.
    assert!(!seams(&made.outline).iter().any(|s| s.start.distance(Point::new(0.0, 8.0)) < 1e-9));
}

#[test]
fn a_button_stand_only_at_a_straight_seam_and_where_the_facing_fits() {
    let p = front();
    let neck = seam_near(&p.outline, (5.5, 6.0));
    assert_eq!(placket(&p, neck, &Measures::default()), Err(PlacketError::NotStraight));
    let cf = seam_near(&p.outline, (0.0, 25.0));
    assert_eq!(placket(&p, cf, &Measures { facing: 40.0, ..Measures::default() }), Err(PlacketError::NoFacing));
    // With a dart in the shoulder, too: the facing takes the shoulder up to the dart at most.
    let (p, _) = sample::front();
    let cf = seam_near(&p.outline, (0.0, 25.0));
    assert!(placket(&p, cf, &Measures::default()).is_ok());
}

/// The length of seam `s` of `piece` that is on the facing `f`.
fn seam_on(piece: &Piece, s: &schnitt_kern::measure::Seam, f: &schnitt_kern::facing::Facing) -> f64 {
    let own = |k: &usize| f.segments[*k].is_some_and(|old| schnitt_kern::allowance::keep::holds(&piece.outline, s, old));
    (0..f.piece.outline.segments()).filter(own).map(|k| schnitt_kern::measure::segment_length(&f.piece.outline, k)).sum()
}

fn polygon(points: &[(f64, f64)]) -> Piece {
    Piece { outline: Line::polygon(points.iter().copied()), inner: vec![] }
}

#[test]
fn a_facing_along_many_short_pieces_has_the_whole_seam() {
    // A hip seam in pieces of 2 cm, with one more point a hair beside the line.
    let hip = |y: f64| 20.0 + 3.3 * (std::f64::consts::PI * y / 40.0).sin();
    for off in [0.0, 0.005, -0.005] {
        let mut points: Vec<(f64, f64)> = (0..=20).map(|k| (hip(f64::from(k) * 2.0), f64::from(k) * 2.0)).collect();
        points.insert(11, (hip(20.0) + off, 20.1));
        points.extend([(0.0, 40.0), (0.0, 0.0)]);
        for p in others(&polygon(&points)) {
            let all = seams(&p.outline);
            let i = (0..all.len()).max_by(|a, b| all[*a].length.total_cmp(&all[*b].length)).unwrap();
            let f = facing(&p, i, 4.0).unwrap();
            assert!((seam_on(&p, &all[i], &f) - all[i].length).abs() < 1e-3);
            assert!((area(&f.piece.outline) - 4.0 * all[i].length).abs() < 4.0, "{off}: {}", area(&f.piece.outline));
        }
    }
}

#[test]
fn a_facing_around_a_tight_round_in_pieces_is_whole_or_refused() {
    // A corner of radius 3 in 14 pieces, on the inside of which a facing of 4 cm folds onto itself.
    let round = (0..=14).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_2 / 14.0).map(|a| (37.0 + 3.0 * a.sin(), 3.0 - 3.0 * a.cos()));
    let points: Vec<(f64, f64)> = [(0.0, 0.0)].into_iter().chain(round).chain([(40.0, 40.0), (0.0, 40.0)]).collect();
    for p in others(&polygon(&points)) {
        let all = seams(&p.outline);
        let i = (0..all.len()).max_by(|a, b| all[*a].length.total_cmp(&all[*b].length)).unwrap();
        match facing(&p, i, 4.0) {
            Ok(f) => {
                assert!((seam_on(&p, &all[i], &f) - all[i].length).abs() < 1e-3);
                assert!((area(&f.piece.outline) - (40.0 * 4.0 + 36.0 * 4.0)).abs() < 4.0, "{}", area(&f.piece.outline));
            }
            Err(e) => assert_eq!(e, FacingError::TooWide),
        }
    }
}

#[test]
fn a_facing_ends_in_the_middle_of_a_corner_that_goes_in() {
    // A full front with a V-neck: each half of the neck has its own facing, and they meet at the centre.
    let v = polygon(&[(-8.0, 0.0), (0.0, 18.0), (8.0, 0.0), (20.0, 4.0), (23.0, 60.0), (-23.0, 60.0), (-20.0, 4.0)]);
    for p in others(&v) {
        for (i, s) in seams(&p.outline).iter().enumerate().filter(|(_, s)| (s.length - 388f64.sqrt()).abs() < 1e-6) {
            let f = facing(&p, i, 4.0).unwrap();
            assert!((seam_on(&p, s, &f) - s.length).abs() < 1e-3);
            let a = area(&f.piece.outline);
            // The strip and the point it comes to at the centre; at the shoulder it ends on this one.
            let point = 0.5 * 16.0 * (18.0 / 8.0);
            assert!((a - 4.0 * s.length - point).abs() < 4.0, "{a}");
            let centre = p.outline.nodes.iter().find(|n| (n.p.y - 18.0).abs() < 1e-9).unwrap().p.x;
            let sides = f.piece.outline.nodes.iter().map(|n| n.p.x - centre).filter(|x| x.abs() > 1e-6).map(f64::signum).collect::<Vec<_>>();
            assert!(sides.windows(2).all(|w| w[0] == w[1]), "it stays on its side");
            assert_eq!(f.piece.outline.nodes.len(), 4, "no point more than its corners: {f:?}");
        }
    }
    // A square neck on half a front: the bottom edge's facing ends on the diagonal.
    let square = polygon(&[(0.0, 14.0), (8.0, 14.0), (8.5, 0.0), (19.0, 4.0), (17.0, 20.0), (23.0, 21.0), (22.0, 43.0), (0.0, 43.0)]);
    for width in [0.3, 4.0] {
        for p in others(&square) {
            let i = (0..8).find(|i| (seams(&p.outline)[*i].length - 8.0).abs() < 1e-9).unwrap();
            let f = facing(&p, i, width).unwrap();
            let a = area(&f.piece.outline);
            assert!((a - 8.0 * width - 0.5 * width * width).abs() < 0.05 * width * width + 0.01, "{width}: {a}");
        }
    }
    // Where the seam only bends a little, no long tail runs down beside the next one.
    let side = polygon(&[(0.0, 0.0), (20.0, 0.0), (23.0, 25.0), (18.0, 100.0), (0.0, 100.0)]);
    for p in others(&side) {
        let i = (0..5).find(|i| (seams(&p.outline)[*i].length - 634f64.sqrt()).abs() < 1e-6).unwrap();
        let f = facing(&p, i, 4.0).unwrap();
        let low = f.piece.outline.nodes.iter().map(|n| n.p.y).fold(0.0, f64::max);
        assert!(low < 26.0, "{low}");
    }
}

#[test]
fn the_facing_of_a_button_stand_starts_at_the_shoulder_of_a_square_neck() {
    let square = polygon(&[(0.0, 14.0), (8.0, 14.0), (8.5, 0.0), (19.0, 4.0), (17.0, 20.0), (23.0, 21.0), (22.0, 53.0), (0.0, 53.0)]);
    let on_shoulder = Point::new(8.5, 0.0) + (Point::new(19.0, 4.0) - Point::new(8.5, 0.0)).normalize() * 2.0;
    for p in others(&square) {
        let i = (0..8).find(|i| (seams(&p.outline)[*i].length - 39.0).abs() < 1e-9).unwrap();
        let made = placket(&p, i, &Measures { attached: false, ..Measures::default() }).unwrap();
        let f = made.facing.unwrap().piece.outline;
        let there = |q: Point| f.nodes.iter().any(|n| n.p.distance(q) < 1e-6);
        assert!(there(on_shoulder) || there(Point::new(60.0 - on_shoulder.x, on_shoulder.y)), "{f:?}");
        assert!(placket(&p, i, &Measures::default()).is_ok());
    }
}

#[test]
fn the_mirrored_neck_is_as_long_as_the_neck_it_is_sewn_to() {
    let p = front();
    let cf = seam_near(&p.outline, (0.0, 25.0));
    for overlap in [0.0, 1.5] {
        let m = Measures { overlap, shoulder: 0.0, buttons: 0, facing: 5.0, ..Measures::default() };
        let own = placket(&p, cf, &Measures { attached: false, ..m }).unwrap().facing.unwrap();
        let cut = placket(&p, cf, &m).unwrap().outline;
        let wide = placket(&p, cf, &Measures { facing: 0.0, ..m }).unwrap().outline;
        // Cut in one, the piece grows by exactly the facing.
        assert!((area(&cut) - area(&wide) - area(&own.piece.outline)).abs() < 1e-6, "{overlap}");
        assert!((length(&cut) - length(&wide) - length(&own.piece.outline) + 2.0 * fold_length(&own.piece.outline)).abs() < 1e-6, "{overlap}");
    }
}

/// The length of the longest seam at the left: the fold of a facing.
fn fold_length(l: &Line) -> f64 {
    let left = l.nodes.iter().map(|n| n.p.x).fold(f64::MAX, f64::min);
    seams(l).iter().filter(|s| (s.start.x - left).abs() < 1e-9 && (s.end.x - left).abs() < 1e-9).map(|s| s.length).sum()
}

#[test]
fn a_facing_beside_an_evenly_shaped_curve_reaches_it() {
    // The curve's handles are at a third of its length: its cubic equation is all but a quadratic one.
    for bulge in [1.5, -1.5] {
        let mut p = polygon(&[(23.1, 1.4), (22.7, 31.5), (-12.2, 16.9), (-19.8, 2.5), (-24.2, -24.3), (4.7, -15.8)]);
        let (a, b) = (p.outline.nodes[4].p, p.outline.nodes[5].p);
        let v = b - a;
        let beside = kurbo::Vec2::new(-v.y, v.x).normalize() * bulge;
        p.outline.nodes[4].h_out = a + v / 3.0 + beside;
        p.outline.nodes[5].h_in = b - v / 3.0 + beside;
        for p in others(&p) {
            for (i, s) in seams(&p.outline).iter().enumerate() {
                let f = facing(&p, i, 2.96).unwrap();
                assert!((seam_on(&p, s, &f) - s.length).abs() < 1e-3);
            }
        }
    }
}

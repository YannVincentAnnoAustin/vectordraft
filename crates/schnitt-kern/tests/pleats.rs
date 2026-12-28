//! Pleats, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point};
use schnitt_kern::measure::{area, length, seams, segment_length};
use schnitt_kern::pleats::{
    Course, Hand, Kind, Laid, Mark, Pleat, PleatError, Pleated, SeamPleatMeasures, SkirtMeasures, Taper, at_fold, cross, edge_folds, lay, rough, row,
    seam_pleat, share_dart, skirt,
};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Node, Piece};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} is not {b}");
}

/// A piece with a slanted, curved top, a slanted side and a curved hem.
fn front() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::corner((0.0, 1.0)),
            Node::new((30.0, -2.0), (18.0, 3.0), (30.0, -2.0)),
            Node::new((34.0, 40.0), (31.0, 15.0), (34.0, 40.0)),
            Node::new((0.0, 43.0), (12.0, 44.5), (0.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![Line::polyline([(0.0, 20.0), (32.0, 20.0)])] }
}

/// A place on the edge of `piece` where the level through `x` runs down, at the top or at the bottom.
fn down(piece: &Piece, x: f64) -> (Point, Point) {
    let lines = row(&piece.outline, pt(0.0, 1.0), pt(0.0, 43.0), 2, x, Hand::Left, 0.01).unwrap();
    lines[1]
}

/// Checks what holds for all pleats: each part keeps its shape, the edge between the pleats is as long as
/// it was, and laid, every layer ends exactly at the old edge. `from` tells which old seam that is.
fn sound(piece: &Piece, made: &Pleated, off: f64) {
    let old = &piece.outline;
    assert_eq!(made.from.len(), made.outline.segments());
    assert!(!crosses_itself(&made.outline), "the outline crosses itself");
    let (mut own, mut hidden) = (0.0, 0.0);
    for (i, s) in made.outline.iter_segments().enumerate() {
        let on = |p: Point| made.pleats.iter().flat_map(|l| &l.layers).find(|l| l.outline.nearest(p).is_some_and(|n| n.distance < 1e-7));
        match on(s.eval(0.5)) {
            Some(layer) => {
                hidden += segment_length(&made.outline, i);
                for t in [0.0, 0.3, 0.7, 1.0] {
                    let laid = layer.laid * s.eval(t);
                    let far = old.nearest(laid).unwrap().distance;
                    assert!(far <= off, "laid, the edge at {laid:?} is {far} off");
                }
                let seg = old.nearest(layer.laid * s.eval(0.5)).unwrap().seg;
                assert_eq!(made.from[i], seg);
            }
            None => own += segment_length(&made.outline, i),
        }
    }
    near(own, length(old), 1e-5, "the edge when laid");
    assert!(hidden > 0.0);
    let parts: f64 = made.parts.iter().map(|(l, _)| area(l)).sum();
    let cloth: f64 = made.pleats.iter().flat_map(|l| &l.layers).map(|l| area(&l.outline)).sum();
    near(parts, area(old), 1e-5, "the parts");
    near(area(&made.outline), parts + cloth, 1e-5, "all the cloth");
}

const LAID: [Kind; 6] = [
    Kind::OneWay { under: Hand::Left },
    Kind::OneWay { under: Hand::Right },
    Kind::Inverted,
    Kind::Box,
    Kind::Tuck { over: Hand::Left },
    Kind::Tuck { over: Hand::Right },
];

#[test]
fn laid_the_edge_is_as_it_was_for_every_kind_and_whatever_way_the_piece_lies() {
    let p = front();
    let ((a, b), (c, d)) = (down(&p, 10.0), down(&p, 20.0));
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    for by in [Affine::IDENTITY, over, Affine::rotate(0.7)] {
        for back in [false, true] {
            let o = p.outline.turned(by);
            let piece = Piece { outline: if back { backwards(&o) } else { o }, inner: vec![p.inner[0].turned(by)] };
            for kind in LAID {
                for depth in [[6.0, 6.0], [6.0, 2.0], [5.0, 0.0], [0.0, 7.0]] {
                    let pleats = [Pleat::new(by * a, by * b, kind, depth), Pleat::new(by * d, by * c, kind, [depth[1], depth[0]])];
                    let made = lay(&piece, &pleats, None, 0.01).unwrap();
                    sound(&piece, &made, 1e-6);
                    for l in &made.pleats {
                        near(l.off, 0.0, 1e-7, "hidden corner");
                    }
                    near(made.pleats[0].width[0], depth[0], 1e-6, "width");
                    near(made.pleats[1].width[0], depth[1], 1e-6, "width");
                }
            }
        }
    }
}

#[test]
fn one_way_pleats_lie_under_the_side_that_was_chosen() {
    let p = front();
    let (a, b) = down(&p, 12.0);
    for hand in [Hand::Left, Hand::Right] {
        let made = lay(&p, &[Pleat::new(a, b, Kind::OneWay { under: hand }, [6.0, 6.0])], None, 0.01).unwrap();
        for l in &made.pleats[0].layers {
            for n in &l.outline.nodes {
                let laid = l.laid * n.p;
                let far = (b - a).normalize().cross(laid - a);
                assert!(far.abs() < 1e-6 || Hand::of(a, b, laid) == hand, "{laid:?} is not under it");
                assert!(far.abs() < 3.0 + 1e-6, "it reaches half its depth");
            }
        }
        // The arrow runs from the fold to where that is laid.
        let l = &made.pleats[0];
        let on = |m: Mark, p: Point| l.marks.iter().any(|(k, l)| *k == m && l.nearest(p).unwrap().distance < 1e-6);
        assert!(on(Mark::Fold, l.arrows[0].nodes[0].p) && on(Mark::Place, l.arrows[0].nodes[1].p));
    }
}

#[test]
fn inverted_and_box_pleats_reach_as_far_to_both_sides() {
    let p = front();
    let (a, b) = down(&p, 14.0);
    let made = |kind| lay(&p, &[Pleat::new(a, b, kind, [8.0, 8.0])], None, 0.01).unwrap();
    let (inverted, boxed) = (made(Kind::Inverted), made(Kind::Box));
    assert_eq!(inverted.outline, boxed.outline, "they are cut alike");
    let far: Vec<f64> = inverted.pleats[0].layers.iter().flat_map(|l| l.outline.nodes.iter().map(|n| (l.laid * n.p).x - a.x)).collect();
    near(far.iter().copied().fold(0.0, f64::min), -2.0, 1e-6, "left");
    near(far.iter().copied().fold(0.0, f64::max), 2.0, 1e-6, "right");
    // The folds of a box pleat are the hidden ones of the other.
    let of = |l: &Laid, m: Mark| l.marks.iter().filter(|(k, _)| *k == m).map(|(_, l)| l.clone()).collect::<Vec<_>>();
    assert_eq!(of(&inverted.pleats[0], Mark::Hidden), of(&boxed.pleats[0], Mark::Fold));
    assert_eq!(of(&inverted.pleats[0], Mark::Fold), of(&boxed.pleats[0], Mark::Hidden));
}

#[test]
fn a_row_of_pleats_through_a_curved_armhole_keeps_the_edges() {
    // Slanted pleats that run from the side into the armhole.
    let outline = Line {
        nodes: vec![
            Node::corner((0.0, 0.0)),
            Node::new((30.0, 3.0), (30.0, 3.0), (26.0, 14.0)),
            Node::new((36.0, 24.0), (27.0, 24.0), (36.0, 24.0)),
            Node::corner((35.0, 60.0)),
            Node::corner((-2.0, 60.0)),
        ],
        closed: true,
    };
    let p = Piece { outline, inner: vec![] };
    let lines = row(&p.outline, p.outline.segment(4).unwrap().eval(0.45), p.outline.segment(1).unwrap().eval(0.7), 4, 2.5, Hand::Left, 0.01).unwrap();
    let pleats: Vec<Pleat> = lines.iter().map(|(a, b)| Pleat::new(*a, *b, Kind::OneWay { under: Hand::Left }, [5.0, 5.0])).collect();
    let made = lay(&p, &pleats, None, 0.01).unwrap();
    sound(&p, &made, 1e-6);
    // Half as deep as they are apart, each ends right at the next one.
    assert!(made.pleats.iter().all(|l| !l.stacked));
    let deeper: Vec<Pleat> = pleats.iter().map(|p| Pleat { depth: [6.0, 6.0], ..*p }).collect();
    let made = lay(&p, &deeper, None, 0.01).unwrap();
    sound(&p, &made, 1e-6);
    assert!(made.pleats[1].stacked);
}

#[test]
fn a_pleat_that_ends_inside_has_no_fold_below_and_leaves_the_far_edge() {
    let p = front();
    let (a, b) = down(&p, 15.0);
    let end = a.lerp(b, 0.4);
    let made = lay(&p, &[Pleat::new(a, end, Kind::Inverted, [6.0, 0.0])], None, 0.01).unwrap();
    let l = &made.pleats[0];
    let long = a.distance(end);
    assert!(l.marks.iter().all(|(_, m)| length(m) < long * 1.05), "the folds stop there");
    assert!(l.loose > 0.0 && l.loose < 6.0);
    let hem =
        |o: &Line| (0..o.segments()).filter(|i| o.segment(*i).is_some_and(|s| s.p0.y > 35.0 && s.p3.y > 35.0)).map(|i| segment_length(o, i)).sum();
    near(hem(&made.outline), hem(&p.outline), 1e-6, "the hem");
    // Opened below as well, the width stays loose there.
    let made = lay(&p, &[Pleat::new(a, end, Kind::Inverted, [6.0, 6.0])], None, 0.01).unwrap();
    near(made.pleats[0].loose, 6.0, 1e-6, "loose width");
}

/// A piece whose top has a dart, 3 cm wide and 12 cm long.
fn with_dart() -> Piece {
    let tip = pt(15.0, 12.0);
    Piece { outline: Line::polygon([pt(0.0, 0.0), pt(13.5, 0.0), tip, pt(16.5, 0.0), pt(32.0, 0.0), pt(32.0, 50.0), pt(0.0, 50.0)]), inner: vec![] }
}

#[test]
fn a_dart_becomes_a_pleat_and_its_edge_closes_even() {
    let p = with_dart();
    for kind in LAID {
        let made = lay(&p, &[Pleat::of_dart(pt(15.0, 0.0), kind)], None, 0.01).unwrap();
        let l = &made.pleats[0];
        near(area(&made.outline) - area(&p.outline), l.layers.iter().map(|l| area(&l.outline)).sum(), 1e-6, "its cloth");
        near(l.width[0], 3.0, 1e-9, "its width");
        // The legs come together, and the hidden edge lies on the edge beside them.
        for layer in &l.layers {
            for n in made.outline.nodes.iter().filter(|n| layer.outline.nodes.iter().any(|m| m.p == n.p) && n.p.distance(pt(15.0, 12.0)) > 1.0) {
                let q = layer.laid * n.p;
                // Laid on the first leg, the second half of the edge is slanted by the dart.
                let edge = Line::polyline([pt(0.0, 0.0), pt(13.5, 0.0)]).nearest(q).unwrap().distance;
                let turned = Affine::rotate_about(-2.0 * (1.5f64 / 12.0).atan(), pt(15.0, 12.0));
                let other = Line::polyline([turned * pt(16.5, 0.0), turned * pt(32.0, 0.0)]).nearest(q).unwrap().distance;
                assert!(edge.min(other) < 1e-6, "{q:?} is off the edge");
            }
        }
    }
    assert_eq!(lay(&p, &[Pleat::of_dart(pt(5.0, 5.0), Kind::Inverted)], None, 0.01), Err(PleatError::NoDart));
}

#[test]
fn a_pleat_below_a_dart_takes_the_dart_in() {
    let p = with_dart();
    let tip = pt(15.0, 12.0);
    let made = lay(&p, &[Pleat::new(tip, pt(15.0, 50.0), Kind::OneWay { under: Hand::Left }, [8.0, 8.0])], None, 0.01).unwrap();
    let l = &made.pleats[0];
    near(l.width[0], 11.0, 1e-9, "depth and dart");
    near(l.width[1], 8.0, 1e-9, "depth");
    near(l.off, 0.0, 1e-9, "a dart that lies evenly");
    // The top is as long as it was without the dart, and all cloth added is in the pleat.
    let cloth: f64 = l.layers.iter().map(|l| area(&l.outline)).sum();
    near(area(&made.outline), area(&p.outline) + cloth, 1e-6, "all the cloth");
    let fold = l.marks.iter().find(|(m, _)| *m == Mark::Fold).unwrap();
    assert_eq!(fold.1.nodes.len(), 3, "the fold follows the dart's leg");
    // One leg along the pleat, the other slanted: possible, but a hidden corner is off, and that is said.
    let slanted = Piece {
        outline: Line::polygon([pt(0.0, 0.0), pt(15.0, 0.0), tip, pt(17.9, 0.35), pt(32.0, 0.0), pt(32.0, 50.0), pt(0.0, 50.0)]),
        inner: vec![],
    };
    let made = lay(&slanted, &[Pleat::new(tip, pt(15.0, 50.0), Kind::Inverted, [8.0, 8.0])], None, 0.01).unwrap();
    assert!(made.pleats[0].off > 0.1 && made.pleats[0].off < 2.0, "{}", made.pleats[0].off);
}

#[test]
fn a_dart_is_shared_out_among_pleats_of_the_same_width() {
    let p = with_dart();
    let starts = [pt(9.0, 0.0), pt(15.0, 50.0), pt(20.0, 0.0)];
    let (made, at, width) = share_dart(&p, pt(15.0, 0.0), &starts, 0.01).unwrap();
    near(area(&made.outline), area(&p.outline), 1e-6, "nothing is added");
    let pleats: Vec<Pleat> = at.iter().map(|p| Pleat::of_dart(*p, Kind::Inverted)).collect();
    let laid = lay(&made, &pleats, None, 0.01).unwrap();
    for l in &laid.pleats {
        near(l.width[0], width, 1e-6, "each as wide");
    }
    assert!(width > 0.5 && width < 3.0);
    // The top runs on where the dart was.
    assert!(share_dart(&p, pt(28.0, 40.0), &starts, 0.01).is_err());
}

#[test]
fn tapers_take_in_the_waist_and_flare_the_hem() {
    let p = front();
    let lines = [8.0, 16.0, 24.0].map(|x| down(&p, x));
    let taper = [Taper { narrower: 1.2, over: 14.0 }, Taper { narrower: -1.0, over: 18.0 }];
    for kind in [Kind::OneWay { under: Hand::Left }, Kind::OneWay { under: Hand::Right }, Kind::Inverted] {
        let pleats = lines.map(|(a, b)| Pleat { taper, ..Pleat::new(a, b, kind, [6.0, 6.0]) });
        let made = lay(&p, &pleats, None, 0.01).unwrap();
        // What is left of the old top between the pleats, and the hem with what was added.
        let own = |low: bool| {
            let is = |s: &kurbo::CubicBez| (s.p0.y > 30.0 && s.p3.y > 30.0) == low && (s.p0.y < 10.0 && s.p3.y < 10.0) != low;
            let inside = |q: Point| made.pleats.iter().flat_map(|l| &l.layers).any(|l| l.outline.nearest(q).unwrap().distance < 1e-7);
            let of = |(i, s): (usize, kurbo::CubicBez)| if is(&s) && !inside(s.eval(0.5)) { segment_length(&made.outline, i) } else { 0.0 };
            made.outline.iter_segments().enumerate().map(of).sum::<f64>()
        };
        near(own(false), segment_length(&p.outline, 0) - 3.0 * 1.2, 1e-5, "the waist");
        near(own(true), segment_length(&p.outline, 2) + 3.0, 1e-5, "the hem");
        assert!(made.pleats.iter().all(|l| l.width[0] > 6.0 && l.width[1] < 6.0));
        // The top is slanted, so the two sides of a pleat are not quite as long; that much is a hidden corner off.
        assert!(made.pleats.iter().all(|l| l.off < 0.4));
    }
}

#[test]
fn gathers_only_widen_the_edge() {
    let p = front();
    let (a, b) = down(&p, 15.0);
    let made = lay(&p, &[Pleat::new(a, b, Kind::Gather, [6.0, 6.0])], None, 0.01).unwrap();
    assert!(made.pleats[0].marks.is_empty() && made.pleats[0].notches.len() == 4);
    let more = length(&made.outline) - length(&p.outline);
    assert!((11.99..12.5).contains(&more), "{more}");
    assert_eq!(seams(&made.outline).len(), seams(&p.outline).len(), "the edge runs on without a corner");
}

#[test]
fn a_scissor_pleat_closes_to_the_old_piece() {
    // The head of a sleeve.
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 14.0), (0.0, 14.0), (7.0, 12.0)),
            Node { smooth: true, ..Node::new((17.0, 0.0), (11.0, 0.0), (23.0, 0.0)) },
            Node::new((34.0, 15.0), (27.0, 13.0), (34.0, 15.0)),
            Node::corner((29.0, 55.0)),
            Node::corner((4.0, 55.0)),
        ],
        closed: true,
    };
    let p = Piece { outline, inner: vec![Line::polyline([(2.0, 30.0), (31.0, 30.0)])] };
    let on = |x: f64, low: bool| {
        let y = if low { 55.0 } else { -5.0 };
        let hit =
            |s: kurbo::CubicBez| schnitt_kern::meet::hits(&s, kurbo::Line::new((x, y - 6.0), (x, y + 12.0))).first().map(|h| s.eval(h.on_curve));
        p.outline.iter_segments().find_map(hit).unwrap()
    };
    let lines = [(on(15.5, false), on(22.0, true)), (on(18.5, false), on(11.0, true))];
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    for by in [Affine::IDENTITY, over, Affine::rotate(-0.4)] {
        for depth in [[9.5, 0.0], [8.0, 3.0]] {
            let piece = Piece { outline: p.outline.turned(by), inner: vec![p.inner[0].turned(by)] };
            for lines in [lines, [lines[1], lines[0]]] {
                let made = cross(&piece, lines.map(|(a, b)| (by * a, by * b)), depth, 0.01).unwrap();
                assert!(!crosses_itself(&made.outline));
                // Every layer lies on the old piece when laid, and ends at its edge.
                for l in made.pleats.iter().flat_map(|p| &p.layers) {
                    for s in l.outline.iter_segments() {
                        if made.outline.nearest(s.eval(0.5)).unwrap().distance < 1e-7 {
                            for t in [0.1, 0.5, 0.9] {
                                let q = l.laid * s.eval(t);
                                assert!(piece.outline.nearest(q).unwrap().distance < 1e-6, "{q:?}");
                            }
                        }
                    }
                }
                // The outer edges keep their length, up to where the folds to be seen are.
                near(made.pleats[0].width[0], depth[0], 1e-6, "depth");
                near(made.pleats[1].width[1], depth[1], 1e-6, "depth");
                let apart = made.crossing.distance(by * lines[0].0);
                assert!((5.0..30.0).contains(&apart));
                assert!(made.width < 2.0 * depth[0] - 2.0 && made.width > 2.0 * depth[0] - 5.0, "{}", made.width);
                assert_eq!(made.from.len(), made.outline.segments());
                assert_eq!(made.inner.len(), 3);
            }
        }
    }
    assert_eq!(cross(&p, [lines[0], (on(18.5, false), on(26.0, true))], [9.0, 0.0], 0.01), Err(PleatError::NotCrossing));
}

#[test]
fn half_a_pleat_at_the_fold_is_half_of_the_whole_one() {
    let p = front();
    let seam = seams(&p.outline).iter().position(|s| s.start.x == 0.0 && s.end.x == 0.0).unwrap();
    for (on_top, depth) in [(false, [8.0, 8.0]), (true, [8.0, 8.0]), (false, [4.0, 10.0]), (true, [0.0, 6.0])] {
        let made = at_fold(&p, seam, on_top, depth, [Taper::default(); 2]).unwrap();
        let cloth: f64 = made.pleats[0].layers.iter().map(|l| area(&l.outline)).sum();
        near(area(&made.outline), area(&p.outline) + cloth, 1e-5, "half the cloth");
        near(cloth, 0.25 * (depth[0] + depth[1]) * 42.0, 0.6, "about half the depth");
        // The top without the pleat is as long as before, and laid, the edge lies on the old one.
        for l in &made.pleats[0].layers {
            for s in l.outline.iter_segments().filter(|s| made.outline.nearest(s.eval(0.5)).unwrap().distance < 1e-7) {
                let q = l.laid * s.eval(0.5);
                // The new centre lies on the old one.
                assert!(p.outline.nearest(q).unwrap().distance < 1e-6 || q.x.abs() < 1e-6, "{q:?}");
            }
        }
        assert_eq!(made.from.len(), made.outline.segments());
        assert_eq!(made.inner.len(), 1);
    }
}

#[test]
fn strips_folded_at_an_edge_end_at_the_neck() {
    // A front with a curved neck; the centre runs down at x = 0.
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (5.0, 8.0)),
            Node::new((8.0, 0.0), (8.0, 5.0), (8.0, 0.0)),
            Node::corner((24.0, 4.0)),
            Node::corner((24.0, 60.0)),
            Node::corner((0.0, 61.0)),
        ],
        closed: true,
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    for line in [outline.clone(), backwards(&outline), outline.turned(over)] {
        let p = Piece { outline: line, inner: vec![] };
        let seam = seams(&p.outline).iter().position(|s| s.start.x == 0.0 && s.end.x == 0.0).unwrap();
        let made = edge_folds(&p, seam, &[3.0, 2.7, 2.7, 3.0]).unwrap();
        assert!(!crosses_itself(&made.outline));
        assert_eq!((made.folds.len(), made.strips.len()), (4, 4));
        assert_eq!(made.from.len(), made.outline.segments());
        for l in &made.strips {
            for s in l.outline.iter_segments().filter(|s| made.outline.nearest(s.eval(0.5)).unwrap().distance < 1e-7) {
                let q = l.laid * s.eval(0.4);
                assert!(p.outline.nearest(q).unwrap().distance < 1e-6 || (q.x.abs() - 0.0).abs() < 1e-6, "{q:?}");
            }
        }
        let cloth: f64 = made.strips.iter().map(|l| area(&l.outline)).sum();
        near(area(&made.outline), area(&p.outline) + cloth, 1e-6, "all the cloth");
        assert_eq!(edge_folds(&p, seam, &[3.0, 4.0]), Err(PleatError::FoldsStickOut));
    }
}

#[test]
fn the_underlay_fits_the_extensions_of_a_seam_pleat() {
    let p = front();
    let all = seams(&p.outline);
    let side = all.iter().position(|s| s.start.x > 25.0 && s.end.x > 25.0).unwrap();
    let m = SeamPleatMeasures { opening: 18.0, slant: 5.0, ..Default::default() };
    let made = seam_pleat(&p, side, true, &m).unwrap();
    let back = Piece { outline: backwards(&p.outline), inner: vec![] };
    let other = seams(&back.outline).iter().position(|s| s.start.x > 25.0 && s.end.x > 25.0).unwrap();
    let same = seam_pleat(&back, other, false, &m).unwrap();
    near(area(&made.outline), area(&same.outline), 1e-9, "whichever way round");
    assert_eq!((made.from.len(), same.from.len()), (made.outline.segments(), same.outline.segments()));
    for (o, from, old) in [(&made.outline, &made.from, &p.outline), (&same.outline, &same.from, &back.outline)] {
        for (i, s) in o.iter_segments().enumerate() {
            let q = s.eval(0.5);
            if old.nearest(q).unwrap().distance < 1e-7 {
                assert_eq!(from[i], old.nearest(q).unwrap().seg);
            }
        }
    }
    // Both edges that are sewn together are as long, and so is the hem behind.
    let edge = |l: &Line, long: f64| l.iter_segments().filter(|s| (s.p0.distance(s.p3) - long).abs() < 1e-6).count();
    assert_eq!(edge(&made.outline, made.side), 1);
    assert_eq!(edge(&made.underlay, made.side), 2);
    let area_added = area(&made.outline) - area(&p.outline);
    assert!(area_added > 0.0 && area(&made.underlay) > 1.5 * 18.0 * 4.0);
    assert!(!crosses_itself(&made.outline) && !crosses_itself(&made.underlay));
}

#[test]
fn a_skirt_uses_the_cloth_and_comes_out_at_waist_and_hip() {
    let inverted = Kind::Inverted;
    let one = Kind::OneWay { under: Hand::Right };
    for (kind, plain, count, panels) in [(one, [0.0; 2], 18, 2), (inverted, [0.0; 2], 13, 3), (one, [25.0, 30.0], 21, 2), (one, [0.0; 2], 5, 1)] {
        let m =
            SkirtMeasures { width: 96.0, waist: 74.0, count, panels, plain, kind, cloth: 300.0 / panels as f64, length: 55.0, ..Default::default() };
        let s = skirt(&m).unwrap();
        assert!(s.panels.len() <= panels);
        near(s.visible * count as f64, m.width, 1e-9, "the width");
        assert!(s.depth <= 2.0 * s.visible + 1e-9);
        let (waist, hip) = s.panels.iter().fold((0.0, 0.0), |(w, h), p| (w + p.laid[0], h + p.laid[1]));
        near(hip, m.width + plain[0] + plain[1], 1e-6, "the hip");
        near(waist, m.waist + plain[0] + plain[1], 1e-6, "the waist");
        let mut cloth = 0.0;
        for p in &s.panels {
            let wide = kurbo::Shape::bounding_box(&p.outline.to_path()).width();
            assert!(wide <= m.cloth + 1e-6, "{wide}");
            cloth += wide;
            assert_eq!(p.outline.segments(), p.outline.nodes.len());
            assert!(p.outline.nodes.iter().any(|n| n.p.distance(Point::ZERO) < 1e-6));
        }
        near(cloth, m.width + plain[0] + plain[1] + s.depth * s.folded as f64, 1e-5, "all the cloth");
        // The folds to be seen are as far apart as the pleats are wide.
        let folds = s.panels.iter().flat_map(|p| &p.marks).filter(|(k, _)| *k == Mark::Fold).count();
        assert!(folds >= s.folded - 1);
    }
    assert_eq!(skirt(&SkirtMeasures { cloth: 40.0, ..Default::default() }), Err(PleatError::ClothTooNarrow));
    assert_eq!(skirt(&SkirtMeasures { kind: Kind::Box, ..Default::default() }), Err(PleatError::SeamShows));
    skirt(&SkirtMeasures::default()).unwrap();
    // Wider at the hem, each pleat to be seen takes that from the cloth in the pleat.
    skirt(&SkirtMeasures { flare: 1.0, ..Default::default() }).unwrap();
}

#[test]
fn what_cannot_be_pleated_is_said() {
    let p = front();
    let (a, b) = down(&p, 28.0);
    let one = |under| [Pleat::new(a, b, Kind::OneWay { under }, [14.0, 14.0])];
    // Seven centimetres fit on the wide side only.
    assert_eq!(lay(&p, &one(Hand::Left), None, 0.01), Err(PleatError::TooDeep));
    assert!(lay(&p, &one(Hand::Right), None, 0.01).is_ok());
    assert_eq!(lay(&p, &[], None, 0.01), Err(PleatError::NoPleat));
    assert_eq!(lay(&p, &[Pleat::new(pt(10.0, 10.0), b, Kind::Inverted, [4.0, 4.0])], None, 0.01), Err(PleatError::StartOffEdge));
    assert_eq!(lay(&p, &[Pleat::new(a, b, Kind::Inverted, [f64::NAN, 4.0])], None, 0.01), Err(PleatError::Depth));
    let taper = [Taper { narrower: -5.0, over: 10.0 }, Taper::default()];
    assert_eq!(lay(&p, &[Pleat { taper, ..Pleat::new(a, b, Kind::Inverted, [4.0, 4.0]) }], None, 0.01), Err(PleatError::NoRoom));
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config { cases: 400, ..Default::default() })]

    /// Whatever is asked for, pleats are either right or refused.
    #[test]
    fn any_pleats_close_to_the_old_piece(
        lines in proptest::collection::vec((0.0f64..1.0, 0.0f64..1.0, 0usize..6, 0.0f64..12.0, 0.0f64..12.0), 1..5),
        turn in -3.0f64..3.0,
        back in proptest::bool::ANY,
    ) {
        let p = front();
        let by = Affine::rotate(turn);
        let o = p.outline.turned(by);
        let piece = Piece { outline: if back { backwards(&o) } else { o }, inner: vec![] };
        // Lines that don't cross, from left to right at the top and at the bottom.
        let (mut tops, mut feet): (Vec<f64>, Vec<f64>) = lines.iter().map(|l| (0.05 + 0.9 * l.0, 0.05 + 0.9 * l.1)).unzip();
        tops.sort_by(f64::total_cmp);
        feet.sort_by(|a, b| b.total_cmp(a));
        // Nobody draws two lines a hair's breadth from each other.
        proptest::prop_assume!([&tops, &feet].iter().all(|v| v.windows(2).all(|w| w[0] == w[1] || (w[0] - w[1]).abs() > 1e-3)));
        let on = |seg: usize, t: f64| { let s = p.outline.segment(seg).unwrap(); by * s.eval(t) };
        let depth = |d: f64| if d < 2.0 { 0.0 } else { d };
        let pleats: Vec<Pleat> = lines.iter().enumerate().map(|(i, l)| Pleat::new(on(0, tops[i]), on(2, feet[i]), LAID[l.2], [depth(l.3).max(0.5), depth(l.4)])).collect();
        if let Ok(made) = lay(&piece, &pleats, None, 0.01) {
            sound(&piece, &made, 1e-5);
        }
    }
}

#[test]
fn the_plain_cloth_holds_the_pleated_piece() {
    let p = front();
    let (a, b) = down(&p, 10.0);
    let lines = row(&p.outline, a, b, 4, 1.5, Hand::Left, 0.01).unwrap();
    let pleats: Vec<Pleat> = lines.iter().map(|(a, b)| Pleat::new(*a, *b, Kind::Tuck { over: Hand::Right }, [1.0, 1.0])).collect();
    let made = lay(&p, &pleats, None, 0.01).unwrap();
    sound(&p, &made, 1e-6);
    let cloth = rough(&made.outline, b - a, 1.0);
    let old = rough(&p.outline, b - a, 1.0);
    assert!(made.outline.nodes.iter().all(|n| schnitt_kern::shape::inside(&cloth.to_path(), n.p)));
    let wide = |l: &Line| area(l) / 47.0;
    assert!(wide(&cloth) > wide(&old) + 3.5);
}

#[test]
fn the_dart_course_is_found_by_its_opening() {
    let p = with_dart();
    assert!(matches!(Pleat::of_dart(pt(15.0, 0.0), Kind::Inverted).course, Course::Dart(_)));
    let made = lay(&p, &[Pleat::of_dart(pt(15.0, 3.0), Kind::Gather)], None, 0.01).unwrap();
    near(area(&made.outline), area(&p.outline) + 18.0, 0.8, "the dart is filled");
}

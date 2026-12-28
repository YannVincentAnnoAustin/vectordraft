//! Darts closed for drawing and opened again, pieces laid together, darts divided and hidden in a
//! seam. All shapes are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point, Vec2};
use schnitt_kern::closed::{Arm, Closed, ClosedError, Join, OpenDart, Several, Shut, Side, cut_out, hidden, joined, open_darts, replaced, several};
use schnitt_kern::measure::{area, length, seams, segment_length};
use schnitt_kern::sample::{TIP, front};
use schnitt_kern::shape::{backwards, crosses_itself, inside};
use schnitt_kern::split::{darts, split, split_at_darts};
use schnitt_kern::spread::{Opening, spread};
use schnitt_kern::unfold::unfold;
use schnitt_kern::{Amount, Cut, Line, Node, Piece, Side as Part};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// A dart and where the piece opens for it.
type To = (OpenDart, Option<Point>);

/// A front with a shoulder dart only, as wide as `front` makes it.
fn one_dart() -> Piece {
    front().0
}

/// The same with a second dart from the waist to the same tip.
fn two_darts() -> Piece {
    let cut = Cut::plan(&one_dart(), Point::new(9.0, 43.0), TIP, 1e-3).unwrap();
    cut.turn(Part::A, cut.angle_for(Amount::Percent(40.0), Part::A).unwrap()).into_piece()
}

fn back() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((40.0, 2.0), (40.0, 2.0), (36.0, 2.0)),
            Node::new((33.0, 0.0), (33.6, 1.6), (33.0, 0.0)),
            Node::new((20.8, 4.0), (20.8, 4.0), (24.0, 11.0)),
            Node::new((17.0, 21.0), (23.0, 20.0), (17.0, 21.0)),
            Node::corner((18.0, 43.0)),
            Node::corner((40.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![] }
}

/// The dart that opens upwards, and the one that opens downwards.
fn upper(p: &Piece) -> OpenDart {
    open_darts(&p.outline).into_iter().find(|d| d.ends[0].y < d.tip.y && d.ends[1].y < d.tip.y).unwrap()
}

fn lower(p: &Piece) -> OpenDart {
    open_darts(&p.outline).into_iter().find(|d| d.ends[0].y > d.tip.y && d.ends[1].y > d.tip.y).unwrap()
}

/// The piece as it is, the other way round, turned over and slanted, with the motion of each.
fn others(p: &Piece) -> Vec<(Piece, Affine)> {
    let of = |by: Affine, back: bool| {
        let l = p.outline.turned(by);
        (Piece { outline: if back { backwards(&l) } else { l }, inner: p.inner.iter().map(|l| l.turned(by)).collect() }, by)
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.7)].into_iter().flat_map(|by| [of(by, false), of(by, true)]).collect()
}

fn turned(d: &OpenDart, by: Affine, p: &Piece) -> OpenDart {
    let ends = d.ends.map(|e| by * e);
    let same = |x: &OpenDart| x.ends.iter().all(|e| ends.iter().any(|f| f.distance(*e) < 1e-9));
    open_darts(&p.outline).into_iter().find(same).unwrap()
}

fn on_edge(p: &Piece, x: f64, y: f64) -> Option<Point> {
    p.outline.nearest(Point::new(x, y)).map(|n| n.p)
}

fn all_seams(p: &Piece) -> f64 {
    length(&p.outline)
}

#[test]
fn a_piece_that_was_not_changed_is_exactly_as_before() {
    let place = |x: f64, y: f64| Some(Point::new(x, y));
    let one = one_dart();
    let two = two_darts();
    let (up, down) = (upper(&two), lower(&two));
    // Into the centre front, the side, the waist, wherever there is room, and into the other dart.
    let mut cases: Vec<(Piece, Vec<To>)> = [place(0.0, 25.0), place(0.0, 17.3), on_edge(&one, 26.1, 36.0), place(6.0, 43.0), None]
        .into_iter()
        .map(|to| (one.clone(), vec![(upper(&one), to)]))
        .collect();
    cases.push((two.clone(), vec![(up, None)]));
    cases.push((two.clone(), vec![(down, Some(up.ends[0].midpoint(up.ends[1]) + Vec2::new(0.0, 5.0)))]));
    cases.push((two.clone(), vec![(up, place(0.0, 25.0)), (down, place(0.0, 25.0))]));
    cases.push((two, vec![(up, None), (down, None)]));
    for (piece, shuts) in cases {
        for (p, by) in others(&piece) {
            let shuts: Vec<Shut> = shuts.iter().map(|(d, to)| Shut { dart: turned(d, by, &p), to: to.map(|t| by * t) }).collect();
            for hold in [None, Some(by * Point::new(3.0, 20.0)), Some(by * Point::new(17.0, 30.0))] {
                let c = Closed::plan(&p, &shuts, hold).unwrap();
                assert!(!crosses_itself(&c.piece.outline));
                near(area(&c.piece.outline), area(&p.outline), 1e-6);
                let o = c.open(&c.piece.outline, &[]).unwrap();
                assert_eq!(o.piece, p);
                assert_eq!(c.open(&backwards(&c.piece.outline), &[]).unwrap().piece, p);
                for q in [Point::new(3.0, 20.0), Point::new(17.0, 30.0), Point::new(12.0, 8.0)].map(|q| by * q) {
                    if inside(&p.outline.to_path(), q) {
                        near(c.to_open(c.to_closed(q)).unwrap().distance(q), 0.0, 1e-9);
                    }
                }
                if let Some(h) = hold {
                    near(c.to_closed(h).distance(h), 0.0, 1e-9);
                }
            }
        }
    }
}

#[test]
fn a_new_neckline_goes_over_the_closed_dart_and_back() {
    for (p, by) in others(&one_dart()) {
        let dart = turned(&upper(&one_dart()), by, &p);
        for to in [Some(by * Point::new(0.0, 25.0)), None] {
            let c = Closed::plan(&p, &[Shut { dart, to }], Some(by * Point::new(2.0, 20.0))).unwrap();
            // From the centre front to the shoulder on the far side of the dart, as a curve.
            let shoulder = c.to_closed(by * front().0.outline.nodes[4].p.lerp(front().0.outline.nodes[5].p, 0.4));
            let start = by * Point::new(0.0, 14.0);
            let neck = Line {
                nodes: vec![
                    Node::new(start, start, by * Point::new(6.0, 14.0)),
                    Node::new(shoulder, shoulder + (by * Point::new(0.0, 6.0) - by * Point::ZERO), shoulder),
                ],
                closed: false,
            };
            let shape = replaced(&c.piece.outline, &neck, 1e-3).unwrap();
            let open = c.open(&shape, std::slice::from_ref(&neck)).unwrap().piece;
            let made = open_darts(&open.outline).into_iter().find(|d| d.tip.distance(dart.tip) < 1e-9).unwrap();
            // The dart is as wide as before, its legs are shorter and equally long.
            near(made.angle, dart.angle, 1e-9);
            let legs = made.ends.map(|e| e.distance(made.tip));
            near(legs[0], legs[1], 1e-6);
            assert!(legs[0] < dart.ends[0].distance(dart.tip) - 1.0);
            // The neckline in its two parts is as long as it was drawn, and nothing but it changed.
            let old: Vec<f64> = seams(&p.outline).iter().map(|s| s.length).collect();
            let new = seams(&open.outline);
            let parts: Vec<f64> = new
                .iter()
                .filter(|s| made.ends.iter().any(|e| s.start == *e || s.end == *e) && s.start != made.tip && s.end != made.tip)
                .map(|s| s.length)
                .collect();
            assert_eq!(parts.len(), 2);
            near(parts.iter().sum(), length(&neck), 1e-6);
            for long in [segment_length(&one_dart().outline, 5), segment_length(&one_dart().outline, 6), segment_length(&one_dart().outline, 7)] {
                assert!(old.iter().any(|l| (l - long).abs() < 1e-9) && new.iter().any(|s| s.length == long || (s.length - long).abs() < 1e-9));
            }
            for n in p.outline.nodes.iter().filter(|n| (by.inverse() * n.p).y > 20.0) {
                assert!(open.outline.nodes.contains(n), "{n:?}");
            }
            near(area(&open.outline), area(&shape), 1e-6);
        }
    }
}

#[test]
fn a_line_across_the_closed_dart_is_divided_there() {
    let p = one_dart();
    let dart = upper(&p);
    let c = Closed::plan(&p, &[Shut { dart, to: Some(Point::new(0.0, 25.0)) }], Some(Point::new(18.0, 30.0))).unwrap();
    let at = |x: f64, y: f64| c.to_closed(Point::new(x, y));
    let (from, to) = (at(1.0, 14.0), at(19.0, 18.0));
    let curve = Line { nodes: vec![Node::new(from, from, from + (5.0, 3.0)), Node::new(to, to + (-6.0, 4.0), to)], closed: false };
    // A line on one side of the dart, and a round one over it.
    let low = Line::polyline([at(14.0, 30.0), at(19.0, 35.0)]);
    let round = {
        let m = c.to_closed(dart.ends[0].lerp(dart.tip, 0.5));
        Line::polygon([m + (-2.0, -2.0), m + (2.0, -2.0), m + (2.0, 2.0), m + (-2.0, 2.0)])
    };
    let o = c.open(&c.piece.outline, &[curve.clone(), low.clone(), round.clone()]).unwrap();
    assert_eq!(o.piece, p);
    assert!(o.over_opening.is_empty());
    let parts = |i: usize| o.drawn.iter().filter(|d| d.from == i).collect::<Vec<_>>();
    for (i, line) in [(0, &curve), (2, &round)] {
        let made = parts(i);
        assert!(made.len() == 2 && made.iter().all(|d| d.divided && !d.line.closed));
        near(made.iter().map(|d| length(&d.line)).sum(), length(line), 1e-6);
        // The ends on the dart's legs are equally far from its tip.
        let ends: Vec<Point> = made.iter().flat_map(|d| [d.line.nodes[0].p, d.line.nodes.last().unwrap().p]).collect();
        let legs = Line::polyline([dart.ends[0], dart.tip, dart.ends[1]]);
        let mut far: Vec<f64> = ends.iter().filter(|e| legs.nearest(**e).unwrap().distance < 1e-6).map(|e| e.distance(dart.tip)).collect();
        far.sort_by(f64::total_cmp);
        assert_eq!(far.len(), 2 * i.max(1));
        assert!(far.chunks(2).all(|c| (c[0] - c[1]).abs() < 1e-6));
        // No part lies in the dart.
        let region = p.outline.to_path();
        assert!(made.iter().all(|d| d.line.iter_segments().all(|s| [0.1, 0.5, 0.9].iter().all(|t| inside(&region, s.eval(*t))))));
    }
    assert!(parts(1).len() == 1 && !parts(1)[0].divided);
    near(length(&parts(1)[0].line), length(&low), 1e-9);
}

#[test]
fn what_is_drawn_over_the_temporary_opening_is_told() {
    let p = one_dart();
    let to = Point::new(0.0, 25.0);
    let c = Closed::plan(&p, &[Shut { dart: upper(&p), to: Some(to) }], Some(Point::new(18.0, 30.0))).unwrap();
    let line = Line::polyline([c.to_closed(Point::new(3.0, 20.0)), Point::new(3.0, 34.0)]);
    let o = c.open(&c.piece.outline, std::slice::from_ref(&line)).unwrap();
    assert_eq!(o.over_opening, [0]);
    let whole: f64 = o.drawn.iter().map(|d| length(&d.line)).sum();
    assert!(o.drawn.len() == 2 && whole < length(&line) - 0.5);
    // An outline with the opening filled can't be opened.
    let gap = open_darts(&c.piece.outline).into_iter().find(|d| d.tip.distance(TIP) < 1e-6).unwrap();
    let filled = Line { nodes: c.piece.outline.nodes.iter().copied().filter(|n| n.p.distance(gap.tip) > 1e-6).collect(), closed: true };
    assert_eq!(c.open(&filled, &[]), Err(ClosedError::OpeningChanged));
}

#[test]
fn parts_cut_off_a_closed_piece_go_back_or_stay_closed() {
    let p = one_dart();
    let c = Closed::plan(&p, &[Shut { dart: upper(&p), to: Some(Point::new(0.0, 25.0)) }], Some(Point::new(18.0, 30.0))).unwrap();
    // A yoke over the closed dart, and a corner beside it.
    let ends = [c.to_closed(Point::new(0.0, 14.0)), c.to_closed(p.outline.nodes[5].p.lerp(p.outline.nodes[6].p, 0.5))];
    let armhole = c.piece.outline.nearest(ends[1]).unwrap().p;
    let yoke = split(&c.piece, &Line::polyline([ends[0], armhole]), 0.01).unwrap();
    let (top, rest): (Vec<_>, Vec<_>) = yoke.iter().partition(|h| !h.piece.outline.nodes.iter().any(|n| n.p.distance(TIP) < 1e-6));
    assert_eq!(c.open(&top[0].piece.outline, &[]), Err(ClosedError::TipGone));
    let open = c.open(&rest[0].piece.outline, &[]).unwrap().piece;
    near(area(&open.outline) + area(&top[0].piece.outline), area(&p.outline), 1e-6);
    near(open_darts(&open.outline)[0].angle, upper(&p).angle, 1e-9);
    let corner =
        split(&c.piece, &Line::polyline([c.to_closed(Point::new(0.0, 20.0)), c.to_closed(p.outline.segment(0).unwrap().eval(0.6))]), 0.01).unwrap();
    let small = corner.iter().map(|h| &h.piece.outline).min_by(|a, b| area(a).total_cmp(&area(b))).unwrap();
    let back = c.open(small, &[]).unwrap().piece.outline;
    assert!(back.nodes.iter().any(|n| n.p == Point::new(0.0, 8.0)));
}

#[test]
fn legs_that_differ_a_little_come_back_as_they_were() {
    for by in [0.03, 0.4] {
        let mut p = one_dart();
        let end = p.outline.nodes[4].p;
        let longer = end + (end - TIP).normalize() * by;
        p.outline.nodes[4] = Node::corner(longer);
        let dart = upper(&p);
        for to in [None, Some(Point::new(0.0, 25.0))] {
            let c = Closed::plan(&p, &[Shut { dart, to }], None).unwrap();
            assert_eq!(c.open(&c.piece.outline, &[]).unwrap().piece, p);
            // A change elsewhere leaves both legs as they were, too.
            let mut shape = c.piece.outline.clone();
            let hem = shape.nodes.iter().position(|n| n.p.distance(c.to_closed(p.outline.nodes[7].p)) < 1e-9).unwrap();
            shape.nodes[hem] = Node::corner(shape.nodes[hem].p + (1.0, 2.0));
            let open = c.open(&shape, &[]).unwrap().piece.outline;
            assert!(open.nodes.contains(&p.outline.nodes[4]) && open.nodes.contains(&p.outline.nodes[2]));
            assert_eq!(open.nodes.iter().filter(|n| p.outline.nodes.contains(n)).count(), 8);
        }
    }
}

fn shoulder_join(f: &Piece, b: &Piece) -> Join {
    let front = |i: usize| f.outline.nodes[i].p;
    Join { a: Side { piece: 0, ends: [front(1), front(2)] }, b: Side { piece: 1, ends: [b.outline.nodes[1].p, b.outline.nodes[2].p] }, slide: 0.0 }
}

/// A front without a dart.
fn plain_front() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::new((19.0, 4.5), (19.0, 4.5), (16.0, 11.0)),
            Node::new((23.0, 21.0), (17.0, 20.0), (23.0, 21.0)),
            Node::corner((22.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![] }
}

#[test]
fn pieces_lie_together_at_a_seam_and_each_gets_its_part_of_a_line() {
    let f = plain_front();
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 90.0, 0.0]);
    let b = back();
    let turned_over = Piece { outline: b.outline.turned(over), inner: vec![] };
    for (b, mirrored) in [(b, false), (turned_over, true)] {
        let join = shoulder_join(&f, &b);
        for join in [join, Join { a: Side { piece: 0, ..join.a }, ..join }] {
            let j = joined(&[f.clone(), b.clone()], &[join], 1e-6).unwrap();
            assert_eq!(j.pieces[1].mirrored, mirrored);
            assert!(j.pieces[1].apart < 1e-6);
            near(j.pieces[1].longer, length(&Line::polyline(join.b.ends)) - length(&Line::polyline(join.a.ends)), 1e-9);
            // The pieces lie on either side of the shoulder: together they cover both areas.
            let whole = j.whole().unwrap();
            assert!(!crosses_itself(&whole.outline));
            near(area(&whole.outline), area(&f.outline) + area(&b.outline), 1e-2);
            // A neckline across the shoulder, from centre front to centre back.
            let [cf, cb] = [Point::new(0.0, 12.0), j.pieces[1].by * Point::new(if mirrored { 50.0 } else { 40.0 }, 6.0)];
            let along = (join.a.ends[1] - join.a.ends[0]).normalize();
            let over = join.a.ends[0] + along * 3.0;
            let line = Line {
                nodes: vec![
                    Node::new(cf, cf, cf + (6.0, 0.0)),
                    Node::new(over, over + (along.y * 4.0, 4.0), over - (along.y * 4.0, 4.0)),
                    Node::corner(cb),
                ],
                closed: false,
            };
            let parts = j.open(std::slice::from_ref(&line));
            assert!(parts.iter().all(|p| p.len() == 1));
            near(parts.iter().map(|p| length(&p[0].line)).sum(), length(&line), 1e-6);
            // On either piece it meets the shoulder equally far from the neck.
            let far = |line: &Line, side: Side| {
                let on = |p: Point| Line::polyline(side.ends).nearest(p).unwrap().distance < 1e-6;
                line.nodes.iter().map(|n| n.p).find(|p| on(*p)).unwrap().distance(side.ends[0])
            };
            near(far(&parts[0][0].line, join.a), 3.0, 1e-6);
            near(far(&parts[1][0].line, join.b), 3.0, 1e-6);
            // As the new edge, it shortens both shoulders alike.
            for (piece, part) in [&f, &b].into_iter().zip(&parts) {
                let new = replaced(&piece.outline, &part[0].line, 1e-3).unwrap();
                assert!(area(&new) < area(&piece.outline) && !crosses_itself(&new));
                assert!(seams(&new).iter().any(|s| (s.length - length(&part[0].line)).abs() < 1e-6));
            }
        }
    }
}

#[test]
fn pieces_can_be_chained_and_slid_and_a_circle_of_seams_is_refused() {
    let square = |x: f64| Piece {
        outline: Line::polygon([(x, 0.0), (x + 10.0, 0.0), (x + 10.0, 20.0), (x, 20.0)]),
        inner: vec![Line::polyline([(x, 5.0), (x + 10.0, 5.0)])],
    };
    let pieces = [square(0.0), square(50.0), square(100.0)];
    let side = |piece: usize, x: f64| Side { piece, ends: [Point::new(x, 0.0), Point::new(x, 20.0)] };
    let chain = [Join { a: side(1, 60.0), b: side(2, 100.0), slide: 0.0 }, Join { a: side(1, 50.0), b: side(0, 10.0), slide: 0.0 }];
    let j = joined(&pieces, &chain, 1e-6).unwrap();
    let whole = j.whole().unwrap();
    near(area(&whole.outline), 600.0, 1e-6);
    assert_eq!(whole.inner.len(), 3);
    let line = Line::polyline([(-3.0, 8.0), (33.0, 8.0)]);
    let parts = j.open(&[line]);
    // What sticks out beyond the pieces stays with the outer ones.
    let long: Vec<f64> = parts.iter().map(|p| p.iter().map(|d| length(&d.line)).sum()).collect();
    for (l, want) in long.iter().zip([13.0, 10.0, 13.0]) {
        near(*l, want, 1e-6);
    }
    let circle = [chain[0], chain[1], Join { a: side(0, 0.0), b: side(2, 110.0), slide: 0.0 }];
    assert_eq!(joined(&pieces, &circle, 1e-6).unwrap_err(), ClosedError::NotSewn);
    assert_eq!(joined(&pieces, &chain[..1], 1e-6).unwrap_err(), ClosedError::NotSewn);
    // Slid along the seam, the piece leaves a step at either end and the area is the same.
    let slid = joined(&pieces[..2], &[Join { a: side(0, 10.0), b: side(1, 50.0), slide: -1.5 }], 1e-6).unwrap().whole().unwrap();
    near(area(&slid.outline), 400.0, 1e-6);
    near(length(&slid.outline), 80.0 + 3.0, 1e-6);
}

#[test]
fn where_seams_overlap_both_pieces_get_the_line_and_in_a_gap_neither() {
    let bulge = |out: f64| Line {
        nodes: vec![
            Node::corner((0.0, 0.0)),
            Node::new((10.0, 0.0), (10.0, 0.0), (10.0 + out, 7.0)),
            Node::new((10.0, 20.0), (10.0 + out, 13.0), (10.0, 20.0)),
            Node::corner((0.0, 20.0)),
        ],
        closed: true,
    };
    let side = |piece: usize| Side { piece, ends: [Point::new(10.0, 0.0), Point::new(10.0, 20.0)] };
    for (out, more) in [(2.0, true), (-2.0, false)] {
        let p = Piece { outline: bulge(out), inner: vec![] };
        let j = joined(&[p.clone(), p.clone()], &[Join { a: side(0), b: side(1), slide: 0.0 }], 1e-6).unwrap();
        assert!(j.pieces[1].mirrored && j.pieces[1].apart > 1.0);
        let line = Line::polyline([(2.0, 10.0), (18.0, 10.0)]);
        let parts = j.open(std::slice::from_ref(&line));
        let long: f64 = parts.iter().flatten().map(|d| length(&d.line)).sum();
        assert_eq!(long > length(&line) + 1.0, more);
        assert_eq!(long < length(&line) - 1.0, !more);
        // Each part ends on its piece's own seam.
        assert!(parts.iter().all(|p| p.len() == 1 && p[0].line.nodes.iter().any(|n| bulge(out).nearest(n.p).unwrap().distance < 1e-6)));
    }
}

#[test]
fn one_dart_becomes_several_that_open_equally() {
    let p = two_darts();
    let old = lower(&p);
    let kinds = [
        Several::default(),
        Several { count: 2, mouths: 2.0, ..Several::default() },
        Several { count: 3, tips: 3.0, mouths: 2.0, short: 1.0 },
        Several { count: 1, short: 3.0, ..Several::default() },
    ];
    for how in kinds {
        for (q, by) in others(&p) {
            let made = several(&q, &turned(&old, by, &q), &how).unwrap();
            assert_eq!(made.darts.len(), how.count);
            assert!(!crosses_itself(&made.piece.outline));
            let wide = made.darts[0].mouth();
            for d in &made.darts {
                near(d.mouth(), wide, 1e-6);
                near(d.ends[0].distance(d.tip), d.ends[1].distance(d.tip), 1e-6);
            }
            // The waist keeps its length, and all darts together take in about what the one did.
            let legs = |ds: &[OpenDart]| ds.iter().map(|d| d.ends[0].distance(d.tip) + d.ends[1].distance(d.tip)).sum::<f64>();
            near(all_seams(&made.piece) - legs(&made.darts), all_seams(&q) - legs(&[old]), 1e-3);
            assert!((wide * how.count as f64 - old.mouth()).abs() < 0.25 * old.mouth());
            // The rest of the piece stays.
            assert!(q.outline.nodes.iter().filter(|n| made.piece.outline.nodes.iter().any(|m| m.p == n.p)).count() >= q.outline.nodes.len() - 3);
        }
    }
    let wrong = Several { count: 3, mouths: 0.0, ..Several::default() };
    assert_eq!(several(&p, &old, &wrong), Err(ClosedError::Measure));
}

#[test]
fn both_darts_disappear_in_a_seam_over_their_tip() {
    let p = two_darts();
    let (up, down) = (upper(&p), lower(&p));
    let armhole = p.outline.nodes[2].p.lerp(p.outline.nodes[3].p, 0.5);
    let start = p.outline.nearest(armhole).unwrap().p;
    let curve = Line { nodes: vec![Node::new(start, start, start + (-3.0, 1.0)), Node::new(TIP, TIP + (3.0, -5.0), TIP)], closed: false };
    let straight = Line::polyline([Point::new(4.0, 43.0), TIP]);
    for (q, by) in others(&p) {
        let [u, d] = [up, down].map(|x| turned(&x, by, &q));
        for (arms, closed) in [
            ([Arm::Line(curve.turned(by)), Arm::Dart(d)], 1),
            ([Arm::Line(curve.turned(by)), Arm::Line(straight.turned(by))], 2),
            ([Arm::Dart(u), Arm::Dart(d)], 0),
        ] {
            let [a, b] = hidden(&q, by * TIP, &arms, 1e-3).unwrap();
            assert_eq!(a.closed + b.closed, closed);
            near(a.length(), b.length(), 1e-6);
            near(area(&a.piece.outline) + area(&b.piece.outline), area(&q.outline), 1e-6);
            for h in [&a, &b] {
                assert!(open_darts(&h.piece.outline).iter().all(|d| d.tip.distance(by * TIP) > 1e-6));
                assert!(!crosses_itself(&h.piece.outline));
                assert!(h.seam.iter_segments().all(|s| h.piece.outline.nearest(s.eval(0.5)).unwrap().distance < 1e-6));
            }
            // The seams between the darts' legs and the rest of the edge are as long as before.
            let legs: f64 = [&u, &d].iter().map(|x| x.ends[0].distance(x.tip) + x.ends[1].distance(x.tip)).sum();
            near(all_seams(&a.piece) + all_seams(&b.piece) - 2.0 * a.length(), all_seams(&q) - legs, 1e-6);
        }
    }
}

#[test]
fn a_drawn_dart_is_cut_out_and_can_be_closed() {
    let outline = Line::polygon([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)]);
    let wedge = [Line::polyline([(12.0, 30.0), (14.0, 14.0)]), Line::polyline([(16.0, 30.0), (14.0, 14.0)])];
    let across = Line::polyline([(0.0, 25.0), (30.0, 25.0)]);
    let p = Piece { outline, inner: wedge.into_iter().chain([across]).collect() };
    let made = cut_out(&p, &darts(&p)[0]).unwrap();
    near(area(&made.outline), 900.0 - 32.0, 1e-9);
    // Of the lines only the one across is left, without its stretch over the dart.
    assert_eq!(made.inner.len(), 2);
    let d = open_darts(&made.outline);
    assert_eq!(d.len(), 1);
    let c = Closed::plan(&made, &[Shut { dart: d[0], to: None }], None).unwrap();
    assert_eq!(c.open(&c.piece.outline, &[]).unwrap().piece, made);
}

#[test]
fn any_corner_can_be_moved_while_the_darts_are_closed() {
    let two = two_darts();
    let (up, down) = (upper(&two), lower(&two));
    // A dart with curved legs, as a cut along a curve opens it.
    let start = on_edge(&one_dart(), 23.0, 14.0).unwrap();
    let curve = Line { nodes: vec![Node::new(start, start, start + (-4.0, 0.0)), Node::new(TIP, TIP + (3.0, -5.0), TIP)], closed: false };
    let cut = Cut::plan_along(&one_dart(), &curve, 1e-3).unwrap();
    let side = [Part::A, Part::B].into_iter().find(|s| cut.dart(*s).is_some()).unwrap();
    let bent = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap()).into_piece();
    let round = open_darts(&bent.outline).into_iter().find(|d| d.tip.distance(TIP) < 1e-6).unwrap();
    let front = Some(Point::new(0.0, 25.0));
    let cases = [
        (one_dart(), vec![Shut { dart: upper(&one_dart()), to: front }], true),
        (two.clone(), vec![Shut { dart: up, to: None }], true),
        (two.clone(), vec![Shut { dart: up, to: front }, Shut { dart: down, to: front }], true),
        (bent, vec![Shut { dart: round, to: None }], false),
    ];
    for (p, shuts, straight) in cases {
        let c = Closed::plan(&p, &shuts, None).unwrap();
        assert_eq!(c.open(&c.piece.outline, &[]).unwrap().piece, p);
        let opening = open_darts(&c.piece.outline).into_iter().find(|d| d.tip.distance(c.to_closed(shuts[0].dart.tip)) < 1e-6).unwrap();
        let fixed = [opening.tip, opening.ends[0], opening.ends[1]];
        let corners: Vec<usize> =
            (0..c.piece.outline.nodes.len()).filter(|i| fixed.iter().all(|f| f.distance(c.piece.outline.nodes[*i].p) > 1e-6)).collect();
        assert!(corners.len() >= 6);
        for i in corners {
            for by in [Vec2::new(0.6, -0.4), Vec2::new(-0.5, 0.7)] {
                let mut shape = c.piece.outline.clone();
                let n = &mut shape.nodes[i];
                (n.p, n.h_in, n.h_out) = (n.p + by, n.h_in + by, n.h_out + by);
                let open = c.open(&shape, &[]).unwrap().piece.outline;
                near(area(&open), area(&shape), 1e-5);
                // The darts open as wide as before, with legs of one length.
                for shut in &shuts {
                    let d = open_darts(&open)
                        .into_iter()
                        .filter(|d| d.tip.distance(shut.dart.tip) < 1e-6)
                        .min_by(|a, b| (a.angle - shut.dart.angle).abs().total_cmp(&(b.angle - shut.dart.angle).abs()))
                        .unwrap();
                    near(d.ends[0].distance(d.tip), d.ends[1].distance(d.tip), 1e-5);
                    // The opening of a dart with curved legs is measured between their ends, which moved.
                    if straight {
                        near(d.angle, shut.dart.angle, 1e-9);
                    }
                }
                // Only what lies at the corner changed.
                let kept = p.outline.nodes.iter().filter(|n| open.nodes.iter().any(|m| m == *n)).count();
                assert!(kept + 4 >= p.outline.nodes.len());
            }
        }
    }
}

#[test]
fn broken_shapes_are_refused_or_left_alone_without_a_crash() {
    let p = one_dart();
    let dart = upper(&p);
    let c = Closed::plan(&p, &[Shut { dart, to: None }], None).unwrap();
    let nan = Point::new(f64::NAN, 1.0);
    let lines = [
        Line::default(),
        Line { nodes: vec![Node::corner(TIP)], closed: true },
        Line::polyline([TIP, TIP]),
        Line::polyline([nan, TIP]),
        Line::polygon([TIP, nan, Point::new(1e12, -1e12)]),
        Line::polygon([(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]),
    ];
    for l in &lines {
        let piece = Piece { outline: l.clone(), inner: lines.to_vec() };
        assert!(Closed::plan(&piece, &[Shut { dart, to: None }], None).is_err());
        assert!(several(&piece, &dart, &Several::default()).is_err());
        assert!(hidden(&piece, TIP, &[Arm::Line(l.clone()), Arm::Dart(dart)], 0.1).is_err());
        assert!(hidden(&p, TIP, &[Arm::Line(l.clone()), Arm::Dart(dart)], 0.1).is_err());
        assert!(replaced(&p.outline, l, 0.1).is_err());
        let _ = c.open(l, &lines);
        let side = |piece: usize| Side { piece, ends: [Point::new(0.0, 8.0), Point::new(0.0, 43.0)] };
        assert!(joined(&[p.clone(), piece], &[Join { a: side(0), b: side(1), slide: 0.0 }], 0.1).is_err());
    }
    assert_eq!(c.open(&c.piece.outline, &lines).unwrap().piece, p);
    assert!(Closed::plan(&p, &[Shut { dart, to: Some(nan) }], None).is_err());
    assert!(joined(&[], &[], 0.1).unwrap().whole().is_err());
}

// The functions of the list, each with the calls that make it.

/// 18 and 19: a whole front whose darts lie differently on either side of the centre front.
#[test]
fn a_whole_front_gets_darts_across_the_centre() {
    let half = Piece { inner: vec![], ..two_darts() };
    let centre = seams(&half.outline).iter().position(|s| s.start.x.abs() < 1e-9 && s.end.x.abs() < 1e-9).unwrap();
    let whole = unfold(&half, centre).unwrap().piece;
    let at =
        |right: bool, up: bool| open_darts(&whole.outline).into_iter().find(|d| (d.tip.x > 0.0) == right && (d.ends[0].y < d.tip.y) == up).unwrap();
    // On the right the dart at the shoulder is closed, on the left the one at the waist: both into the other one.
    let c = Closed::plan(&whole, &[Shut { dart: at(true, true), to: None }, Shut { dart: at(false, false), to: None }], Some(Point::new(0.0, 30.0)))
        .unwrap();
    assert_eq!(open_darts(&c.piece.outline).len(), 2);
    let line = |from: Point, to: Point| {
        let v = to - from;
        let bow = Vec2::new(v.y, -v.x) * 0.08;
        let start = c.piece.outline.nearest(from).unwrap().p;
        Line { nodes: vec![Node::new(start, start, start.lerp(to, 0.35) + bow), Node::new(to, start.lerp(to, 0.7) + bow, to)], closed: false }
    };
    let (right, left) = (TIP, Point::new(-TIP.x, TIP.y));
    let mut now = c.piece.clone();
    let edge = length(&now.outline);
    // Both new darts start on the other half: one at the waist, one at the armhole.
    for (tip, from) in [(right, Point::new(-20.0, 43.0)), (left, Point::new(23.0, 14.0))] {
        let start = open_darts(&now.outline).into_iter().find(|d| d.tip.distance(tip) < 1.0).unwrap();
        let cut = Cut::plan_along(&now, &line(from, start.tip), 0.5).unwrap();
        let side = [Part::A, Part::B].into_iter().find(|s| cut.dart(*s).is_some()).unwrap();
        now = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap()).into_piece();
    }
    let ends = open_darts(&now.outline);
    assert_eq!(ends.len(), 2);
    near(area(&now.outline), area(&whole.outline), 1e-6);
    assert!((length(&now.outline) - edge).abs() > 0.1 && !crosses_itself(&now.outline));
}

/// 21: a waist seam with the pieces laid together at the side seam; the back's dart is closed first.
#[test]
fn a_waist_line_runs_over_front_and_back() {
    let f = Piece { inner: vec![], ..two_darts() };
    let b = back();
    let side = |p: &Piece, a: Point, z: Point| [p.outline.nearest(a).unwrap().p, p.outline.nearest(z).unwrap().p];
    let armpit = f.outline.nodes.iter().map(|n| n.p).filter(|p| p.y < 30.0).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let foot = f.outline.nodes.iter().map(|n| n.p).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let foot = if foot == armpit { f.outline.nodes[f.outline.nodes.iter().position(|n| n.p == armpit).unwrap() + 1].p } else { foot };
    let closed = Closed::plan(&f, &[Shut { dart: lower(&f), to: None }], Some(Point::new(18.0, 35.0))).unwrap();
    let join = Join {
        a: Side { piece: 0, ends: side(&closed.piece, closed.to_closed(foot), closed.to_closed(armpit)) },
        b: Side { piece: 1, ends: [Point::new(18.0, 43.0), Point::new(17.0, 21.0)] },
        slide: 0.0,
    };
    let j = joined(&[closed.piece.clone(), b.clone()], &[join], 1e-3).unwrap();
    let ends = [closed.to_closed(Point::new(0.0, 38.0)), j.pieces[1].by * Point::new(40.0, 38.0)];
    let level = join.a.ends[0].lerp(join.a.ends[1], 0.25);
    let waist = Line {
        nodes: vec![
            Node::new(ends[0], ends[0], ends[0].lerp(level, 0.6)),
            Node::new(level, level.lerp(ends[0], 0.3), level.lerp(ends[1], 0.3)),
            Node::corner(ends[1]),
        ],
        closed: false,
    };
    let parts = j.open(std::slice::from_ref(&waist));
    near(parts.iter().flatten().map(|d| length(&d.line)).sum(), length(&waist), 1e-6);
    // The front's part goes on over its closed waist dart, back to the open piece.
    let front = closed.open(&closed.piece.outline, &[parts[0][0].line.clone()]).unwrap();
    assert_eq!(front.drawn.len(), 2);
    near(front.drawn.iter().map(|d| length(&d.line)).sum(), length(&parts[0][0].line), 1e-6);
    assert!(split(&b, &parts[1][0].line, 0.01).is_ok());
}

/// 34, 46, 64 and 75: a wedge is taken off at the neck or the armhole, up to the tip of the dart.
#[test]
fn a_wedge_at_the_edge_is_taken_into_the_dart() {
    let p = Piece { inner: vec![], ..one_dart() };
    let c = Closed::plan(&p, &[Shut { dart: upper(&p), to: Some(Point::new(9.0, 43.0)) }], None).unwrap();
    let armhole = c.piece.outline.nearest(c.to_closed(p.outline.nodes[5].p.lerp(p.outline.nodes[6].p, 0.5))).unwrap().p;
    let tip = c.to_closed(TIP);
    let before = open_darts(&c.piece.outline)[0].angle;
    let made = spread(&c.piece, &[Opening { start: armhole, end: tip, at_start: -0.7, at_end: 0.0 }], None, true, 1e-3).unwrap();
    let after = open_darts(&made.outline).into_iter().find(|d| d.tip.distance(tip) < 1.0).unwrap();
    near(2.0 * armhole.distance(tip) * (0.5 * (after.angle - before)).sin(), 0.7, 1e-6);
    // Afterwards the dart lies where it was, wider by the wedge, and the edge has lost what was taken off.
    let line = Line::polyline([c.to_closed(Point::new(7.5, 12.0)), c.to_closed(Point::new(20.0, 12.0))]);
    let open = c.open(&made.outline, std::slice::from_ref(&line)).unwrap();
    let dart = open_darts(&open.piece.outline).into_iter().find(|d| d.tip.distance(tip) < 1e-6).unwrap();
    near(dart.angle - upper(&p).angle, after.angle - before, 1e-9);
    near(dart.ends[0].distance(dart.tip), dart.ends[1].distance(dart.tip), 1e-6);
    near(length(&open.piece.outline), length(&made.outline) - 2.0 * after.ends[0].distance(tip) + 2.0 * dart.ends[0].distance(tip), 1e-6);
    assert!(open.drawn.len() == 2 && open.over_opening.is_empty());
    near(open.drawn.iter().map(|d| length(&d.line)).sum(), length(&line), 1e-6);
    let region = open.piece.outline.to_path();
    assert!(open.drawn.iter().all(|d| d.line.iter_segments().all(|s| inside(&region, s.eval(0.5)))));
}

/// 39: a yoke over the waist: its two halves are laid together without the dart.
#[test]
fn a_yoke_loses_the_dart_that_runs_through_it() {
    let outline = Line::polygon([(0.0, 0.0), (24.0, 0.0), (24.0, 60.0), (0.0, 60.0)]);
    let diamond = Line::polygon([(11.0, 5.0), (12.5, 28.0), (11.0, 50.0), (9.5, 28.0)]);
    let p = Piece { outline, inner: vec![diamond] };
    let lines = [[(0.0, 22.0), (24.0, 18.0)], [(0.0, 36.0), (24.0, 32.0)]];
    let cut = |q: &Piece, l: [(f64, f64); 2]| split_at_darts(q, &Line::polyline(l), 0.01, &darts(q), 0.1).unwrap();
    let below = cut(&p, lines[0]).into_iter().max_by(|a, b| area(&a.piece.outline).total_cmp(&area(&b.piece.outline))).unwrap().piece;
    let yoke = cut(&below, lines[1]).into_iter().min_by(|a, b| area(&a.piece.outline).total_cmp(&area(&b.piece.outline))).unwrap().piece;
    // Along each leg of the diamond the yoke falls into two halves.
    let legs = [[(11.0, 5.0), (9.5, 28.0), (11.0, 50.0)], [(11.0, 5.0), (12.5, 28.0), (11.0, 50.0)]].map(Line::polyline);
    let bare = Piece { inner: vec![], ..yoke };
    let halves = legs.each_ref().map(|leg| {
        let on = schnitt_kern::split::trimmed(&bare.outline, leg, 0.01).unwrap();
        let ends = [on.nodes[0].p, on.nodes.last().unwrap().p];
        (split(&bare, &on, 0.01).unwrap(), ends)
    });
    let outer =
        |k: usize, left: bool| halves[k].0.iter().map(|h| h.piece.clone()).find(|h| h.outline.nodes.iter().any(|n| n.p.x < 1.0) == left).unwrap();
    let pieces = [outer(0, true), outer(1, false)];
    let j = joined(&pieces, &[Join { a: Side { piece: 0, ends: halves[0].1 }, b: Side { piece: 1, ends: halves[1].1 }, slide: 0.0 }], 1e-3).unwrap();
    let whole = j.whole().unwrap();
    assert!(!crosses_itself(&whole.outline) && open_darts(&whole.outline).is_empty());
    let top = |p: &Piece| seams(&p.outline).iter().filter(|s| s.start.y.max(s.end.y) < 24.0).map(|s| s.length).sum::<f64>();
    near(top(&whole), top(&pieces[0]) + top(&pieces[1]), 0.05);
}

/// 44 and 174: a neckline over one shoulder of a whole front, with both shoulder darts closed.
#[test]
fn a_slanted_neckline_runs_over_a_whole_front() {
    let half = Piece { inner: vec![], ..one_dart() };
    let centre = seams(&half.outline).iter().position(|s| s.start.x.abs() < 1e-9 && s.end.x.abs() < 1e-9).unwrap();
    let whole = unfold(&half, centre).unwrap().piece;
    let shuts: Vec<Shut> = open_darts(&whole.outline).into_iter().map(|dart| Shut { dart, to: None }).collect();
    let c = Closed::plan(&whole, &shuts, Some(Point::new(0.0, 25.0))).unwrap();
    let (high, low) = (c.to_closed(half.outline.nodes[4].p.lerp(half.outline.nodes[5].p, 0.7)), c.to_closed(on_edge(&whole, -27.0, 25.0).unwrap()));
    let neck = Line { nodes: vec![Node::new(high, high, high + (-5.0, 9.0)), Node::new(low, low + (9.0, -3.0), low)], closed: false };
    let halves = split(&c.piece, &neck, 1e-3).unwrap();
    let main = halves.iter().map(|h| &h.piece.outline).max_by(|a, b| area(a).total_cmp(&area(b))).unwrap();
    let open = c.open(main, std::slice::from_ref(&neck)).unwrap();
    let ds = open_darts(&open.piece.outline);
    assert_eq!(ds.len(), 2);
    for d in &ds {
        near(d.ends[0].distance(d.tip), d.ends[1].distance(d.tip), 1e-6);
        near(d.angle, shuts[0].dart.angle, 1e-9);
    }
    // Over both darts the neckline is in three parts, as long as drawn.
    assert_eq!(open.drawn.len(), 3);
    near(open.drawn.iter().map(|d| length(&d.line)).sum(), length(&neck), 1e-6);
}

/// 113: the shoulder is raised at its outer end while the dart lies in the centre front.
#[test]
fn a_raised_shoulder_keeps_the_dart() {
    let p = Piece { inner: vec![], ..one_dart() };
    let dart = upper(&p);
    let c = Closed::plan(&p, &[Shut { dart, to: Some(Point::new(0.0, 25.0)) }], Some(Point::new(18.0, 30.0))).unwrap();
    // Turned about the neck point, so that the shoulder keeps its length; it is one straight line now.
    let (neck, old) = (c.to_closed(p.outline.nodes[1].p), c.to_closed(p.outline.nodes[5].p));
    let mut shape = c.piece.outline.clone();
    shape.nodes.retain(|n| n.p.distance(c.to_closed(dart.ends[0])) > 1e-6);
    let end = shape.nodes.iter().position(|n| n.p.distance(old) < 1e-9).unwrap();
    let up = Affine::rotate_about(-1.0 / neck.distance(old), neck) * old;
    shape.nodes[end] = Node { p: up, h_in: up, ..shape.nodes[end] };
    let open = c.open(&shape, &[]).unwrap().piece.outline;
    let made = open_darts(&open)[0];
    near(made.angle, dart.angle, 1e-9);
    near(made.ends[0].distance(made.tip), made.ends[1].distance(made.tip), 1e-6);
    // Both parts of the shoulder together are as long as the straight line that was drawn.
    let shoulder: f64 = seams(&open)
        .iter()
        .filter(|s| made.ends.contains(&s.start) != made.ends.contains(&s.end) && s.start != made.tip && s.end != made.tip)
        .map(|s| s.length)
        .sum();
    near(shoulder, neck.distance(old), 1e-6);
    assert!(area(&open) > area(&p.outline));
}

/// 186: the side part is cut off, moved up along the cut and joined again.
#[test]
fn a_part_is_moved_up_along_a_cut() {
    let p = Piece { inner: vec![], ..one_dart() };
    let c = Closed::plan(&p, &[Shut { dart: upper(&p), to: Some(Point::new(0.0, 25.0)) }], Some(Point::new(18.0, 30.0))).unwrap();
    let ends = [15.0, 15.0].map(|x| c.to_closed(Point::new(x, 43.0)));
    let up = Line::polyline([ends[0], ends[0] + (0.0, -60.0)]);
    let cut = schnitt_kern::split::trimmed(&c.piece.outline, &up, 1e-3).unwrap();
    let seam = [cut.nodes[0].p, cut.nodes[1].p];
    let [a, b] = split(&c.piece, &cut, 1e-3).unwrap().map(|h| h.piece);
    let (still, moves) = if a.outline.nodes.iter().any(|n| n.p.distance(c.to_closed(TIP)) < 1e-6) { (a, b) } else { (b, a) };
    let j = joined(&[still, moves], &[Join { a: Side { piece: 0, ends: seam }, b: Side { piece: 1, ends: seam }, slide: 1.5 }], 1e-3).unwrap();
    let moved = j.pieces[1].by * Point::ZERO;
    near(moved.x, 0.0, 1e-9);
    near(moved.y, -1.5, 1e-9);
    let whole = j.whole().unwrap();
    near(area(&whole.outline), area(&p.outline), 1e-6);
    // The dart goes back to the shoulder afterwards.
    let open = c.open(&whole.outline, &[]).unwrap().piece.outline;
    let made = open_darts(&open).into_iter().find(|d| d.tip.distance(TIP) < 1e-6).unwrap();
    near(made.angle, upper(&p).angle, 1e-9);
    near(area(&open), area(&p.outline), 1e-6);
}

/// 57: the dart opens in a line under the lapel, which bends towards the old tip at its end.
#[test]
fn a_dart_moves_into_a_line_with_a_corner() {
    let p = Piece { inner: vec![], ..one_dart() };
    let start = p.outline.segment(0).unwrap().eval(0.7);
    let cut = Cut::plan_along(&p, &Line::polyline([start, Point::new(7.5, 19.0), TIP]), 1e-3).unwrap();
    let side = [Part::A, Part::B].into_iter().find(|s| cut.dart(*s).is_some()).unwrap();
    let made = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    assert!(made.joined && !crosses_itself(&made.outline));
    near(area(&made.outline), area(&p.outline), 1e-6);
    near(length(&made.outline), length(&p.outline) - 2.0 * upper(&p).ends[0].distance(TIP) + 2.0 * cut.length(), 1e-6);
}

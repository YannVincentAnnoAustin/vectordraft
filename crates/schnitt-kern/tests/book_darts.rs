//! Darts closed to draw, seams through them, yokes, and darts and pieces that move: seams that are sewn
//! together are equally long, edges keep their length, and it works whichever way a piece lies.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::{Given, Group, Input, Outcome, Taken, Values};
use schnitt_kern::measure::area;
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book_darts/shapes.rs"]
mod shapes;
use shapes::*;

const SAME: f64 = 1e-3;

fn say(out: &Outcome, label: &str) -> f64 {
    let found = out.says.iter().find(|s| s.label == label);
    assert!(found.is_some(), "{label}: {:?}", out.says);
    found.unwrap().value
}

#[track_caller]
fn equal(a: f64, b: f64) {
    assert!((a - b).abs() < SAME, "{a} {b}");
}

#[track_caller]
fn alike(out: &Outcome, a: &str, b: &str) {
    assert!(say(out, a) > 0.5, "{a}");
    equal(say(out, a), say(out, b));
}

/// Everything that was made is closed, crosses itself nowhere and tells where its edges come from.
#[track_caller]
fn sound(out: &Outcome) {
    assert!(!out.changes.is_empty() || !out.parts.is_empty());
    for p in &out.parts {
        assert!(p.outline.closed && !crosses_itself(&p.outline) && !p.name.is_empty(), "{}", p.name);
        assert!(p.from.as_ref().is_none_or(|f| f.1.len() == p.outline.segments()));
    }
    for c in &out.changes {
        if let Some(o) = &c.outline {
            assert!(o.closed && !crosses_itself(o));
            assert_eq!(c.segments.len(), o.segments());
        }
    }
}

fn areas(out: &Outcome) -> f64 {
    out.parts.iter().map(|p| area(&p.outline)).chain(out.changes.iter().filter_map(|c| c.outline.as_ref().map(area))).sum()
}

fn edge(p: &Piece, by: Affine, x: f64, y: f64) -> Taken {
    at(0, p.outline.nearest(by * Point::new(x, y)).unwrap().p)
}

/// A yoke line over the shoulder dart, drawn on [`shoulder`] and [`both`].
fn over() -> Line {
    Line { nodes: vec![Node::new((-1.0, 14.0), (-1.0, 14.0), (8.0, 13.0)), Node::new((26.0, 12.0), (18.0, 12.0), (26.0, 12.0))], closed: false }
}

fn made_of(piece: &Piece, by: Affine) -> Piece {
    Piece { outline: piece.outline.turned(by), inner: piece.inner.iter().map(|l| l.turned(by)).collect() }
}

#[test]
fn a_piece_with_closed_darts_keeps_its_edge() {
    for (p, by) in others(&both()).into_iter().chain(others(&whole())) {
        let out = work("close", &[&p], vec![vec![at(0, by * Point::new(3.0, 20.0))], vec![], vec![]], &[]).unwrap();
        sound(&out);
        alike(&out, "Edge of the help piece without the opening", "Edge of the piece without these darts");
        assert!(area(&out.parts[0].outline) - area(&p.outline) < SAME);
    }
}

#[test]
fn what_is_drawn_on_the_help_piece_goes_back_wherever_it_lies() {
    let p = shoulder();
    let first = vec![at(0, Point::new(3.0, 20.0))];
    let help = work("close", &[&p], vec![first.clone(), vec![], vec![]], &[]).unwrap().parts.remove(0).outline;
    for by in [Affine::IDENTITY, Affine::translate((70.0, 5.0)), Affine::translate((90.0, 0.0)) * Affine::rotate(0.4)] {
        let help = Piece { outline: help.turned(by), inner: vec![] };
        let line = over().turned(by);
        let run = |how: f64| {
            let taken = vec![first.clone(), vec![at(1, by * Point::new(3.0, 20.0))], vec![on(&line)]];
            work("open", &[&p, &help], taken, &[("use", how)]).unwrap()
        };
        let cut = run(0.0);
        sound(&cut);
        assert_eq!(cut.parts.len(), 2);
        equal(areas(&cut), area(&p.outline));
        alike(&cut, "New seam on the first part", "New seam on the second part");
        let edge = run(1.0);
        sound(&edge);
        alike(&edge, "New edge as drawn", "New edge on the piece");
        let drawn = run(2.0);
        assert!(!drawn.changes[0].lines.is_empty());
        assert!(say(&drawn, "Lines on the piece") <= say(&drawn, "Lines as drawn") + SAME);
    }
}

#[test]
fn a_changed_help_piece_changes_the_piece() {
    let p = shoulder();
    let first = vec![at(0, Point::new(3.0, 20.0))];
    let mut help = work("close", &[&p], vec![first.clone(), vec![], vec![]], &[]).unwrap().parts.remove(0).outline;
    let asked = |help: &Line| {
        work("open", &[&p, &Piece { outline: help.clone(), inner: vec![] }], vec![first.clone(), vec![at(1, Point::new(3.0, 20.0))], vec![]], &[])
    };
    assert!(asked(&help).unwrap_err().contains("Nothing is changed"));
    // A deeper neck at the centre.
    let n = help.nodes.iter_mut().find(|n| n.p.distance(Point::new(0.0, 8.0)) < 1e-6).unwrap();
    *n = Node::new((0.0, 11.0), (0.0, 11.0), (4.5, 11.0));
    let out = asked(&help).unwrap();
    sound(&out);
    assert!(area(out.changes[0].outline.as_ref().unwrap()) < area(&p.outline));
}

#[test]
fn a_line_over_an_open_dart_is_led_across() {
    for base in [shoulder(), both()] {
        for (p, by) in others(&base) {
            let line = over().turned(by);
            let taken = || vec![vec![at(0, by * Point::new(3.0, 20.0))], vec![on(&line)]];
            let cut = work("across", &[&p], taken(), &[]).unwrap();
            sound(&cut);
            equal(areas(&cut), area(&p.outline));
            alike(&cut, "New seam on the first part", "New seam on the second part");
            let edge = work("across", &[&p], taken(), &[("use", 1.0)]).unwrap();
            sound(&edge);
            alike(&edge, "New edge as drawn", "New edge on the piece");
        }
    }
}

#[test]
fn a_princess_seam_has_equal_sides() {
    let starts = [(24.0, 14.0), (18.5, 2.0), (4.0, 7.0)];
    for (base, beside) in [(shoulder(), 0.0), (both(), 0.0), (dress(), 0.0), (both(), 1.5), (dress(), 1.5), (shoulder(), 5.0)] {
        for (p, by) in others(&base) {
            let dart = at(0, dart_top(&p, by));
            for (x, y) in starts.into_iter().take(if beside > 0.0 { 1 } else { 3 }) {
                let out = work("princess", &[&p], vec![vec![dart.clone()], vec![edge(&p, by, x, y)], vec![]], &[("beside", beside)]).unwrap();
                sound(&out);
                assert_eq!(out.parts.len(), 2);
                let names: Vec<_> = out.parts.iter().map(|p| p.name.as_str()).collect();
                assert!(names.contains(&"Teil Mitte") && names.contains(&"Teil Seite"), "{names:?}");
                alike(&out, "Seam on the first part", "Seam on the second part");
            }
        }
    }
}

/// Where the shoulder dart of the invented front begins.
fn dart_top(p: &Piece, by: Affine) -> Point {
    p.outline.nearest(by * Point::new(11.0, 1.6)).unwrap().p
}

#[test]
fn a_dart_disappears_in_a_drawn_seam() {
    let line =
        Line { nodes: vec![Node::new((25.0, 15.0), (25.0, 15.0), (14.0, 16.0)), Node::new((-1.0, 43.5), (6.0, 34.0), (-1.0, 43.5))], closed: false };
    for (p, by) in others(&both()) {
        let line = line.turned(by);
        for round in [0.0, 3.0] {
            let out = work("hide", &[&p], vec![vec![at(0, by * Point::new(3.0, 20.0))], vec![on(&line)]], &[("round", round)]).unwrap();
            sound(&out);
            alike(&out, "Seam on the first part", "Seam on the second part");
            assert!(say(&out, "Darts closed in the seam") > 0.0);
            if round == 0.0 {
                equal(areas(&out), area(&p.outline));
            }
        }
    }
}

#[test]
fn a_waist_yoke_loses_only_the_darts() {
    let level = |a: f64, z: f64| Line {
        nodes: vec![Node::new((-1.0, a), (-1.0, a), (6.0, a)), Node::new((30.0, z), (20.0, a - 1.5), (30.0, z))],
        closed: false,
    };
    for (p, by) in others(&dress()) {
        let two = [level(38.0, 34.0).turned(by), level(47.0, 44.0).turned(by)];
        let taken = vec![vec![at(0, by * Point::new(3.0, 40.0))], two.iter().map(on).collect()];
        let out = work("waistYoke", &[&p], taken, &[("round", 0.0)]).unwrap();
        sound(&out);
        assert_eq!(out.parts.len(), 3);
        // The cloth of the dart is gone from all three parts; its legs are straight within the yoke.
        let dart = area(&Line::polygon([(10.5, 28.0), (9.0, 42.0), (10.5, 57.0), (12.0, 42.0)]));
        assert!(areas(&out) < area(&p.outline) && areas(&out) + dart > area(&p.outline) - SAME);
        assert!(say(&out, "Taken out by the darts") < say(&out, "Edges of the yoke before"));
        sound(&work("waistYoke", &[&p], vec![vec![at(0, by * Point::new(3.0, 40.0))], two.iter().map(on).collect()], &[]).unwrap());
    }
}

/// Front and back, each lying some way, with clicks on the seams that run by these places.
fn two_pieces(front: &Piece, a: (f64, f64), b: (f64, f64)) -> Vec<([Piece; 2], Vec<Vec<Taken>>)> {
    let place = |p: (f64, f64), by: Affine| by * Point::new(p.0, p.1);
    let all = others(front).into_iter().flat_map(|f| others(&back()).into_iter().map(move |b| (f.clone(), b))).step_by(5);
    all.map(|((f, m), (k, n))| {
        let taken = vec![vec![seam(0, &f, place(a, m))], vec![seam(1, &k, place(b, n))]];
        ([f, k], taken)
    })
    .collect()
}

const SHOULDERS: [(f64, f64); 2] = [(20.0, 3.9), (24.0, 2.9)];
const SIDES: [(f64, f64); 2] = [(26.5, 33.0), (17.5, 33.0)];

#[test]
fn a_shoulder_yoke_fits_the_pieces_below_it() {
    for front in [shoulder(), both()] {
        for ([f, b], taken) in two_pieces(&front, SHOULDERS[0], SHOULDERS[1]) {
            for deep in [6.0, 10.0, 14.0] {
                let out = work("shoulderYoke", &[&f, &b], taken.clone(), &[("back", deep), ("drop", 0.0)]).unwrap();
                sound(&out);
                assert_eq!(out.parts.len(), 3);
                alike(&out, "Yoke seam in front", "Front below it");
                alike(&out, "Yoke seam behind", "Back below it");
            }
            sound(&work("shoulderYoke", &[&f, &b], taken, &[]).unwrap());
        }
    }
}

#[test]
fn several_darts_leave_the_edge_as_long() {
    for (p, by) in others(&shoulder()).into_iter().chain(others(&both())) {
        for set in [&[][..], &[("count", 3.0), ("tips", 2.0), ("mouths", 2.0)], &[("count", 3.0), ("tips", 2.0)], &[("make", 1.0)]] {
            let out = work("several", &[&p], vec![vec![at(0, dart_top(&p, by))]], set).unwrap();
            sound(&out);
            alike(&out, "Edge without the darts before", "Edge without the darts after");
        }
    }
}

#[test]
fn shares_of_a_dart_open_elsewhere() {
    for (p, by) in others(&shoulder()).into_iter().chain(others(&both())) {
        let places = [(24.0, 14.0), (4.0, 7.0), (0.0, 30.0)].map(|(x, y)| edge(&p, by, x, y));
        for (count, keep) in [(1, 0.0), (3, 0.0), (3, 25.0)] {
            let taken = vec![vec![at(0, dart_top(&p, by))], places[..count].to_vec()];
            let out = work("places", &[&p], taken, &[("keep", keep), ("short", 0.0)]).unwrap();
            sound(&out);
            equal(areas(&out), area(&p.outline));
            alike(&out, "Edge without the darts before", "Edge without the darts after");
            let new = say(&out, "Angle of each new dart") * count as f64;
            equal(new + say(&out, "Angle that stays there"), say(&out, "Angle of the old dart before"));
            // Every part that moved lies on the new piece.
            let change = &out.changes[0];
            let new = change.outline.as_ref().unwrap();
            assert!(change.moved.iter().all(|(l, by)| {
                l.nodes.iter().all(|n| new.nearest(n.p).unwrap().distance < SAME && p.outline.nearest(by.inverse() * n.p).unwrap().distance < SAME)
            }));
        }
    }
}

#[test]
fn a_dart_opens_along_a_drawn_line() {
    let curved =
        Line { nodes: vec![Node::new((28.0, 33.0), (28.0, 33.0), (18.0, 34.0)), Node::new((11.0, 25.4), (13.0, 30.0), (11.0, 25.4))], closed: false };
    let pocket = Line::polyline([(15.0, 15.0), (24.0, 12.0)]);
    for (p, by) in others(&shoulder()).into_iter().chain(others(&both())) {
        for line in [&curved, &pocket] {
            for share in [100.0, 50.0] {
                let line = line.turned(by);
                let out = work("intoLine", &[&p], vec![vec![at(0, dart_top(&p, by))], vec![on(&line)]], &[("share", share)]).unwrap();
                sound(&out);
                alike(&out, "One leg of the new dart", "Other leg of the new dart");
                alike(&out, "Edge without the darts before", "Edge without the darts after");
            }
        }
    }
}

#[test]
fn a_wedge_shortens_the_edge_and_opens_the_dart() {
    for (p, by) in others(&shoulder()).into_iter().chain(others(&both())) {
        let out = work("wedge", &[&p], vec![vec![edge(&p, by, 5.0, 6.0)], vec![]], &[]).unwrap();
        sound(&out);
        assert!(say(&out, "Edge without the darts after") < say(&out, "Edge without the darts before") - 0.2);
        assert!(say(&out, "Width of the dart now") > say(&out, "Width of the dart before") + 0.2);
    }
}

#[test]
fn curved_darts_lie_across_the_whole_front() {
    for (p, by) in others(&whole()) {
        let click = |x: f64, y: f64| edge(&p, by, x, y);
        let darts = [vec![click(-11.0, 1.6)], vec![click(11.0, 1.6)]];
        for second in [vec![click(27.5, 34.0)], vec![]] {
            let mut taken = darts.to_vec();
            taken.extend([vec![click(24.0, 12.0)], second]);
            let out = work("cross", &[&p], taken, &[]).unwrap();
            sound(&out);
            alike(&out, "Edge without the darts before", "Edge without the darts after");
            alike(&out, "One leg of the first dart", "Other leg of the first dart");
            alike(&out, "One leg of the second dart", "Other leg of the second dart");
        }
    }
}

#[test]
fn two_pieces_make_one_and_lines_go_back() {
    for ([f, b], taken) in two_pieces(&shoulder(), SIDES[0], SIDES[1]) {
        let one = work("together", &[&f, &b], taken.clone(), &[]).unwrap();
        sound(&one);
        equal(areas(&one), area(&f.outline) + area(&b.outline));
        let by = Affine::translate((150.0, 4.0)) * Affine::rotate(0.2);
        let help = made_of(&Piece { outline: one.parts[0].outline.clone(), inner: vec![] }, by);
        // From one centre to the other.
        let ends = [&f, &b].map(|p| p.outline.nodes.iter().map(|n| n.p).fold(Point::ZERO, |s, q| s + q.to_vec2() / p.outline.nodes.len() as f64));
        let laid = |p: Point| help.outline.nearest(by * p).unwrap().p;
        let line = Line::polyline([laid(ends[0]), schnitt_kern::book::Part::new("", help.outline.clone()).upright().grain.unwrap().0]);
        let mut all = taken.clone();
        all.extend([vec![at(2, line.nodes[0].p)], vec![on(&line)]]);
        let back = work("linesBack", &[&f, &b, &help], all, &[]).unwrap();
        alike(&back, "Lines as drawn", "Lines on both pieces");
    }
}

#[test]
fn a_moved_side_seam_is_equal_on_both_pieces() {
    for ([f, b], taken) in two_pieces(&shoulder(), SIDES[0], SIDES[1]) {
        for by in [1.0, -3.0] {
            let out = work("sideSeam", &[&f, &b], taken.clone(), &[("by", by)]).unwrap();
            sound(&out);
            alike(&out, "New seam of the piece that got wider", "New seam of the other piece");
            equal(areas(&out), area(&f.outline) + area(&b.outline));
            let front = out.changes.iter().find(|c| c.piece == 0).unwrap();
            assert_eq!(area(front.outline.as_ref().unwrap()) > area(&f.outline), by > 0.0);
        }
    }
}

#[test]
fn shoulders_rise_with_their_darts() {
    for front in [shoulder(), both()] {
        for ([f, b], taken) in two_pieces(&front, SHOULDERS[0], SHOULDERS[1]) {
            let out = work("raise", &[&f, &b], taken, &[]).unwrap();
            sound(&out);
            for (c, p) in out.changes.iter().zip([&f, &b]) {
                let new = c.outline.as_ref().unwrap();
                assert!(area(new) > area(&p.outline));
                let darts = schnitt_kern::closed::open_darts(new);
                assert_eq!(darts.len(), schnitt_kern::closed::open_darts(&p.outline).len());
                assert!(darts.iter().all(|d| (d.ends[0].distance(d.tip) - d.ends[1].distance(d.tip)).abs() < SAME));
            }
            assert!(say(&out, "Shoulder of the first piece after") > say(&out, "Shoulder of the first piece before"));
        }
    }
}

#[test]
fn the_outer_part_moves_up_along_a_straight_line() {
    let kimono = Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
                Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
                Node::corner((22.0, 5.0)),
                Node::corner((52.0, 30.0)),
                Node::corner((44.0, 40.0)),
                Node::new((25.0, 24.0), (25.0, 24.0), (23.0, 26.0)),
                Node::corner((23.0, 60.0)),
                Node::corner((0.0, 60.0)),
            ],
            closed: true,
        },
        inner: vec![Line::polyline([(0.0, 30.0), (23.0, 30.0)])],
    };
    for (p, by) in others(&kimono).into_iter().take(4) {
        let line = Line::polyline([(18.0, 2.0), (18.0, 62.0)]).turned(by);
        let taken = || vec![vec![at(0, by * Point::new(3.0, 20.0))], vec![on(&line)]];
        sound(&work("shift", &[&p], taken(), &[]).unwrap());
        let out = work("shift", &[&p], taken(), &[("round", 0.0)]).unwrap();
        sound(&out);
        equal(areas(&out), area(&p.outline));
        let new = out.changes[0].outline.as_ref().unwrap();
        // The hand is higher, the centre is where it was.
        assert!(new.nearest(by * Point::new(52.0, 28.5)).unwrap().distance < SAME);
        assert!(new.nearest(by * Point::new(0.0, 60.0)).unwrap().distance < SAME);
    }
}

#[test]
fn wrong_clicks_are_told() {
    let bare = Piece { outline: Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 40.0), (0.0, 40.0)]), inner: vec![] };
    let click = vec![at(0, Point::new(10.0, 0.0))];
    assert!(work("close", &[&bare], vec![click.clone(), vec![], vec![]], &[]).unwrap_err().contains("no open dart"));
    assert!(work("several", &[&bare], vec![click.clone()], &[]).unwrap_err().contains("no open dart"));
    assert!(work("wedge", &[&bare], vec![click, vec![]], &[]).unwrap_err().contains("where the wedge ends"));
    let p = shoulder();
    let same = vec![vec![seam(0, &p, Point::new(26.5, 33.0))], vec![seam(0, &p, Point::new(0.0, 20.0))]];
    assert!(work("together", &[&p, &p], same, &[]).unwrap_err().contains("two pieces"));
}

#[test]
fn notches_and_lines_stay_on_the_parts() {
    // A notch on the side seam and the bust line are found again on one of the parts.
    let p = both();
    let g = Group::of("darts").unwrap();
    let k = g.kind("princess").unwrap();
    let notch = p.outline.nearest(Point::new(27.5, 33.0)).unwrap().p;
    let input = Input {
        pieces: vec![Given { piece: p.clone(), notches: vec![notch], up: None }],
        taken: vec![vec![at(0, dart_top(&p, Affine::IDENTITY))], vec![edge(&p, Affine::IDENTITY, 24.0, 14.0)], vec![]],
    };
    let out = g.work(k, &Values::default(), &input).unwrap();
    assert_eq!(out.parts.iter().map(|p| p.notches.len()).sum::<usize>(), 1);
    assert!(out.parts.iter().all(|p| !p.lines.is_empty()));
}

#[test]
fn a_dart_drawn_where_one_is_open_is_not_another_one() {
    let (f, b) = (shoulder(), back());
    let taken = |b: &Piece| vec![vec![seam(0, &f, SHOULDERS[0].into())], vec![seam(1, b, SHOULDERS[1].into())]];
    let bare = work("shoulderYoke", &[&f, &b], taken(&b), &[]).unwrap();
    // The wider and longer dart that the open one was drawn from.
    let d = schnitt_kern::closed::open_darts(&b.outline)[0];
    let tip = d.tip + (d.tip - d.ends[0].midpoint(d.ends[1])) * 0.3;
    let mut drawn = b.clone();
    drawn.inner = d.ends.iter().map(|e| Line::polyline([e.lerp(tip, 0.1), tip])).collect();
    let out = work("shoulderYoke", &[&f, &drawn], taken(&drawn), &[]).unwrap();
    sound(&out);
    for label in ["Shoulder of the back", "Yoke seam behind", "Back below it"] {
        equal(say(&out, label), say(&bare, label));
    }
}

#[test]
fn a_side_seam_that_goes_in_at_the_waist_can_move() {
    let waisted = |mut p: Piece, at: Point, by: f64| {
        let on = p.outline.nearest(at).unwrap();
        let i = p.outline.insert(on.seg, on.t).unwrap();
        let n = p.outline.nodes[i].p + kurbo::Vec2::new(by, 0.0);
        p.outline.nodes[i] = Node { smooth: true, ..Node::new(n, n - kurbo::Vec2::new(0.0, 4.0), n + kurbo::Vec2::new(0.0, 4.0)) };
        p
    };
    let (f, b) = (waisted(shoulder(), SIDES[0].into(), -3.0), waisted(back(), SIDES[1].into(), 3.0));
    for by in [1.5, -1.5] {
        let out = work("sideSeam", &[&f, &b], vec![vec![seam(0, &f, SIDES[0].into())], vec![seam(1, &b, SIDES[1].into())]], &[("by", by)]).unwrap();
        sound(&out);
        let (a, b) = (say(&out, "New seam of the piece that got wider"), say(&out, "New seam of the other piece"));
        assert!((a - b).abs() < 0.2, "{a} {b}");
        // Both keep their waist: the seam still goes in there.
        for c in &out.changes {
            let side = if c.piece == 0 { 1.0 } else { -1.0 };
            let o = c.outline.as_ref().unwrap();
            let least = |y: f64| {
                o.iter_segments()
                    .flat_map(|s| (0..=20).map(move |k| kurbo::ParamCurve::eval(&s, f64::from(k) / 20.0)))
                    .filter(|p| (p.y - y).abs() < 1.0)
                    .map(|p| p.x * side)
                    .fold(f64::MIN, f64::max)
            };
            assert!(least(33.0) < least(42.5) - 1.0, "{} {}", least(33.0), least(42.5));
        }
    }
}

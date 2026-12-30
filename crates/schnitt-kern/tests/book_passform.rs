//! A finished pattern fitted to a figure. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape, Vec2};
use schnitt_kern::book::*;
use schnitt_kern::closed::open_darts;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[allow(dead_code)]
#[path = "book/bodies.rs"]
mod bodies;
#[path = "book/figure.rs"]
mod figure;
#[allow(dead_code)]
#[path = "book/garments.rs"]
mod garments;
#[path = "book/show.rs"]
mod show;
use figure::*;
use garments::{Clicks, clicked, on};

/// The case with its pieces moved `by`; a piece that was turned knows which way is up.
fn input(c: &Case, by: Affine, back: bool) -> Input {
    let clicks: Clicks = c.clicks.iter().map(|all| all.iter().map(|(p, seam)| (*p, on(&c.pieces[*p], *seam, 0.5))).collect()).collect();
    let mut input = clicked(&c.pieces, &clicks, by, back);
    let up = by * Point::new(0.0, -1.0) - by * Point::ZERO;
    if up.dot(Vec2::new(0.0, -1.0)) < 0.999 {
        input.pieces.iter_mut().for_each(|g| g.up = Some(up));
    }
    input
}

fn values(c: &Case) -> (&'static Group, Values) {
    let g = Group::of("fit").unwrap();
    let k = g.kind(c.kind).unwrap();
    let mut values = Values::default();
    c.set.iter().for_each(|(key, v)| values.set(k.field(key).unwrap(), *v));
    (g, values)
}

fn work(c: &Case, by: Affine, back: bool) -> Outcome {
    let (g, values) = values(c);
    g.work(g.kind(c.kind).unwrap(), &values, &input(c, by, back)).map_err(|e| format!("{} {:?}: {e}", c.kind, c.set)).unwrap()
}

fn plain(c: &Case) -> Outcome {
    work(c, Affine::IDENTITY, false)
}

fn of(kind: &str) -> impl Iterator<Item = (Case, Outcome)> + '_ {
    cases().into_iter().filter(move |c| c.kind == kind).map(|c| {
        let o = plain(&c);
        (c, o)
    })
}

fn said(o: &Outcome, label: &str) -> Option<f64> {
    o.says.iter().find(|s| s.label == label).map(|s| s.value)
}

fn say(o: &Outcome, label: &str) -> f64 {
    said(o, label).ok_or_else(|| format!("{label}: {:?}", o.says)).unwrap()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} {b}");
}

fn new(o: &Outcome, piece: usize) -> &Line {
    o.changes.iter().find(|c| c.piece == piece).unwrap().outline.as_ref().unwrap()
}

/// The seams of a line without the legs of the darts that are open in it.
fn long(l: &Line) -> Vec<f64> {
    let tips: Vec<Point> = open_darts(l).iter().map(|d| d.tip).collect();
    let at = |i: usize| l.nodes[i].p;
    seams(l).iter().filter(|s| !tips.iter().any(|t| at(s.from).distance(*t) < 1e-6 || at(s.to).distance(*t) < 1e-6)).map(|s| s.length).collect()
}

fn has(l: &Line, cm: f64) {
    assert!(long(l).iter().any(|a| (a - cm).abs() < 1e-3), "{cm}: {:?}", long(l));
}

/// The outline of piece `i` before.
fn old(c: &Case, i: usize) -> &Line {
    &c.pieces[i].outline
}

/// Areas of the pieces, lengths of what is drawn on them, and what the window tells.
fn measures(o: &Outcome) -> Vec<f64> {
    let changes = o.changes.iter().flat_map(|c| {
        let inner: f64 = c.inner.iter().flatten().map(|l| length(&l.line)).sum();
        [c.outline.as_ref().map_or(0.0, area), c.lines.iter().map(|d| length(&d.line)).sum::<f64>(), inner, c.notches.len() as f64]
    });
    changes.chain(o.says.iter().map(|s| s.value)).collect()
}

fn outlines(o: &Outcome) -> impl Iterator<Item = &Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref())
}

#[test]
fn look_at_them() {
    for (i, c) in cases().iter().enumerate() {
        show::show(&format!("{i:02}_{}", c.kind), &input(c, Affine::IDENTITY, false), &plain(c));
    }
}

#[test]
fn every_function_of_the_group_has_a_case() {
    let all = cases();
    for k in &Group::of("fit").unwrap().kinds {
        assert!(all.iter().any(|c| c.kind == k.key), "{}", k.key);
        // Each choice stands at each of its places in one of them.
        for (f, n) in k.fields.iter().filter_map(|f| if let Entry::Choice(all) = f.entry { Some((f, all.len())) } else { None }) {
            for at in 0..n {
                let set = |c: &Case| c.set.iter().find(|(key, _)| *key == f.key).map_or(0.0, |s| s.1);
                assert!(all.iter().any(|c| c.kind == k.key && set(c) == at as f64), "{} {} {at}", k.key, f.key);
            }
        }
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
                assert!(change.segments.iter().filter(|s| s.is_none()).count() <= 2, "{} {:?}", c.kind, c.set);
            }
            let now = measures(&made);
            assert_eq!(now.len(), plain.len());
            for (i, (a, b)) in now.iter().zip(&plain).enumerate() {
                assert!((a - b).abs() < 3e-3, "{} {:?} {i}: {a} {b} {by:?} {back}\n{:?}", c.kind, c.set, made.says);
            }
        }
    }
}

/// Every value at both of its limits and between: whole pieces, or a sentence.
#[test]
fn values_at_their_limits_give_whole_pieces_or_a_sentence() {
    for c in cases() {
        let (g, start) = values(&c);
        let k = g.kind(c.kind).unwrap();
        for f in &k.fields {
            for v in [-1e9, 1e9, 0.7 * f.clamped(1e9)] {
                let mut values = start.clone();
                values.set(f, v);
                match g.work(k, &values, &input(&c, Affine::IDENTITY, false)) {
                    Ok(made) => {
                        for l in outlines(&made) {
                            assert!(l.closed && area(l) > 0.1 && !crosses_itself(l), "{} {:?} {} {v}", c.kind, c.set, f.key);
                        }
                        assert!(made.says.iter().all(|s| s.value.is_finite()), "{} {:?} {} {v}", c.kind, c.set, f.key);
                    }
                    Err(e) => assert!(!e.is_empty() && !e.ends_with('.'), "{} {}: {e}", c.kind, f.key),
                }
            }
        }
    }
}

/// Clicks on a piece that is no garment piece, or on another seam, give a sentence or whole pieces, and no panic.
#[test]
fn a_piece_that_does_not_fit_gives_a_sentence() {
    let square = || Piece { outline: Line::polygon([(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)]), inner: vec![] };
    for c in cases() {
        let (g, values) = values(&c);
        let k = g.kind(c.kind).unwrap();
        let mut bad = Case { pieces: c.pieces.iter().map(|_| square()).collect(), clicks: c.clicks.clone(), kind: c.kind, set: c.set.clone() };
        bad.clicks.iter_mut().flatten().for_each(|t| t.1 %= 4);
        assert!(g.work(k, &values, &input(&bad, Affine::IDENTITY, false)).is_err_and(|e| !e.is_empty() && !e.ends_with('.')), "{}", c.kind);
        for step in 1..5 {
            let mut wrong = Case { pieces: c.pieces.clone(), clicks: c.clicks.clone(), kind: c.kind, set: c.set.clone() };
            wrong.clicks.iter_mut().flatten().for_each(|t| t.1 = (t.1 + step) % seams(&c.pieces[t.0].outline).len());
            match g.work(k, &values, &input(&wrong, Affine::IDENTITY, false)) {
                Ok(made) => assert!(outlines(&made).all(|l| l.closed && !crosses_itself(l)), "{}", c.kind),
                Err(e) => assert!(!e.is_empty() && !e.ends_with('.'), "{}: {e}", c.kind),
            }
        }
    }
}

/// The seams that are sewn together change alike, whatever the garment and the posture; the shoulders stay as they are.
#[test]
fn seams_change_alike_for_every_posture() {
    let pairs = [
        ("Seam of the front to the side panel", "Seam of the side panel to the front", [(0, 3), (2, 3)]),
        ("Seam of the back to the side panel", "Seam of the side panel to the back", [(1, 3), (2, 1)]),
        ("Side seam, front", "Side seam, back", [(0, 3), (1, 3)]),
    ];
    for kind in ["posture", "shoulderHeight", "shirtChest"] {
        for (c, o) in of(kind) {
            for (a, b, [p, q]) in pairs {
                let (Some(x), Some(y)) = (said(&o, a), said(&o, b)) else { continue };
                // Below a yoke the side is one seam earlier.
                let q = if seams(old(&c, q.0)).len() == 5 { (q.0, 2) } else { q };
                let was = |(i, s): (usize, usize)| seams(old(&c, i))[s].length;
                near(x - was(p), y - was(q));
                has(new(&o, p.0), x);
                has(new(&o, q.0), y);
            }
            if let Some(shoulder) = said(&o, "Shoulder of the front") {
                near(shoulder, seams(old(&c, 0))[1].length);
            }
        }
    }
}

/// Upright the front edge gets longer and the centre back shorter by what was asked for, stooped the other way round.
#[test]
fn a_posture_changes_the_lengths_as_asked() {
    for (c, o) in of("posture") {
        let set = |key: &str| c.set.iter().find(|s| s.0 == key).map_or(0.0, |s| s.1);
        let grown = |a: &str, b: &str| said(&o, a).zip(said(&o, b)).map(|(a, b)| b - a);
        let front = grown("Front edge before", "Front edge after").unwrap();
        let back = grown("Centre back before", "Centre back after").unwrap_or(0.0);
        let garment = set("garment") as usize;
        match set("stands") as usize {
            0 => assert!((front - [1.5, 1.0, 1.0][garment]).abs() < 0.1 && (back + [1.2, 2.0, 1.0][garment]).abs() < 0.1, "{front} {back}"),
            1 => assert!((front + [1.5, 1.0, 1.0][garment]).abs() < 0.1 && (back - [1.5, 2.0, 1.0][garment]).abs() < 0.1, "{front} {back}"),
            _ => assert!((-0.01..1.0).contains(&front) && back.abs() < 0.01, "{front} {back}"),
        }
    }
}

/// The dart under the lapel holds what the front opens, with legs of one length.
#[test]
fn the_front_edge_opens_into_a_dart_under_the_lapel() {
    let (_, o) = of("posture").find(|(c, _)| c.set == [("stands", 0.0)] && c.pieces.len() == 3).unwrap();
    let darts = open_darts(new(&o, 0));
    assert_eq!(darts.len(), 1);
    near(darts[0].mouth(), say(&o, "Dart under the lapel"));
    near(darts[0].ends[0].distance(darts[0].tip), darts[0].ends[1].distance(darts[0].tip));
}

/// A dart that is open in the hem stays as wide and its legs as long when the hem moves.
#[test]
fn a_dart_in_the_hem_stays_when_the_hem_moves() {
    for (c, o) in of("posture").filter(|(c, _)| c.set.contains(&("garment", 1.0)) && c.set.contains(&("stands", 2.0))) {
        // Down both legs to the hem, which lies below 55.
        let legs = |l: &Line| {
            let n = l.nodes.len();
            let tip = (0..n).find(|i| l.nodes[*i].p.distance(open_darts(l)[0].tip) < 1e-9).unwrap();
            let foot = |step: usize| {
                let mut i = tip;
                while l.nodes[i].p.y < 55.0 {
                    i = (i + step) % n;
                }
                l.nodes[i].p
            };
            (foot(1), foot(n - 1), l.nodes[tip].p)
        };
        let ((a, b, _), (p, q, tip)) = (legs(old(&c, 0)), legs(new(&o, 0)));
        near(a.distance(b), p.distance(q));
        near(p.distance(tip), q.distance(tip));
    }
}

/// The hem goes the way that was asked for; both parts stay as unlike at the elbow seam as they were, and alike in front.
#[test]
fn a_turned_sleeve_keeps_its_seams_in_step() {
    for (c, o) in of("turnSleeve") {
        let was = |i: usize, s: usize| seams(old(&c, i))[s].length;
        let elbow = say(&o, "Elbow seam of the upper sleeve");
        near(elbow - was(0, 1), say(&o, "Elbow seam of the under sleeve") - was(1, 1));
        for i in 0..2 {
            has(new(&o, i), was(i, 3));
            has(new(&o, i), was(i, 2));
            let foot = |l: &Line| l.nodes.iter().map(|n| n.p).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap().x;
            // The front lies on the left.
            let forward = foot(old(&c, i)) - foot(new(&o, i));
            assert!(if c.set.is_empty() { forward < -1.0 && elbow < was(0, 1) } else { forward > 1.0 && elbow > was(0, 1) }, "{forward}");
        }
    }
}

/// What the balance tells is what the two measures of the body ask for.
#[test]
fn the_balance_tells_which_posture_it_is() {
    let all: Vec<Outcome> = of("balance").map(|c| c.1).collect();
    assert!(all.iter().all(|o| o.changes.is_empty() && o.says.len() > 4));
    let more = say(&all[1], "Difference in balance");
    near(more, say(&all[1], "Make the front longer by") + say(&all[1], "Make the back shorter by"));
    // The second body is 7 longer in front and 1 shorter behind.
    near(more - say(&all[0], "Difference in balance"), 8.0);
}

/// The back gets longer at its centre by what each cut opens; the side seam and the hem stay.
#[test]
fn a_round_back_gets_longer_at_its_centre_only() {
    for (c, o) in of("roundBack") {
        let l = new(&o, 0);
        [3, 4].iter().for_each(|s| has(l, seams(old(&c, 0))[*s].length));
        let more = say(&o, "Centre back after") - say(&o, "Centre back before");
        let round = c.set[0].1 == 2.0;
        assert!(more > if round { 1.2 } else { 0.3 } && more < if round { 1.5 } else { 0.9 }, "{:?} {more}", c.set);
        assert!(say(&o, "Shoulder of the back") > say(&o, "Shoulder of the back before") - 0.3);
        // Sewn as a dart it leaves the shoulder as it was.
        if c.set[1].1 == 1.0 {
            near(say(&o, "Shoulder of the back"), say(&o, "Shoulder of the back before"));
            assert_eq!(open_darts(l).len(), 1);
        }
    }
}

/// Yoke and back stay as long as each other where they are sewn together.
#[test]
fn a_yoke_still_fits_its_back() {
    for (c, o) in of("bladesYoke") {
        let grown = say(&o, "Top edge of the back") - say(&o, "Top edge of the back before");
        near(grown, c.set.first().map_or(0.5, |s| s.1));
        near(grown, say(&o, "Lower edge of the yoke") - say(&o, "Lower edge of the yoke before"));
        has(new(&o, 1), say(&o, "Lower edge of the yoke"));
        // Its shoulder, neck and centre stay.
        [0, 1, 4].iter().for_each(|s| has(new(&o, 1), seams(old(&c, 1))[*s].length));
    }
    for (c, o) in of("shoulderHeight").filter(|(c, _)| c.pieces.len() == 4) {
        near(say(&o, "Top edge of the back"), seams(old(&c, 1))[0].length);
        near(say(&o, "Lower edge of the yoke"), seams(old(&c, 2))[3].length);
    }
}

/// The armhole goes up or down as a whole: it stays as long, but for what the slant of the shoulder does.
#[test]
fn the_armhole_stays_as_long_with_higher_or_lower_shoulders() {
    for (c, o) in of("shoulderHeight") {
        let by = say(&o, "Armholes together after") - say(&o, "Armholes together before");
        assert!(by.abs() < 0.3, "{by}");
        let up = c.set.is_empty();
        let grown = area(new(&o, 0)) - area(old(&c, 0));
        assert!(if up { grown > 5.0 } else { grown < -5.0 }, "{grown}");
    }
}

/// What the front gets narrower the back gets wider, and neither hem nor side seam changes in all.
#[test]
fn a_chest_only_moves_the_side_seam() {
    for (_, o) in of("shirtChest") {
        let grown = |s: &str| say(&o, s) - say(&o, &format!("{s} before"));
        near(grown("Front at the underarm"), -grown("Back at the underarm"));
        near(grown("Front at the underarm").abs(), 1.0);
        let up = |s: &str| say(&o, s);
        near(up("Side seam, front"), up("Side seam, back"));
    }
}

/// Collar and stand change at both edges by as much as half the neck does.
#[test]
fn collar_and_stand_follow_the_neck() {
    for (c, o) in of("shirtCollarFit") {
        let shorter = said(&o, "Collar and stand shorter at the centre back by").map(|cm| -cm);
        let by = shorter.unwrap_or_else(|| say(&o, "Collar and stand longer at the centre back by"));
        near(by, say(&o, "Half the neck now") - say(&o, "Half the neck before"));
        // The new outline begins at the shoulder and ends with the neck.
        let neck = |i: usize| *long(new(&o, i)).last().unwrap();
        near(by, neck(0) + neck(1) - long(old(&c, 0))[0] - long(old(&c, 1))[0]);
        assert!(if c.set[0].1 == 2.0 { by > 0.4 } else { by < 0.0 }, "{by}");
        near(say(&o, "Shoulder of the front") - seams(old(&c, 0))[1].length, say(&o, "Shoulder of the back") - seams(old(&c, 1))[1].length);
        for i in [2, 3] {
            // The edge at the centre back is as high as it was, the front end where it was.
            has(new(&o, i), seams(old(&c, i))[1].length);
            has(new(&o, i), seams(old(&c, i))[3].length);
            [0, 2].iter().for_each(|s| has(new(&o, i), seams(old(&c, i))[*s].length + by));
        }
    }
}

/// The front end of a stand may be round: then its edges meet there without a short one between them.
#[test]
fn a_round_stand_follows_the_neck() {
    let (mut c, o) = of("shirtCollarFit").next().unwrap();
    let round = &mut c.pieces[2].outline.nodes;
    round.truncate(3);
    round[0].h_in = Point::new(0.0, 3.0);
    let now = plain(&c);
    let by = say(&now, "Half the neck now") - say(&now, "Half the neck before");
    near(by, say(&o, "Half the neck now") - say(&o, "Half the neck before"));
    [0, 2].iter().for_each(|s| has(new(&now, 2), seams(old(&c, 2))[*s].length + by));
}

/// The hips move forward: front wider, back narrower; waist, side and inner seams stay as long, and so do the darts.
#[test]
fn hips_pushed_forward_leave_waist_and_seams() {
    let (c, o) = of("hipForward").next().unwrap();
    near(say(&o, "Waist, front and back"), say(&o, "Waist before, front and back"));
    let grown = |s: &str| say(&o, s) - say(&o, &format!("{s} before"));
    assert!((grown("Front at the hip") - 2.0).abs() < 0.1 && (grown("Back at the hip") + 2.0).abs() < 0.1);
    for i in 0..2 {
        let (was, now) = (seams(old(&c, i)), new(&o, i));
        near(say(&o, ["Inner seam, front", "Inner seam, back"][i]), was[c.clicks[i][0].1].length);
        let (a, b) = (open_darts(old(&c, i)), open_darts(now));
        near(a[0].mouth(), b[0].mouth());
        assert!(
            (b[0].ends[0].distance(b[0].tip) - b[0].ends[1].distance(b[0].tip)).abs()
                < (a[0].ends[0].distance(a[0].tip) - a[0].ends[1].distance(a[0].tip)).abs() + 1e-3
        );
    }
}

/// The back gets wider and longer below the knee, the waist and the front hem stay.
#[test]
fn strong_calves_get_room_behind() {
    let (c, o) = of("strongCalves").next().unwrap();
    let hem = |l: &Line| seams(l).iter().map(|s| s.length).filter(|a| (20.0..26.0).contains(a)).fold(0.0, f64::max);
    near(hem(new(&o, 0)), hem(old(&c, 0)));
    near(hem(new(&o, 1)), hem(old(&c, 1)) + 1.0);
    assert!(say(&o, "Back longer at the side seam by") > 0.3 && say(&o, "Back longer at the inner seam by") > 0.3);
    // The notches of front and back belong together, and lie on the edges.
    for change in &o.changes {
        assert_eq!(change.notches.len(), 4);
        assert!(change.notches.iter().all(|p| change.outline.as_ref().unwrap().nearest(*p).unwrap().distance < 1e-3));
    }
}

/// Front and back turn to opposite sides, no seam changes its length, and the crease ends in the middle of the hem.
#[test]
fn turned_feet_move_the_hems_and_the_crease() {
    for (c, o) in of("feet") {
        let inward = c.set.is_empty();
        for i in 0..2 {
            let hem = |l: &Line| l.nodes.iter().filter(|n| n.p.y > 102.0).map(|n| n.p).fold(Vec2::ZERO, |a, p| a + p.to_vec2() * 0.5);
            let by = hem(new(&o, i)) - hem(old(&c, i));
            // The inner seam lies on the right on both.
            assert!((by.x - if inward == (i == 0) { 2.0 } else { -2.0 }).abs() < 0.05, "{by:?}");
            let crease = &o.changes[i].lines[0].line;
            assert!(crease.nodes[0].p.distance(hem(new(&o, i)).to_point()) < 1e-6);
        }
        near(say(&o, "Side seam, front"), say(&o, "Side seam before"));
        near(say(&o, "Inner seam, front"), say(&o, "Inner seam before"));
        near(say(&o, "Side seam, back"), figure_side(&c));
    }
}

/// A line drawn at the hem goes along with the hem.
#[test]
fn what_is_drawn_on_the_leg_turns_with_it() {
    for (mut c, _) in of("feet") {
        let hem = |l: &Line| l.nodes.iter().filter(|n| n.p.y > 102.0).map(|n| n.p).fold(Vec2::ZERO, |a, p| a + p.to_vec2() * 0.5);
        let was = [hem(old(&c, 0)), hem(old(&c, 1))];
        for (i, was) in was.iter().enumerate() {
            let p = (*was + Vec2::new(4.0, 0.0)).to_point();
            c.pieces[i].inner.push(Line::polyline([p, p - Vec2::new(0.0, 8.0)]));
        }
        let o = plain(&c);
        for i in 0..2 {
            let drawn = o.changes[i].inner.as_ref().and_then(|l| l.last()).unwrap();
            let by = (drawn.line.nodes[0].p.to_vec2() - was[i]) - (hem(new(&o, i)) - was[i]);
            assert!((by.x - 4.0).abs() < 0.1, "{by:?}");
        }
    }
}

/// The side seam of the back of the trousers, in two stretches.
fn figure_side(c: &Case) -> f64 {
    let l = old(c, 1);
    let run = Line { nodes: [9, 10, 11, 0].iter().map(|i| l.nodes[*i]).collect(), closed: false };
    length(&run)
}

/// A dart that lies above the cut goes along as a whole. One that a cut would run through is named, with the function
/// that moves it out of the way.
#[test]
fn a_dart_in_the_shoulder_is_kept_or_sent_out_of_the_way() {
    let mut c = of("posture").find(|(c, _)| c.set == [("stands", 0.0), ("garment", 1.0)]).unwrap().0;
    let try_it = |c: &Case| {
        let (g, values) = values(c);
        g.work(g.kind(c.kind).unwrap(), &values, &input(c, Affine::IDENTITY, false))
    };
    let plain = c.pieces.clone();
    let long = seams(old(&c, 1))[1].length;
    c.pieces[1] = with_dart(plain[1].clone(), 1);
    c.clicks[1][0].1 = 5;
    for stands in [0.0, 1.0, 2.0] {
        c.set = vec![("stands", stands), ("garment", 1.0)];
        let o = try_it(&c).unwrap();
        near(say(&o, "Shoulder of the back"), 0.9 * long);
        near(open_darts(old(&c, 1))[0].mouth(), open_darts(new(&o, 1))[0].mouth());
    }
    c.pieces = vec![with_dart(plain[0].clone(), 1), plain[1].clone()];
    c.clicks = vec![vec![(0, 5)], vec![(1, 2)]];
    c.set = vec![("stands", 0.0), ("garment", 1.0)];
    let front = try_it(&c).unwrap_err();
    let blades = Case { kind: "roundBack", set: vec![], pieces: vec![with_dart(plain[1].clone(), 1)], clicks: vec![vec![(0, 5)]] };
    for e in [front, try_it(&blades).unwrap_err()] {
        let name = e.split(['“', '”']).nth(1).unwrap_or_default().to_owned();
        assert!(groups().iter().flat_map(|g| &g.kinds).any(|k| k.label == name), "{e}");
    }
}

/// Lines of the draft that meet just inside the armhole are no dart: nothing is cut out there, nor is one in the way.
#[test]
fn lines_of_the_draft_at_the_armhole_are_no_dart() {
    let mut c = of("posture").find(|(c, _)| c.set == [("stands", 0.0), ("garment", 1.0)]).unwrap().0;
    let (_, seam) = c.clicks[0][0];
    let line = old(&c, 0).clone();
    let work = |c: &Case| {
        let (g, values) = values(c);
        g.work(g.kind(c.kind).unwrap(), &values, &input(c, Affine::IDENTITY, false)).unwrap()
    };
    let without = work(&c);
    let s = &seams(&line)[seam];
    let [a, b] = [0.75, 0.78].map(|t| schnitt_kern::measure::place_on(&line, s, t * s.length));
    let way = (line.to_path().bounding_box().center() - a).normalize();
    let inside = a + way * 3.0;
    let more = [inside + way * 4.0, inside + Vec2::new(-way.y, way.x) * 2.0];
    c.pieces[0].inner.extend([a, b].into_iter().chain(more).map(|p| Line::polyline([inside, p])));
    assert_eq!(new(&work(&c), 0), new(&without, 0));
}

/// The two ends of a grain line are alike, so a piece that lies upside down says that up is where its hem is.
#[test]
fn a_piece_that_lies_upside_down_is_found_out() {
    for kind in ["posture", "roundBack", "shoulderHeight", "balance", "turnSleeve"] {
        for (c, o) in of(kind) {
            let (g, values) = values(&c);
            let mut over = input(&c, Affine::rotate(std::f64::consts::PI), false);
            over.pieces.iter_mut().for_each(|g| g.up = None);
            let now = g.work(g.kind(kind).unwrap(), &values, &over).unwrap_or_else(|e| panic!("{kind} {:?}: {e}", c.set));
            o.says.iter().zip(&now.says).for_each(|(a, b)| near(a.value, b.value));
        }
    }
}

/// Beside a dart in the shoulder only the stretch next to the armhole or the neck is drawn anew: the dart stays closed
/// as it was, and the shoulder as long.
#[test]
fn a_shoulder_moves_beside_its_dart() {
    for (kind, set) in [
        ("shoulderHeight", vec![]),
        ("shoulderHeight", vec![("shoulders", 1.0)]),
        ("shirtCollarFit", vec![]),
        ("shirtCollarFit", vec![("fault", 1.0)]),
    ] {
        let front = with_dart(shirt_front(), 1);
        let c = Case { kind, set, pieces: vec![front, bodies_back()], clicks: vec![vec![(0, 5)], vec![(1, 2)]] };
        let o = plain(&c);
        let (was, now) = (open_darts(old(&c, 0)), open_darts(new(&o, 0)));
        assert_eq!(now.len(), 1);
        near(was[0].mouth(), now[0].mouth());
        assert!(was[0].tip.distance(now[0].tip) < 1e-6);
        near(
            say(&o, "Shoulder of the front") - say(&o, "Shoulder of the back"),
            0.9 * seams(&shirt_front().outline)[1].length - seams(old(&c, 1))[1].length,
        );
    }
}

/// `p` with a dart open in the middle of its straight edge from point `at` on.
fn with_dart(mut p: Piece, at: usize) -> Piece {
    let nodes = &mut p.outline.nodes;
    let (a, b) = (nodes[at].p, nodes[at + 1].p);
    nodes[at].h_out = a;
    let mouth = [0.45, 0.55].map(|t| Node::corner(a.lerp(b, t)));
    let tip = Node::corner(a.lerp(b, 0.5) + Vec2::new(0.0, 8.0));
    nodes.splice(at + 1..at + 1, [mouth[0], tip, mouth[1]]);
    p
}

/// A cut for the pocket in the side seam of the front, with edges of two lengths, is no part of the seam that is sewn.
#[test]
fn a_cut_for_the_pocket_does_not_count_as_side_seam() {
    let c = of("posture").find(|(c, _)| c.set == [("stands", 0.0)] && c.pieces.len() == 3).unwrap().0;
    let label = "Seam of the front to the side panel";
    let mut cut = Case { pieces: c.pieces.clone(), clicks: c.clicks.clone(), kind: c.kind, set: c.set.clone() };
    let line = &mut cut.pieces[0].outline;
    let side = seams(line)[3];
    let (p, q) = (line.nodes[side.to].p, line.nodes[0].p.midpoint(line.nodes[line.nodes.len() / 2].p));
    let i = side.to;
    let before = line.nodes[(i + line.nodes.len() - 1) % line.nodes.len()].p;
    let on = |t: f64| p.lerp(before, t / p.distance(before));
    let into = if q.x < p.x { -1.0 } else { 1.0 };
    let notch = [on(14.0), on(13.0) + kurbo::Vec2::new(9.0 * into, 1.0), on(13.0)].map(|p| schnitt_kern::Node::corner((p.x, p.y)));
    line.nodes.splice(i..i, notch);
    let off = say(&plain(&c), label) - say(&plain(&cut), label);
    assert!((off - 1.0).abs() < 0.05, "{off}");
}

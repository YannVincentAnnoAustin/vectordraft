//! Sleeve shapes and yokes from clicks on the armholes and the cap, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

mod laid;
use laid::{Marked, all_ways, arm, arm_with_dart, back, front, front_with_dart, short_arm};

fn group() -> &'static Group {
    Group::of("arms").unwrap()
}

/// A click on the edge of piece `piece` at `at`.
fn click(piece: usize, of: &Piece, at: Point) -> Taken {
    let all = seams(&of.outline);
    let far = |i: &usize| seam_line(&of.outline, &all[*i]).nearest(at).unwrap().distance;
    let seam = (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    Taken { piece, seam, at, line: None }
}

/// The armhole of a body or the cap of a sleeve is clicked near its middle.
fn hole(piece: usize, m: &Marked) -> Taken {
    let edge = &m.piece.outline;
    let near = |p: Point| edge.nearest(p).unwrap().p;
    // A little above the notch, or beside the top.
    let at = if m.at.len() == 5 { m.at[2].lerp(m.at[1], 0.2) } else { m.at[0].lerp(m.at[1], 0.2) };
    click(piece, &m.piece, near(at))
}

fn given(m: &Marked, notches: bool) -> Given {
    let own = if m.at.len() == 5 { vec![m.at[2]] } else { vec![m.at[1], m.at[0], m.at[2]] };
    Given { piece: m.piece.clone(), notches: if notches { own } else { vec![] }, up: None }
}

/// What the kind asks for: front, back and sleeve, or those of them it needs.
fn input(k: &Kind, [f, b, s]: &[Marked; 3], notches: bool) -> Input {
    let mut out = Input::default();
    for ask in &k.asks {
        let m = if ask.label.starts_with("Cap") {
            s
        } else if ask.label.ends_with("front") {
            f
        } else {
            b
        };
        out.taken.push(vec![hole(out.pieces.len(), m)]);
        out.pieces.push(given(m, notches));
    }
    out
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn kind(key: &str) -> &'static Kind {
    group().kind(key).unwrap()
}

fn values(k: &Kind, set: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    set.iter().for_each(|(key, x)| v.set(k.field(key).unwrap(), *x));
    v
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
}

fn sound(key: &str, o: &Outcome) {
    assert!(!outlines(o).is_empty() || o.changes.iter().any(|c| !c.notches.is_empty()), "{key}");
    for l in outlines(o) {
        assert!(l.closed && !crosses_itself(l) && area(l) > 5.0, "{key}: {}", area(l));
    }
    for c in o.changes.iter().filter(|c| c.outline.is_some()) {
        assert_eq!(c.segments.len(), c.outline.as_ref().unwrap().segments(), "{key}");
        // Beside its tab the front and the back get edges that are new.
        assert!(key == "shoulderTab" || c.segments.iter().all(Option::is_some), "{key}");
    }
    for p in &o.parts {
        if let Some((_, from)) = &p.from {
            assert_eq!(from.len(), p.outline.segments(), "{key} {}", p.name);
        }
        let (at, way) = p.grain.unwrap();
        assert!(at.is_finite() && way.hypot() > 0.1, "{key} {}", p.name);
        assert!(p.notches.iter().all(|n| p.outline.nearest(*n).unwrap().distance < 0.05), "{key} {}", p.name);
    }
}

fn work(k: &Kind, v: &Values, i: &Input) -> Outcome {
    group().work(k, v, i).unwrap_or_else(|e| panic!("{}: {e}", k.key))
}

/// Every function with the values it starts with, however the pieces lie, with notches and without.
#[test]
fn every_sleeve_comes_out_whole_whichever_way_the_pieces_lie() {
    // Functions that ask for other seams are tried where their pieces are.
    let usual = |k: &&Kind| k.asks.iter().all(|a| a.label.starts_with("Cap of the sleeve") || a.label.starts_with("Armhole of the "));
    for k in group().kinds.iter().filter(usual) {
        let arms = if k.key == "elbowDart" { arm_with_dart() } else { arm() };
        let mut first: Option<Vec<f64>> = None;
        for [f, b, a] in all_ways(&front()) {
            // `all_ways` turns the plain sleeve: do the same to this one.
            let by = turn_between(&arm(), &a);
            let a = arms.turned(by, reversed(&arm(), &a, by));
            for notches in [true, false] {
                let made = work(k, &Values::default(), &input(k, &[f.clone(), b.clone(), a.clone()], notches));
                sound(k.key, &made);
                if notches {
                    let areas: Vec<f64> = outlines(&made).into_iter().map(area).collect();
                    let old = first.get_or_insert_with(|| areas.clone());
                    assert!(old.iter().zip(&areas).all(|(p, q)| (p - q).abs() < 0.02), "{}: {old:?} {areas:?}", k.key);
                }
            }
        }
    }
}

/// The motion between two copies of a sleeve, from three of its points.
fn turn_between(a: &Marked, b: &Marked) -> Affine {
    let basis = |m: &Marked| {
        let (u, v) = (m.at[3] - m.at[0], m.at[4] - m.at[0]);
        Affine::new([u.x, u.y, v.x, v.y, m.at[0].x, m.at[0].y])
    };
    basis(b) * basis(a).inverse()
}

fn reversed(a: &Marked, b: &Marked, by: Affine) -> bool {
    (a.piece.outline.signed_area() * by.determinant()).signum() != b.piece.outline.signed_area().signum()
}

/// Seams that are sewn together are told as one length, or by how much the shoulders made them differ.
#[test]
fn the_seams_of_a_laid_sleeve_are_told_and_agree() {
    let shoulders = laid::shoulders(&schnitt_kern::lay_on::Measures::default()).abs();
    // These two take a sleeve and both armholes, but lay nothing on.
    let laid = |k: &&Kind| !["shoulderTab", "easeNotches"].contains(&k.key);
    for k in group().kinds.iter().filter(|k| k.asks.len() == 3 && k.asks[2].label.starts_with("Cap") && k.asks[2].least == 1).filter(laid) {
        let made = work(k, &Values::default(), &input(k, &[front(), back(), arm()], true));
        for s in made.says.iter().filter(|s| s.label.contains("longer") || s.label.contains("difference")) {
            let upper = s.label.starts_with("Seam along the upper arm") || s.label.starts_with("Shoulder");
            assert!(upper && s.value.abs() < shoulders + 0.3, "{} {s:?} {shoulders}", k.key);
        }
        let caps = length_of_cap(&arm());
        assert!((say(&made, "Cap of the sleeve") - caps).abs() < 1e-3);
        assert!((say(&made, "Ease of the cap") - (caps - say(&made, "Armhole, front") - say(&made, "Armhole, back"))).abs() < 1e-9);
    }
}

fn length_of_cap(m: &Marked) -> f64 {
    let all = seams(&m.piece.outline);
    let t = hole(0, m);
    all[t.seam].length
}

/// The edges of a new piece that come from an old one know which segment they were, so their allowance stays.
#[test]
fn the_hem_and_the_side_keep_their_allowance() {
    let mut all = vec![];
    for key in ["raglan", "looseRaglan", "looseInside", "square", "batRaglan", "tulip"] {
        let k = kind(key);
        for set in all_ways(&front()) {
            let made = work(k, &Values::default(), &input(k, &set, true));
            // The hem and the seam under the arm are the sleeve's, whatever was done to them.
            for p in made.parts.iter().filter(|p| p.name.starts_with("Ärmel")) {
                let known = p.from.as_ref().unwrap_or_else(|| panic!("{key} {}", p.name)).1.iter().flatten().count();
                assert!(known >= 3, "{key} {} {:?}", p.name, p.from);
            }
        }
    }
    let k = kind("raglan");
    all.extend(work(k, &Values::default(), &input(k, &[front(), back(), arm()], true)).parts);
    assert_eq!(all.len(), 4);
    for p in &all {
        let (piece, from) = p.from.clone().unwrap();
        let old = [front(), back(), arm()][piece].piece.outline.clone();
        let known = from.iter().flatten().count();
        assert!(known >= 4, "{} {from:?}", p.name);
        for (i, k) in from.iter().enumerate().filter_map(|(i, k)| Some((i, (*k)?))) {
            let (a, b) = (p.outline.segment(i).unwrap(), old.segment(k).unwrap());
            // It may be a part of the old one, but no more than that.
            let long =
                |c| length(&Line { nodes: vec![Node::new(kurbo::CubicBez::from(c).p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false });
            assert!(long(a) < long(b) + 0.02, "{}", p.name);
        }
    }
}

/// The front whose dart was turned from the hem into the shoulder (0) or the armhole (1).
fn with_dart(at: usize) -> Marked {
    use schnitt_kern::cut::{Amount, Cut, Side};
    let m = front_with_dart();
    let open = if at == 0 { m.at[0].midpoint(m.at[1]) } else { m.at[1].lerp(m.at[2], 0.6) };
    let open = m.piece.outline.nearest(open).unwrap().p;
    let cut = Cut::plan(&m.piece, open, m.dart.unwrap(), 0.01).unwrap();
    // The side turns, the centre stays.
    let side = if cut.contains(Side::A, m.at[3] - kurbo::Vec2::new(1.0, -4.0)) { Side::A } else { Side::B };
    let turned = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap());
    let moves = |i: usize| i > 2 || (at == 0 && i > 0);
    let at = m.at.iter().enumerate().map(|(i, p)| if moves(i) { turned.by * *p } else { *p }).collect();
    Marked { piece: turned.into_piece(), at, dart: None }
}

#[test]
fn a_dart_in_the_armhole_or_the_shoulder_is_moved_out_of_the_way() {
    for at in [0, 1] {
        let f = with_dart(at);
        assert!(!crosses_itself(&f.piece.outline), "{at}");
        for (flip, over) in [(Affine::IDENTITY, false), (Affine::FLIP_X, false), (Affine::IDENTITY, true)] {
            for key in ["raglan", "bat", "roundYoke", "kite"] {
                let k = kind(key);
                let mut set = input(k, &[f.turned(flip, over), back(), arm()], false);
                // Both parts of a divided armhole can be clicked.
                let up = flip * f.at[1].lerp(f.at[2], 0.1);
                set.taken[0] = vec![click(0, &set.pieces[0].piece, set.pieces[0].piece.outline.nearest(up).unwrap().p)];
                let made = work(k, &Values::default(), &set);
                sound(key, &made);
                assert!(made.notes.iter().any(|n| n.starts_with("The dart of the front")), "{key} {at} {:?}", made.notes);
                // The armhole is as long as if the dart had never been in it.
                let whole = work(k, &Values::default(), &input(k, &[front_with_dart(), back(), arm()], false));
                let differ = say(&made, "Armhole, front") - say(&whole, "Armhole, front");
                assert!(differ.abs() < 1e-3, "{key} {at} {differ}");
            }
        }
    }
}

/// A point that somebody set divides a seam, but it is still the same armhole.
#[test]
fn a_set_point_in_the_armhole_or_the_cap_changes_nothing() {
    let k = kind("raglan");
    let plain = work(k, &Values::default(), &input(k, &[front(), back(), arm()], true));
    let mut all = [front(), back(), arm()];
    for m in &mut all {
        let near = if m.at.len() == 5 { m.at[2] } else { m.at[1] };
        let on = m.piece.outline.nearest(near).unwrap();
        let i = m.piece.outline.insert(on.seg, on.t).unwrap();
        m.piece.outline.nodes[i].divides = true;
    }
    assert_eq!(seams(&all[0].piece.outline).len(), seams(&front().piece.outline).len() + 1);
    let made = work(k, &Values::default(), &input(k, &all, true));
    for (a, b) in plain.says.iter().zip(&made.says) {
        assert!(a.label == b.label && (a.value - b.value).abs() < 1e-4, "{a:?} {b:?}");
    }
}

/// The sleeve divided along the upper arm, as [`the_two_halves`] and people have it.
#[test]
fn a_divided_sleeve_goes_as_well_as_a_whole_one() {
    let cut = kind("upperSeam");
    let halves = work(cut, &values(cut, &[("take", 0.0), ("bow", 0.0)]), &input(cut, &[front(), back(), arm()], true));
    assert_eq!(halves.parts.len(), 2);
    for order in [[0, 1], [1, 0]] {
        for key in ["raglan", "kite", "looseInside", "bat"] {
            let k = kind(key);
            let whole = work(k, &Values::default(), &input(k, &[front(), back(), arm()], true));
            let mut set = input(k, &[front(), back(), arm()], true);
            set.pieces.truncate(2);
            set.taken[2].clear();
            for i in order {
                let part = &halves.parts[i];
                let piece = Piece { outline: part.outline.clone(), inner: vec![] };
                let notch = arm().at[1 + i];
                let at = piece.outline.nearest(notch.lerp(arm().at[0], 0.2)).unwrap().p;
                set.taken[2].push(click(set.pieces.len(), &piece, at));
                set.pieces.push(Given { piece, notches: vec![notch], up: None });
            }
            let made = work(k, &Values::default(), &set);
            let areas = |o: &Outcome| o.parts.iter().map(|p| area(&p.outline)).collect::<Vec<_>>();
            assert!(areas(&whole).iter().zip(areas(&made)).all(|(a, b)| (a - b).abs() < 0.05), "{key} {:?} {:?}", areas(&whole), areas(&made));
            // One half alone is not enough.
            set.taken[2].truncate(1);
            assert!(group().work(k, &Values::default(), &set).unwrap_err().contains("both halves"));
        }
    }
}

#[test]
fn what_was_clicked_wrongly_is_said_in_a_sentence() {
    let k = kind("raglan");
    let good = input(k, &[front(), back(), arm()], true);
    let at = |i: usize, seam: usize| {
        let mut set = good.clone();
        set.taken[i][0].seam = seam;
        group().work(k, &Values::default(), &set)
    };
    for i in 0..2 {
        let own = good.taken[i][0].seam;
        for seam in (0..seams(&good.pieces[i].piece.outline).len()).filter(|s| *s != own) {
            assert!(at(i, seam).unwrap_err().contains("armhole"), "{i} {seam}");
        }
    }
    let own = good.taken[2][0].seam;
    for seam in (0..seams(&good.pieces[2].piece.outline).len()).filter(|s| *s != own) {
        assert!(at(2, seam).is_err(), "{seam}");
    }
    let mut same = good.clone();
    same.taken[1] = same.taken[0].clone();
    assert!(group().work(k, &Values::default(), &same).unwrap_err().contains("two pieces"));
}

fn sleeves() -> [(Marked, &'static str); 3] {
    [(arm(), "plain"), (arm_with_dart(), "dart"), (short_arm(), "short")]
}

fn alone(key: &str, m: &Marked, set: &[(&str, f64)]) -> Result<Outcome, String> {
    let k = kind(key);
    let mut input = Input { pieces: vec![given(m, true)], taken: vec![vec![hole(0, m)]] };
    input.taken.resize(k.asks.len(), vec![]);
    group().work(k, &values(k, set), &input)
}

#[test]
fn a_fuller_sleeve_gets_the_width_where_it_was_asked_for_and_keeps_its_seams() {
    for (m, what) in sleeves() {
        for key in ["clubSleeve", "puffSleeve", "bishopSleeve", "bellSleeve"] {
            for cuts in [1.0, 2.0, 5.0] {
                let made = alone(key, &m, &[("cuts", cuts)]).unwrap_or_else(|e| panic!("{key} {what}: {e}"));
                sound(key, &made);
                let k = kind(key);
                let (cap, hem) = (k.field("cap").unwrap().start(), k.field("hem").unwrap().start());
                let more = say(&made, "Cap of the sleeve") - say(&made, "Cap before");
                if cap == 0.0 {
                    assert!(more.abs() < 1e-3, "{key} {what} {cuts} {more}");
                } else {
                    assert!(more > 0.6 * cap && more < 1.8 * cap + 4.0, "{key} {what} {cuts} {more}");
                }
                if hem > 0.0 {
                    let wider = say(&made, "Hem") - say(&made, "Hem before");
                    assert!(wider > 0.7 * hem && wider < 1.8 * hem, "{key} {what} {cuts} {wider}");
                }
                let (a, b) = (say(&made, "Sleeve seam, front edge"), say(&made, "Sleeve seam, back edge"));
                let old = alone(key, &m, &[("cap", 0.0), ("hem", 0.0), ("raise", 0.0), ("drop", 0.0)]).unwrap();
                assert!(
                    (a - say(&old, "Sleeve seam, front edge")).abs() < 1e-3 && (b - say(&old, "Sleeve seam, back edge")).abs() < 1e-3,
                    "{key} {what}"
                );
                assert!((say(&old, "Cap longer by")).abs() < 1e-3, "{key} {what}: nothing asked, nothing changed");
            }
        }
    }
}

#[test]
fn a_lower_cap_is_as_long_as_the_high_one() {
    for (m, what) in sleeves() {
        for (lower, hem) in [(2.5, 1.0), (-2.0, 1.0), (3.0, 0.0)] {
            let made = alone("capHeight", &m, &[("lower", lower), ("hem", hem)]).unwrap();
            sound(what, &made);
            assert!((say(&made, "Cap of the sleeve") - length_of_cap(&m)).abs() < 1e-3, "{what}");
            assert!((say(&made, "Cap height before") - say(&made, "Cap height") - lower).abs() < 1e-3);
            assert!((say(&made, "Width at the underarm") - say(&made, "Width at the underarm before")) * lower > 0.0);
        }
        let [with, without] = [1.0, 0.0].map(|h| alone("capHeight", &m, &[("hem", h)]).unwrap());
        let plain = alone("bellSleeve", &m, &[]).unwrap();
        for seam in ["Sleeve seam, front edge", "Sleeve seam, back edge"] {
            assert!((say(&with, seam) - say(&plain, seam)).abs() < 1e-3);
            assert!((say(&without, seam) - say(&plain, seam)).abs() < 0.5);
        }
    }
}

#[test]
fn a_trumpet_sleeve_flares_and_keeps_its_seams() {
    for (m, begin) in [(arm(), 22.0), (arm_with_dart(), 22.0), (short_arm(), 10.0)] {
        let made = alone("trumpet", &m, &[("begin", begin)]).unwrap();
        sound("trumpet", &made);
        let plain = alone("bellSleeve", &m, &[]).unwrap();
        for seam in ["Sleeve seam, front edge", "Sleeve seam, back edge"] {
            assert!((say(&made, seam) - say(&plain, seam)).abs() < 1e-3);
        }
        assert!(say(&made, "Hem") > say(&made, "Hem before") + 4.0);
    }
}

#[test]
fn an_elbow_dart_goes_into_the_seam_and_needs_one_at_the_hem() {
    let made = alone("elbowDart", &arm_with_dart(), &[]).unwrap();
    sound("elbowDart", &made);
    let old = arm_with_dart().piece.outline;
    // Turning a part of the sleeve keeps all of its cloth, but for the hem that was evened.
    assert!((area(made.changes[0].outline.as_ref().unwrap()) - area(&old)).abs() < 0.03 * area(&old));
    assert!(say(&made, "Dart in the seam") > 0.5);
    assert!(alone("elbowDart", &arm(), &[]).unwrap_err().contains("no elbow dart"));
}

#[test]
fn both_edges_of_a_new_seam_down_the_sleeve_are_equally_long() {
    for (m, what) in sleeves() {
        for key in ["twoPiece", "upperSeam"] {
            let made = alone(key, &m, &[]).unwrap_or_else(|e| panic!("{key} {what}: {e}"));
            sound(key, &made);
            assert_eq!(made.parts.len(), 2);
            let (a, b) = (say(&made, "New seam, front part"), say(&made, "New seam, back part"));
            assert!((a - b).abs() < 1e-3, "{key} {what} {a} {b}");
            let cap = say(&made, "Cap of both parts");
            let taken = if key == "upperSeam" { 2.5 } else { 0.0 };
            assert!((length_of_cap(&m) - cap - taken).abs() < 0.6 * taken + 1e-3, "{key} {what} {cap}");
        }
        // Without a bend, the two parts are the sleeve.
        let flat = alone("twoPiece", &m, &[("bow", 0.0)]).unwrap();
        let sum: f64 = flat.parts.iter().map(|p| area(&p.outline)).sum();
        assert!((sum - area(&m.piece.outline)).abs() < 1e-2, "{what} {sum}");
    }
}

#[test]
fn a_lower_armhole_and_its_sleeve_change_together() {
    let k = kind("armhole");
    for [f, b, a] in all_ways(&front()) {
        let set = input(k, &[f, b, a], true);
        let same = work(k, &values(k, &[("deepen", 0.0)]), &set);
        for (c, g) in same.changes.iter().zip(&set.pieces) {
            assert!((area(c.outline.as_ref().unwrap()) - area(&g.piece.outline)).abs() < 1e-3);
        }
        for depth in [2.0, 5.0] {
            let made = work(k, &values(k, &[("deepen", depth), ("open", 1.0)]), &set);
            sound("armhole", &made);
            assert!(say(&made, "Armhole, front") + say(&made, "Armhole, back") > say(&made, "Both armholes before") + depth);
            // Side seams differ as before, and so do those of the sleeve.
            let gap = |o: &Outcome, x: &str, y: &str| say(o, x) - say(o, y);
            for (x, y) in [("Side seam, front", "Side seam, back"), ("Sleeve seam, front edge", "Sleeve seam, back edge")] {
                assert!((gap(&made, x, y) - gap(&same, x, y)).abs() < 1e-3, "{x}");
            }
            // The part below the notches is as long on the sleeve as on front and back.
            let ease = say(&made, "Ease of the cap") - say(&made, "Ease of the cap before");
            assert!(ease > -0.2 && ease < 2.0, "{ease}");
        }
    }
}

#[test]
fn a_dart_at_the_waist_loosens_the_armhole() {
    let k = kind("looseRaglan");
    let set = input(k, &[front_with_dart(), back(), arm()], true);
    let [tight, open] = [0.0, 1.0].map(|v| work(k, &values(k, &[("loosen", v)]), &set));
    assert!(say(&open, "Sleeve seam, front") != say(&tight, "Sleeve seam, front"));
    assert!(open.notes.len() > tight.notes.len(), "the back has no dart");
}

/// A dart that opens the armhole turns the centre of the front: its grain and its allowance go with it.
#[test]
fn the_grain_of_the_front_stays_along_its_centre() {
    for key in ["bat", "wideBat", "batRaglan", "kite"] {
        let made = work(kind(key), &Values::default(), &input(kind(key), &[front_with_dart(), back(), arm()], true));
        let part = &made.parts[0];
        let from = &part.from.as_ref().unwrap().1;
        let centre = front_with_dart().piece.outline.nodes.len() - 1;
        let i = from.iter().position(|k| *k == Some(centre)).unwrap();
        let s = part.outline.segment(i).unwrap();
        assert!((s.p3 - s.p0).normalize().cross(part.grain.unwrap().1).abs() < 1e-6, "{key}");
    }
}

#[test]
fn a_puff_sleeve_hangs_lower_in_the_middle_of_its_hem() {
    let flat = alone("puffSleeve", &short_arm(), &[("drop", 0.0)]).unwrap();
    let low = alone("puffSleeve", &short_arm(), &[("drop", 3.0)]).unwrap();
    let deepest =
        |o: &Outcome| o.changes[0].outline.as_ref().unwrap().iter_segments().map(|s| s.eval(0.0).y.max(s.eval(0.5).y)).fold(f64::MIN, f64::max);
    assert!(deepest(&low) > deepest(&flat) + 1.0);
}

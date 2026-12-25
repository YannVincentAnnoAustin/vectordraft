//! Darts in invented pieces that seams run over: closed with legs that differ, measured across, under a
//! facing, and folded to one side.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::allowance::{Fold, check, darts, keep, towards_centre};
use schnitt_kern::facing::{FacingError, facing};
use schnitt_kern::measure::{length, seam_line, seams};
use schnitt_kern::over::Seams;
use schnitt_kern::sample::{DART_DEGREES, TIP, front};
use schnitt_kern::sleeve::{SleeveError, armhole};
use schnitt_kern::{Amount, Cut, Line, Node, Piece, Turned};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// The invented front, its second dart leg `longer` than the first one. Its shoulder runs on straight
/// once the dart is closed.
fn piece(longer: f64) -> Piece {
    let mut p = front().0;
    let shoulder = Affine::rotate(DART_DEGREES.to_radians()) * Point::new(4.0, 1.6);
    let new = p.outline.nodes[4].p + shoulder.to_vec2().normalize() * 9.0;
    let by = (p.outline.nodes[4].p - TIP).normalize() * longer;
    let on = new - p.outline.nodes[5].p;
    for i in [5, 6, 7] {
        p.outline.nodes[i] = p.outline.nodes[i].turned(Affine::translate(on));
    }
    for i in [4, 5, 6, 7] {
        let n = &mut p.outline.nodes[i];
        *n = Node { p: n.p + by, h_in: n.h_in + by, h_out: n.h_out + by, ..*n };
    }
    p
}

/// The number of the seam nearest to `p`.
fn seam_at(line: &Line, p: Point) -> usize {
    let far = |i: &usize| seam_line(line, &seams(line)[*i]).nearest(p).unwrap().distance;
    (0..seams(line).len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
}

const ARMHOLE: Point = Point::new(22.5, 16.0);
const SIDE: Point = Point::new(26.0, 30.0);

fn closed(p: &Piece, start: Point) -> Turned {
    let start = p.outline.nearest(start).unwrap().p;
    let cut = Cut::plan(p, start, TIP, 0.01).unwrap();
    let side = cut.smaller();
    cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).unwrap())
}

/// What `given` becomes on the turned piece, as the program writes it.
fn carried(p: &Piece, given: &[keep::Given], t: &Turned) -> Vec<keep::Given> {
    keep::moved((&p.outline, given), &t.outline, 0.0, |q| t.back(&p.outline, q))
}

#[test]
fn legs_that_differ_a_little_leave_one_seam_with_one_allowance() {
    for longer in [0.004, 0.012, -0.03, 0.045] {
        let p = piece(longer);
        let mut given = keep::first(&p.outline);
        given.iter_mut().filter(|g| g.width > 0.0).for_each(|g| g.width = 1.5);
        let shoulder: f64 =
            [seam_at(&p.outline, Point::new(9.0, 0.8)), seam_at(&p.outline, Point::new(20.0, 5.0))].map(|i| seams(&p.outline)[i].length).iter().sum();
        for start in [ARMHOLE, SIDE, Point::new(12.0, 43.0)] {
            let t = closed(&p, start);
            assert!(t.joined && t.step == 0.0, "{longer}");
            near(t.evened, longer.abs(), 1e-9);
            let all = seams(&t.outline);
            assert!(all.iter().all(|s| s.length > 2.0), "no step is left: {all:?}");
            // The shoulder is one seam, as long as its two parts were.
            assert_eq!(all.len(), seams(&p.outline).len());
            assert!(all.iter().any(|s| (s.length - shoulder).abs() < longer.abs()), "{all:?} {shoulder}");
            assert_eq!(t.outline.clone().without_doubles(), t.outline, "read back it has the same seams");
            let now = carried(&p, &given, &t);
            let legs = darts(&t.outline).iter().flat_map(|d| [d.corner, d.corner + 1]).collect::<Vec<_>>();
            assert!(
                now.iter().enumerate().all(|(i, g)| g.width == if legs.contains(&i) { 0.0 } else { 1.5 }),
                "{longer} {start:?} {legs:?} {:?}",
                now.iter().map(|g| (g.width, g.length)).collect::<Vec<_>>()
            );
            let plan = keep::plan(&now);
            let cut = schnitt_kern::allowance::allowance(&t.outline, &plan).unwrap().cut_line;
            assert!(check(&t.outline, &plan.seams, &cut).is_empty());
            // Beside the closed dart the cutting line is as far away as anywhere.
            let mouth = t.inner.iter().find(|i| i.from.is_none()).unwrap().line.nodes[0].p;
            near(cut.nearest(mouth).unwrap().distance, 1.5, 0.05);
        }
    }
}

#[test]
fn a_step_that_stays_has_the_allowance_beside_it() {
    let p = piece(0.4);
    let mut given = keep::first(&p.outline);
    given.iter_mut().filter(|g| g.width > 0.0).for_each(|g| g.width = 1.5);
    let t = closed(&p, ARMHOLE);
    near(t.step, 0.4, 1e-9);
    assert_eq!(t.evened, 0.0);
    let now = carried(&p, &given, &t);
    let step = seams(&t.outline).iter().position(|s| s.length < 0.5).unwrap();
    assert_eq!(now[step].width, 1.5);
    assert_eq!(now.iter().filter(|g| g.width == 0.0).count(), 2, "the legs of the new dart: {now:?}");
}

#[test]
fn the_armhole_counts_whole_across_the_dart_turned_into_it() {
    let p = piece(0.0);
    let whole = seam_line(&p.outline, &seams(&p.outline)[seam_at(&p.outline, ARMHOLE)]);
    let t = closed(&p, ARMHOLE);
    let dart = darts(&t.outline)[0];
    let n = seams(&t.outline).len();
    for i in [dart.corner + n - 1, dart.corner + 2] {
        let a = armhole(&t.outline, i % n).unwrap();
        assert_eq!(a.seams.len(), 2);
        near(length(&a.line), length(&whole), 1e-6);
        // Lying as it did before: its lower end never moved.
        assert!(a.line.nodes.iter().all(|k| whole.nearest(k.p).unwrap().distance < 1e-6));
        // And back to where each place is on the piece now.
        assert!(a.line.nodes.iter().all(|k| t.outline.nearest(a.back(k.p)).unwrap().distance < 1e-6));
    }
    // A dart at a corner of the armhole is none in it.
    assert_eq!(armhole(&p.outline, seam_at(&p.outline, ARMHOLE)).unwrap().seams.len(), 1);
}

#[test]
fn an_armhole_whose_dart_cannot_be_closed_is_refused() {
    let mut p = closed(&piece(0.0), ARMHOLE).into_piece();
    let d = darts(&p.outline)[0];
    // One leg two centimetres longer than the other.
    let end = seams(&p.outline)[d.corner].from;
    let n = p.outline.nodes[end];
    let by = (n.p - d.tip).normalize() * 2.0;
    p.outline.nodes[end] = Node { p: n.p + by, h_in: n.h_in + by, h_out: n.p + by, ..n };
    let at = Seams::of(&p.outline);
    let (_, beside) = at.beyond(d.corner + 2, false).unwrap();
    assert_eq!(armhole(&p.outline, beside), Err(SleeveError::DartInArmhole));
}

/// `f` is one piece `width` wide everywhere along the seam `line`, without an edge at a dart.
fn is_strip(f: &Piece, line: f64, width: f64) {
    assert!(darts(&f.outline).is_empty());
    let all = seams(&f.outline);
    assert!(all.iter().any(|s| (s.length - line).abs() < 0.05), "{all:?} {line}");
    assert_eq!(all.len(), 4, "the seam, two ends and the inner edge: {all:?}");
    let on = all.iter().position(|s| (s.length - line).abs() < 0.05).unwrap();
    let inner = seam_line(&f.outline, &all[(on + 2) % 4]);
    let edge = seam_line(&f.outline, &all[on]);
    for c in inner.iter_segments() {
        let far = edge.nearest(kurbo::ParamCurve::eval(&c, 0.5)).unwrap().distance;
        assert!((width - 0.01..width + 0.4).contains(&far), "{far}");
    }
}

#[test]
fn a_facing_runs_on_over_a_dart_as_if_it_was_closed() {
    for longer in [0.0, 0.03] {
        let p = piece(longer);
        let at = |q: Point| seam_at(&p.outline, q);
        // The dart is 4.3 cm from the neck: a facing 6 cm wide runs over it.
        let neck = at(Point::new(4.0, 7.0));
        let f = facing(&p, neck, 6.0).unwrap();
        is_strip(&f.piece, seams(&p.outline)[neck].length, 6.0);
        // Every edge knows its seam on the piece, also beyond the dart.
        let beyond = at(Point::new(20.0, 5.0));
        let of = |i: usize| f.segments.iter().flatten().any(|s| keep::holds(&p.outline, &seams(&p.outline)[i], *s));
        assert!(of(neck) && of(beyond));
        assert_eq!(f.from.len(), f.piece.inner.len());

        // With the dart in the armhole the facing is as long as the whole armhole.
        let t = closed(&p, ARMHOLE).into_piece();
        let whole = seams(&p.outline)[at(ARMHOLE)].length;
        let d = darts(&t.outline)[0];
        let f = facing(&t, d.corner + 2, 4.0).unwrap();
        is_strip(&f.piece, whole, 4.0);
    }
}

#[test]
fn a_facing_wider_than_its_dart_is_long_names_the_width_that_works() {
    // A sheet of 40 × 30 cm with a dart 6 cm long in its upper edge.
    let p =
        Piece { outline: Line::polygon([(0.0, 0.0), (18.0, 0.0), (19.5, 6.0), (21.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)]), inner: vec![] };
    assert!(facing(&p, 0, 5.0).is_ok());
    let Err(FacingError::DartInWay { width }) = facing(&p, 0, 8.0) else { panic!("it runs over the tip") };
    assert!(width > 5.0 && width < 6.1, "{width}");
    assert!(facing(&p, 0, width).is_ok() && facing(&p, 0, width + 0.1).is_err());
    let said = FacingError::DartInWay { width }.to_string();
    assert!(said.contains("dart") && said.contains(&format!("{width:.1} cm")), "{said}");
}

#[test]
fn darts_are_folded_towards_the_centre_where_it_can_be_told() {
    let front = piece(0.0).outline;
    // The centre front is at the left, before the dart along the outline.
    assert_eq!(towards_centre(&front), Vec::<usize>::new());
    // A back runs the other way round the page: its centre comes after the dart.
    let back = front.turned(Affine::FLIP_X);
    let back = Line { nodes: back.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect(), closed: true };
    assert_eq!(towards_centre(&back), vec![darts(&back)[0].corner]);
    // Lying on its side, or as high at the side as at the centre, nothing is told.
    assert!(towards_centre(&back.turned(Affine::rotate(std::f64::consts::FRAC_PI_2))).is_empty());
    let skirt = Line::polygon([(0.0, 0.0), (8.0, 0.0), (9.0, 9.0), (10.0, 0.0), (20.0, 0.0), (22.0, 50.0), (0.0, 50.0)]);
    assert!(towards_centre(&skirt).is_empty());
    // The other side is the other side for every dart.
    let given = keep::first(&back);
    let plan = keep::plan_for(&given, &back, true);
    assert_eq!((plan.fold, plan.over.len()), (Fold::End, 1));
}

/// An invented front, 40 cm wide and opened out, with a dart in either side seam right below the armhole.
fn opened() -> Line {
    let right = [(8.0, 0.0), (18.0, 4.0), (16.0, 14.0), (20.0, 20.0), (10.0, 23.0), (20.5, 24.0), (21.0, 60.0)];
    let left = right.iter().rev().map(|(x, y)| (-x, *y));
    Line::polygon(right.into_iter().chain(left).collect::<Vec<_>>())
}

#[test]
fn both_darts_of_an_opened_piece_are_folded_down_and_the_allowance_is_the_same_on_both_sides() {
    let front = opened();
    let all = seams(&front);
    let mut found = darts(&front);
    found.retain(|d| (d.tip.y - 23.0).abs() < 1e-9);
    assert_eq!(found.len(), 2);
    // Going round, one dart is reached from above and the other from below: only the first goes on to the end.
    let over = towards_centre(&front);
    let from_above = |c: usize| all[c].start.y < all[(c + 1) % all.len()].end.y;
    for d in &found {
        assert_eq!(over.contains(&d.corner), from_above(d.corner));
    }
    let given = keep::first(&front);
    let line = schnitt_kern::allowance::allowance(&front, &keep::plan_for(&given, &front, false)).unwrap().cut_line;
    for n in &line.nodes {
        let there = Point::new(-n.p.x, n.p.y);
        near(line.nearest(there).unwrap().distance, 0.0, 1e-3);
    }
}

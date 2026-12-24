//! Choosing the shape of corners, and keeping the choice while a piece changes. The shapes are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Vec2};
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::allowance::{Corner, NoteKind, allowance, check, corners};
use schnitt_kern::{Line, measure};

/// A triangle with a right angle at the start and 45° at the two other corners.
fn triangle() -> Line {
    let mut line = Line::polyline([Point::new(0.0, 0.0), Point::new(20.0, 0.0), Point::new(0.0, 20.0)]);
    line.closed = true;
    line
}

/// The first seam 1 cm, the second (the long side) 1.5 cm, the third 1 cm.
fn given(line: &Line) -> Vec<Given> {
    let mut given = keep::first(line);
    given[1].width = 1.5;
    given
}

fn cut(line: &Line, given: &[Given]) -> Line {
    let made = allowance(line, &keep::plan(given)).unwrap();
    assert!(!made.notes.iter().any(|n| matches!(n.kind, NoteKind::CornerExtended { .. })), "{:?}", made.notes);
    let off = check(line, &keep::plan(given).seams, &made.cut_line);
    assert!(off.is_empty(), "{off:?}");
    made.cut_line
}

fn has(line: &Line, p: Point) -> bool {
    line.nodes.iter().any(|n| n.p.distance(p) < 1e-6)
}

/// The squared end at the corner (20, 0) between the first seam, along x, and the second: the first
/// seam line runs on to the second's edge, and from there the end goes square out.
fn ends_square_to_first(cut: &Line, w1: f64, w2: f64) -> bool {
    // The second seam's edge is the line x + y = 20 + w2·√2; on the first seam's line, y = 0.
    let y = Point::new(20.0 + w2 * 2f64.sqrt(), 0.0);
    has(cut, y) && has(cut, y + Vec2::new(0.0, -w1))
}

#[test]
fn a_sharp_corner_is_squared_and_the_other_seam_can_come_first() {
    let line = triangle();
    let mut g = given(&line);
    let plain = cut(&line, &g);
    assert!(!ends_square_to_first(&plain, 1.0, 1.5));
    keep::choose(&mut g, 0, Some(Corner::SquareToFirst));
    let first = cut(&line, &g);
    assert!(ends_square_to_first(&first, 1.0, 1.5), "{:?}", first.nodes);
    // Swapped, the end is square to the second seam: from where its line meets the first edge (y = -1).
    keep::choose(&mut g, 0, Some(Corner::SquareToSecond));
    let second = cut(&line, &g);
    let along = Vec2::new(-1.0, 1.0).normalize();
    let out = Vec2::new(1.0, 1.0).normalize();
    let y = Point::new(20.0, 0.0) - along * 2f64.sqrt();
    assert!(has(&second, y) && has(&second, y + out * 1.5), "{:?}", second.nodes);
    // The piece sewn to the first seam is its mirror image, with the seams the other way round. Its
    // corner squared to the same seam has the same edges, so what is sewn together is as long.
    let mut mirrored = Line::polyline([Point::new(20.0, 0.0), Point::new(0.0, 0.0), Point::new(0.0, -20.0)]);
    mirrored.closed = true;
    let mut h = keep::first(&mirrored);
    h[2].width = 1.5;
    keep::choose(&mut h, 2, Some(Corner::SquareToSecond));
    let other = cut(&mirrored, &h);
    keep::choose(&mut g, 0, Some(Corner::SquareToFirst));
    for p in cut(&line, &g).nodes.iter().map(|n| n.p).filter(|p| p.x > 20.0) {
        assert!(has(&other, Point::new(p.x, -p.y)), "{p:?} {:?}", other.nodes);
    }
}

#[test]
fn all_sharp_corners_are_squared_with_the_wider_allowance_first_and_hems_and_folds_stay() {
    let line = triangle();
    let mut g = given(&line);
    // Both 45° corners have the 1.5 cm seam: it comes second at the first corner, first at the next.
    assert_eq!(corners::sharp(&line, &g, false), vec![(0, Corner::SquareToSecond), (1, Corner::SquareToFirst)]);
    g[0].hem = true;
    assert_eq!(corners::sharp(&line, &g, false), vec![(1, Corner::SquareToFirst)]);
    g[0].hem = false;
    g[2].width = 0.0;
    assert_eq!(corners::sharp(&line, &g, false), vec![(0, Corner::SquareToSecond)], "a fold stays");
    // At a hem the usual corner is the mirrored one, and that is not noted as a choice.
    g[0].hem = true;
    keep::choose(&mut g, 0, Some(Corner::MirrorFirst));
    assert_eq!(g[0].corner, None);
    assert_eq!(keep::plan(&g).corners[0], Corner::MirrorFirst);
    cut(&line, &g);
}

#[test]
fn an_inner_corner_has_one_way_only() {
    let mut line = Line::polyline([Point::new(0.0, 0.0), Point::new(10.0, 6.0), Point::new(20.0, 0.0), Point::new(10.0, 20.0)]);
    line.closed = true;
    let g = keep::first(&line);
    let all = corners::corners(&line, &g);
    let inner: Vec<_> = all.iter().filter(|c| c.inner()).collect();
    assert_eq!((all.len(), inner.len()), (4, 1));
    assert!(inner[0].at.distance(Point::new(10.0, 6.0)) < 1e-6);
    assert!(Corner::ALL.into_iter().filter(|k| *k != Corner::Extend).all(|k| !corners::possible(&line, &g, false, inner[0], k)));
    assert!(corners::sharp(&line, &g, false).iter().all(|(i, _)| *i != inner[0].corner));
}

#[test]
fn a_choice_stays_with_its_corner_and_changes_sides_in_a_mirrored_part() {
    let line = triangle();
    let mut g = given(&line);
    keep::choose(&mut g, 0, Some(Corner::SquareToFirst));
    // The same triangle starting at another point: the corner is between the last and the first seam.
    let mut shifted = Line::polyline([Point::new(20.0, 0.0), Point::new(0.0, 20.0), Point::new(0.0, 0.0)]);
    shifted.closed = true;
    let h = keep::by_segment((&line, &g), &shifted, &[1, 2, 0]);
    assert_eq!(h.iter().map(|g| g.corner).collect::<Vec<_>>(), vec![None, None, Some(Corner::SquareToFirst)]);
    // Mirrored, the seams follow each other the other way round.
    let mut mirrored = Line::polyline([Point::new(0.0, 0.0), Point::new(-20.0, 0.0), Point::new(0.0, 20.0)]);
    mirrored.closed = true;
    let flipped = |p: Point| Point::new(-p.x, p.y);
    for h in [keep::by_segment((&line, &g), &mirrored, &[0, 1, 2]), keep::moved((&line, &g), &mirrored, 1.0, flipped)] {
        // Here the numbers run the same way, so the choice stays as it is.
        assert_eq!(h[0].corner, Some(Corner::SquareToFirst));
    }
    let mut reversed = Line::polyline([Point::new(0.0, 0.0), Point::new(0.0, 20.0), Point::new(-20.0, 0.0)]);
    reversed.closed = true;
    let h = keep::by_segment((&line, &g), &reversed, &[2, 1, 0]);
    assert_eq!(h.iter().map(|g| g.corner).collect::<Vec<_>>(), vec![None, Some(Corner::SquareToSecond), None]);
    assert!(reversed.nodes[2].p.distance(Point::new(-20.0, 0.0)) < 1e-9 && measure::seams(&reversed).len() == 3);
}

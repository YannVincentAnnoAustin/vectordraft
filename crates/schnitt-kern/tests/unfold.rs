//! Making whole pieces of half ones, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::overlap::overlaps;
use schnitt_kern::unfold::{UnfoldError, stretch_at, unfold, unfold_at};
use schnitt_kern::{Line, Piece, sample};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

/// The number of the seam at the centre front.
fn front_seam(p: &Piece) -> usize {
    seams(&p.outline).iter().position(|s| s.start.x.abs() < 1e-9 && s.end.x.abs() < 1e-9).unwrap()
}

#[test]
fn the_whole_front_is_twice_the_half_without_the_fold() {
    let (p, _) = sample::front();
    let made = unfold(&p, front_seam(&p)).unwrap();
    let whole = &made.piece.outline;
    near(area(whole), 2.0 * area(&p.outline), 1e-9);
    near(length(whole), 2.0 * (length(&p.outline) - 35.0), 1e-9);
    // Every point has its mirror image.
    for n in &whole.nodes {
        assert!(whole.nodes.iter().any(|m| m.p.distance(Point::new(-n.p.x, n.p.y)) < 1e-9), "{:?}", n.p);
    }
    // Neck and waist run over the centre without a corner: one seam less than twice as many on each.
    assert_eq!(seams(whole).len(), 2 * (seams(&p.outline).len() - 1) - 2);
    assert_eq!(made.segments.len(), whole.nodes.len());
    for (i, seg) in made.segments.iter().enumerate() {
        let (new, old) = (whole.segment(i).unwrap(), p.outline.segment(*seg).unwrap());
        near(new.p0.distance(new.p3), old.p0.distance(old.p3), 1e-9);
    }
}

#[test]
fn lines_that_end_on_the_fold_go_on_and_others_come_twice() {
    let (p, _) = sample::front();
    let made = unfold(&p, front_seam(&p)).unwrap();
    // Bust and waist line go across; the square is there twice.
    assert_eq!(made.from, [0, 1, 2, 2]);
    near(length(&made.piece.inner[0]), 2.0 * length(&p.inner[0]), 1e-9);
    near(area(&made.piece.inner[3]), 100.0, 1e-9);
}

#[test]
fn a_curved_seam_is_no_fold() {
    let (p, _) = sample::front();
    let neck = seams(&p.outline).iter().position(|s| s.end.distance(Point::new(7.0, 0.0)) < 1e-9).unwrap();
    assert_eq!(unfold(&p, neck), Err(UnfoldError::NotStraight));
}

/// A front whose centre front is straight below and slants outwards above it, 1.5 cm over 12 cm, with two
/// points on the straight part.
fn bent(out: f64) -> Piece {
    let outline = Line::polygon([(0.0, 40.0), (0.0, 26.0), (0.0, 12.0), (-out, 0.0), (9.0, 1.0), (24.0, 6.0), (25.0, 40.0)]);
    Piece { outline, inner: vec![Line::polyline([(0.0, 26.0), (24.7, 26.0)])] }
}

fn segment_lengths(l: &Line) -> Vec<f64> {
    (0..l.segments()).map(|i| schnitt_kern::measure::segment_length(l, i)).collect()
}

/// Every edge of the whole piece is as long as the one of the half it comes from, to the last digit.
fn assert_lengths(p: &Piece, made: &schnitt_kern::unfold::Unfolded, stretch: f64) {
    let (new, old) = (segment_lengths(&made.piece.outline), segment_lengths(&p.outline));
    assert_eq!(new.len(), made.segments.len());
    for (l, from) in new.iter().zip(&made.segments) {
        near(*l, old[*from], 1e-12);
    }
    near(length(&made.piece.outline), 2.0 * (length(&p.outline) - stretch), 1e-9);
}

#[test]
fn an_edge_that_bends_opens_at_either_of_its_straight_stretches() {
    // 0.3 cm on 12 cm is no corner: the whole edge is one seam, and as a whole it still says where it bends.
    for out in [0.3, 1.5, -0.3, -1.5] {
        let p = bent(out);
        let below = stretch_at(&p.outline, 0).unwrap();
        assert_eq!((below.from, below.to), (0, 2), "both straight pieces below the bend");
        assert_eq!(stretch_at(&p.outline, 1), Ok(below));
        let above = stretch_at(&p.outline, 2).unwrap();
        assert_eq!((above.from, above.to), (2, 3));
        for stretch in [below, above] {
            let made = unfold_at(&p, &stretch).unwrap();
            assert_lengths(&p, &made, stretch.length);
            // The ends of the stretch are where the halves are joined.
            for end in [stretch.start, stretch.end] {
                assert!(made.piece.outline.nodes.iter().any(|n| n.p.distance(end) < 1e-12));
            }
            // The rest of the edge is there twice, as long as it was.
            let rest: Vec<usize> = (0..3).filter(|i| !(stretch.from..stretch.to).contains(i)).collect();
            for seg in rest {
                assert_eq!(made.segments.iter().filter(|s| **s == seg).count(), 2);
            }
        }
    }
    let p = bent(0.3);
    let centre = seams(&p.outline).iter().position(|s| s.length > 39.0).unwrap();
    assert!(matches!(unfold(&p, centre), Err(UnfoldError::Bends(_))));
}

#[test]
fn halves_that_lie_on_each_other_are_made_and_marked() {
    use schnitt_kern::allowance::{AllowanceError, Plan, allowance};
    let p = bent(1.5);
    let below = stretch_at(&p.outline, 0).unwrap();
    let made = unfold_at(&p, &below).unwrap();
    let marked = overlaps(&made.piece.outline);
    assert!(!marked.is_empty());
    // The overlap is between the bend and the neck, no wider than what stood out.
    for q in marked.iter().flatten() {
        assert!(q.x.abs() < 1.5 + 1e-9 && q.y < 12.0 + 1e-9, "{q:?}");
    }
    let lowest = marked.iter().flatten().map(|q| q.y).fold(f64::MIN, f64::max);
    near(lowest, 12.0, 1e-9);
    let plan = Plan::even(&made.piece.outline, 1.0);
    assert_eq!(allowance(&made.piece.outline, &plan).unwrap_err(), AllowanceError::CrossesItself);
    // The other way round there is a gap between the halves, and nothing lies on anything.
    let p = bent(-1.5);
    let made = unfold_at(&p, &stretch_at(&p.outline, 0).unwrap()).unwrap();
    assert!(overlaps(&made.piece.outline).is_empty());
    allowance(&made.piece.outline, &Plan::even(&made.piece.outline, 1.0)).unwrap();
}

#[test]
fn a_crossing_right_at_a_point_is_found_and_darts_with_one_tip_are_none() {
    // The edge goes out beyond the fold and comes back to it: both halves meet at a point on it.
    let half = Line::polygon([(0.0, 40.0), (0.0, 20.0), (-2.0, 10.0), (0.0, 0.0), (20.0, 0.0), (20.0, 40.0)]);
    let p = Piece { outline: half, inner: vec![] };
    let made = unfold_at(&p, &stretch_at(&p.outline, 0).unwrap()).unwrap();
    assert!(!overlaps(&made.piece.outline).is_empty());
    let darts = Line::polygon([
        (0.0, 0.0),
        (9.0, 0.0),
        (10.0, 10.0),
        (11.0, 0.0),
        (20.0, 0.0),
        (20.0, 20.0),
        (11.0, 20.0),
        (10.0, 10.0),
        (9.0, 20.0),
        (0.0, 20.0),
    ]);
    assert!(overlaps(&darts).is_empty());
    let bow = Line::polygon([(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 7.0)]);
    assert!(!overlaps(&bow).is_empty());
}

#[test]
fn a_piece_on_both_sides_of_the_fold_is_unfolded_all_the_same() {
    let l = Piece { outline: Line::polygon([(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (5.0, 5.0), (5.0, 10.0), (0.0, 10.0)]), inner: vec![] };
    let step = seams(&l.outline).iter().position(|s| s.start == Point::new(10.0, 5.0)).unwrap();
    let made = unfold(&l, step).unwrap();
    assert_lengths(&l, &made, 5.0);
    assert!(!overlaps(&made.piece.outline).is_empty());
}

#[test]
fn a_curved_stretch_is_refused_and_so_is_a_curve_in_small_straight_pieces() {
    let (p, _) = sample::front();
    let curve = (0..p.outline.segments()).find(|i| schnitt_kern::shape::bend(&p.outline.segment(*i).unwrap()) > 0.5).unwrap();
    assert_eq!(stretch_at(&p.outline, curve), Err(UnfoldError::Curved));
    let mut points: Vec<(f64, f64)> = (0..=60).map(|k| f64::from(k) * 0.025).map(|a: f64| (20.0 * a.cos(), 20.0 * a.sin())).collect();
    points.push((0.0, 0.0));
    let outline = Line::polygon(points);
    assert_eq!(stretch_at(&outline, 30), Err(UnfoldError::Curved));
}

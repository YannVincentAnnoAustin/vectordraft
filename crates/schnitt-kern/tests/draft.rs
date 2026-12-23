//! Finding the pieces in a draft, on invented lines.

#![allow(clippy::unwrap_used)]

use schnitt_kern::Line;
use schnitt_kern::draft::{enclosed, lines_on, off};
use schnitt_kern::measure::area;

fn line(points: &[(f64, f64)]) -> Line {
    Line::polyline(points.iter().copied())
}

/// Two panels beside each other. The left one has a waist dart in it and two shoulder lines, which
/// enclose a strip; a line sticks out at its foot.
fn draft() -> Vec<Line> {
    vec![
        line(&[(0.0, 2.0), (0.0, 40.0)]),
        line(&[(0.0, 40.0), (50.0, 40.0)]),
        line(&[(20.0, 0.0), (20.0, 45.0)]),
        line(&[(0.0, 2.0), (20.0, 0.0)]),
        line(&[(0.0, 2.0), (20.0, 1.0)]),
        line(&[(20.0, 0.0), (50.0, 0.0)]),
        line(&[(50.0, 0.0), (50.0, 40.0)]),
        line(&[(10.0, 15.0), (11.0, 22.0)]),
        line(&[(11.0, 22.0), (10.0, 30.0)]),
        line(&[(10.0, 30.0), (9.0, 22.0)]),
        line(&[(9.0, 22.0), (10.0, 15.0)]),
    ]
}

#[test]
fn a_draft_encloses_its_panels_with_their_darts() {
    let found = enclosed(&draft()).unwrap();
    assert_eq!((found.pieces.len(), found.strips), (2, 1), "{found:?}");
    let mut areas: Vec<(f64, usize)> = found.pieces.iter().map(|p| (area(&p.outline), p.darts.len())).collect();
    areas.sort_by(|a, b| a.0.total_cmp(&b.0));
    // From the lower shoulder line down, and the plain panel beside it.
    assert!((areas[0].0 - 770.0).abs() < 1e-6 && (areas[1].0 - 1200.0).abs() < 1e-6, "{areas:?}");
    assert_eq!((areas[0].1, areas[1].1), (1, 0));
    let dart = found.pieces.iter().find_map(|p| p.darts.first()).unwrap();
    assert!((area(dart) - 15.0).abs() < 1e-6);

    // A dart whose tip is on the edge is still in the piece, and no slit in it.
    let mut touching = draft();
    touching.extend([line(&[(20.0, 25.0), (30.0, 23.0), (35.0, 25.0)]), line(&[(20.0, 25.0), (30.0, 27.0), (35.0, 25.0)])]);
    let found = enclosed(&touching).unwrap();
    assert!(found.pieces.iter().any(|p| (area(&p.outline) - 1200.0).abs() < 1e-6 && p.darts.len() == 1), "{found:?}");

    // A strip that stands on its own is a piece: a belt.
    let belt = [line(&[(0.0, 0.0), (60.0, 0.0), (60.0, 1.0), (0.0, 1.0), (0.0, 0.0)])];
    assert_eq!(enclosed(&belt).unwrap().pieces.len(), 1);
    assert!(enclosed(&[line(&[(0.0, 0.0), (9.0, 0.0)])]).unwrap().pieces.is_empty());
}

#[test]
fn construction_lines_end_at_the_edge_of_the_piece() {
    let outline = Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 40.0), (0.0, 40.0)]);
    let dart = line(&[(10.0, 15.0), (11.0, 22.0)]);
    let lines = [
        // The hip line runs on over the next piece, the centre line along the edge.
        line(&[(-5.0, 20.0), (50.0, 20.0)]),
        line(&[(0.0, -3.0), (0.0, 44.0)]),
        dart.clone(),
        // The hip line once more, and one beside the piece.
        line(&[(0.0, 20.0), (20.0, 20.0)]),
        line(&[(25.0, 5.0), (30.0, 5.0)]),
    ];
    let on = lines_on(&outline, &[dart], &lines);
    assert_eq!(on.len(), 1, "{on:?}");
    let (hip, from) = &on[0];
    assert_eq!(*from, 0);
    assert!((schnitt_kern::measure::length(hip) - 20.0).abs() < 1e-9);
}

#[test]
fn a_moved_line_shows_that_a_piece_is_not_the_drafts_any_more() {
    let outline = Line::polygon([(0.0, 0.0), (20.0, 0.0), (20.0, 40.0), (0.0, 40.0)]);
    let mut lines: Vec<Line> = outline.iter_segments().map(|s| Line::polyline([s.p0, s.p3])).collect();
    assert_eq!(off(&outline, &lines), 0);
    lines[1] = line(&[(20.0, 0.0), (24.0, 40.0)]);
    assert!(off(&outline, &lines) > 0);
}

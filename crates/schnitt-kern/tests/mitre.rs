//! The mitred corner between two hems, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Vec2};
use schnitt_kern::Line;
use schnitt_kern::allowance::keep::{Given, first, plan};
use schnitt_kern::allowance::{NoteKind, allowance};

/// A skirt panel whose lower right corner has the angle `degrees`; the hem gets `hem`, the slit at
/// the right edge `slit`, everything else 1 cm. Returns the cutting line and the corner.
fn panel(degrees: f64, hem: f64, slit: f64) -> (Line, Point) {
    let corner = Point::new(30.0, 60.0);
    let up = corner + 50.0 * Vec2::from_angle(std::f64::consts::PI + degrees.to_radians());
    let outline = Line::polygon([Point::new(-30.0, 5.0), up, corner, Point::new(-30.0, 60.0)]);
    let mut given: Vec<Given> = first(&outline);
    assert_eq!(given.len(), 4);
    given[1] = Given { width: slit, hem: true, ..given[1] };
    given[2] = Given { width: hem, hem: true, ..given[2] };
    let made = allowance(&outline, &plan(&given)).unwrap();
    assert!(!made.notes.iter().any(|n| matches!(n.kind, NoteKind::CornerExtended { .. })), "{:?}", made.notes);
    (made.cut_line, corner)
}

#[test]
fn equal_hems_at_a_right_angle_are_cut_straight_across() {
    let (cut, p) = panel(90.0, 4.0, 4.0);
    // The cut runs at 45 degrees, 1 cm outside of the corner.
    let out = Vec2::new(1.0, 1.0).normalize();
    let on: Vec<Point> = cut.nodes.iter().map(|n| n.p).filter(|q| ((*q - p).dot(out) - 1.0).abs() < 1e-6).collect();
    assert_eq!(on.len(), 2, "{cut:?}");
    let r = 2f64.sqrt();
    assert!(on.iter().any(|q| q.distance(p + (4.0, r - 4.0)) < 1e-6) && on.iter().any(|q| q.distance(p + (r - 4.0, 4.0)) < 1e-6), "{on:?}");
}

#[test]
fn folded_over_the_two_edges_meet_in_one_seam() {
    for degrees in [60.0, 75.0, 90.0, 110.0, 130.0] {
        for (hem, slit) in [(4.0, 4.0), (4.0, 3.0), (3.0, 1.5), (2.0, 5.0)] {
            let (cut, p) = panel(degrees, hem, slit);
            let along_hem = Vec2::new(-1.0, 0.0);
            let along_slit = Vec2::from_angle(std::f64::consts::PI + f64::to_radians(degrees));
            // Where the folded edges cross: `hem` above the hem and `slit` beside the slit.
            let beside = Vec2::new(along_slit.y, -along_slit.x);
            let beside = if beside.dot(along_hem) < 0.0 { -beside } else { beside };
            let up = Vec2::new(0.0, -1.0);
            let o = p + hem * up;
            let q = p + slit * beside;
            let x = o + (q - o).cross(along_slit) / along_hem.cross(along_slit) * along_hem;
            // The seam unfolded onto either allowance is as long, and 1 cm (or half the narrower) inside the cut.
            let spare = 1f64.min(0.5 * hem.min(slit));
            for fold in [along_hem, along_slit] {
                let end = Affine::reflect(p, fold) * x;
                assert!((end.distance(p) - x.distance(p)).abs() < 1e-9);
                assert!(
                    cut.nearest(end).unwrap().distance < 1e-6,
                    "{degrees} {hem} {slit}: {end:?} {:?}",
                    cut.nodes.iter().map(|n| n.p).collect::<Vec<_>>()
                );
                let middle = p.midpoint(end);
                let d = cut.nearest(middle).unwrap().distance;
                assert!(d > spare - 1e-6, "{degrees} {hem} {slit}: {d} {spare}");
            }
        }
    }
}

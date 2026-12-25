//! Building blocks: the welt pocket's measures.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Shape, Vec2};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::pocket::{Measures, PocketError, upright, welt_pocket};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

#[test]
fn every_part_has_the_measures_asked_for() {
    let m = Measures { length: 13.5, welt: 0.5, depth: 16.0, beyond: 2.0, strip: 5.0 };
    let along = Vec2::new(3.0, 5.0);
    let start = Point::new(4.0, 7.0);
    let p = welt_pocket(start, along, false, &m).unwrap();
    let sides: Vec<f64> = seams(&p.welts).iter().map(|s| s.length).collect();
    for (a, b) in sides.iter().zip([13.5, 1.0, 13.5, 1.0]) {
        near(*a, b, 1e-9);
    }
    near(area(&p.strip), 17.5 * 5.0, 1e-9);
    // The bag is 17.5 cm wide and 16 cm deep, less what its two round corners lose.
    let r = 16.0f64 / 3.0;
    near(area(&p.bag), 17.5 * 16.0 - 2.0 * r * r * (1.0 - std::f64::consts::FRAC_PI_4), 0.02);
    // The opening runs from the start in the direction asked for.
    let middle = p.welts.nodes[0].p.midpoint(p.welts.nodes[3].p);
    assert!(middle.distance(start) < 1e-9);
    near(length(&p.opening[0]), 11.5, 1e-9);
    // Turned flat, the bag is as wide and deep as measured.
    let flat = upright(&p.bag, along).to_path().bounding_box();
    near(flat.width(), 17.5, 1e-6);
    near(flat.height(), 16.0, 1e-6);
}

#[test]
fn the_bag_hangs_on_the_side_asked_for() {
    let m = Measures::default();
    let along = Vec2::new(1.0, 0.0);
    let down = welt_pocket(Point::ZERO, along, false, &m).unwrap().bag.to_path().bounding_box();
    let up = welt_pocket(Point::ZERO, along, true, &m).unwrap().bag.to_path().bounding_box();
    assert!(down.y1 > 15.9 && down.y0 > -1e-9 && up.y0 < -15.9 && up.y1 < 1e-9);
}

#[test]
fn a_measure_of_nothing_is_refused() {
    let m = Measures { length: 0.0, ..Measures::default() };
    assert_eq!(welt_pocket(Point::ZERO, Vec2::new(1.0, 0.0), false, &m), Err(PocketError::Measures));
    assert_eq!(welt_pocket(Point::ZERO, Vec2::ZERO, false, &Measures::default()), Err(PocketError::Measures));
}

/// Every kind of pocket on invented pieces.
#[path = "pocket/kinds.rs"]
mod kinds;

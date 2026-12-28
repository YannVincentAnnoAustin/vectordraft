//! Two seams beside each other, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::compare::{CompareError, Match, Strand, compare, length, place};
use schnitt_kern::seam::Stretch;
use schnitt_kern::{Line, Node};

/// A block with a level upper edge from x = 0 to `wide`, with a dart 3 wide at `dart`.
fn block(wide: f64, dart: Option<f64>) -> (Line, Stretch) {
    let mut points = vec![(0.0, 0.0)];
    if let Some(x) = dart {
        points.extend([(x, 0.0), (x + 1.5, 12.0), (x + 3.0, 0.0)]);
    }
    points.push((wide, 0.0));
    let to = points.len() - 1;
    points.extend([(wide, 30.0), (0.0, 30.0)]);
    (Line::polygon(points), Stretch { from: 0, to })
}

fn strand((outline, stretch): (Line, Stretch), back: bool, notches: &[f64]) -> Strand {
    Strand { outline, stretch, back, notches: notches.iter().map(|x| Point::new(*x, 0.0)).collect() }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[test]
fn a_dart_on_the_way_counts_as_closed_and_notches_beyond_it_come_nearer() {
    // 20 without the dart.
    let a = [strand(block(23.0, Some(8.0)), false, &[5.0, 8.0, 11.0, 18.0])];
    let b = [strand(block(12.0, None), false, &[5.0]), strand(block(7.0, None), false, &[2.5])];
    let made = compare(&a, &b, Match::Length).unwrap();
    let [first, second] = &made.sides;
    near(first.length, 20.0);
    near(second.length, 19.0);
    near(made.difference, 1.0);
    near(made.percent, 100.0 / 19.0);
    assert_eq!(second.strands, vec![12.0, 7.0]);
    // Both ends of the dart's mouth are one place.
    assert_eq!(first.marks.iter().map(|m| m.at.along.round()).collect::<Vec<_>>(), [5.0, 8.0, 15.0]);
    assert_eq!(first.gaps.iter().map(|g| g.round()).collect::<Vec<_>>(), [5.0, 3.0, 7.0, 5.0]);
    near(first.gaps.iter().sum::<f64>(), first.length);
    // The last one meets the second piece 3 from its start, half a centimetre before its notch.
    let last = first.marks[2];
    let meets = last.meets.unwrap();
    assert_eq!(meets.strand, 1);
    near(meets.p.x, 3.0);
    let (which, off) = last.notch.unwrap();
    assert_eq!(which, 1);
    near(off, -0.5);
    near(length(&b).unwrap(), 19.0);
}

#[test]
fn run_backwards_the_start_is_the_other_end() {
    let a = [strand(block(20.0, None), true, &[5.0])];
    let b = [strand(block(20.0, Some(4.0)), false, &[18.0])];
    let made = compare(&a, &b, Match::Length).unwrap();
    near(made.sides[0].marks[0].at.along, 15.0);
    // 15 along the other side is 18 with the dart's mouth.
    near(made.sides[0].marks[0].meets.unwrap().p.x, 18.0);
    near(made.sides[0].marks[0].notch.unwrap().1, 0.0);
    near(made.sides[1].marks[0].meets.unwrap().p.x, 5.0);
}

#[test]
fn a_longer_side_is_spread_evenly_or_left_over_at_the_end() {
    let a = [strand(block(22.0, None), false, &[11.0, 21.5])];
    let b = [strand(block(20.0, None), false, &[10.0])];
    let even = compare(&a, &b, Match::Share).unwrap();
    near(even.sides[0].marks[0].meets.unwrap().along, 10.0);
    near(even.sides[1].marks[0].meets.unwrap().along, 11.0);
    let left = compare(&a, &b, Match::Length).unwrap();
    assert!(left.sides[0].marks[1].meets.is_none() && left.sides[0].marks[0].meets.is_some());
}

#[test]
fn places_on_curves_are_found_by_length() {
    let outline = Line {
        nodes: vec![Node::new((0.0, 0.0), (0.0, 0.0), (6.0, -9.0)), Node::new((20.0, 0.0), (17.0, 8.0), (20.0, 0.0)), Node::corner((10.0, 40.0))],
        closed: true,
    };
    let whole = [Strand { outline: outline.clone(), stretch: Stretch { from: 0, to: 1 }, back: false, notches: vec![] }];
    let long = length(&whole).unwrap();
    let half = place(&whole, 0.5 * long).unwrap().unwrap();
    let back = [Strand { back: true, notches: vec![half.p], ..whole[0].clone() }];
    let made = compare(&back, &whole, Match::Length).unwrap();
    assert!((made.sides[0].marks[0].at.along - 0.5 * long).abs() < 1e-5);
    assert!(made.difference.abs() < 1e-9);
    assert_eq!(place(&whole, long + 1.0).unwrap(), None);
    assert_eq!(compare(&[], &whole, Match::Length), Err(CompareError::NoSeam));
    let none = Strand { stretch: Stretch { from: 0, to: 0 }, outline: Line::polyline([(0.0, 0.0), (1.0, 0.0)]), back: false, notches: vec![] };
    assert_eq!(length(&[none]), Err(CompareError::NoLength));
}

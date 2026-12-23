//! Laying pieces out on paper and cloth, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Shape, Vec2};
use proptest::prelude::*;
use schnitt_kern::lay::{CELL, LayError, Layout, Sheet, Turns, free_spots, lay_out};
use schnitt_kern::{Line, sample};

const A0: Sheet = Sheet { width: 84.1, length: Some(118.9), margin: 1.0, gap: 0.5 };

fn rect(w: f64, h: f64) -> Line {
    Line::polygon([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])
}

/// Everything lies on its sheet, inside the margin, and at least the gap apart.
fn check(all: &[(Line, Turns)], sheet: &Sheet, l: &Layout) {
    assert_eq!(l.placed.len() + l.too_large.len(), all.len());
    let laid: Vec<(usize, Line)> = l.placed.iter().map(|p| (p.sheet, all[p.piece].0.turned(p.by))).collect();
    for (k, line) in &laid {
        let b = line.to_path().bounding_box();
        let length = l.lengths[*k];
        let m = sheet.margin - 1e-6;
        assert!(b.x0 >= m && b.y0 >= m && b.x1 <= sheet.width - m && b.y1 <= length - m, "{b:?} on {length}");
    }
    for (i, (k, a)) in laid.iter().enumerate() {
        for (_, b) in laid.iter().skip(i + 1).filter(|(j, _)| j == k) {
            for (a, b) in [(a, b), (b, a)] {
                let inside = b.to_path();
                for p in a.iter_segments().flat_map(|s| (0..40).map(move |t| s.eval(f64::from(t) / 40.0))) {
                    assert_eq!(inside.winding(p), 0, "{p:?} lies on another piece");
                    let d = b.nearest(p).unwrap().distance;
                    assert!(d >= sheet.gap - 1e-6, "{d} apart");
                }
            }
        }
    }
}

#[test]
fn pieces_lie_close_and_never_on_each_other() {
    let front = sample::front().0.outline;
    let all: Vec<(Line, Turns)> =
        (0..5).map(|_| (front.clone(), Turns::Half)).chain((0..5).map(|k| (rect(8.0 + f64::from(k), 20.0), Turns::Quarter))).collect();
    let l = lay_out(&all, &A0).unwrap();
    check(&all, &A0, &l);
    assert_eq!(l.lengths, [118.9]);
    // On a roll they need no more length than on the sheet.
    let roll = Sheet { length: None, ..A0 };
    let l = lay_out(&all, &roll).unwrap();
    check(&all, &roll, &l);
    assert!(l.lengths.len() == 1 && l.lengths[0] < 118.9, "{:?}", l.lengths);
}

#[test]
fn what_does_not_fit_goes_on_another_sheet_or_is_named() {
    let all = vec![(rect(60.0, 100.0), Turns::Half), (rect(60.0, 100.0), Turns::Half), (rect(90.0, 130.0), Turns::Quarter)];
    let l = lay_out(&all, &A0).unwrap();
    check(&all, &A0, &l);
    assert_eq!((l.lengths.len(), l.too_large), (2, vec![2]));
    // A wide piece fits when it may be turned by a quarter.
    let wide = |t| lay_out(&[(rect(110.0, 60.0), t)], &A0).unwrap().too_large.len();
    assert_eq!((wide(Turns::Quarter), wide(Turns::Half)), (0, 1));
}

#[test]
fn a_piece_as_large_as_the_sheet_fits() {
    let all = vec![(rect(82.1, 116.9), Turns::Never)];
    let l = lay_out(&all, &A0).unwrap();
    assert_eq!(l.placed.len(), 1);
    let sizes = [(29.7, 42.0), (42.0, 59.4), (59.4, 84.1)];
    for (w, h) in sizes {
        let sheet = Sheet { width: w, length: Some(h), margin: 0.0, gap: 0.0 };
        let l = lay_out(&[(rect(w, h), Turns::Never)], &sheet).unwrap();
        assert_eq!(l.placed.len(), 1, "{w} x {h}");
    }
}

/// The check square found on every sheet touches no piece; where none has room there is none.
#[test]
fn a_check_square_goes_where_there_is_room() {
    let sizes = [Vec2::new(10.0, 10.0), Vec2::new(10.0, 1.0)];
    let front = sample::front().0.outline;
    let all: Vec<(Line, Turns)> = (0..6).map(|_| (front.clone(), Turns::Quarter)).collect();
    for sheet in [A0, Sheet { length: None, ..A0 }, Sheet { width: 42.0, length: Some(59.4), ..A0 }] {
        let mut l = lay_out(&all, &sheet).unwrap();
        let spots = free_spots(&all, &mut l, &sheet, &sizes);
        assert_eq!(spots.len(), l.lengths.len());
        // The square as one more piece keeps to the rules of all others.
        let (mut with, mut placed) = (all.clone(), l.clone());
        for (k, spot) in spots.iter().enumerate() {
            let (size, at) = spot.unwrap();
            placed.placed.push(schnitt_kern::lay::Placed { piece: with.len(), sheet: k, by: kurbo::Affine::translate(at.to_vec2()) });
            with.push((rect(sizes[size].x, sizes[size].y), Turns::Never));
        }
        check(&with, &sheet, &placed);
    }
    // A sheet that a piece fills but for a strip takes the smaller mark, a full one none.
    for (h, wanted) in [(38.0, Some(1)), (40.0, None)] {
        let sheet = Sheet { width: 29.7, length: Some(42.0), ..A0 };
        let all = [(rect(27.7, h), Turns::Never)];
        let mut l = lay_out(&all, &sheet).unwrap();
        assert_eq!(free_spots(&all, &mut l, &sheet, &sizes)[0].map(|s| s.0), wanted);
    }
}

#[test]
fn bad_sheets_are_refused() {
    let none = |s: Sheet| lay_out(&[], &s).unwrap_err();
    assert_eq!(none(Sheet { width: 0.0, ..A0 }), LayError::BadSheet);
    assert_eq!(none(Sheet { margin: 60.0, ..A0 }), LayError::BadSheet);
    assert_eq!(none(Sheet { width: f64::NAN, ..A0 }), LayError::BadSheet);
    assert_eq!(lay_out(&[], &A0).unwrap(), Layout::default());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn any_pieces_stay_apart(
        shapes in prop::collection::vec((prop::collection::vec(3.0f64..25.0, 3..9), 0usize..3), 1..12),
        gap in 0.0f64..1.5,
        width in 60.0f64..140.0,
        roll in any::<bool>(),
    ) {
        // Star shapes around a point, hollow ones too.
        let star = |r: &Vec<f64>| Line::polygon(r.iter().enumerate().map(|(i, r)| {
            let a = i as f64 / 1.0 * std::f64::consts::TAU / 9.0f64.max(3.0);
            (r * a.cos(), r * a.sin())
        }));
        let all: Vec<(Line, Turns)> = shapes.iter().map(|(r, t)| (star(r), [Turns::Never, Turns::Half, Turns::Quarter][*t])).collect();
        let sheet = Sheet { width, length: (!roll).then_some(118.9), margin: 1.0, gap };
        let l = lay_out(&all, &sheet).unwrap();
        check(&all, &sheet, &l);
        prop_assert!(l.too_large.is_empty());
        prop_assert!(CELL > 0.0);
    }
}

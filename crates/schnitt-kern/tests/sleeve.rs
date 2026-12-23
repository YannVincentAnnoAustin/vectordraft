//! The set-in sleeve, on an invented armhole.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::measure::{is_corner, length, seams};
use schnitt_kern::shape::{Line, Node, inside};
use schnitt_kern::sleeve::{Measures, Sleeve, SleeveError, sleeve};

/// The front armhole, from the shoulder down to the side seam at its right.
fn front() -> Line {
    Line {
        nodes: vec![
            Node::new((1.6, 0.0), (1.6, 0.0), (0.4, 4.0)),
            Node { smooth: true, ..Node::new((0.0, 10.5), (0.0, 7.0), (0.0, 14.2)) },
            Node::new((5.2, 16.6), (2.0, 16.6), (5.2, 16.6)),
        ],
        closed: false,
    }
}

/// The back one, with the side seam at its left.
fn back() -> Line {
    Line {
        nodes: vec![
            Node::new((-1.2, 0.0), (-1.2, 0.0), (-0.2, 4.0)),
            Node { smooth: true, ..Node::new((0.0, 11.0), (0.1, 7.0), (-0.1, 15.0)) },
            Node::new((-6.3, 17.9), (-3.0, 17.9), (-6.3, 17.9)),
        ],
        closed: false,
    }
}

fn made(m: Measures) -> Sleeve {
    sleeve(&front(), &back(), &m).unwrap()
}

#[test]
fn it_belongs_to_the_armhole() {
    let s = made(Measures::default());
    let c = s.check;
    assert!((c.round - length(&front()) - length(&back())).abs() < 1e-9);
    assert!((c.high - 34.5).abs() < 0.01 && (c.across - 11.5).abs() < 0.05, "{c:?}");
    println!("{c:?}");
    // The rules a good sleeve keeps: 4 to 6 cm wider than the armhole, the cap 1.5 to 3.5 cm lower
    // than the sleeve is wide, and 6 to 12 % more to go into the armhole.
    assert!((4.0..=6.0).contains(&(c.width - c.across)), "{c:?}");
    assert!((1.5..=3.5).contains(&(c.width - c.cap)), "{c:?}");
    assert!((0.06..=0.12).contains(&(c.ease / c.round)), "{c:?}");
    assert!((0.0..3.0).contains(&(2.0 * c.width - c.arm)), "{c:?}");
}

#[test]
fn length_hem_and_dart_are_as_asked() {
    let s = made(Measures { length: 58.0, hem: 24.0, ..Measures::default() });
    let b = kurbo::Shape::bounding_box(&s.piece.outline.to_path());
    let hem = s.piece.inner[1].nodes.last().unwrap().p;
    let crown = s.marks[1].at;
    assert!((s.check.hem - 24.0).abs() < 1e-9);
    assert!((b.y0 - crown.y).abs() < 1e-6, "the crown is the highest place");
    // The back end of the hem is the full length below it, the front end 2 cm less.
    assert!((hem.y - crown.y - 56.0).abs() < 1e-9);
    assert_eq!(schnitt_kern::allowance::darts(&s.piece.outline).len(), 1);
    // Both legs of the elbow dart are equally long.
    let n = &s.piece.outline.nodes;
    let tip = s.piece.inner[2].nodes[1].p;
    let i = n.iter().position(|n| n.p == tip).unwrap();
    assert!((n[i - 1].p.distance(tip) - n[i + 1].p.distance(tip)).abs() < 1e-9);
}

#[test]
fn without_a_dart_the_hem_comes_out_by_itself() {
    let s = made(Measures { dart: false, ..Measures::default() });
    assert!(schnitt_kern::allowance::darts(&s.piece.outline).is_empty());
    assert!(s.check.hem > 24.0 && s.check.hem < 2.0 * s.check.width, "{:?}", s.check);
    assert!(s.check.stretch.abs() < 0.5, "{:?}", s.check);
    // Cap, two sides, hem.
    assert_eq!(seams(&s.piece.outline).len(), 4);
}

#[test]
fn the_cap_is_one_seam_and_carries_the_armhole_s_own_curve() {
    let s = made(Measures::default());
    let all = seams(&s.piece.outline);
    let cap = all.iter().map(|x| x.length).fold(0.0, f64::max);
    assert!(all.iter().any(|x| (x.length - s.check.round - s.check.ease).abs() < 1e-6), "{all:?}");
    assert!(cap > 0.0);
    // From the front mark down, sleeve and armhole are equally long.
    let mark = s.piece.outline.nodes.iter().position(|n| n.p.distance(s.marks[0].at) < 1e-9).unwrap();
    assert!(!is_corner(&s.piece.outline, mark));
    let below = Line { nodes: s.piece.outline.nodes[..=mark].to_vec(), closed: false };
    let near = front().nearest(s.on_front).unwrap();
    assert!(near.distance < 1e-9 && (16.6 - s.on_front.y - 0.25 * s.check.across).abs() < 1e-6);
    let mut rest = front();
    let i = rest.insert(near.seg, near.t).unwrap();
    rest.nodes.drain(..i);
    assert!((length(&below) - length(&rest)).abs() < 1e-6, "{} {}", length(&below), length(&rest));
    // And from the back mark there is half a centimetre to spare.
    assert!((17.9 - s.on_back.y - 0.25 * 17.9).abs() < 1e-6);
}

#[test]
fn marks_and_lines_lie_on_the_sleeve() {
    for dart in [true, false] {
        let s = made(Measures { dart, ..Measures::default() });
        assert_eq!(s.marks.len(), 7);
        for m in &s.marks {
            assert!(s.piece.outline.nearest(m.at).unwrap().distance < 1e-3, "{m:?}");
        }
        let path = s.piece.outline.to_path();
        for l in &s.piece.inner {
            for c in l.iter_segments() {
                let middle = c.p0.midpoint(c.p3);
                assert!(inside(&path, middle), "{middle:?}");
            }
        }
    }
}

#[test]
fn it_does_not_matter_how_the_pieces_lie() {
    let turned = |l: &Line| {
        let nodes = l.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect();
        Line { nodes, closed: false }.turned(kurbo::Affine::new([-1.0, 0.0, 0.0, 1.0, 40.0, 7.0]))
    };
    let (a, b) = (made(Measures::default()), sleeve(&turned(&front()), &turned(&back()), &Measures::default()).unwrap());
    assert!((a.check.ease - b.check.ease).abs() < 1e-9 && (a.check.width - b.check.width).abs() < 1e-9);
    assert!((b.on_front - Point::new(40.0 - a.on_front.x, a.on_front.y + 7.0)).hypot() < 1e-6);
}

#[test]
fn a_flatter_cap_makes_the_sleeve_wider_and_less_length_takes_ease_off() {
    let usual = made(Measures::default()).check;
    let flat = made(Measures { lower: 1.5, ..Measures::default() }).check;
    assert!(flat.width > usual.width && flat.cap < usual.cap);
    let full = made(Measures { less: 0.0, ..Measures::default() }).check;
    assert!(full.ease > usual.ease + 0.5 && full.width > usual.width);
}

#[test]
fn what_is_no_armhole_or_no_sleeve_is_refused() {
    let m = Measures::default();
    let straight = Line::polyline([(0.0, 0.0), (0.0, 20.0)]);
    let shoulder = Line::polyline([(0.0, 0.0), (12.0, 4.0)]);
    for bad in [&straight, &shoulder] {
        assert_eq!(sleeve(bad, &back(), &m), Err(SleeveError::NoArmhole));
        assert_eq!(sleeve(&front(), bad, &m), Err(SleeveError::NoArmhole));
    }
    for (m, why) in [
        (Measures { length: 20.0, ..m }, SleeveError::TooShort),
        (Measures { hem: 40.0, ..m }, SleeveError::HemTooWide),
        (Measures { hem: 3.0, ..m }, SleeveError::NoSleeve),
        (Measures { hem: f64::NAN, ..m }, SleeveError::NoSleeve),
        (Measures { less: 15.0, ..m }, SleeveError::NoSleeve),
        (Measures { lower: 14.0, ..m }, SleeveError::NoSleeve),
    ] {
        assert_eq!(sleeve(&front(), &back(), &m).unwrap_err(), why, "{m:?}");
    }
    // Without the dart the hem's width does not matter.
    assert!(sleeve(&front(), &back(), &Measures { hem: 40.0, dart: false, ..m }).is_ok());
}

#[test]
fn an_armhole_of_many_short_pieces_makes_the_same_sleeve() {
    let pieces = |l: &Line, n: usize| {
        let places = l.iter_segments().flat_map(|c| (0..n).map(move |k| kurbo::ParamCurve::eval(&c, k as f64 / n as f64))).collect::<Vec<_>>();
        Line::polyline(places.into_iter().chain([l.nodes.last().unwrap().p]))
    };
    for n in [20, 40] {
        let s = sleeve(&pieces(&front(), n), &pieces(&back(), n), &Measures::default()).unwrap();
        assert!((s.check.ease - made(Measures::default()).check.ease).abs() < 0.1);
        let cap = s.check.round + s.check.ease;
        assert!(seams(&s.piece.outline).iter().any(|x| (x.length - cap).abs() < 1e-6), "{n}: the cap is one seam");
    }
}

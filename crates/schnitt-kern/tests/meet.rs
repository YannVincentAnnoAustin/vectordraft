//! Where curves meet lines, against curves whose place is known.

#![allow(clippy::unwrap_used)]

use kurbo::{BezPath, CubicBez, Line, ParamCurve, ParamCurveNearest, Point, Shape, Vec2};
use schnitt_kern::meet::{hits, winding};

/// The same numbers every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn point(&mut self) -> Point {
        Point::new(40.0 * self.next(), 40.0 * self.next())
    }

    /// A free curve, or an even one: its handles at a third of its length and equally far beside it.
    fn curve(&mut self, even: bool) -> CubicBez {
        let (a, b) = (self.point(), self.point());
        let v = b - a;
        let beside = Vec2::new(-v.y, v.x) * (0.4 * (self.next() - 0.5));
        if even { CubicBez::new(a, a + v / 3.0 + beside, b - v / 3.0 + beside, b) } else { CubicBez::new(a, self.point(), self.point(), b) }
    }
}

#[test]
fn a_line_through_a_place_on_the_curve_meets_it_there() {
    let mut dice = Dice(7);
    for even in [true, false] {
        for _ in 0..20_000 {
            let c = dice.curve(even);
            let on = c.eval(dice.next());
            let along = (dice.point() - on).normalize();
            let line = Line::new(on - along * 200.0, on + along * 200.0);
            let found = hits(&c, line);
            assert!(!found.is_empty() && found.len() <= 3);
            for h in &found {
                assert!(line.eval(h.on_line).distance(c.eval(h.on_curve)) < 1e-9);
                assert!(c.nearest(line.eval(h.on_line), 1e-12).distance_sq.sqrt() < 1e-6);
            }
            assert!(found.iter().any(|h| line.eval(h.on_line).distance(on) < 1e-5), "{c:?} {on:?}");
        }
    }
}

#[test]
fn inside_is_what_an_outline_of_many_short_pieces_says() {
    let mut dice = Dice(11);
    for even in [true, false] {
        for _ in 0..300 {
            let (a, b) = (dice.curve(even), dice.curve(even));
            let mut path = BezPath::new();
            path.move_to(a.p0);
            path.curve_to(a.p1, a.p2, a.p3);
            path.line_to(b.p0);
            path.curve_to(b.p1, b.p2, b.p3);
            path.close_path();
            let mut flat = BezPath::new();
            flat.move_to(a.p0);
            for c in [a, b] {
                (0..=400).for_each(|k| flat.line_to(c.eval(f64::from(k) / 400.0)));
            }
            flat.close_path();
            for _ in 0..40 {
                let p = dice.point();
                let near = path.segments().map(|s| s.nearest(p, 1e-9).distance_sq.sqrt()).fold(f64::MAX, f64::min);
                if near > 0.02 {
                    assert_eq!(winding(&path, p), flat.winding(p), "{path:?} {p:?}");
                }
            }
        }
    }
}

#[test]
fn a_ray_through_a_corner_counts_once() {
    let square = BezPath::from_svg("M0,0 L10,0 L10,10 L5,5 L0,10 Z").unwrap();
    for (p, is_in) in [
        ((8.0, 5.0), true),
        ((12.0, 5.0), false),
        ((5.0, 0.5), true),
        ((12.0, 0.0), false),
        ((12.0, 10.0), false),
        ((5.0, 8.0), false),
        ((-1.0, 5.0), false),
    ] {
        assert_eq!(winding(&square, p.into()) != 0, is_in, "{p:?}");
    }
}

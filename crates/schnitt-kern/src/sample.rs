//! An invented piece to try the tools on. Its shape is made up; it is no real pattern.

use kurbo::{Affine, Point};

use crate::shape::{Line, Node, Piece};

/// The dart's opening (degrees).
pub const DART_DEGREES: f64 = 14.0;
/// The dart's tip (cm).
pub const TIP: Point = Point::new(10.5, 25.0);

/// A front from the centre front to the side, with a shoulder dart, a bust line, a waist line and
/// a control square of 10 × 10 cm, and the lines' names. In centimetres, y pointing down.
pub fn front() -> (Piece, [&'static str; 3]) {
    let mouth = Point::new(11.0, 1.6);
    let second = Affine::rotate_about(DART_DEGREES.to_radians(), TIP) * mouth;
    let shoulder = second + (8.2, 3.6);
    let end = shoulder + (2.2, 16.5);
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::corner(mouth),
            Node::corner(TIP),
            Node::corner(second),
            Node::new(shoulder, shoulder, shoulder + (-2.6, 6.5)),
            Node::new(end, shoulder + (-2.2, 14.0), end),
            Node::corner((end.x - 1.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    let side = |y: f64| end.x - (y - end.y) / (43.0 - end.y);
    let level = |y: f64| Line::polyline([(0.0, y), (side(y), y)]);
    let square = Line::polygon([(1.0, 27.0), (11.0, 27.0), (11.0, 37.0), (1.0, 37.0)]);
    (Piece { outline, inner: vec![level(TIP.y), level(40.0), square] }, ["Brustlinie", "Taillenlinie", "Quadrat 10 × 10 cm"])
}

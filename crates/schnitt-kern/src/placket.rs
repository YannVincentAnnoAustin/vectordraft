//! The button stand: the piece goes on past its centre front by the overlap, and its facing is cut
//! in one with it, mirrored at the fold.

use kurbo::{Affine, Point, Vec2};

use crate::facing::{Facing, FacingError, part_with, run_through};
use crate::measure::{Bend, Seam, bend_of, place_on, seams};
use crate::shape::{Line, Node, Piece, STRAIGHT, bend, crosses_itself};

/// How far a buttonhole reaches past the centre front towards the edge (cm).
const PAST: f64 = 0.2;
/// The size of the cross where a button is sewn on (cm).
const CROSS: f64 = 0.6;
/// A button is no nearer to the lower edge than this (cm).
const LEAST: f64 = 1.0;
/// A seam that goes up by more than this belongs to the neck (cm).
const RISES: f64 = 0.3;
/// How much of the centre front the facing takes to get from the shoulder to its width.
const SWING: f64 = 0.4;

/// The measures (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// How far the piece goes on past the centre front; 0 for an edge at the centre front.
    pub overlap: f64,
    /// The facing's width from the centre front; 0 for none.
    pub facing: f64,
    /// How much of the shoulder the facing takes; 0 lets it run straight up to the neck.
    pub shoulder: f64,
    /// The facing is cut in one with the piece, else as a piece of its own.
    pub attached: bool,
    pub buttons: usize,
    /// How far the first button is from the upper end of the centre front.
    pub first: f64,
    pub spacing: f64,
    /// The length of a buttonhole; 0 for none.
    pub hole: f64,
}

impl Default for Measures {
    fn default() -> Self {
        Self { overlap: 1.5, facing: 7.0, shoulder: 2.0, attached: true, buttons: 5, first: 1.5, spacing: 8.0, hole: 2.0 }
    }
}

/// Why there is no button stand.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum PlacketError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The centre front must be a straight seam")]
    NotStraight,
    #[error(
        "This edge is not straight: it bends most {:.1} cm from its upper end. Move the point there until the edge is straight, or divide the piece there",
        .0.from_top
    )]
    Bends(Bend),
    #[error("The facing does not fit on the piece")]
    NoFacing,
}

impl From<FacingError> for PlacketError {
    fn from(_: FacingError) -> Self {
        Self::NoFacing
    }
}

/// A piece with a button stand. The lines drawn on the piece stay as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Placket {
    pub outline: Line,
    /// For each segment of the outline, the piece's segment it continues, lies on or mirrors.
    pub segments: Vec<Option<usize>>,
    pub centre: Line,
    /// Where the facing is folded under; none when it is a piece of its own, or without overlap.
    pub fold: Option<Line>,
    /// The facing as a piece of its own, where it lies on the piece.
    pub facing: Option<Facing>,
    /// The crosses of the buttons, two strokes each.
    pub crosses: Vec<Line>,
    pub holes: Vec<Line>,
}

/// Give `piece` a button stand at its straight seam number `seam`, the centre front. The upper end is
/// the one farther up on the page (y points down).
pub fn placket(piece: &Piece, seam: usize, m: &Measures) -> Result<Placket, PlacketError> {
    let old = &piece.outline;
    let all = seams(old);
    let Some(s) = all.get(seam).filter(|_| old.closed && all.len() > 1) else { return Err(PlacketError::NoOutline) };
    let (a, b, n) = (s.start, s.end, old.nodes.len());
    let count = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
    let along = b - a;
    let length = along.hypot();
    let off = |p: Point| along.cross(p - a) / length.max(STRAIGHT);
    let straight = (0..count).filter_map(|k| old.segment((s.from + k) % n)).all(|c| bend(&c) <= STRAIGHT && off(c.p3).abs() <= STRAIGHT);
    if length < 10.0 * STRAIGHT || !straight {
        return Err(bend_of(old, s).map_or(PlacketError::NotStraight, PlacketError::Bends));
    }
    let along = along / length;
    // Away from the piece.
    let out = if old.signed_area() > 0.0 { Vec2::new(along.y, -along.x) } else { Vec2::new(-along.y, along.x) };
    let by = m.overlap.max(0.0) * out;

    // The outline from the seam's end round to its start, and on to the new edge, which closes it.
    let mut nodes: Vec<Node> = (0..=n - count).filter_map(|k| old.nodes.get((s.to + k) % n).copied()).collect();
    let mut segments: Vec<Option<usize>> = (0..n - count).map(|k| Some((s.to + k) % n)).collect();
    if let Some(first) = nodes.first_mut() {
        *first = first.without_in();
    }
    if let Some(last) = nodes.last_mut() {
        *last = last.without_out();
    }
    if m.overlap > 0.0 {
        nodes.insert(0, Node::corner(b + by));
        nodes.push(Node::corner(a + by));
        segments.insert(0, Some(s.to % n));
        segments.push(Some((s.from + n - 1) % n));
    }
    segments.push(Some(s.from));
    let wide = Piece { outline: Line { nodes, closed: true }, inner: vec![] };

    let (top, down) = if a.y <= b.y { (a, along) } else { (b, -along) };
    let facing = (m.facing > 0.0).then(|| {
        let shoulder = (m.shoulder > 0.0).then(|| {
            let at_start = top == a;
            let seam = shoulder_of(&all, seam, at_start)?;
            let d = m.shoulder.min(0.9 * seam.length);
            Some(place_on(old, seam, if at_start { seam.length - d } else { d }))
        });
        let shoulder = shoulder.flatten();
        let edge = facing_edge(&wide.outline, (top, down, length), out, m.facing, shoulder)?;
        // It must come from the shoulder, not from the neck on its way.
        if shoulder.is_some_and(|s| edge.nodes.iter().all(|n| n.p.distance(s) > 1e-3)) {
            return None;
        }
        part_with(&wide, &edge, a.midpoint(b) + by).ok()
    });
    let facing = match facing {
        Some(None) => return Err(PlacketError::NoFacing),
        Some(made) => made,
        None => None,
    };
    let mut outline = wide.outline;
    let attached = facing.as_ref().filter(|_| m.attached);
    if let Some(f) = attached {
        let mirror = Affine::reflect(a + by, along);
        let (image, from, [at_b, at_a]) = image(f, a + by, b + by, mirror).ok_or(PlacketError::NoFacing)?;
        // The new edge is the fold now, and the facing's edge goes round to where it began.
        segments.pop();
        segments.extend(from.into_iter().map(|i| i.and_then(|i| segments.get(i).copied().flatten())).collect::<Vec<_>>());
        // A curve that ends on the fold goes on in its mirror image, as long as it is on the facing.
        let bent = |own: Point, p: Point, h: Point| if h == p { own } else { mirror * h };
        if let Some(k) = outline.nodes.first_mut() {
            k.h_in = bent(k.p, at_b.p, at_b.h_out);
        }
        if let Some(k) = outline.nodes.last_mut() {
            k.h_out = bent(k.p, at_a.p, at_a.h_in);
        }
        outline.nodes.extend(image);
        if crosses_itself(&outline) {
            return Err(PlacketError::NoFacing);
        }
    }
    let cut_in_one = attached.is_some();
    let fold = (cut_in_one && m.overlap > 0.0).then(|| Line::polyline([a + by, b + by]));

    let places: Vec<Point> =
        (0..m.buttons).map(|k| m.first + k as f64 * m.spacing.max(0.1)).take_while(|d| *d <= length - LEAST).map(|d| top + d * down).collect();
    let stroke = |p: Point, v: Vec2| Line::polyline([p - 0.5 * CROSS * v, p + 0.5 * CROSS * v]);
    let crosses = places.iter().flat_map(|p| [stroke(*p, out), stroke(*p, down)]).collect();
    let hole = |p: &Point| Line::polyline([*p + PAST.min(m.overlap) * out, *p + (PAST.min(m.overlap) - m.hole) * out]);
    let holes = if m.hole > 0.0 { places.iter().map(hole).collect() } else { vec![] };
    let facing = facing.filter(|_| !cut_in_one);
    Ok(Placket { outline, segments, centre: Line::polyline([a, b]), fold, facing, crosses, holes })
}

/// The shoulder: the first seam past the top of the neck, which may have corners itself. Without a
/// neck that rises, the seam after the one beside the centre front number `seam`.
fn shoulder_of(all: &[Seam], seam: usize, at_start: bool) -> Option<&Seam> {
    let n = all.len();
    let beside = |k: usize| all.get(if at_start { (seam + n - k % n) % n } else { (seam + k) % n });
    let rise = |s: &Seam| if at_start { s.end.y - s.start.y } else { s.start.y - s.end.y };
    let mut risen = false;
    for k in 1..n {
        let s = beside(k)?;
        if rise(s) > RISES {
            risen = true;
        } else if risen && rise(s) < 0.0 {
            return Some(s);
        } else if risen {
            break;
        }
    }
    beside(2)
}

/// The facing's inner edge on the piece: from the shoulder in a gentle curve to `width` beside the
/// centre front, and down parallel to it.
fn facing_edge(outline: &Line, (top, down, length): (Point, Vec2, f64), out: Vec2, width: f64, shoulder: Option<Point>) -> Option<Line> {
    let beyond = 200.0;
    let swing = top + SWING * length * down - width * out;
    let end = Node::corner(swing + beyond * down);
    let nodes = match shoulder {
        Some(s) => {
            let reach = 0.4 * (swing - s).dot(down).max(0.0);
            vec![Node::new(s, s, s + reach * down), Node::new(swing, swing - reach * down, swing), end]
        }
        None => vec![Node::corner(swing - beyond * down), Node::corner(swing), end],
    };
    run_through(outline, &Line { nodes, closed: false }, swing)
}

/// Points, the segment each edge between them mirrors, and the facing's own two points at the fold.
type Image = (Vec<Node>, Vec<Option<usize>>, [Node; 2]);

/// The edge of the facing `f` mirrored, from the fold's start `a` round to its end `b`, without these
/// two points; the segment of the wide piece that each of its segments mirrors; and the facing's own
/// points at `b` and `a`.
fn image(f: &Facing, a: Point, b: Point, mirror: Affine) -> Option<Image> {
    let nodes = &f.piece.outline.nodes;
    let n = nodes.len();
    let at = |p: Point| nodes.iter().position(|k| k.p.distance(p) < 1e-6);
    let (from, to) = (at(b)?, at(a)?);
    // On the facing the edge runs from the fold's end to its start; mirrored it runs back.
    let steps = (to + n - from) % n;
    let mirrored = |k: &Node| {
        let m = k.turned(mirror);
        Node { h_in: m.h_out, h_out: m.h_in, ..m }
    };
    let between = (1..steps).rev().filter_map(|k| nodes.get((from + k) % n)).map(mirrored).collect();
    let segments = (0..steps).rev().map(|k| f.segments.get((from + k) % n).copied().flatten()).collect();
    Some((between, segments, [*nodes.get(from)?, *nodes.get(to)?]))
}

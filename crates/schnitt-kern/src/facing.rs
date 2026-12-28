//! Facings: a strip along a seam, as wide everywhere, cut as a piece of its own.

use kurbo::{Affine, CubicBez, Point, Vec2};

use crate::allowance::edge::beside;
use crate::allowance::keep::holds;
use crate::cut::{Amount, Cut, EVENED, Side, divide_at};
use crate::measure::{Seam, directions, seam_line, seams};
use crate::over::{Seams, leg_distance};
use crate::shape::{Line, Node, Piece, backwards, crosses_itself, inside};
use crate::split::{SplitError, crossings, split};

/// How far the ends of the inner edge are drawn on to reach the seams beside (cm).
const BEYOND: f64 = 200.0;
/// How near a place on the new edge must be to an old one to come from it (cm).
const ON: f64 = 1e-4;

/// At a corner with more cloth than this the facing ends on the corner's own middle line: the edge
/// run on straight would meet the next seam far away, or not at all.
const WIDE_CORNER: f64 = 150.0;
/// The widths tried for the message that names the widest one that works (cm).
const FINE: f64 = 0.1;

/// Why there is no facing.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum FacingError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The facing is too wide for this seam")]
    TooWide,
    #[error("The line leaves the piece or crosses itself")]
    Crosses,
    /// A dart on the way can't be closed for a facing this wide, only for one of `width` (cm).
    #[error("There is a dart in the way. The facing can be up to {width:.1} cm wide here")]
    DartInWay { width: f64 },
    #[error("There is a dart in the way that cannot be closed here. Turn it to another place first")]
    DartStays,
}

impl From<SplitError> for FacingError {
    fn from(e: SplitError) -> Self {
        match e {
            SplitError::NoOutline => Self::NoOutline,
            SplitError::Crosses | SplitError::AlongEdge => Self::Crosses,
            SplitError::NoLine | SplitError::EndInside => Self::TooWide,
        }
    }
}

/// A facing, where it lies on its piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Facing {
    pub piece: Piece,
    /// The line of the piece that each line comes from.
    pub from: Vec<usize>,
    /// For each segment of the outline, the piece's segment it lies on; none on the inner edge.
    pub segments: Vec<Option<usize>>,
}

/// The facing along seam number `seam` of `piece` (as [`seams`] counts them), `width` wide. It is made
/// as if the darts it runs over were closed, so that it is one piece without them.
pub fn facing(piece: &Piece, seam: usize, width: f64) -> Result<Facing, FacingError> {
    let at = Seams::of(&piece.outline);
    let whole = |i: Option<usize>| i.is_none_or(|i| !on_leg(&piece.outline, &at, i));
    let plain = strip(piece, seam, width);
    if at.is_leg(seam) || !(width.is_finite() && width > 0.0) {
        return plain;
    }
    let beside = [true, false].into_iter().any(|on| at.beyond(seam, on).is_some());
    let failed = match plain {
        Ok(made) if !beside && made.segments.iter().all(|i| whole(*i)) => return Ok(made),
        Ok(_) => FacingError::TooWide,
        Err(e) => e,
    };
    let Some(line) = at.all.get(seam).map(|s| seam_line(&piece.outline, s)) else { return Err(failed) };
    if !at.darts.iter().any(|d| leg_distance(&at, d, &line) < width) {
        return Err(failed);
    }
    if let Some(made) = over_darts(piece, seam, width) {
        return Ok(made);
    }
    // The widest one that works, a millimetre fine.
    let (mut works, mut fails) = (0i32, (width / FINE).ceil() as i32);
    while fails - works > 1 {
        let middle = works + (fails - works) / 2;
        if over_darts(piece, seam, f64::from(middle) * FINE).is_some() { works = middle } else { fails = middle }
    }
    if works > 0 { Err(FacingError::DartInWay { width: f64::from(works) * FINE }) } else { Err(FacingError::DartStays) }
}

/// Is segment `i` of `outline` part of a dart's leg?
fn on_leg(outline: &Line, at: &Seams, i: usize) -> bool {
    at.all.iter().enumerate().any(|(k, s)| at.is_leg(k) && holds(outline, s, i))
}

/// The facing on the piece as it is, without closing darts.
fn strip(piece: &Piece, seam: usize, width: f64) -> Result<Facing, FacingError> {
    let outline = &piece.outline;
    let all = seams(outline);
    let Some(s) = all.get(seam).filter(|_| outline.closed && all.len() > 1) else { return Err(FacingError::NoOutline) };
    let edge = inner_edge(outline, s, width).ok_or(FacingError::TooWide)?;
    // The half that has the middle of the seam on its edge.
    let middle = crate::measure::place_on(outline, s, 0.5 * s.length);
    let made = part_with(piece, &edge, middle)?;
    // The whole seam must be on it, and it must not cross itself.
    let own = made.segments.iter().enumerate().filter(|(_, old)| old.is_some_and(|i| holds(outline, s, i)));
    let long: f64 = own.map(|(i, _)| crate::measure::segment_length(&made.piece.outline, i)).sum();
    if (long - s.length).abs() > 1e-3 || crosses_itself(&made.piece.outline) {
        return Err(FacingError::TooWide);
    }
    Ok(made)
}

/// The facing once every dart in its way is closed. None when one can't be, or the facing still has an
/// edge at a dart.
fn over_darts(piece: &Piece, seam: usize, width: f64) -> Option<Facing> {
    let s = *seams(&piece.outline).get(seam)?;
    let p = crate::measure::place_on(&piece.outline, &s, 0.5 * s.length);
    let mut now = piece.clone();
    // Which line and which segment of the piece each one comes from.
    let mut from: Vec<Option<usize>> = (0..piece.inner.len()).map(Some).collect();
    let mut segments: Vec<Option<usize>> = (0..piece.outline.segments()).map(Some).collect();
    for _ in 0..=Seams::of(&piece.outline).darts.len() {
        let at = Seams::of(&now.outline);
        let seam = at.all.iter().position(|s| now.outline.nearest(p).is_some_and(|n| holds(&now.outline, s, n.seg)))?;
        let line = seam_line(&now.outline, at.all.get(seam)?);
        let Some(dart) = at.darts.iter().find(|d| leg_distance(&at, d, &line) < width) else {
            let made = strip(&now, seam, width).ok()?;
            if made.segments.iter().flatten().any(|i| on_leg(&now.outline, &at, *i)) {
                return None;
            }
            let lines = made.piece.inner.into_iter().zip(made.from).filter_map(|(l, i)| Some((l, from.get(i).copied().flatten()?)));
            let (inner, from) = lines.unzip();
            let segments = made.segments.into_iter().map(|i| i.and_then(|i| segments.get(i).copied().flatten())).collect();
            return Some(Facing { piece: Piece { outline: made.piece.outline, inner }, from, segments });
        };
        let (closed, lines, on) = close(&now, dart.tip, p, (&line, width))?;
        from = lines.into_iter().map(|i| i.and_then(|i| from.get(i).copied().flatten())).collect();
        segments = on.into_iter().map(|i| i.and_then(|i| segments.get(i).copied().flatten())).collect();
        now = closed;
    }
    None
}

/// Which old line or segment each new one comes from.
type Origins = Vec<Option<usize>>;

/// `piece` with the dart at `tip` closed and opened again far away, where it is not in the way of the
/// strip `width` wide along `seam`. The place `p` stays. Also the line and the segment of `piece` that
/// each of the new ones comes from.
fn close(piece: &Piece, tip: Point, p: Point, (seam, width): (&Line, f64)) -> Option<(Piece, Origins, Origins)> {
    let old = &piece.outline;
    let far = |q: Point| seam.nearest(q).map_or(0.0, |n| n.distance);
    if far(tip) <= width {
        return None;
    }
    let places = old.iter_segments().flat_map(|c| [0.0, 0.25, 0.5, 0.75].map(|t| kurbo::ParamCurve::eval(&c, t)));
    let mut places: Vec<(f64, Point)> = places.map(|q| (far(q), q)).filter(|(d, _)| *d > width).collect();
    places.sort_by(|a, b| b.0.total_cmp(&a.0));
    let clear = |q: Point| (1..8).all(|k| far(q.lerp(tip, f64::from(k) / 8.0)) > width);
    places.into_iter().filter(|(_, q)| clear(*q)).find_map(|(_, q)| {
        let cut = Cut::plan(piece, q, tip, ON).ok()?;
        let near = |side: Side| distance(cut.region(side), p);
        let side = if near(Side::A) < near(Side::B) { Side::B } else { Side::A };
        let made = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).ok()?);
        // A step at the seam would be one in the facing, and a corner in its edge.
        if !made.joined || made.step > 0.0 {
            return None;
        }
        let lines = made.inner.iter().map(|i| i.from).collect();
        let on = comes_from_turned(&made.outline, old, made.by);
        Some((made.into_piece(), lines, on))
    })
}

/// Divide `piece` along `edge` and take the part that has `p` on its outline.
pub(crate) fn part_with(piece: &Piece, edge: &Line, p: Point) -> Result<Facing, FacingError> {
    let halves = split(piece, edge, ON)?;
    let half = halves.into_iter().find(|h| h.piece.outline.nearest(p).is_some_and(|n| n.distance < ON)).ok_or(FacingError::TooWide)?;
    let segments = comes_from(&half.piece.outline, &piece.outline);
    Ok(Facing { piece: half.piece, from: half.from, segments })
}

/// For each segment of `new`, the segment of `old` it lies on.
pub(crate) fn comes_from(new: &Line, old: &Line) -> Vec<Option<usize>> {
    let of = |c: CubicBez| {
        let places = [0.3, 0.5, 0.7].map(|t| old.nearest(kurbo::ParamCurve::eval(&c, t)));
        let [_, middle, _] = places;
        places.iter().all(|n| n.is_some_and(|n| n.distance < ON)).then(|| middle.map(|n| n.seg)).flatten()
    };
    new.iter_segments().map(of).collect()
}

/// How far `p` is from the line `path`, squared.
fn distance(path: &kurbo::BezPath, p: Point) -> f64 {
    path.segments().map(|s| kurbo::ParamCurveNearest::nearest(&s, p, 1e-9).distance_sq).fold(f64::INFINITY, f64::min)
}

/// The same where a part of `old` turned `by` and ends of segments may have been evened out.
pub(crate) fn comes_from_turned(new: &Line, old: &Line, by: Affine) -> Vec<Option<usize>> {
    let back = by.inverse();
    let of = |c: CubicBez| {
        let on = |by: Affine| {
            let places = [0.3, 0.5, 0.7].map(|t| old.nearest(by * kurbo::ParamCurve::eval(&c, t)));
            let [_, middle, _] = places;
            (places.iter().map(|n| n.map_or(f64::INFINITY, |n| n.distance)).fold(0.0, f64::max), middle.map(|n| n.seg))
        };
        let (stayed, turned) = (on(Affine::IDENTITY), on(back));
        let near = if turned.0 < stayed.0 { turned } else { stayed };
        near.1.filter(|_| near.0 < EVENED)
    };
    new.iter_segments().map(of).collect()
}

/// The line inside the outline that is `width` from `seam` everywhere and runs from edge to edge.
fn inner_edge(outline: &Line, seam: &Seam, width: f64) -> Option<Line> {
    if !(width.is_finite() && width > 0.0) {
        return None;
    }
    let n = outline.nodes.len();
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    let curves: Vec<CubicBez> = (0..count).filter_map(|k| outline.segment((seam.from + k) % n)).collect();
    // Run backwards, the inside of the piece is on the other side.
    let back = |curves: Vec<CubicBez>| curves.iter().rev().map(|c| CubicBez::new(c.p3, c.p2, c.p1, c.p0)).collect::<Vec<_>>();
    let curves = if outline.signed_area() > 0.0 { back(beside(&back(curves), width)?) } else { beside(&curves, width)? };
    let (first, last) = (curves.first()?, curves.last()?);
    let toward = |from: Point, to: [Point; 3]| to.into_iter().map(|q| q - from).find(|v| v.hypot() > 1e-9).map(Vec2::normalize);
    let back_from = -toward(first.p0, [first.p1, first.p2, first.p3])?;
    let on_from = -toward(last.p3, [last.p2, last.p1, last.p0])?;
    // `curves` may run against the seam.
    let against = first.p0.distance(seam.start) > first.p0.distance(seam.end);
    let (start, end) = if against { (seam.to, seam.from) } else { (seam.from, seam.to) };
    let mut nodes = vec![];
    let mut h_in = first.p0;
    for c in &curves {
        nodes.push(Node::new(c.p0, h_in, c.p1));
        h_in = c.p2;
    }
    nodes.push(Node::new(last.p3, h_in, last.p3));
    let middle = curves.get(curves.len() / 2)?;
    let mut edge = Line { nodes, closed: false };
    for (corner, on) in [(end, on_from), (start, back_from)] {
        edge = ended(outline, edge, corner, on, width)?;
        edge = backwards(&edge);
    }
    run_through(outline, &edge, kurbo::ParamCurve::eval(middle, 0.5))
}

/// `edge` with its end at the outline: at a wide corner on the line that halves it, else run on in
/// the direction `on`.
fn ended(outline: &Line, mut edge: Line, corner: usize, on: Vec2, width: f64) -> Option<Line> {
    let at = edge.nodes.last()?.p;
    let Some((p, middle)) = middle_line(outline, corner) else {
        run_on(&mut edge, at + on * BEYOND);
        return Some(edge);
    };
    let far = (p - at).cross(middle) / on.cross(middle);
    if far < 0.0 {
        // It has passed the middle line already: back to where it met it.
        let ray = Line::polyline([p - middle * (4.0 * width), p + middle * (4.0 * width)]);
        let cuts = crossings(&edge, &ray);
        edge = divide_at(&edge, &cuts).into_iter().next()?;
    } else {
        run_on(&mut edge, at + on * far);
    }
    edge.nodes.push(Node::corner(p));
    Some(edge)
}

/// Run `line` on straight to `to`; one that is straight at its end needs no further point for that.
fn run_on(line: &mut Line, to: Point) {
    let straight = |a: &Node, b: &Node| a.h_out == a.p && b.h_in == b.p;
    if let [.., a, b] = line.nodes.as_mut_slice()
        && straight(a, b)
    {
        *b = Node::corner(to);
    } else {
        line.nodes.push(Node::corner(to));
    }
}

/// The corner at point `i` of the outline and the direction of the line that halves it, where the
/// piece has more than [`WIDE_CORNER`] there.
fn middle_line(outline: &Line, i: usize) -> Option<(Point, Vec2)> {
    let (arrive, leave) = directions(outline, i);
    let (a, b) = (arrive?, leave?);
    let turn = a.cross(b).atan2(a.dot(b)) * outline.signed_area().signum();
    let cloth = std::f64::consts::PI - turn;
    (cloth > WIDE_CORNER.to_radians())
        .then(|| {
            let along = (a + b).normalize();
            (outline.nodes.get(i).map(|n| n.p), Vec2::new(-along.y, along.x))
        })
        .and_then(|(p, v)| Some((p?, v)))
}

/// The part of `line` that runs through `p`, from edge to edge of `outline`.
pub(crate) fn run_through(outline: &Line, line: &Line, p: Point) -> Option<Line> {
    if !inside(&outline.to_path(), p) {
        return None;
    }
    let parts = divide_at(line, &crossings(line, outline));
    let on_edge = |n: Option<&Node>| n.and_then(|n| outline.nearest(n.p)).is_some_and(|n| n.distance < ON);
    let of = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
    let part = parts.into_iter().min_by(|a, b| of(a).total_cmp(&of(b)))?;
    (of(&part) < ON && on_edge(part.nodes.first()) && on_edge(part.nodes.last())).then_some(part)
}

/// Fold the facing `f` out over the edge from `a` to `b` that closes `outline`: its mirror image goes on
/// from there, so that `a`-`b` is a fold. `segments` tells what each segment of the outline comes from;
/// the facing's name those of the outline.
pub(crate) fn fold_out(outline: &mut Line, segments: &mut Vec<Option<usize>>, f: &Facing, [a, b]: [Point; 2]) -> Option<()> {
    let mirror = Affine::reflect(a, b - a);
    let (image, from, [at_b, at_a]) = image(f, a, b, mirror)?;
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
    Some(())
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

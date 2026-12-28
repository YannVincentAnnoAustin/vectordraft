//! Reading a skirt from the piece whose waist was clicked, and bringing a changed one back onto it.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::{Half, NEAR, Role, SkirtError, first, last};
use crate::cut::divide_at;
use crate::made::curve::part;
use crate::measure::{bends, length};
use crate::over::Seams;
use crate::shape::{Line, Piece, backwards, inside};
use crate::split::crossings;

/// The centre may be off a straight line by this (cm).
const STRAIGHT: f64 = 0.05;
/// Two edges whose slopes differ by less than this are told apart by the page (radians).
const ALIKE: f64 = 0.02;

/// A skirt as it was clicked.
#[derive(Clone, Debug)]
pub struct Read {
    pub half: Half,
    /// From the skirt's frame to the piece.
    pub to: Affine,
    /// The lines drawn on the piece, in the frame.
    pub inner: Vec<Line>,
    /// The piece goes on beyond its centre, as for a vent; that is not in `half`.
    pub beyond: bool,
    /// For each segment of the piece's outline the edge it lies on, and where on it (0 to 1).
    places: Vec<(Role, f64)>,
    /// The piece's outline turns from x to y.
    forwards: bool,
}

/// How the parts of a skirt moved: those between the lines, from the centre to the side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    pub lines: Vec<Line>,
    pub by: Vec<Affine>,
}

/// What became of the piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    pub outline: Line,
    /// For each segment the one of the old outline it lies on or takes the place of.
    pub segments: Vec<Option<usize>>,
    /// The lines on it, each with the number of the one it comes from, and whether it is only a part of it.
    pub inner: Vec<(Line, usize, bool)>,
    pub moved: Vec<(Line, Affine)>,
}

/// The points from number `from` on to number `to` of a closed line, as an open one.
fn run(line: &Line, from: usize, to: usize) -> Line {
    let n = line.nodes.len().max(1);
    let count = (to + n - from) % n;
    let mut nodes: Vec<_> = (0..=count).filter_map(|k| line.nodes.get((from + k) % n).copied()).collect();
    if let Some(k) = nodes.first_mut() {
        *k = k.without_in();
    }
    if let Some(k) = nodes.last_mut() {
        *k = k.without_out();
    }
    Line { nodes, closed: false }
}

/// How far a line is off the straight one between its ends (cm).
fn off(line: &Line) -> f64 {
    let (a, v) = (first(line), last(line) - first(line));
    let far = |p: Point| (v.cross(p - a) / v.hypot().max(NEAR)).abs();
    line.iter_segments().flat_map(|c| (1..=8).map(move |k| c.eval(f64::from(k) / 8.0))).map(far).fold(0.0, f64::max)
}

/// Read the skirt whose waist is seam number `seam` of `piece`, or a part of it beside a dart. Its centre is
/// the straight edge at one end of the waist, square to it.
pub fn read(piece: &Piece, seam: usize) -> Result<Read, SkirtError> {
    let old = &piece.outline;
    let at = Seams::of(old);
    let count = old.nodes.len();
    if !old.closed || at.all.len() < 4 || at.all.get(seam).is_none() || at.is_leg(seam) {
        return Err(SkirtError::NoWaist);
    }
    // The stretches of the waist, and the tips between them, in the outline's order.
    let mut parts = vec![seam];
    let mut tips = vec![];
    for on in [true, false] {
        loop {
            let from = if on { parts.last() } else { parts.first() }.copied().unwrap_or(seam);
            let Some((dart, next)) = at.beyond(from, on).filter(|(_, next)| !parts.contains(next)) else { break };
            if at.is_leg(next) || (dart.legs.0 - dart.legs.1).abs() > 1.0 {
                return Err(SkirtError::DartStays);
            }
            let tip = at.all.get(dart.corner).map_or(0, |s| s.to);
            if on {
                parts.push(next);
                tips.push(tip);
            } else {
                parts.insert(0, next);
                tips.insert(0, tip);
            }
        }
    }
    let ends: Vec<(usize, usize)> = parts.iter().filter_map(|i| at.all.get(*i)).map(|s| (s.from, s.to)).collect();
    let (Some((a, _)), Some((_, b))) = (ends.first().copied(), ends.last().copied()) else { return Err(SkirtError::NoWaist) };
    let corner = |from: usize, step: usize| (1..count).map(|k| (from + k * step) % count).find(|i| bends(old, *i)).ok_or(SkirtError::NoCentre);
    let (after, before) = (corner(b, 1)?, corner(a, count - 1)?);
    if after == a || before == b || after == before {
        return Err(SkirtError::NoCentre);
    }
    // Both edges beside the waist, from there down.
    let edges = [backwards(&run(old, before, a)), run(old, b, after)];
    let chord = last(&run(old, a, b)) - first(&run(old, a, b));
    let end = |k: usize| if k == 0 { a } else { b };
    let k = centre_of(&edges, chord)?;
    let centre = edges.get(k).ok_or(SkirtError::NoCentre)?;

    let up = first(centre) - last(centre);
    let mut by = Affine::rotate(-std::f64::consts::FRAC_PI_2 - up.atan2()) * Affine::translate(-first(centre).to_vec2());
    let other = old.nodes.get(end(1 - k)).ok_or(SkirtError::NoWaist)?.p;
    if (by * other).x < 0.0 {
        by = Affine::FLIP_X * by;
    }
    // From the centre along the waist: against the outline's order when the centre comes after the waist.
    let flat = old.turned(by);
    let turn = k == 1;
    let edge = |from: usize, to: usize| if turn { backwards(&run(&flat, to, from)) } else { run(&flat, from, to) };
    let (top, low, out) = if turn { (b, after, a) } else { (a, before, b) };
    let mut ends: Vec<(usize, usize)> = if turn { ends.iter().rev().map(|(x, y)| (*y, *x)).collect() } else { ends };
    if turn {
        tips.reverse();
    }
    let waist: Vec<Line> = ends.iter().map(|(x, y)| edge(*x, *y)).collect();
    let mouths = ends.windows(2).filter_map(|w| Some((w.first()?.1, w.last()?.0))).collect::<Vec<_>>();
    let legs = mouths.iter().zip(&tips).map(|((x, y), tip)| [edge(*x, *tip), edge(*tip, *y)]).collect();
    ends.clear();

    let rest = edge(out, low);
    let corners = (1..rest.nodes.len().saturating_sub(1)).filter(|i| bends(&rest, *i));
    let far = |i: &usize| rest.nodes.get(*i).map_or(f64::MIN, |n| n.p.x + n.p.y);
    let at_side = corners.max_by(|a, b| far(a).total_cmp(&far(b))).ok_or(SkirtError::NoWaist)?;
    let open = |from: usize, to: usize| {
        let mut l = Line { nodes: rest.nodes.get(from..=to).unwrap_or(&[]).to_vec(), closed: false };
        l.nodes.iter_mut().take(1).for_each(|n| *n = n.without_in());
        let end = l.nodes.len().saturating_sub(1);
        l.nodes.iter_mut().skip(end).for_each(|n| *n = n.without_out());
        l
    };
    let (side, hem) = (open(0, at_side), open(at_side, rest.nodes.len().saturating_sub(1)));
    if holds_dart(&hem) {
        return Err(SkirtError::NoWaist);
    }
    let beyond = hem.nodes.iter().any(|n| n.p.x <= -0.01);
    let (hem, centre) = if beyond { trimmed(&hem, &edge(low, top))? } else { (hem, edge(low, top)) };
    let half = Half { waist, legs, side, hem, centre };
    if half.sides().iter().any(|p| p.x < 1.0) || length(&half.side) < 2.0 {
        return Err(SkirtError::NoWaist);
    }
    let forwards = old.signed_area() > 0.0;
    let inner = piece.inner.iter().map(|l| l.turned(by)).collect();
    let places = placed(&flat, &half);
    Ok(Read { half, to: by.inverse(), inner, beyond, places, forwards })
}

/// Does a dart cut into the edge below? Then it is the waist, and the hem was clicked.
fn holds_dart(hem: &Line) -> bool {
    hem.nodes.windows(3).any(|w| {
        let [a, tip, b] = w else { return false };
        let (u, v) = (a.p - tip.p, b.p - tip.p);
        u.y > 3.0 && v.y > 3.0 && u.normalize().dot(v.normalize()) > 0.8
    })
}

/// Which of the two edges beside the waist is the centre.
fn centre_of(edges: &[Line; 2], waist: Vec2) -> Result<usize, SkirtError> {
    let [a, b] = edges;
    let bent = edges.each_ref().map(|l| off(l) > STRAIGHT);
    match bent {
        [true, true] => return Err(SkirtError::NoCentre),
        [false, true] => return Ok(0),
        [true, false] => return Ok(1),
        [false, false] => {}
    }
    // Both are straight: the one that is squarer to the waist, or else straighter down the page.
    let down = |l: &Line| last(l) - first(l);
    let slant = |v: Vec2, w: Vec2| (v.normalize().dot(w.normalize())).abs();
    let (s, t) = (slant(down(a), waist), slant(down(b), waist));
    if (s - t).abs() > ALIKE {
        return Ok(usize::from(t < s));
    }
    let level = Vec2::new(1.0, 0.0);
    Ok(usize::from(slant(down(b), level) + 1e-9 < slant(down(a), level)))
}

/// The hem and the centre without what goes on beyond the centre, such as the underlap of a vent.
fn trimmed(hem: &Line, centre: &Line) -> Result<(Line, Line), SkirtError> {
    let deep = hem.nodes.iter().map(|n| n.p.y).fold(0.0, f64::max) + 10.0;
    let across = Line::polyline([(0.0, first(centre).y + 0.01), (0.0, deep)]);
    let at = crossings(hem, &across).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).ok_or(SkirtError::NoCentre)?;
    let near = hem.nearest(at).ok_or(SkirtError::NoCentre)?;
    let before: f64 = (0..near.seg).map(|i| crate::measure::segment_length(hem, i)).sum::<f64>() + hem.into_segment(&near);
    let hem = part(hem, 0.0, before);
    let low = last(&hem);
    Ok((hem, Line::polyline([low, last(centre)])))
}

/// For each segment of `outline` the edge of `half` it lies on, and where.
fn placed(outline: &Line, half: &Half) -> Vec<(Role, f64)> {
    let edges = half.edges();
    let whole = |role: Role| edges.iter().filter(|(r, _)| *r == role).map(|(_, l)| length(l)).sum::<f64>().max(NEAR);
    outline
        .iter_segments()
        .map(|s| {
            let p = s.eval(0.5);
            let mut best = (f64::INFINITY, Role::Hem, 0.0);
            for (i, (role, line)) in edges.iter().enumerate() {
                let Some(n) = line.nearest(p).filter(|n| n.distance < best.0 - 1e-9) else { continue };
                let before: f64 = edges.iter().take(i).filter(|(r, _)| r == role).map(|(_, l)| length(l)).sum();
                let on = (0..n.seg).map(|k| crate::measure::segment_length(line, k)).sum::<f64>() + line.into_segment(&n);
                best = (n.distance, *role, (before + on) / whole(*role));
            }
            (best.1, best.2)
        })
        .collect()
}

impl Read {
    /// For each segment of the outline of `half`, still in the frame, the piece's segment it takes the place of.
    pub fn segments(&self, half: &Half, new: &[Role]) -> Vec<Option<usize>> {
        let one = |(role, share): (Role, f64)| {
            let same = self.places.iter().enumerate().filter(|(_, p)| p.0 == role && !new.contains(&role));
            same.min_by(|a, b| (a.1.1 - share).abs().total_cmp(&(b.1.1 - share).abs())).map(|(i, _)| i)
        };
        placed(&half.outline(), half).into_iter().map(one).collect()
    }

    /// The outline of `half` on the piece, and for each segment the one of the old outline that it takes the
    /// place of. A seam that `new` says is one the piece didn't have comes from none.
    pub fn back(&self, half: &Half, new: &[Role]) -> (Line, Vec<Option<usize>>) {
        let mut from = self.segments(half, new);
        let outline = half.outline().turned(self.to);
        if (outline.signed_area() > 0.0) == self.forwards {
            return (outline, from);
        }
        // Against the order: the segment before the last point is the first one then.
        from.reverse();
        if !from.is_empty() {
            from.rotate_left(1);
        }
        (backwards(&outline), from)
    }

    /// The piece as `half` makes it, with the lines on it moved along.
    pub fn changed(&self, half: &Half, moves: &Moves) -> Changed {
        let (outline, segments) = self.back(half, &[]);
        let flat = half.outline();
        let inner = self.carried(&flat, moves).into_iter().map(|(l, from, divided)| (l.turned(self.to), from, divided)).collect();
        let back = self.to.inverse();
        let mut moved = vec![];
        for (k, by) in moves.by.iter().enumerate().filter(|(_, by)| **by != Affine::IDENTITY) {
            let region = moves.region(&self.half, k).turned(self.to * *by);
            moved.push((region, self.to * *by * back));
        }
        Changed { outline, segments, inner, moved }
    }

    /// The lines drawn on the piece as they are on `outline`, still in the frame.
    pub fn carried(&self, outline: &Line, moves: &Moves) -> Vec<(Line, usize, bool)> {
        let mut out = vec![];
        for (from, line) in self.inner.iter().enumerate() {
            let at: Vec<Point> = moves.lines.iter().flat_map(|c| crossings(line, c)).collect();
            for l in divide_at(line, &at) {
                let middle = l.segment(l.segments() / 2).map_or_else(|| first(&l), |s| s.eval(0.5));
                let l = moves.by.get(moves.part(middle)).map_or_else(|| l.clone(), |by| l.turned(*by));
                out.extend(within(&l, outline).into_iter().map(|l| (l, from)));
            }
        }
        let numbers: Vec<usize> = out.iter().map(|(_, from)| *from).collect();
        let divided = |from: &usize| numbers.iter().filter(|n| *n == from).count() > 1;
        out.into_iter().map(|(l, from)| (l, from, divided(&from))).collect()
    }
}

/// The parts of `line` that lie on the piece `outline`.
pub(super) fn within(line: &Line, outline: &Line) -> Vec<Line> {
    let path = outline.to_path();
    let on = |p: Point| inside(&path, p) || outline.nearest(p).is_some_and(|n| n.distance < 0.01);
    let whole = |l: &Line| l.iter_segments().all(|s| on(s.eval(0.5)));
    if line.closed {
        return if line.nodes.iter().all(|n| on(n.p)) { vec![line.clone()] } else { vec![] };
    }
    divide_at(line, &crossings(line, outline)).into_iter().filter(|l| length(l) > 0.05 && whole(l)).collect()
}

impl Moves {
    /// The number of the part that `p` lies on.
    fn part(&self, p: Point) -> usize {
        let beyond = |l: &&Line| (last(l) - first(l)).cross(p - first(l)) < 0.0;
        self.lines.iter().filter(beyond).count()
    }

    /// Part number `k` of `half`, roughly: what lies between the lines beside it.
    fn region(&self, half: &Half, k: usize) -> Line {
        let far = 0.5;
        let ends = |l: &Line| (first(l), last(l));
        let left = k.checked_sub(1).and_then(|i| self.lines.get(i)).map_or((half.top(), first(&half.centre)), ends);
        let [side, low] = half.sides();
        let right = self.lines.get(k).map_or((Point::new(half.width(0.0).max(side.x) + far, side.y), Point::new(low.x + far, low.y)), ends);
        Line::polygon([left.0 + (0.0, -far), right.0 + (0.0, -far), right.1 + (0.0, far), left.1 + (0.0, far)])
    }
}

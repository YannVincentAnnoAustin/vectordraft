//! Opening a sleeve toward its hem: it is cut from the hem up to the cap and its parts are turned
//! around the ends of the cuts there, so the cap stays as long as it is.

use kurbo::{Affine, Point};

use crate::measure::segment_length;
use crate::shape::{Line, Node};

/// A cut, from a point of the cap down to one of the hem.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slash {
    pub cap: Point,
    pub hem: Point,
}

pub(super) struct Fan {
    pub outline: Line,
    slashes: Vec<Slash>,
    /// How the part before the first cut moved, and those after each one.
    moves: Vec<Affine>,
    /// The ends of the hem on either side of each gap: on the part behind it and on the one before.
    pub gaps: Vec<[Point; 2]>,
    /// The number of the hem's segments.
    pub hem: Vec<usize>,
}

/// Open `outline` by `amount` (cm, straight across at the hem) at each of `slashes`, which run from the
/// front to the back. The outline runs along the cap from the front to the back and back along the hem,
/// which starts at `from` and ends at `to`. The cut at `upright` keeps the middle of its gap where it
/// was; without one the part at the front stays.
pub(super) fn open(outline: &Line, [from, to]: [Point; 2], slashes: &[Slash], amount: f64, upright: Option<usize>) -> Option<Fan> {
    let mut line = outline.clone();
    // The ends of the cuts become points of the outline.
    for p in slashes.iter().flat_map(|s| [s.cap, s.hem]) {
        if !line.nodes.iter().any(|n| n.p.distance(p) < 1e-6) {
            let near = line.nearest(p)?;
            line.insert(near.seg, near.t)?;
        }
    }
    let at = |p: Point| line.nodes.iter().position(|n| n.p.distance(p) < 1e-4);
    let caps = slashes.iter().map(|s| at(s.cap)).collect::<Option<Vec<_>>>()?;
    let hems = slashes.iter().map(|s| at(s.hem)).collect::<Option<Vec<_>>>()?;
    let ordered = caps.windows(2).all(|w| matches!(w, [a, b] if a < b)) && hems.windows(2).all(|w| matches!(w, [a, b] if a > b));
    if !ordered {
        return None;
    }

    let angle = |s: &Slash| (0.5 * amount / s.cap.distance(s.hem)).clamp(-1.0, 1.0).asin() * -2.0;
    let mut moves = vec![Affine::IDENTITY];
    for s in slashes {
        let before = moves.last().copied()?;
        moves.push(before * Affine::rotate_about(angle(s), s.cap));
    }
    if let Some((k, s)) = upright.and_then(|k| Some((k, slashes.get(k)?))) {
        let so_far: f64 = slashes.iter().take(k).map(angle).sum::<f64>() + 0.5 * angle(s);
        let now = moves.get(k).map(|m| *m * s.cap)?;
        let back = Affine::translate(s.cap - now) * Affine::rotate_about(-so_far, now);
        moves.iter_mut().for_each(|m| *m = back * *m);
    }

    let mut nodes = vec![];
    let mut gaps = vec![[Point::ZERO; 2]; slashes.len()];
    let mut turned = vec![];
    for (i, n) in line.nodes.iter().enumerate() {
        let part = caps.iter().filter(|a| **a < i).count() - hems.iter().filter(|b| **b < i).count();
        let here = moves.get(part).copied()?;
        if caps.contains(&i) {
            // The two parts meet at an angle, which the cap runs smoothly over.
            let next = moves.get(part + 1).copied()?;
            let p = here * n.p;
            let (h_in, h_out) = (here * n.h_in - p, next * n.h_out - p);
            let along = (h_out.normalize() - h_in.normalize()).normalize();
            let smooth = n.smooth && along.is_finite();
            let node = if smooth { Node::new(p, p - along * h_in.hypot(), p + along * h_out.hypot()) } else { Node::new(p, p + h_in, p + h_out) };
            turned.push(nodes.len());
            nodes.push(Node { smooth: true, ..node });
        } else if let Some(k) = hems.iter().position(|b| *b == i) {
            let before = moves.get(part.checked_sub(1)?).copied()?;
            let ends = [here * n.p, before * n.p];
            nodes.extend(ends.map(Node::corner));
            *gaps.get_mut(k)? = ends;
        } else {
            nodes.push(n.turned(here));
        }
    }
    let mut outline = Line { nodes, closed: true };
    let around = |l: &Line| (0..l.segments()).map(|i| segment_length(l, i)).collect::<Vec<_>>();
    let cap: f64 = around(&line).iter().take(caps.last()? + 1).sum();
    keep_length(&mut outline, &turned, cap);

    let (first, last) = (*moves.last()? * from, *moves.first()? * to);
    let place = |p: Point| outline.nodes.iter().position(|n| n.p.distance(p) < 1e-6);
    let (first, last) = (place(first)?, place(last)?);
    let mut edge = outline.nodes.get(first..=last)?.to_vec();
    if gaps.len() > 1 {
        edge = thinned(&edge, &gaps);
    }
    even(&mut edge);
    let end = first + edge.len() - 1;
    outline.nodes.splice(first..=last, edge);
    Some(Fan { outline, slashes: slashes.to_vec(), moves, gaps, hem: (first..end).collect() })
}

/// Make the edge of `line` as long as `cap` from its first point to the one behind the last of `at`, by
/// longer or shorter handles at the points `at`: made smooth there, it had changed a little.
fn keep_length(line: &mut Line, at: &[usize], cap: f64) {
    let Some(last) = at.last() else { return };
    let was = line.clone();
    let with = |by: f64| {
        let mut l = was.clone();
        for (_, n) in l.nodes.iter_mut().enumerate().filter(|(i, _)| at.contains(i)) {
            n.h_in = n.p + (n.h_in - n.p) * by;
            n.h_out = n.p + (n.h_out - n.p) * by;
        }
        l
    };
    let off = |l: &Line| (0..=*last).map(|i| segment_length(l, i)).sum::<f64>() - cap;
    let (mut few, mut many) = (0.4, 1.8);
    if off(&with(few)) > 0.0 || off(&with(many)) < 0.0 {
        return;
    }
    for _ in 0..40 {
        let by = 0.5 * (few + many);
        if off(&with(by)) < 0.0 { few = by } else { many = by }
    }
    *line = with(0.5 * (few + many));
}

/// The hem runs across several gaps: one point in the middle of each is enough for an even curve, and
/// points so near that they would make it uneven are left out (cm).
const NEAR: f64 = 4.0;

fn thinned(hem: &[Node], gaps: &[[Point; 2]]) -> Vec<Node> {
    let last = hem.len().saturating_sub(1);
    let middle = |g: &[Point; 2]| g[0].midpoint(g[1]);
    let keep = |(i, n): (usize, &Node)| {
        if i == 0 || i == last {
            return Some(*n);
        }
        match gaps.iter().find(|g| g.contains(&n.p)) {
            Some(g) => (g[0] == n.p).then(|| Node::corner(middle(g))),
            None => gaps.iter().all(|g| middle(g).distance(n.p) > NEAR).then_some(*n),
        }
    };
    hem.iter().enumerate().filter_map(keep).collect()
}

/// Let the hem run through all its points as one even curve. At its ends it keeps the angle it has with
/// the seams.
fn even(hem: &mut [Node]) {
    let at: Vec<Point> = hem.iter().map(|n| n.p).collect();
    let last = at.len().saturating_sub(1);
    for (i, n) in hem.iter_mut().enumerate() {
        let before = i.checked_sub(1).and_then(|k| at.get(k)).copied();
        let after = at.get(i + 1).copied();
        let own = [n.h_out - n.p, n.p - n.h_in].into_iter().find(|v| (i == 0 || i == last) && v.hypot() > 1e-6);
        let along = own.unwrap_or_else(|| after.unwrap_or(n.p) - before.unwrap_or(n.p)).normalize();
        let handle = |q: Option<Point>, way: f64| q.map(|q| n.p + along * (way * q.distance(n.p) / 3.0));
        let (h_in, h_out) = (handle(before, -1.0), handle(after, 1.0));
        n.h_in = h_in.unwrap_or(n.h_in);
        n.h_out = h_out.unwrap_or(n.h_out);
        n.smooth = i > 0 && i < last;
    }
}

impl Fan {
    /// The part that `p` of the sleeve as it was lies on. The end of a cut at the cap is on both.
    fn part(&self, p: Point) -> usize {
        self.slashes.iter().filter(|s| (s.hem - s.cap).cross(p - s.cap) < -1e-9).count()
    }

    pub fn moved(&self, p: Point) -> Point {
        self.moves.get(self.part(p)).map_or(p, |m| *m * p)
    }

    /// The parts of the straight-lined `line` between the cuts, each where it lies now.
    pub fn line(&self, line: &[Point]) -> Vec<Line> {
        let mut parts: Vec<Vec<Point>> = vec![vec![]; self.moves.len()];
        for w in line.windows(2) {
            let [a, b] = *w else { continue };
            let mut places = vec![0.0, 1.0];
            for s in &self.slashes {
                let along = s.hem - s.cap;
                let t = along.cross(s.cap - a) / along.cross(b - a);
                if t > 0.0 && t < 1.0 {
                    places.push(t);
                }
            }
            places.sort_by(f64::total_cmp);
            for t in places.windows(2) {
                let [s, e] = *t else { continue };
                let k = self.part(a.lerp(b, 0.5 * (s + e)));
                if let (Some(m), Some(points)) = (self.moves.get(k), parts.get_mut(k)) {
                    let ends = [a.lerp(b, s), a.lerp(b, e)].map(|p| *m * p);
                    if points.last().is_none_or(|p| p.distance(ends[0]) > 1e-9) {
                        points.push(ends[0]);
                    }
                    points.push(ends[1]);
                }
            }
        }
        parts.into_iter().filter(|p| p.len() > 1).map(Line::polyline).collect()
    }

    /// How far the gaps are open together where the sleeve was at height `y`.
    pub fn open_at(&self, y: f64) -> f64 {
        let each = |(s, g): (&Slash, &[Point; 2])| g[0].distance(g[1]) * ((y - s.cap.y) / (s.hem.y - s.cap.y)).clamp(0.0, 1.0);
        self.slashes.iter().zip(&self.gaps).map(each).sum()
    }
}

//! Giving back what was not changed: an outline that was closed and opened again gets the points of
//! the outline it was made from wherever it is still the same, to the last digit.

use kurbo::Point;

use crate::cut::EVENED;
use crate::shape::{Line, Node};

/// Points nearer than this are the same one, moved there and back (cm).
const SAME_PLACE: f64 = 1e-6;

/// For each of `a` which of `b` it is, both in the same order around.
fn matched(a: &[Node], b: &[Node], same: &dyn Fn(usize, usize) -> bool) -> Vec<Option<usize>> {
    let (n, m) = (a.len(), b.len());
    let mut out = vec![None; n];
    let once = |i: usize| {
        let mut all = (0..m).filter(|j| same(i, *j));
        let first = all.next()?;
        (all.next().is_none() && (0..n).filter(|k| same(*k, first)).count() == 1).then_some((i, first))
    };
    let Some((i0, j0)) = (0..n).find_map(once) else { return out };
    let mut next = 0;
    for step in 0..n {
        let i = (i0 + step) % n;
        let beside = |off: usize| {
            let j = j0 + off;
            same((i + 1) % n, (j + 1) % m) || same((i + n - 1) % n, (j + m - 1) % m)
        };
        let all: Vec<usize> = (next..m).filter(|off| same(i, (j0 + off) % m)).collect();
        if let Some(off) = all.iter().copied().find(|off| beside(*off)).or(all.first().copied()) {
            out.iter_mut().skip(i).take(1).for_each(|o| *o = Some((j0 + off) % m));
            next = off + 1;
        }
    }
    out
}

fn at(p: Point, q: Point) -> bool {
    p.distance(q) < SAME_PLACE
}

/// `made`, an outline opened again, with the points of `old` wherever it still is as `plain`, which is
/// `old` closed and opened again without a change. The ends in `loose` were evened out on the way.
pub(super) fn restored(made: Line, plain: &Line, old: &Line, loose: &[Point]) -> Line {
    let (b, c, o) = (&made.nodes, &plain.nodes, &old.nodes);
    let get = |nodes: &[Node], i: usize| nodes.get(i % nodes.len().max(1)).copied().unwrap_or(Node::corner(Point::ZERO));
    let is_loose = |p: Point| loose.iter().any(|q| at(*q, p));
    let old_of = matched(c, o, &|i, k| {
        let (p, q) = (get(c, i).p, get(o, k).p);
        at(p, q) || (is_loose(q) && p.distance(q) <= EVENED)
    });
    let plain_of = matched(b, c, &|i, k| at(get(b, i).p, get(c, k).p));
    let (n, m, all) = (b.len(), c.len(), o.len());
    let anchor = |i: usize| plain_of.get(i % n.max(1)).copied().flatten().and_then(|j| old_of.get(j).copied().flatten().map(|k| (j, k)));
    // How many segments from point `i` on are as they were, up to the next point that `old` has, too.
    let run = |i: usize| -> Option<usize> {
        let (j, _) = anchor(i)?;
        for k in 1..n {
            let (x, y) = (get(b, i + k - 1), get(b, i + k));
            let (u, v) = (get(c, j + k - 1), get(c, j + k));
            let goes_on = plain_of.get((i + k) % n).copied().flatten() == Some((j + k) % m);
            if !goes_on || !at(x.h_out, u.h_out) || !at(y.h_in, v.h_in) {
                return None;
            }
            if old_of.get((j + k) % m).is_some_and(Option::is_some) {
                return Some(k);
            }
        }
        None
    };
    let Some(first) = (0..n).find(|i| anchor(*i).is_some()) else { return made };
    let before = (0..n).any(|i| run(i).is_some_and(|k| (i + k) % n == first && (0..k).all(|d| (i + d) % n != first)));
    let mut arrived = before;
    let mut nodes: Vec<Node> = vec![];
    let mut i = 0;
    while i < n {
        let here = first + i;
        let node = get(b, here);
        let Some((_, k)) = anchor(here) else {
            nodes.push(node);
            (arrived, i) = (false, i + 1);
            continue;
        };
        let was = get(o, k);
        let moved = |h: Point| if h == node.p { was.p } else { h + (was.p - node.p) };
        let on = run(here);
        nodes.push(Node {
            p: was.p,
            h_in: if arrived { was.h_in } else { moved(node.h_in) },
            h_out: if on.is_some() { was.h_out } else { moved(node.h_out) },
            smooth: if arrived && on.is_some() { was.smooth } else { node.smooth },
            divides: was.divides,
        });
        if let Some(count) = on {
            if let Some((_, end)) = anchor(here + count) {
                nodes.extend((1..(end + all - k) % all).map(|d| get(o, k + d)));
            }
            (arrived, i) = (true, i + count);
        } else {
            (arrived, i) = (false, i + 1);
        }
    }
    let mut out = Line { nodes, closed: true };
    // Where the old outline started; at the tip of two darts the next point tells which time.
    let count = out.nodes.len();
    let starts = (0..count).filter(|i| get(&out.nodes, *i).p == get(o, 0).p);
    let like =
        |i: &usize| [get(&out.nodes, i + 1).p == get(o, 1).p, get(&out.nodes, i + count - 1).p == get(o, all - 1).p].iter().filter(|x| **x).count();
    if let Some(start) = starts.max_by_key(like) {
        out.start_at(start);
    }
    out
}

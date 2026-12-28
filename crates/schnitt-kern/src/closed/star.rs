//! An outline seen from the tip of its darts: the stretches between two visits of the tip can turn
//! around it, which closes the dart at one end of the stretch and opens the one at the other end.

use kurbo::{Affine, Point};

use crate::cut::{NARROWEST_DART, WIDEST_DART, join_curved, join_legs, leg, node, turn_between};
use crate::shape::{Line, Node, SAME, backwards};

/// A dart that is open in an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenDart {
    pub tip: Point,
    /// Where the leg that the outline runs down to the tip begins, and where the other one ends.
    pub ends: [Point; 2],
    /// Its opening (radians).
    pub angle: f64,
}

impl OpenDart {
    /// How wide it is open at its mouth, straight across (cm).
    pub fn mouth(&self) -> f64 {
        self.ends[0].distance(self.ends[1])
    }
}

pub(super) fn sense(outline: &Line) -> f64 {
    if outline.signed_area() < 0.0 { -1.0 } else { 1.0 }
}

/// All darts that are open in `outline`, in its order.
pub fn open_darts(outline: &Line) -> Vec<OpenDart> {
    (0..outline.nodes.len()).filter_map(|i| dart_at(outline, i)).collect()
}

/// The dart whose tip is point `i`.
pub(super) fn dart_at(outline: &Line, i: usize) -> Option<OpenDart> {
    if !outline.closed || outline.nodes.len() < 4 {
        return None;
    }
    let (before, after) = (leg(outline, i, true).end, leg(outline, i, false).end);
    let tip = node(outline, i).p;
    let (back, out) = (before - tip, after - tip);
    if back.hypot() < SAME || out.hypot() < SAME {
        return None;
    }
    let angle = if sense(outline) > 0.0 { turn_between(back, out) } else { turn_between(out, back) };
    (NARROWEST_DART..=WIDEST_DART).contains(&angle).then_some(OpenDart { tip, ends: [before, after], angle })
}

/// Where `dart` is in `outline`: the visit of its tip whose legs end nearest to its own.
pub(super) fn find(outline: &Line, dart: &OpenDart) -> Option<(usize, OpenDart)> {
    let off = |d: &OpenDart| d.tip.distance(dart.tip) + d.ends[0].distance(dart.ends[0]) + d.ends[1].distance(dart.ends[1]);
    let all = (0..outline.nodes.len()).filter_map(|i| dart_at(outline, i).map(|d| (i, d)));
    all.filter(|(_, d)| d.tip.distance(dart.tip) < 1e-3).min_by(|a, b| off(&a.1).total_cmp(&off(&b.1))).filter(|(_, d)| off(d) < 0.2)
}

/// The leg of the dart at point `i`, from the tip to the edge: the one before the tip, or after it.
pub(super) fn leg_line(outline: &Line, i: usize, before: bool) -> Line {
    let n = outline.nodes.len().max(1);
    let points = leg(outline, i, before).points;
    let mut nodes: Vec<Node> = (0..=points).map(|k| node(outline, if before { (i + n - k % n) % n } else { (i + k) % n })).collect();
    if before {
        nodes = nodes.into_iter().map(|k| Node { h_in: k.h_out, h_out: k.h_in, ..k }).collect();
    }
    if let Some(k) = nodes.first_mut() {
        *k = k.without_in();
    }
    if let Some(k) = nodes.last_mut() {
        *k = k.without_out();
    }
    Line { nodes, closed: false }
}

/// Lead `outline` from its point `s` along `cut` to the cut's end and back again. Returns which point
/// that end is.
pub(super) fn slit(outline: &mut Line, s: usize, cut: &Line) -> usize {
    let k = node(outline, s);
    let back = backwards(cut);
    let last = cut.nodes.len().saturating_sub(1);
    let (Some(a), Some(b)) = (cut.nodes.first(), cut.nodes.last()) else { return s };
    let mut nodes = vec![Node { h_out: if a.h_out == a.p { k.p } else { a.h_out }, smooth: false, ..k }];
    nodes.extend(cut.nodes.get(1..last).unwrap_or(&[]));
    nodes.push(Node::new(b.p, b.h_in, b.h_in));
    nodes.extend(back.nodes.get(1..last).unwrap_or(&[]));
    nodes.push(Node { h_in: if a.h_out == a.p { k.p } else { a.h_out }, smooth: false, ..k });
    outline.nodes.splice(s..=s, nodes);
    s + last
}

/// Turn the stretch from point `from` to point `to` (which may be the number of points), both at the tip.
pub(super) fn turn_stretch(nodes: &mut [Node], from: usize, to: usize, by: Affine) {
    let n = nodes.len().max(1);
    nodes.iter_mut().take(to).skip(from + 1).for_each(|k| *k = k.turned(by));
    // The tip itself stays exactly where it is, and a handle on it is none.
    let handle = |h: Point, p: Point| if h == p { p } else { by * h };
    if let Some(k) = nodes.get_mut(from) {
        *k = Node { h_out: handle(k.h_out, k.p), smooth: false, ..*k };
    }
    if let Some(k) = nodes.get_mut(to % n) {
        *k = Node { h_in: handle(k.h_in, k.p), smooth: false, ..*k };
    }
}

/// The area that the stretch from point `from` to point `to`, both at the tip, runs around.
pub(super) fn stretch(outline: &Line, from: usize, to: usize) -> Line {
    let n = outline.nodes.len().max(1);
    let mut nodes: Vec<Node> = (from..to).map(|i| node(outline, i % n)).collect();
    if let Some(first) = nodes.first_mut() {
        *first = Node { h_in: node(outline, to % n).h_in, smooth: false, ..*first };
    }
    Line { nodes, closed: true }
}

/// Make the legs of the dart at point `visit`, which lie on each other, one line, and return it, from
/// the edge to the tip. None when they are not alike.
pub(super) fn join(nodes: &mut Vec<Node>, visit: usize) -> Option<Line> {
    if let Some(old) = join_curved(nodes, visit) {
        return Some(old);
    }
    let line = Line { nodes: nodes.clone(), closed: true };
    if !(leg(&line, visit, true).straight && leg(&line, visit, false).straight) {
        return None;
    }
    join_legs(nodes, visit)
}

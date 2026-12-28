//! Darts that disappear in a seam: the seam runs over their tip, and each of the two pieces it makes
//! turns together there.

use kurbo::{Affine, Point, Vec2};

use super::ClosedError;
use super::carve::{Region, carve};
use super::star::{OpenDart, dart_at, find, join, sense, slit, stretch, turn_stretch};
use crate::cut::{Cut, leg, node, place, visit_towards};
use crate::measure::{directions, segment_length};
use crate::shape::{Line, Piece, SAME, backwards};

/// Where a seam runs from the tip of the darts.
#[derive(Clone, Debug, PartialEq)]
pub enum Arm {
    /// Along a line that starts on the edge of the piece and ends at the tip.
    Line(Line),
    /// Through a dart at the tip: each piece gets one of its legs.
    Dart(OpenDart),
}

/// One of the two pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Hidden {
    pub piece: Piece,
    /// Which line of the piece that was divided each of its lines comes from.
    pub from: Vec<usize>,
    /// The new seam, from the first arm's end on the edge over the tip to the second one's.
    pub seam: Line,
    /// How many darts were closed on this piece.
    pub closed: usize,
}

/// An arm in the outline: how the outline runs past the tip there, and how many segments the arm has.
struct Way {
    tip: Point,
    along: (Option<Vec2>, Option<Vec2>),
    count: usize,
}

/// Divide `piece` along a seam that runs over `tip`, and close all darts at that tip but those the seam
/// runs through. The part next to the first arm stays where it is on either piece.
pub fn hidden(piece: &Piece, tip: Point, arms: &[Arm; 2], reach: f64) -> Result<[Hidden; 2], ClosedError> {
    let mut outline = piece.outline.clone();
    let mut ways = vec![];
    for arm in arms {
        match arm {
            Arm::Dart(d) => {
                let (i, _) = find(&outline, d).filter(|(_, f)| f.tip.distance(tip) < 1e-2).ok_or(ClosedError::NoDart)?;
                ways.push(Way { tip: node(&outline, i).p, along: directions(&outline, i), count: leg(&outline, i, true).points });
            }
            Arm::Line(line) => {
                let cut = Cut::plan_along(&Piece { outline: outline.clone(), inner: vec![] }, line, reach)?;
                if cut.tip().distance(tip) > reach.max(1e-2) {
                    return Err(ClosedError::NoDart);
                }
                let s = place(&mut outline, cut.start(), 1e-3).ok_or(ClosedError::OffEdge)?;
                let s = visit_towards(&outline, s, directions(cut.line(), 0).1.unwrap_or_default());
                let i = slit(&mut outline, s, cut.line());
                ways.push(Way { tip: cut.tip(), along: directions(&outline, i), count: cut.line().segments() });
            }
        }
    }
    let [first, second] = ways.as_slice() else { return Err(ClosedError::NoDart) };
    // Of the times the outline comes by the tip, the one that arrives and leaves as the arm does.
    let at = |way: &Way| {
        let like = |i: &usize| match (directions(&outline, *i), way.along) {
            ((Some(a), Some(b)), (Some(c), Some(d))) => a.dot(c) + b.dot(d),
            _ => -2.0,
        };
        let visits = (0..outline.nodes.len()).filter(|i| node(&outline, *i).p.distance(way.tip) < SAME);
        visits.max_by(|a, b| like(a).total_cmp(&like(b))).ok_or(ClosedError::NoDart)
    };
    let (a, b) = (at(first)?, at(second)?);
    let n = outline.nodes.len();
    let counts = [first.count, second.count];
    if a == b {
        return Err(ClosedError::NoDart);
    }
    let one = half(piece, &stretch(&outline, a, if b > a { b } else { b + n }), counts, false)?;
    let two = half(piece, &stretch(&outline, b, if a > b { a } else { a + n }), counts, true)?;
    Ok([one, two])
}

/// The piece that the stretch `edge`, which starts at the tip, runs around, with its darts closed. With
/// `ends_first` the seam's first arm is where the stretch ends, otherwise where it starts; `counts` are the
/// segments of both arms.
fn half(piece: &Piece, edge: &Line, counts: [usize; 2], ends_first: bool) -> Result<Hidden, ClosedError> {
    // From the first arm on, so that the part beside it stays.
    let mut line = edge.clone();
    if ends_first {
        line = backwards(edge);
        line.nodes.rotate_right(1);
    }
    let tip = node(&line, 0).p;
    let n = line.nodes.len();
    let visits: Vec<usize> = (1..n).filter(|i| node(&line, *i).p.distance(tip) < SAME).collect();
    let stops: Vec<usize> = std::iter::once(0).chain(visits.iter().copied()).chain([n]).collect();
    // The sectors between the darts, and how each one moves.
    let mut sectors = vec![];
    let mut angles = vec![];
    let mut turned = 0.0;
    for pair in stops.windows(2) {
        let &[from, to] = pair else { continue };
        if from > 0 {
            let d = dart_at(&line, from).ok_or(ClosedError::NotAlike)?;
            turned -= d.angle * sense(&line);
        }
        angles.push(turned);
        sectors.push(Region::new(stretch(&line, from, to)));
    }
    let moves: Vec<Affine> = angles.iter().map(|a| Affine::rotate_about(*a, tip)).collect();
    for (pair, by) in stops.windows(2).zip(&moves) {
        if let &[from, to] = pair {
            turn_stretch(&mut line.nodes, from, to, *by);
        }
    }
    for _ in &visits {
        let closed = |i: &usize| {
            let (x, y) = directions(&line, *i);
            node(&line, *i).p.distance(tip) < SAME && x.zip(y).is_some_and(|(x, y)| x.cross(y).abs() < 1e-9 && x.dot(y) < 0.0)
        };
        let i = (0..line.nodes.len()).find(closed).ok_or(ClosedError::NotAlike)?;
        join(&mut line.nodes, i).ok_or(ClosedError::NotAlike)?;
    }
    let start = (0..line.nodes.len()).find(|i| node(&line, *i).p.distance(tip) < SAME).ok_or(ClosedError::NotAlike)?;
    line.start_at(start);
    let seam = seam_over(&line, counts);
    let mut inner = vec![];
    let mut from = vec![];
    let borders: Vec<Line> =
        sectors.iter().map(|s| Line { closed: false, nodes: s.line.nodes.iter().copied().chain(s.line.nodes.first().copied()).collect() }).collect();
    for (i, l) in piece.inner.iter().enumerate() {
        let class = |p: Point| sectors.iter().position(|s| s.holds(p)).unwrap_or(sectors.len());
        for (c, part) in carve(l, &borders, &class) {
            if let Some(by) = moves.get(c) {
                inner.push(part.turned(*by));
                from.push(i);
            }
        }
    }
    let outline = if ends_first { backwards(&line) } else { line };
    Ok(Hidden { piece: Piece { outline, inner }, from, seam, closed: visits.len() })
}

/// The seam of a piece whose point 0 is the tip: from where the first arm begins to the other one's end.
fn seam_over(line: &Line, [first, last]: [usize; 2]) -> Line {
    let n = line.nodes.len();
    let nodes = (0..=first + last).map(|k| node(line, (n + first - k) % n)).collect::<Vec<_>>();
    let nodes = nodes.into_iter().map(|k| crate::shape::Node { h_in: k.h_out, h_out: k.h_in, ..k });
    let mut seam = Line { nodes: nodes.collect(), closed: false };
    if let Some(k) = seam.nodes.first_mut() {
        *k = k.without_in();
    }
    if let Some(k) = seam.nodes.last_mut() {
        *k = k.without_out();
    }
    seam
}

impl Hidden {
    /// The length of the new seam (cm).
    pub fn length(&self) -> f64 {
        (0..self.seam.segments()).map(|i| segment_length(&self.seam, i)).sum()
    }
}

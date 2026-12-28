//! Dividing a bodice into panels: between two of them a strip of cloth falls away, wide where the figure is
//! narrow. The two edges of a seam are made equally long.

use kurbo::{Point, Vec2};

use super::curve::along;
use super::frame::{NEAR, index, run};
use super::{Made, MadeError};
use crate::measure::length;
use crate::seam::{Stretch, fit};
use crate::shape::{Line, Node, Piece, backwards};
use crate::split::split;

/// Two edges of a seam may differ by this much and still be made equal (cm).
const MOST: f64 = 2.0;

/// What falls away between two panels: the edge of the one nearer the centre and that of the other. Both
/// run from the upper edge of the piece to the lower one.
#[derive(Clone, Debug)]
pub(super) struct Take {
    pub left: Line,
    pub right: Line,
}

/// The upper and the lower end of a panel's edge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ends {
    pub top: Point,
    pub low: Point,
}

impl Ends {
    pub fn of(line: &Line) -> Option<Self> {
        Some(Self { top: line.nodes.first()?.p, low: line.nodes.last()?.p })
    }
}

/// A panel; `left` is its edge towards the centre, which the first one doesn't have.
#[derive(Clone, Debug)]
pub(super) struct Panel {
    pub outline: Line,
    pub left: Option<Ends>,
    pub right: Ends,
}

/// The line from `top` over `waist`, where it runs straight down, to `hem`.
pub(super) fn shaped(top: Point, waist: Point, hem: Point) -> Line {
    let (up, down) = (waist - top, hem - waist);
    let level = |by: f64| Vec2::new(0.0, by);
    let nodes = vec![
        Node::new(top, top, top + up / 3.0),
        Node { smooth: true, ..Node::new(waist, waist - level(0.35 * up.y), waist + level(0.35 * down.y)) },
        Node::new(hem, hem - level(0.3 * down.y), hem),
    ];
    Line { nodes, closed: false }
}

impl Panel {
    /// The edge as an open line from its lower end up.
    pub fn edge(&self, left: bool) -> Option<Line> {
        if left {
            let e = self.left?;
            run(&self.outline, e.low, e.top)
        } else {
            Some(backwards(&run(&self.outline, self.right.top, self.right.low)?))
        }
    }

    /// Make an edge `long` by moving its lower end.
    fn fitted(&mut self, left: bool, long: f64) -> Result<(), MadeError> {
        let e = if left { self.left.ok_or(MadeError::NoRoom)? } else { self.right };
        let now = length(&self.edge(left).ok_or(MadeError::NoRoom)?);
        if (now - long).abs() > MOST {
            return Err(MadeError::Sides);
        }
        let at = |p: Point| index(&self.outline, p).ok_or(MadeError::NoRoom);
        let (from, to) = if left { (at(e.low)?, at(e.top)?) } else { (at(e.top)?, at(e.low)?) };
        let made = fit(&self.outline, Stretch { from, to }, !left, long).map_err(|_| MadeError::NoRoom)?;
        let n = made.line.nodes.len();
        let end = if left { made.stretch.from } else { made.stretch.to };
        let low = made.line.nodes.get(end % n).map(|n| n.p).ok_or(MadeError::NoRoom)?;
        self.outline = made.line;
        if left {
            self.left = Some(Ends { low, ..e });
        } else {
            self.right.low = low;
        }
        Ok(())
    }
}

/// Divide `outline` along `takes`, in order from the centre; `side` is its outer edge.
pub(super) fn divided(outline: &Line, takes: &[Take], side: Ends) -> Result<Vec<Panel>, MadeError> {
    let mut rest = outline.clone();
    let mut left = None;
    let mut out = vec![];
    for t in takes {
        let halves = |line: &Line, on: &Line| split(&Piece { outline: on.clone(), inner: vec![] }, line, 0.02);
        let (l, r) = (Ends::of(&t.left).ok_or(MadeError::NoRoom)?, Ends::of(&t.right).ok_or(MadeError::NoRoom)?);
        let pick = |line: &Line, down: bool, e: Ends| -> Result<Line, MadeError> {
            let made = halves(line, &rest)?;
            let whole = length(line);
            // On the outline, the edge of the panel at the centre goes down, that of the other one goes up.
            let fits = |o: &Line| {
                let edge = if down { run(o, near(o, e.top)?, near(o, e.low)?) } else { run(o, near(o, e.low)?, near(o, e.top)?) };
                edge.filter(|x| (length(x) - whole).abs() < 0.05)
            };
            made.into_iter().map(|h| h.piece.outline).find(|o| fits(o).is_some()).ok_or(MadeError::NoRoom)
        };
        let inner = pick(&t.left, true, l)?;
        let outer = pick(&t.right, false, r)?;
        out.push(Panel { outline: inner, left, right: l });
        left = Some(r);
        rest = outer;
    }
    out.push(Panel { outline: rest, left, right: side });
    // Where a line met the edge, the ends lie exactly on it.
    for p in &mut out {
        let exact = |q: Point| near(&p.outline, q).ok_or(MadeError::NoRoom);
        let ends = |e: Ends| Ok::<_, MadeError>(Ends { top: exact(e.top)?, low: exact(e.low)? });
        let (left, right) = (p.left.map(ends).transpose()?, ends(p.right)?);
        (p.left, p.right) = (left, right);
    }
    Ok(out)
}

/// The point of `line` nearest to `p`, no farther than a bit.
fn near(line: &Line, p: Point) -> Option<Point> {
    line.nodes.iter().map(|n| n.p).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).filter(|q| q.distance(p) < 0.05)
}

/// Make both edges of every seam equally long: the one nearer the centre counts.
pub(super) fn evened(panels: &mut [Panel]) -> Result<(), MadeError> {
    for i in 1..panels.len() {
        let long = panels.get(i - 1).and_then(|p| p.edge(false)).map(|l| length(&l)).ok_or(MadeError::NoRoom)?;
        if let Some(p) = panels.get_mut(i) {
            p.fitted(true, long)?;
        }
    }
    Ok(())
}

/// The same for the side seams of front and back.
pub(super) fn sides(front: &mut [Panel], back: &mut [Panel]) -> Result<(), MadeError> {
    let (Some(f), Some(b)) = (front.last(), back.last_mut()) else { return Err(MadeError::NoRoom) };
    let long = f.edge(false).map(|l| length(&l)).ok_or(MadeError::NoRoom)?;
    b.fitted(false, long)
}

/// The panels as pieces. `up` says for the outer seam of each one how far from its lower end the notches are;
/// both edges of a seam get the same.
pub(super) fn pieces(panels: &[Panel], names: &[&'static str], up: &[&[f64]]) -> Vec<Made> {
    let one = |(i, (p, name)): (usize, (&Panel, &&'static str))| {
        let mut made = Made::new(name, p.outline.clone(), 2);
        let of = |i: Option<usize>| i.and_then(|i| up.get(i)).copied().unwrap_or(&[]);
        for (edge, up) in [(p.edge(true), of(i.checked_sub(1))), (p.edge(false), of(Some(i)))] {
            let Some(edge) = edge else { continue };
            let long = length(&edge);
            made.notches.extend(up.iter().filter(|cm| **cm > 1.0 && **cm < long - 1.0).map(|cm| along(&edge, *cm)));
            made.sewn.push(edge);
        }
        made
    };
    panels.iter().zip(names).enumerate().map(one).collect()
}

/// `p` moved along with the part of a piece it lies on, when only `parts` of it moved.
pub(super) fn followed(line: &Line, parts: &[kurbo::Affine], p: Point) -> Point {
    let on = |q: &Point| line.nodes.iter().any(|n| n.p.distance(*q) < NEAR);
    let all = parts.iter().map(|by| *by * p);
    all.into_iter().find(on).unwrap_or(p)
}

impl Panel {
    /// Its lower edge, from the outer end to the inner one.
    pub fn lower(&self) -> Option<Line> {
        run(&self.outline, self.right.low, self.left.map_or(Point::ORIGIN, |e| e.low))
    }
}

/// How long the lower edges of `panels` are together.
pub(super) fn waist(panels: &[Panel]) -> Option<f64> {
    panels.iter().map(|p| p.lower().map(|l| length(&l))).sum()
}

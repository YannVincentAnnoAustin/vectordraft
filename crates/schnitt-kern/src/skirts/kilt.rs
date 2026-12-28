//! A kilt: a plain part that wraps in front, over one as wide below it, and pleats all round between them.

use kurbo::Point;

use super::SkirtError;
use crate::pleats::{Hand, Kind, Panel, SkirtMeasures, skirt};
use crate::shape::{Line, Node};

/// The measures of a kilt (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KiltMeasures {
    pub waist: f64,
    pub hip: f64,
    pub deep: f64,
    pub long: f64,
    /// More than the hip and the waist, all round.
    pub hip_ease: f64,
    pub waist_ease: f64,
    /// The width of the plain part.
    pub plain: f64,
    pub count: usize,
    /// The width of the cloth, and what the seams take of each panel.
    pub cloth: f64,
    pub panels: usize,
    /// The cloth for the fringe at the edge on top.
    pub fringe: f64,
    /// Each of the two darts in a plain part.
    pub dart: f64,
}

/// What the seams take of the width of the cloth (cm).
const SEAMS: f64 = 2.5;
/// How far a dart in the plain part is from the centre front, and how long it is.
const DART: (f64, f64) = (9.0, 9.5);

#[derive(Clone, Debug, PartialEq)]
pub struct Kilt {
    pub panels: Vec<Panel>,
    /// The centre front on the first and on the last panel, and where the fringe begins on the last.
    pub centres: [Line; 2],
    pub fringe: Option<Line>,
    pub visible: f64,
    pub depth: f64,
    /// All round once it is worn, at the waist and at the hip.
    pub worn: [f64; 2],
    /// By how much each pleat gets narrower to the waist.
    pub taken: f64,
}

pub fn kilt(m: &KiltMeasures) -> Result<Kilt, SkirtError> {
    let goal = [m.waist + m.waist_ease, m.hip + m.hip_ease];
    let plain = [m.plain - 2.0 * m.dart, m.plain];
    let [waist, width] = [goal[0] - plain[0], goal[1] - plain[1]];
    if waist < 5.0 || width < waist || DART.0 + 0.5 * m.dart > 0.5 * m.plain - 1.0 {
        return Err(SkirtError::NoRoom);
    }
    let made = skirt(&SkirtMeasures {
        width,
        waist,
        count: m.count,
        length: m.long,
        hip: m.deep,
        cloth: m.cloth - SEAMS,
        panels: m.panels,
        depth: None,
        plain: [m.plain; 2],
        edge: m.fringe,
        flare: 0.0,
        stitched: 0.0,
        kind: Kind::OneWay { under: Hand::Left },
    })?;
    let mut panels = made.panels;
    let right = panels.last().map_or(0.0, |p| p.outline.nodes.iter().map(|n| n.p.x).fold(f64::MIN, f64::max));
    let middles = [0.5 * m.plain, right - 0.5 * m.plain];
    let last = panels.len().saturating_sub(1);
    for (k, x) in [(0, middles[0]), (last, middles[1])] {
        for at in [x - DART.0, x + DART.0] {
            if let Some(p) = panels.get_mut(k).filter(|_| m.dart > 0.05) {
                p.outline = darted(&p.outline, at, m.dart).ok_or(SkirtError::NoRoom)?;
            }
        }
    }
    let down = |x: f64| Line::polyline([(x, 0.0), (x, m.long)]);
    let fringe = (m.fringe > 0.05).then(|| down(right));
    if let Some(p) = panels.last_mut().filter(|_| m.fringe > 0.05) {
        // The cloth goes on past the edge.
        for n in p.outline.nodes.iter_mut().filter(|n| (n.p.x - right).abs() < 1e-6) {
            *n = Node::corner(Point::new(right + m.fringe, n.p.y));
        }
    }
    Ok(Kilt { panels, centres: middles.map(down), fringe, visible: made.visible, depth: made.depth, worn: goal, taken: made.taken })
}

/// `outline` with a dart `wide` in its straight upper edge at `x`.
fn darted(outline: &Line, x: f64, wide: f64) -> Option<Line> {
    let spans = |a: Point, b: Point| a.y.abs() < 1.0 && (a.y - b.y).abs() < 1e-6 && a.x.min(b.x) < x - 0.5 * wide && a.x.max(b.x) > x + 0.5 * wide;
    let i = (0..outline.segments()).find(|i| outline.segment(*i).is_some_and(|s| spans(s.p0, s.p3)))?;
    let s = outline.segment(i)?;
    let way = (s.p3.x - s.p0.x).signum() * 0.5 * wide;
    let mut out = outline.clone();
    let new = [Point::new(x - way, s.p0.y), Point::new(x, s.p0.y + DART.1), Point::new(x + way, s.p0.y)];
    out.nodes.splice(i + 1..i + 1, new.map(Node::corner));
    Some(out)
}

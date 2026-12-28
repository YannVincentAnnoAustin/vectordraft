//! A pleated skirt of straight panels: how deep its pleats are, and the panels with all their folds. The
//! seams between the panels lie hidden in the middle of a pleat.

use kurbo::Point;

use super::edge::{middle, within};
use super::{Kind, Laid, Mark, Pleat, PleatError, Taper, lay};
use crate::shape::{Line, Piece, SAME, inside};
use crate::split::split;

/// How near something must be to the edge to lie on it (cm).
const NEAR: f64 = 1e-3;

/// The measures of a pleated skirt or kilt. The first values are those of a skirt that is pleated all
/// round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkirtMeasures {
    /// The finished width of the pleated part around the hip, with ease: the hip and 4 to 6 (cm).
    pub width: f64,
    /// The finished width of the same part at the waist: the waist and 2 to 3 (cm).
    pub waist: f64,
    /// How many pleats are to be seen (2 to 200).
    pub count: usize,
    /// From waist to hem (cm; 20 to 150).
    pub length: f64,
    /// From the waist down to the hip (cm; 10 to 30). Down to there the pleats get narrower to the waist.
    pub hip: f64,
    /// How wide the cloth is, without the seam allowances of a panel (cm), and how many panels of it there
    /// are (1 to 10).
    pub cloth: f64,
    pub panels: usize,
    /// How deep each pleat is (cm). Without it they are as deep as the cloth allows, but no deeper than
    /// twice the width that is to be seen, from which on they would lie on each other.
    pub depth: Option<f64>,
    /// The width of a plain part before the first pleat and behind the last one, as a kilt has (cm; 0 to
    /// 60). Without any, the skirt is closed all round and begins and ends in the middle of a pleat.
    pub plain: [f64; 2],
    /// Cloth to keep free at the outer edge of each plain part, for a hem or a fringe (cm; 0 to 10). It is
    /// not on the panel; [`edge_folds`](super::edge_folds) adds it.
    pub edge: f64,
    /// By how much each pleat to be seen is wider at the hem than at the hip (cm; 0 to 2).
    pub flare: f64,
    /// How far the pleats are stitched down from the waist (cm; 0 to 30).
    pub stitched: f64,
    /// To one side or inverted. The other kinds have their cloth on top, where the panels' seams would show.
    pub kind: Kind,
}

impl Default for SkirtMeasures {
    fn default() -> Self {
        Self {
            width: 104.0,
            waist: 78.0,
            count: 20,
            length: 60.0,
            hip: 20.0,
            cloth: 146.0,
            panels: 2,
            depth: None,
            plain: [0.0; 2],
            edge: 0.0,
            flare: 0.0,
            stitched: 15.0,
            kind: Kind::OneWay { under: super::Hand::Left },
        }
    }
}

/// One of the panels.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub outline: Line,
    pub marks: Vec<(Mark, Line)>,
    pub notches: Vec<Point>,
    pub arrows: Vec<Line>,
    /// How wide it is when the pleats are laid, at the waist and at the hip (cm). Half a pleat at its edge
    /// counts half.
    pub laid: [f64; 2],
}

/// A pleated skirt.
#[derive(Clone, Debug, PartialEq)]
pub struct Skirt {
    /// From one end to the other. All have their upper left corner at the same place.
    pub panels: Vec<Panel>,
    /// The width of each pleat to be seen at the hip, and how deep each one is there (cm).
    pub visible: f64,
    pub depth: f64,
    /// How many pleats are folded in, those in the seams included.
    pub folded: usize,
    /// By how much each one takes the waist in (cm).
    pub taken: f64,
}

/// A stretch of the finished skirt between two pleats.
type Cells = Vec<Vec<f64>>;

pub fn skirt(m: &SkirtMeasures) -> Result<Skirt, PleatError> {
    let sound = [m.width, m.waist, m.length, m.hip, m.cloth].iter().all(|v| v.is_finite() && *v > 0.0);
    if !sound || !(2..=200).contains(&m.count) || !(1..=10).contains(&m.panels) || !(m.edge >= 0.0 && m.plain.iter().all(|p| *p >= 0.0)) {
        return Err(PleatError::Depth);
    }
    if !matches!(m.kind, Kind::OneWay { .. } | Kind::Inverted) {
        return Err(PleatError::SeamShows);
    }
    if !(1.0..m.length).contains(&m.hip) {
        return Err(PleatError::NoRoom);
    }
    let visible = m.width / m.count as f64;
    let round = m.plain == [0.0; 2];
    let mut cells = vec![visible; m.count];
    if m.plain[0] > 0.0 {
        cells.insert(0, m.plain[0]);
    }
    if m.plain[1] > 0.0 {
        cells.push(m.plain[1]);
    }
    let folded = if round { cells.len() } else { cells.len() - 1 };
    // As deep as the cloth allows.
    let fits = |depth: f64| divided(&cells, depth, m, round, usize::MAX).is_some();
    let depth = match m.depth {
        Some(d) if (10.0 * SAME..=super::DEEPEST).contains(&d) => d,
        Some(_) => return Err(PleatError::Depth),
        None => deepest(2.0 * visible, fits),
    };
    if depth < 0.1 || !fits(depth) {
        return Err(PleatError::ClothTooNarrow);
    }
    // The pleats are shared out evenly among the panels.
    let shared = (1..=cells.len()).find_map(|most| divided(&cells, depth, m, round, most)).ok_or(PleatError::ClothTooNarrow)?;
    let taken = (m.width - m.waist) / folded as f64;
    let count = shared.len();
    let panel = |(i, cells): (usize, &Vec<f64>)| panel(cells, [round || i > 0, round || i + 1 < count], depth, taken, m);
    let panels = shared.iter().enumerate().map(panel).collect::<Result<_, _>>()?;
    Ok(Skirt { panels, visible, depth, folded, taken })
}

fn deepest(most: f64, fits: impl Fn(f64) -> bool) -> f64 {
    if fits(most) {
        return most;
    }
    let (mut low, mut high) = (0.0, most);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if fits(middle) { low = middle } else { high = middle }
    }
    low
}

/// The stretches on each panel, no more than `most` on one. None when they need more panels than there are.
fn divided(cells: &[f64], depth: f64, m: &SkirtMeasures, round: bool, most: usize) -> Option<Cells> {
    let mut out: Cells = vec![];
    let mut now: Vec<f64> = vec![];
    let count = cells.len();
    // A panel begins and ends with half a pleat, unless the skirt does there.
    let wide = |now: &[f64], first: bool, last: bool| {
        let ends = [first, last].iter().map(|outer| if *outer && !round { m.edge } else { 0.5 * depth }).sum::<f64>();
        now.iter().sum::<f64>() + depth * now.len().saturating_sub(1) as f64 + ends
    };
    for (i, cell) in cells.iter().enumerate() {
        now.push(*cell);
        if now.len() > most || wide(&now, out.is_empty(), i + 1 == count) > m.cloth + 1e-9 {
            now.pop();
            if now.is_empty() {
                return None;
            }
            out.push(std::mem::replace(&mut now, vec![*cell]));
            if wide(&now, false, i + 1 == count) > m.cloth + 1e-9 {
                return None;
            }
        }
    }
    out.push(now);
    (out.len() <= m.panels).then_some(out)
}

/// The panel with `cells`, with half a pleat at its start and its end where `half` says so.
fn panel(cells: &[f64], half: [bool; 2], depth: f64, taken: f64, m: &SkirtMeasures) -> Result<Panel, PleatError> {
    // It is pleated with a bit more at such an end and cut there in the middle of the pleat.
    let spare = depth + taken.abs() + 1.0;
    let mut all: Vec<f64> = cells.to_vec();
    if half[0] {
        all.insert(0, spare);
    }
    if half[1] {
        all.push(spare);
    }
    let mut at = 0.0;
    let mut lines = vec![];
    for cell in all.iter().take(all.len().saturating_sub(1)) {
        at += cell;
        lines.push(at);
    }
    let whole: f64 = all.iter().sum();
    let laid = [0.0, whole].into_iter().zip([1.0, -1.0]).zip(half).map(|((x, way), h)| if h { x + way * spare } else { x }).collect::<Vec<_>>();
    let ends = half.iter().filter(|h| **h).count() as f64;
    let hip = laid.iter().rev().copied().reduce(|a, b| a - b).unwrap_or(whole);
    let taken_all = taken * (lines.len() as f64 - 0.5 * ends);
    let taper = [Taper { narrower: taken, over: m.hip }, Taper { narrower: -m.flare, over: 0.9 * (m.length - m.hip) }];
    let pleat = |x: &f64| Pleat { taper, stitched: m.stitched, ..Pleat::new(Point::new(*x, 0.0), Point::new(*x, m.length), m.kind, [depth; 2]) };
    let plain = Line::polygon([(0.0, 0.0), (whole, 0.0), (whole, m.length), (0.0, m.length)]);
    let (mut outline, laids): (Line, Vec<Laid>) = if lines.is_empty() {
        (plain, vec![])
    } else {
        let made = lay(&Piece { outline: plain, inner: vec![] }, &lines.iter().map(pleat).collect::<Vec<_>>(), Some(Point::new(1e-3, 1.0)), NEAR)?;
        (made.outline, made.pleats)
    };
    let centre = |l: Option<&Laid>| {
        let (a, b) = middle(l?, [depth; 2], taper)?;
        a.zip(b)
    };
    let cuts = [centre(laids.first()).filter(|_| half[0]), centre(laids.last()).filter(|_| half[1])];
    for (cut, right) in cuts.into_iter().zip([true, false]) {
        let Some((a, b)) = cut else { continue };
        let halves = split(&Piece { outline: outline.clone(), inner: vec![] }, &Line::polyline([a, b]), NEAR).map_err(|_| PleatError::NoRoom)?;
        let look = a.midpoint(b) + kurbo::Vec2::new(if right { 0.02 } else { -0.02 }, 0.0);
        let kept = halves.into_iter().find(|h| inside(&h.piece.outline.to_path(), look)).ok_or(PleatError::NoRoom)?;
        outline = kept.piece.outline;
    }
    // To the upper left corner.
    let corner = cuts[0].map_or(Point::ZERO, |(a, _)| a);
    let by = kurbo::Affine::translate(Point::ZERO - corner);
    let on: Vec<Laid> = laids.iter().map(|l| within(l, &outline)).collect();
    // A fold on the seam is the seam.
    let edge = |l: &Line| cuts.iter().flatten().any(|(a, b)| l.nodes.iter().all(|n| (*b - *a).cross(n.p - *a).abs() < NEAR * m.length));
    let marks = on.iter().flat_map(|l| &l.marks).filter(|(_, l)| !edge(l)).map(|(k, l)| (*k, l.turned(by))).collect();
    let notches = on.iter().flat_map(|l| &l.notches).filter(|p| !edge(&Line::polyline([**p]))).map(|p| by * *p).collect();
    let arrows = on.iter().flat_map(|l| &l.arrows).map(|l| l.turned(by)).collect();
    Ok(Panel { outline: outline.turned(by), marks, notches, arrows, laid: [hip - taken_all, hip] })
}

//! The measures of a model in one size.

use super::anatomy::{at, long};
use super::find::{Around, Lines, Tube, heights, width};
use super::follow::waist_of;
use super::plan::{Plan, low, top};
use super::rule::State;
use super::solve::growth;
use crate::meet::hits;
use crate::shape::Line;

/// The measures of a model (cm), around the whole body. What it doesn't have is missing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    pub bust: Option<f64>,
    pub waist: Option<f64>,
    pub hip: Option<f64>,
    /// From the highest point of the body's pieces down to their hem.
    pub length: Option<f64>,
    /// Around a sleeve at the underarm, and its length.
    pub arm: Option<f64>,
    pub sleeve: Option<f64>,
    /// How much two seams that are sewn together differ more than they did, at most.
    pub off: f64,
}

impl Told {
    pub(super) fn of(plan: &Plan, base: &State, now: &State) -> Self {
        let lines = &now.lines;
        let l = Lines { lines, parts: &plan.parts };
        let twice = if plan.whole { 1.0 } else { 2.0 };
        let around = &plan.tubes[..plan.around];
        let first = around.first();
        let across = |t: &Tube, level: f64| -> f64 {
            let off = heights(&t.hangs, lines);
            twice * t.pieces.iter().map(|i| inside(&lines[*i], level - off[*i])).sum::<f64>()
        };
        let levels = |t: &Tube| plan.tubes.iter().position(|o| std::ptr::eq(o, t)).map_or([0.0; 2], |k| now.levels[k]);
        let hems = |t: &Tube| twice * t.pieces.iter().map(|i| long(&lines[*i], &plan.parts[*i].segs(&plan.parts[*i].hem))).sum::<f64>();
        let bust = first.filter(|t| t.shape == Around::Bodice).map(|t| twice * under_width(&l, plan, t, &now.under));
        let waist = first.map(|t| match t.shape {
            Around::Skirt => twice * t.pieces.iter().map(|i| long(&lines[*i], &plan.parts[*i].segs(&plan.parts[*i].top))).sum::<f64>(),
            Around::Leg => {
                twice * t.pieces.iter().map(|i| long(&lines[*i], &waist_of(&Lines { lines: &plan.drawn, parts: &plan.parts }, t, *i))).sum::<f64>()
            }
            _ if levels(t)[0] > low(lines, t) - 0.5 => hems(t),
            _ => across(t, levels(t)[0]),
        });
        let hip = around.last().filter(|t| levels(t)[1] < low(lines, t)).map(|t| across(t, levels(t)[1]));
        let sleeve = plan.tubes.get(plan.around);
        let reach = sleeve.map(|t| low(lines, t) - top(lines, t));
        let differ = plan.sewn().iter().map(|s| growth(s, &base.lines, lines).abs()).fold(0.0, f64::max);
        Self {
            bust,
            waist: waist.filter(|w| *w > 1.0),
            hip,
            length: first.map(|_| around.iter().map(|t| low(lines, t) - top(lines, t)).sum()),
            arm: sleeve.map(|t| under_width(&l, plan, t, &now.under)),
            sleeve: reach,
            off: differ,
        }
    }
}

/// How wide the pieces of `t` are at the underarm, together.
fn under_width(l: &Lines<'_>, plan: &Plan, t: &Tube, under: &[f64]) -> f64 {
    let one = |i: &usize| {
        let own = plan.under_of(t, *i);
        let level = own.iter().map(|k| at(&l.lines[*i], *k).y).sum::<f64>() / own.len().max(1) as f64;
        width(l, *i, if own.is_empty() { under[*i] } else { level })
    };
    t.pieces.iter().map(one).sum()
}

/// How much of the level line at `y` lies on the piece.
fn inside(line: &Line, y: f64) -> f64 {
    let level = kurbo::Line::new((-1e4, y), (1e4, y));
    let mut at: Vec<f64> = line.iter_segments().flat_map(|s| hits(&s, level)).map(|h| h.on_line * 2e4 - 1e4).collect();
    at.sort_by(f64::total_cmp);
    at.as_chunks::<2>().0.iter().map(|[a, b]| b - a).sum()
}

//! What the Measure tool reads off a line under the pointer: how long the stretch there is, and the
//! whole seam from corner to corner when that is more than it. Every line that shows counts, locked
//! ones and guides too; nothing is changed.

use std::sync::Arc;

use craft_geom::kurbo::{Affine, BezPath, Shape};
use craft_geom::{Point, Rect};
use schnitt_kern::Line;
use schnitt_kern::allowance::keep::holds;
use schnitt_kern::measure::{Seam, seams, segment_length};
use vectorcraft_doc::{Node, NodeKind};

use super::bridge::{self, PT_PER_CM, to_cm};
use super::pick::{REACH, path_of};
use crate::{Overlay, ToolContext};

const SEAM: [u8; 3] = [0x00, 0xa8, 0xff];
const STRETCH: [u8; 3] = [0xff, 0x8a, 0x00];

/// The line under the pointer: what is highlighted and what is written.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The pointer's place (pt).
    at: Point,
    /// The segment under it.
    stretch: BezPath,
    /// The seam that segment belongs to, when it has more segments.
    seam: Option<BezPath>,
    /// `Length: …`, or `Segment: …` over `Whole seam: …`, in the document's unit.
    pub text: String,
}

/// The line that shows nearest to `p`, and the number of its segment there.
fn line_under(cx: &ToolContext, p: Point) -> Option<(Line, usize)> {
    let reach = cx.tol(REACH);
    let at = to_cm(p);
    let mut best: Option<(f64, Line, usize)> = None;
    let mut waiting: Vec<&Arc<Node>> = cx.doc.layers.iter().collect();
    // The last in paint order comes first, so that of two lines on each other the upper one counts.
    while let Some(n) = waiting.pop() {
        if !n.visible || (cx.hide_templates && matches!(n.kind, NodeKind::Layer { template: true, .. })) {
            continue;
        }
        if let NodeKind::Path { path, guide, .. } = &n.kind
            && (!guide || cx.guides_visible)
            && path.control_bounds().is_some_and(|b: Rect| b.inflate(reach, reach).contains(p))
        {
            for sp in &path.subpaths {
                let line = bridge::line_in(n, sp);
                let Some(near) = line.nearest(at).filter(|q| q.distance * PT_PER_CM <= reach) else { continue };
                if best.as_ref().is_none_or(|(d, ..)| near.distance < *d - 1e-9) {
                    best = Some((near.distance, line, near.seg));
                }
            }
        }
        waiting.extend(n.children().into_iter().flatten());
    }
    best.map(|(_, line, seg)| (line, seg))
}

fn segments_of(line: &Line, seam: &Seam) -> usize {
    let n = line.nodes.len().max(1);
    if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from }
}

/// What the line under `p` reads.
pub fn read(cx: &ToolContext, p: Point) -> Option<Reading> {
    let (line, seg) = line_under(cx, p)?;
    let s = line.segment(seg)?;
    let stretch = Affine::scale(PT_PER_CM) * s.to_path(0.1);
    let long = |cm: f64| cx.len(cm * PT_PER_CM);
    let segment = segment_length(&line, seg);
    let seam = seams(&line).into_iter().find(|s| holds(&line, s, seg)).filter(|s| segments_of(&line, s) > 1);
    let text = match &seam {
        Some(seam) => format!("Segment: {}\nWhole seam: {}", long(segment), long(seam.length)),
        None => format!("Length: {}", long(segment)),
    };
    Some(Reading { at: p, stretch, seam: seam.map(|s| path_of(&line, &s)), text })
}

impl Reading {
    /// The highlighted line and its length at the pointer.
    pub fn overlays(&self) -> Vec<Overlay> {
        let path = |path: &BezPath, color, width| Overlay::Path { path: path.clone(), color, width, dashed: false };
        let mut out: Vec<Overlay> = self.seam.iter().map(|s| path(s, SEAM, 2.0)).collect();
        out.push(path(&self.stretch, STRETCH, 3.0));
        out.push(Overlay::Measure { p: self.at, text: self.text.clone() });
        out
    }
}

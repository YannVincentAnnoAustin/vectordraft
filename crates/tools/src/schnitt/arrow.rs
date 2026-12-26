//! What Direct Selection picks of a pattern line. Its points that only shape the curve are for the Curve
//! tool: they are never picked alone, and move along with the stretch of the line they shape.

use craft_geom::PathData;
use vectorcraft_doc::{AnchorRef, Node};

use super::bridge::only_shapes;

/// The anchors from one that divides path `n` to the next one, with those between them, when segment `seg` of
/// subpath `si` touches one that only shapes it.
pub fn stretch(n: &Node, si: usize, seg: usize) -> Option<Vec<AnchorRef>> {
    let sp = n.path_data()?.subpaths.get(si)?;
    let count = sp.anchors.len();
    let shapes = |i: usize| sp.anchors.get(i % count.max(1)).is_some_and(|a| only_shapes(n, a));
    if !shapes(seg) && !shapes(seg + 1) {
        return None;
    }
    let (mut first, mut last) = (seg % count, (seg + 1) % count);
    let mut out = vec![first, last];
    // All the way round at most, where nothing divides the line.
    while shapes(first) && out.len() < count && (sp.closed || first > 0) {
        first = (first + count - 1) % count;
        out.push(first);
    }
    while shapes(last) && out.len() < count && (sp.closed || last + 1 < count) {
        last = (last + 1) % count;
        out.push(last);
    }
    out.sort_unstable();
    out.dedup();
    Some(out.into_iter().map(|i| (si, i)).collect())
}

/// What a marquee picks of path `n`: the points in it (`inside`) that divide the line, those between two of them,
/// and the stretches it crosses (`crossed` segments).
pub fn picked(n: &Node, path: &PathData, inside: &[AnchorRef], crossed: &[AnchorRef]) -> Vec<AnchorRef> {
    let shapes = |(si, ai): AnchorRef| path.subpaths.get(si).and_then(|sp| sp.anchors.get(ai)).is_some_and(|a| only_shapes(n, a));
    let mut out: Vec<AnchorRef> = inside.iter().copied().filter(|a| !shapes(*a)).collect();
    let mut between = vec![];
    for (si, sp) in path.subpaths.iter().enumerate() {
        for ai in (0..sp.anchors.len()).filter(|ai| shapes((si, *ai))) {
            let around = stretch(n, si, ai).unwrap_or_default();
            // Nothing divides the line: all of it has to be in the marquee.
            let ends: Vec<AnchorRef> = around.iter().copied().filter(|a| !shapes(*a)).collect();
            let whole = if ends.is_empty() { around.iter().all(|a| inside.contains(a)) } else { ends.iter().all(|a| inside.contains(a)) };
            if whole {
                between.push((si, ai));
            }
        }
    }
    out.extend(between);
    out.extend(crossed.iter().filter_map(|(si, seg)| stretch(n, *si, *seg)).flatten());
    out.sort_unstable();
    out.dedup();
    out
}

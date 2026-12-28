//! The contour waistband: the upper strip of a skirt with its darts closed, and the skirt without it.

use kurbo::{Affine, Point, Vec2};

use super::curve::{closed, pt};
use super::lining::{beside_line, between, longer};
use super::{Base, Input, Made, MadeError, Measure, Need, Role, Set, cm};
use crate::measure::{directions, seam_line, seams};
use crate::over::{Over, Seams, over};
use crate::seam::turn;
use crate::shape::{Line, Node, backwards};
use crate::split::crossings;

pub(super) const NEEDS: &[Need] =
    &[Need::Piece { label: "Front skirt", seams: &["Waist", "Centre front"] }, Need::Piece { label: "Back skirt", seams: &["Waist", "Centre back"] }];
pub(super) const MEASURES: &[Measure] = &[cm("width", "Width of the band", 5.0, 1.0, 20.0)];

/// A bend at a closed dart up to this is made round (radians).
const KINK: f64 = 0.4;

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let mut out = vec![];
    for (base, names) in input.pieces.iter().zip([["Front band", "Front skirt"], ["Back band", "Back skirt"]]) {
        out.extend(one(base, set.get("width"), names)?);
    }
    Ok(out)
}

fn one(base: &Base, width: f64, [band_name, rest_name]: [&'static str; 2]) -> Result<Vec<Made>, MadeError> {
    let outline = &base.piece.outline;
    let [waist, centre, ..] = base.seams.as_slice() else { return Err(MadeError::NoSeam("Centre front")) };
    let whole = over(outline, *waist).filter(|o| !o.blocked).ok_or(MadeError::DartStays)?;
    let (band, lower) = strip(outline, &whole, width).ok_or(MadeError::NoRoom)?;
    let (Some(start), Some(end)) = (lower.nodes.first().map(|n| n.p), lower.nodes.last().map(|n| n.p)) else { return Err(MadeError::NoRoom) };

    // Back on the skirt with its darts open: a stretch of it for each part of the waist.
    let tips = tips(outline, &whole.seams)?;
    let mut stretches: Vec<Line> = vec![];
    let mut left = lower.clone();
    let mut nodes: Vec<Node> = vec![];
    for (k, (part, by)) in whole.parts.iter().enumerate() {
        let back = by.inverse();
        let mut own = left.clone();
        if let (Some(tip), Some(joint)) = (tips.get(k), part.nodes.last()) {
            let leg = Line::polyline([joint.p, *by * *tip]);
            let at = crossings(&left, &leg).into_iter().next().ok_or(MadeError::DartStays)?;
            [own, left] = parted(&left, at)?;
            nodes.extend(ends_cleared(own.turned(back)).nodes);
            nodes.push(Node::corner(*tip));
        } else {
            nodes.extend(ends_cleared(own.turned(back)).nodes);
        }
        stretches.push(own.turned(back));
    }
    let (Some(a), Some(b)) = (nodes.first().map(|n| n.p), nodes.last().map(|n| n.p)) else { return Err(MadeError::NoRoom) };
    let mut old = outline.clone();
    let mut put = |p: Point| {
        let at = old.nearest(p).filter(|at| at.distance < 0.06)?;
        let i = old.insert(at.seg, at.t)?;
        old.nodes.get(i).map(|n| n.p)
    };
    let (from, to) = (put(b).ok_or(MadeError::NoRoom)?, put(a).ok_or(MadeError::NoRoom)?);
    let rest = super::frame::run(&old, from, to).ok_or(MadeError::NoRoom)?;
    let skirt = closed(&[Line { nodes, closed: false }, rest]);

    let mut band_piece = Made::new(band_name, band, 2);
    let centre_line = seams(outline).get(*centre).map(|s| seam_line(outline, s)).ok_or(MadeError::NoSeam("Centre front"))?;
    let edge = fold(&whole.parts, &centre_line, [start, end]).ok_or(MadeError::Centre)?;
    band_piece = band_piece.on_fold(edge.0, edge.1).grained(edge.1 - edge.0);
    band_piece.notches = whole.parts.iter().skip(1).filter_map(|(l, _)| l.nodes.first().map(|n| n.p)).collect();
    band_piece.sewn = vec![lower];
    let mut skirt = Made::new(rest_name, skirt, 1);
    skirt.sewn = stretches;
    skirt.lines = kept(base, &skirt.outline);
    Ok(vec![band_piece, skirt])
}

/// The strip `width` wide along the waist with its darts closed, and its lower edge, in the waist's direction.
fn strip(outline: &Line, waist: &Over, width: f64) -> Option<(Line, Line)> {
    let all = seams(outline);
    let (n, sense) = (all.len(), outline.signed_area().signum());
    let ((first, last), (one, two)) = ((waist.seams.first()?, waist.seams.last()?), (waist.parts.first()?, waist.parts.last()?));
    // The edges beside the waist, where they are once the darts are closed.
    let before = seam_line(outline, all.get((first + n - 1) % n)?).turned(one.1);
    let after = seam_line(outline, all.get((last + 1) % n)?).turned(two.1);
    let top = rounded(&waist.line);
    let inner = beside_line(&top, -width * sense)?;
    let long = longer(&inner);
    let meets = |edge: &Line, near: Point| crossings(&long, edge).into_iter().min_by(|a, b| a.distance(near).total_cmp(&b.distance(near)));
    let (a, b) = (meets(&before, inner.nodes.first()?.p)?, meets(&after, inner.nodes.last()?.p)?);
    let lower = between(&inner, Some(a), Some(b))?;
    let ([_, up], [down, _]) = (parted(&before, a).ok()?, parted(&after, b).ok()?);
    Some((closed(&[top, down, backwards(&lower), up]), lower))
}

/// The lines of the skirt that still lie on it.
fn kept(base: &Base, outline: &Line) -> Vec<(Line, Role)> {
    let path = outline.to_path();
    let on = |l: &&Line| l.nodes.iter().all(|n| crate::shape::inside(&path, n.p) || outline.nearest(n.p).is_some_and(|at| at.distance < 0.01));
    base.piece.inner.iter().filter(on).map(|l| (l.clone(), Role::Kept)).collect()
}

/// The tips of the darts between the parts of a seam, in its order.
fn tips(outline: &Line, parts: &[usize]) -> Result<Vec<Point>, MadeError> {
    let at = Seams::of(outline);
    let tip = |i: &usize| at.beyond(*i, true).map(|(d, _)| d.tip).ok_or(MadeError::DartStays);
    parts.iter().take(parts.len().saturating_sub(1)).map(tip).collect()
}

/// The edge at the centre, from the waist to the band's lower edge.
fn fold(parts: &[(Line, Affine)], centre: &Line, [start, end]: [Point; 2]) -> Option<(Point, Point)> {
    let (first, last) = (parts.first()?, parts.last()?);
    let (a, b) = (first.0.nodes.first()?.p, last.0.nodes.last()?.p);
    let on = |by: &Affine, p: Point| centre.nearest(by.inverse() * p).is_some_and(|n| n.distance < 0.01);
    if on(&first.1, a) {
        Some((a, start))
    } else if on(&last.1, b) {
        Some((b, end))
    } else {
        None
    }
}

/// An open line without handles beyond its ends.
fn ends_cleared(mut line: Line) -> Line {
    if let Some(n) = line.nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = line.nodes.last_mut() {
        *n = n.without_out();
    }
    line
}

fn parted(line: &Line, p: Point) -> Result<[Line; 2], MadeError> {
    let mut line = line.clone();
    let at = line.nearest(p).ok_or(MadeError::NoRoom)?;
    let i = line.insert(at.seg, at.t).ok_or(MadeError::NoRoom)?;
    let part = |nodes: &[Node]| ends_cleared(Line { nodes: nodes.to_vec(), closed: false });
    Ok([part(line.nodes.get(..=i).unwrap_or(&[])), part(line.nodes.get(i..).unwrap_or(&[]))])
}

/// The waist runs without a kink where the darts were.
fn rounded(line: &Line) -> Line {
    let mut out = line.clone();
    let n = line.nodes.len();
    for i in 1..n.saturating_sub(1) {
        let kink = turn(line, i);
        let (Some(arrive), Some(leave)) = directions(line, i) else { continue };
        if !(1e-4..KINK).contains(&kink) || line.nodes.get(i).is_none_or(|k| k.divides) {
            continue;
        }
        let way: Vec2 = (arrive + leave).normalize();
        let other = |k: usize| line.nodes.get(k).map_or(pt(0.0, 0.0), |n| n.p);
        let Some(node) = out.nodes.get_mut(i) else { continue };
        let long = |h: Point, far: Point| if h == node.p { node.p.distance(far) / 3.0 } else { node.p.distance(h) };
        let (back, on) = (long(node.h_in, other(i - 1)), long(node.h_out, other(i + 1)));
        (node.h_in, node.h_out, node.smooth) = (node.p - way * back, node.p + way * on, true);
    }
    out
}

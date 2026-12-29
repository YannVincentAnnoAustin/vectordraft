//! Waistbands from the length of the waist, and strips cut on the bias.

use kurbo::Vec2;

use super::curve::{along, bent, chain, closed, pt, straight};
use super::{Input, Made, MadeError, Measure, Need, Role, Set, cm, flag, joins};
use crate::shape::Line;

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The waist from one end of the band to the other, darts closed")];
pub(super) const SEAMS: &[Need] = &[Need::Lengths("The edges the strip is sewn to")];

const LENGTH: Measure = cm("length", "Waist", 76.0, 5.0, 300.0);
const LAP: Measure = cm("lap", "Underlap", 3.0, 0.0, 15.0);

pub(super) const STRAIGHT: &[Measure] = &[
    LENGTH,
    cm("width", "Finished width", 3.5, 1.0, 15.0),
    LAP,
    flag("folded", "In one with its inside", true),
    flag("elastic", "Elastic in the back", false),
    cm("over", "Elastic over the last part, this long", 25.0, 2.0, 200.0),
    cm("shorter", "Elastic shorter by", 6.0, 0.0, 100.0),
];
pub(super) const POINTED: &[Measure] = &[
    LENGTH,
    cm("width", "Finished width", 4.5, 1.0, 15.0),
    LAP,
    cm("point", "Point in the middle: up, or down when below 0", 3.0, -8.0, 8.0),
    cm("reach", "Where the point begins, from the middle", 12.0, 2.0, 60.0),
];
pub(super) const BIAS: &[Measure] = &[
    cm("length", "Length of the edge", 100.0, 1.0, 5000.0),
    cm("width", "Width of the strip", 4.0, 0.5, 30.0),
    cm("extra", "Longer by", 2.0, 0.0, 20.0),
    cm("longest", "Longest strip the cloth allows", 100.0, 10.0, 500.0),
];

/// The outline of a strip with an underlap at its right end, from its sewn edge at y = 0 up to `-high`.
/// The sewn edge is two seams, the waist and the lap, so that the waist can be measured on it.
fn strip(long: f64, lap: f64, bottom: Line, top: Line, high: f64) -> Line {
    let far = long + lap;
    let mut parts = vec![bottom];
    if lap > 0.0 {
        parts.push(straight(pt(long, 0.0), pt(far, 0.0)));
    }
    parts.extend([straight(pt(far, 0.0), pt(far, -high)), top, straight(pt(0.0, -high), pt(0.0, 0.0))]);
    closed(&parts)
}

/// The notches on the waist: where its seams meet, and where the lap begins.
fn notches(input: &Input, sewn: &Line, long: f64, lap: f64) -> Vec<kurbo::Point> {
    let mut out: Vec<_> = joins(input).into_iter().map(|s| along(sewn, s * long)).collect();
    if lap > 0.0 {
        out.push(pt(long, 0.0));
    }
    out
}

/// A button in the middle of the lap and a buttonhole at the other end.
fn closing(made: &mut Made, long: f64, lap: f64, width: f64) {
    if lap < 1.0 {
        return;
    }
    let (y, x) = (-0.5 * width, long + 0.5 * lap);
    made.lines.push((straight(pt(x - 0.3, y), pt(x + 0.3, y)), Role::Button));
    made.lines.push((straight(pt(x, y - 0.3), pt(x, y + 0.3)), Role::Button));
    made.lines.push((straight(pt(1.0, y), pt(3.0, y)), Role::Buttonhole));
}

pub(super) fn straight_grain(made: Made) -> Made {
    made.grained(Vec2::new(1.0, 0.0))
}

pub(super) fn straight_band(name: &'static str, long: f64, width: f64, lap: f64, folded: bool) -> (Made, Line) {
    let high = if folded { 2.0 * width } else { width };
    let sewn = straight(pt(0.0, 0.0), pt(long, 0.0));
    let outline = strip(long, lap, sewn.clone(), straight(pt(long + lap, -high), pt(0.0, -high)), high);
    let mut made = straight_grain(Made::new(name, outline, if folded { 1 } else { 2 }));
    if folded {
        made.lines.push((straight(pt(0.0, -width), pt(long + lap, -width)), Role::Fold));
    }
    made.sewn = vec![sewn.clone()];
    (made, sewn)
}

pub(super) fn plain(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (long, width, lap) = (set.length(input)?, set.get("width"), set.get("lap"));
    let (mut made, sewn) = straight_band("Waistband", long, width, lap, set.on("folded"));
    made.notches = notches(input, &sewn, long, lap);
    closing(&mut made, long, lap, width);
    if !set.on("elastic") {
        return Ok(vec![made]);
    }
    let from = long - set.get("over");
    let band = set.get("over") - set.get("shorter");
    if band < 1.0 || from < 0.0 {
        return Err(MadeError::NoRoom);
    }
    made.lines.push((straight(pt(from, 0.0), pt(from, -width)), Role::Seam));
    let elastic = Line::polygon([pt(0.0, 0.0), pt(band, 0.0), pt(band, -width), pt(0.0, -width)]);
    Ok(vec![made, straight_grain(Made::new("Elastic", elastic, 1))])
}

pub(super) fn pointed(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (long, width, lap, point) = (set.length(input)?, set.get("width"), set.get("lap"), set.get("point"));
    let middle = 0.5 * long;
    let reach = set.get("reach").min(middle - 0.5);
    if reach < 1.0 {
        return Err(MadeError::NoRoom);
    }
    // From one end to the other at height `y`, with the point `by` upwards.
    let edge = |from: f64, to: f64, y: f64, by: f64| {
        let way = (to - from).signum();
        let (a, b, tip) = (pt(middle - way * reach, y), pt(middle + way * reach, y), pt(middle, y - by));
        let (flat, steep) = (Vec2::new(way * 0.5 * reach, 0.0), Vec2::new(way * 0.3 * reach, 0.0));
        let up = Vec2::new(0.0, -0.45 * by);
        chain(&[straight(pt(from, y), a), bent(a, flat, tip, steep + up), bent(tip, steep - up, b, flat), straight(b, pt(to, y))])
    };
    let sewn = straight(pt(0.0, 0.0), pt(long, 0.0));
    let bottom = if point < 0.0 { edge(0.0, long, 0.0, point) } else { sewn.clone() };
    let top = if point > 0.0 { edge(long + lap, 0.0, -width, point) } else { straight(pt(long + lap, -width), pt(0.0, -width)) };
    let mut made = straight_grain(Made::new("Waistband", strip(long, lap, bottom, top, width), 2));
    if point < 0.0 {
        // The point lies on the skirt below the waist.
        made.lines.push((sewn.clone(), Role::Seam));
    }
    made.notches = notches(input, &sewn, long, lap);
    if point < 0.0 {
        made.notches.retain(|p| (p.x - middle).abs() >= reach);
        made.notches.push(pt(middle, -point));
    }
    made.sewn = vec![sewn];
    closing(&mut made, long, lap, width);
    Ok(vec![made])
}

/// Strips at 45 degrees to the grain, with ends along the grain, that are joined to the whole length.
pub(super) fn bias(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (long, width) = (set.length(input)? + set.get("extra"), set.get("width"));
    let pieces = (long / set.get("longest")).ceil().max(1.0);
    let each = long / pieces;
    let sewn = straight(pt(0.0, 0.0), pt(each, 0.0));
    let corners = [pt(0.0, 0.0), pt(each, 0.0), pt(each + width, -width), pt(width, -width)];
    let mut made = Made::new("Bias strip", Line::polygon(corners), pieces as usize);
    let middle = pt(0.5 * (each + width), -0.5 * width);
    let along = Vec2::new(0.42 * width, -0.42 * width);
    made = made.grained_between(middle - along, middle + along);
    if pieces == 1.0 && input.lengths.len() > 1 {
        let edge = long - set.get("extra");
        made.notches = joins(input).into_iter().map(|s| pt(s * edge, 0.0)).collect();
    }
    made.sewn = vec![sewn];
    Ok(vec![made])
}

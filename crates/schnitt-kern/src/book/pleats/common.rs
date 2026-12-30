//! What all pleat functions share: sides on the screen, the drawn lines, lengths with the pleats laid.

use kurbo::{Affine, Point, Vec2};

use super::super::{Change, Drawn, Inner, Look, Outcome, Unit};
use crate::measure::{Seam, seams, segment_length};
use crate::pleats::{Hand, Kind, Laid, Mark, Pleated};
use crate::seam::Stretch;
use crate::shape::Line;

/// How near a click must be to the edge (cm).
pub(super) const REACH: f64 = 0.1;

/// Does `v` point right, or down when it is steeper than level?
fn forward(v: Vec2) -> bool {
    if v.x.abs() >= v.y.abs() { v.x > 0.0 } else { v.y > 0.0 }
}

/// The side of the line from `start` to `end` that is seen right or below on the screen, or the other one.
pub(super) fn side(start: Point, end: Point, right: bool) -> Hand {
    if forward(Hand::Left.square(end - start)) == right { Hand::Left } else { Hand::Right }
}

/// The pleat of choice `way` whose arrow points to the screen side `right`.
pub(super) fn kind_of(way: usize, start: Point, end: Point, right: bool) -> Kind {
    match way {
        0 => Kind::OneWay { under: side(start, end, right).other() },
        1 => Kind::Inverted,
        _ => Kind::Box,
    }
}

fn mark(m: Mark) -> (&'static str, Look) {
    match m {
        Mark::Fold => ("Faltenbruch", Look::Fold),
        Mark::Hidden => ("Innerer Faltenbruch", Look::Help),
        Mark::Place => ("Anlegelinie", Look::Plain),
        Mark::Stitch => ("Steppnaht", Look::Plain),
    }
}

/// The lines and arrows of laid pleats.
pub(in crate::book) fn drawn<'a>(marks: impl IntoIterator<Item = &'a (Mark, Line)>, arrows: impl IntoIterator<Item = &'a Line>) -> Vec<Drawn> {
    let line = |(m, l): &(Mark, Line)| {
        let (name, look) = mark(*m);
        Drawn { line: l.clone(), name, look }
    };
    let arrow = |l: &Line| Drawn { line: l.clone(), name: "Faltenpfeil", look: Look::Arrow };
    marks.into_iter().map(line).chain(arrows.into_iter().map(arrow)).collect()
}

/// What becomes of the piece that got `made`.
pub(in crate::book) fn change(piece: usize, made: &Pleated) -> Change {
    let inner = made.inner.iter().map(|i| Inner { line: i.line.clone(), from: i.from, divided: i.divided }).collect();
    let moved = made.parts.iter().filter(|(_, by)| *by != Affine::IDENTITY).map(|(l, by)| (l.turned(*by), *by)).collect();
    Change {
        piece,
        outline: Some(made.outline.clone()),
        segments: made.from.iter().map(|s| Some(*s)).collect(),
        inner: Some(inner),
        moved,
        lines: drawn(made.pleats.iter().flat_map(|l| &l.marks), made.pleats.iter().flat_map(|l| &l.arrows)),
        notches: made.pleats.iter().flat_map(|l| l.notches.iter().copied()).collect(),
    }
}

/// How long the stretches of `new` are that come from the seam `seam` of `old` and are seen once the
/// pleats are laid: what lies in a pleat doesn't count.
pub(in crate::book) fn laid_length(old: &Line, seam: &Seam, new: &Line, from: &[usize], laid: &[Laid]) -> f64 {
    let on: Vec<usize> = Stretch { from: seam.from, to: seam.to }.segments(old).collect();
    let hidden = |i: usize| {
        let Some(s) = new.segment(i) else { return false };
        let middle = kurbo::ParamCurve::eval(&s, 0.5);
        laid.iter().flat_map(|l| &l.layers).any(|l| l.outline.nearest(middle).is_some_and(|n| n.distance < 1e-6))
    };
    from.iter().enumerate().filter(|(i, s)| on.contains(s) && !hidden(*i)).map(|(i, _)| segment_length(new, i)).sum()
}

/// The seam of `outline` that `p` lies on; at a corner the one of the two that got more cloth.
fn seam_at(outline: &Line, p: Point, new: &Line, from: &[usize]) -> Option<Seam> {
    let near = |s: &Seam| {
        let on = Stretch { from: s.from, to: s.to };
        let away = |i: usize| outline.segment(i).map(|c| kurbo::ParamCurveNearest::nearest(&c, p, 1e-9).distance_sq.sqrt());
        on.segments(outline).filter_map(away).fold(f64::MAX, f64::min)
    };
    let all = seams(outline);
    let grown = |s: &Seam| laid_length(outline, s, new, from, &[]) - s.length;
    all.iter().filter(|s| near(s) < REACH).max_by(|a, b| grown(a).total_cmp(&grown(b))).copied()
}

const EDGES: [[&str; 2]; 2] = [
    ["Edge at the first click, before", "Edge at the first click, pleats laid"],
    ["Edge at the second click, before", "Edge at the second click, pleats laid"],
];

/// Tell the two seams that were clicked, before and with the pleats laid.
pub(super) fn say_edges(out: &mut Outcome, old: &Line, clicks: [Point; 2], new: &Line, from: &[usize], laid: &[Laid]) {
    let mut told: Option<usize> = None;
    for (at, [before, after]) in clicks.into_iter().zip(EDGES) {
        let Some(s) = seam_at(old, at, new, from) else { continue };
        if told == Some(s.from) {
            continue;
        }
        told = Some(s.from);
        out.say(before, s.length, Unit::Cm);
        out.say(after, laid_length(old, &s, new, from, laid), Unit::Cm);
    }
}

/// Tell the whole outline, before and with the pleats laid: what lies in them, as the sides of a dart
/// do, is gone then.
pub(super) fn say_outline(out: &mut Outcome, old: &Line, made: &Pleated) {
    let seen: f64 = seams(old).iter().map(|s| laid_length(old, s, &made.outline, &made.from, &made.pleats)).sum();
    out.say("Outline before, with the sides of the darts", crate::measure::length(old), Unit::Cm);
    out.say("Outline with the pleats laid", seen, Unit::Cm);
}

/// Tell how much cloth is in a pleat, and what to look out for.
pub(in crate::book) fn say_cloth(out: &mut Outcome, laid: &[Laid]) {
    let Some(first) = laid.first() else { return };
    out.say("Cloth in one pleat at the start", first.width[0], Unit::Cm);
    out.say("Cloth in one pleat at the end", first.width[1], Unit::Cm);
    let all: f64 = laid.iter().map(|l| 0.5 * (l.width[0] + l.width[1])).sum();
    out.say("Width added by all pleats, on average", all, Unit::Cm);
    if laid.iter().any(|l| l.stacked) {
        out.notes.push("The cloth of the pleats lies on top of each other; check that it is not too thick");
    }
    if laid.iter().any(|l| l.off > 0.05) {
        out.notes.push("A hidden corner of the edge does not lie exactly; check the edge with the pleat folded");
    }
}

//! Folds, waistbands, straps and pockets of trousers.

use kurbo::{ParamCurve, Point, Vec2};

use super::super::details::draw::{drawn, fold};
use super::{BACK, FRONT, change, kind, leg};
use crate::book::clicks::within;
use crate::book::{Ask, Drawn, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::shape::{Line, Place};
use crate::trousers::run::{Run, unit};
use crate::trousers::waist::{Dart, Waist};
use crate::trousers::{Leg, TrouserError};

mod around;
mod bands;
mod darts;
mod diagonal;
mod draped;
mod front;
mod hems;
mod inset;
mod pockets;
mod straps;

const FOLDS: &str = "Folds";
const POCKETS: &str = "Pockets at Folds and Darts";
const SEAMS: &str = "Insets and Trims";
const WAIST: &str = "Waist and Waistband";
const BIBS: &str = "Dungarees and Overalls";
const FIGURE: &str = "Fitting the Figure";

type Res<T> = Result<T, String>;

pub(super) fn kinds() -> Vec<Kind> {
    let all = [
        diagonal::kinds(),
        draped::kinds(),
        hems::kinds(),
        darts::kinds(),
        pockets::kinds(),
        bands::kinds(),
        around::kinds(),
        inset::kinds(),
        front::kinds(),
        straps::kinds(),
    ];
    all.into_iter().flatten().collect()
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        "diagonalFold" => diagonal::run(w),
        "drapedYoke" => draped::run(w),
        "hemPleats" => hems::run(w),
        "dartPocket" => darts::closed(w),
        "bentWelt" => darts::bent(w),
        "foldPocket" => pockets::in_fold(w),
        "levelPocket" => pockets::level(w),
        "doubleBand" => bands::double(w),
        "yokeAround" => around::yoke(w),
        "sideElastic" => bands::elastic(w),
        "sideInset" => inset::inset(w),
        "trimStrip" => inset::strip(w),
        "roomierFront" => front::roomier(w),
        "buttonStrip" => front::buttons(w),
        "backStraps" => straps::back(w),
        "hammerLoop" => straps::hammer(w),
        _ => return None,
    };
    Some(made)
}

fn said(e: TrouserError) -> String {
    e.to_string()
}

const NARROW: &str = "These measures leave no room for the piece";

/// The way down the page along the crease of `leg`.
fn down(leg: &Leg) -> Vec2 {
    leg.home() * Point::new(0.0, 1.0) - leg.home() * Point::ZERO
}

/// A piece cut from `leg`, which is piece `piece`: `ring` is its outline in the frame of the leg.
fn cut_from(piece: usize, leg: &Leg, name: &str, ring: Run, count: usize) -> Part {
    let mut p = Part::new(name, ring.line.turned(leg.home()));
    (p.count, p.grain) = (count, Some((within(&p.outline), down(leg))));
    p.from = Some((piece, ring.from));
    p
}

/// A leg that stays beside the piece it was made from, with the lines that were on it.
fn whole_leg(piece: usize, leg: &Leg, name: &str, count: usize) -> Part {
    let made = leg.write();
    let mut p = Part::new(name, made.outline);
    let on = leg.home() * Point::new(0.0, 0.5 * leg.crotch().y);
    (p.count, p.grain) = (count, Some((on, down(leg))));
    p.from = Some((piece, made.segments));
    p.lines = made.inner.into_iter().map(|i| drawn(i.line, "Hilfslinie", Look::Plain)).collect();
    p
}

/// Lines in the frame of `leg` as they lie on the page.
fn on_leg(leg: &Leg, all: impl IntoIterator<Item = Drawn>) -> Vec<Drawn> {
    all.into_iter().map(|d| drawn(d.line.turned(leg.home()), d.name, d.look)).collect()
}

/// A straight strip from the origin, `count` times, with its grain across or along.
fn strip(name: &str, wide: f64, high: f64, count: usize, grain: Vec2) -> Part {
    crate::book::details::draw::cut(Part::new(name, crate::book::details::draw::rect(wide, high)), count, grain)
}

/// The waist left and right of the dart next to the crease, without that dart. When none is nearer than `reach`, the
/// waist is divided at the crease.
fn at_crease(leg: &mut Leg, reach: f64) -> Res<([Run; 2], Option<Dart>)> {
    let mut w = leg.parts_of_waist();
    let legs = leg.dart_legs();
    let far = |d: &Dart| d.a.midpoint(d.b).x.abs();
    let near = w.darts.iter().enumerate().filter(|(_, d)| far(d) < reach).min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
    let Some(k) = near.map(|(k, _)| k) else {
        let top = across(&leg.waist, Point::ORIGIN, Vec2::new(0.0, 1.0)).ok_or(NARROW)?;
        let (a, b) = leg.waist.split(&top);
        return Ok(([a, b], None));
    };
    let right = Waist { seams: w.seams.split_off(k + 1), darts: w.darts.split_off(k + 1) };
    let dart = w.darts.pop();
    Ok(([w.edge(legs), right.edge(legs)], dart))
}

/// Where `run` meets the line through `p` along `way`, the first place on it.
fn across(run: &Run, p: Point, way: Vec2) -> Option<Place> {
    let v = 500.0 * unit(way);
    let ray = kurbo::Line::new(p - v, p + v);
    let hit = run.line.iter_segments().enumerate().find_map(|(i, s)| crate::meet::hits(&s, ray).first().map(|h| (i, *h)));
    hit.map(|(seg, h)| Place { seg, t: h.on_curve, p: ray.p0.lerp(ray.p1, h.on_line), distance: 0.0 })
}

/// Of the lines on `leg` only what lies on it.
fn clipped(leg: &mut Leg) {
    let outline = leg.outline();
    let mut kept = vec![];
    for i in std::mem::take(&mut leg.inner) {
        let parts = crate::cut::divide_at(&i.line, &crate::split::meetings(&i.line, &outline));
        let divided = i.divided || parts.len() > 1;
        let on = |l: &Line| {
            let looks: Vec<Point> = l.iter_segments().flat_map(|s| (1..6).map(move |k| s.eval(f64::from(k) / 6.0))).collect();
            2 * looks.iter().filter(|p| crate::shape::inside(&outline.to_path(), **p)).count() > looks.len()
        };
        kept.extend(parts.into_iter().filter(on).map(|line| crate::trousers::Inner { line, from: i.from, divided }));
    }
    leg.inner = kept;
}

/// How long a stretch of the waist is without the legs of its darts.
fn closed(run: &Run) -> f64 {
    let is_leg = |i: usize| {
        let at = |k: usize| run.line.nodes.get(k).map(|n| n.p).unwrap_or_default();
        let (a, b) = (at(i), at(i + 1));
        (b.y - a.y).abs() > (b.x - a.x).abs()
    };
    (0..run.line.segments()).filter(|i| !is_leg(*i)).map(|i| crate::measure::segment_length(&run.line, i)).sum()
}

fn cm(out: &mut Outcome, label: &'static str, value: f64) {
    out.say(label, value, Unit::Cm);
}

fn line(points: impl IntoIterator<Item = Point>) -> Line {
    Line::polyline(points)
}

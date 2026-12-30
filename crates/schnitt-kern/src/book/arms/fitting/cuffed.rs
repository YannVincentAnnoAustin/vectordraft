//! The hem of a sleeve made as wide as the cuff that is sewn to it.

use kurbo::Vec2;

use super::super::laid::sewn;
use super::super::plain::CHANGED;
use super::super::set_in::Arm;
use super::super::swapped;
use super::read::{FOLD, LAID, Res, any, arrow, dart, drawn, finished, hem_to, on, piece_of};
use crate::book::{Ask, Field, Kind, Look, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{chain, long};
use crate::shape::{Line, inside};

pub const KEY: &str = "hemToCuff";
pub const HEM: &str = "Hem of the sleeve";
pub const DARTED: &str = "The elbow dart was left out: its width goes into the hem";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Fit the Hem to the Cuff",
        chapter: CHANGED,
        about: "What the hem is wider than the cuff goes into darts, into pleats or into the sleeve seams; missing width is added at the seams.",
        asks: vec![Ask::one(Pick::Seam, HEM), Ask::some(Pick::Seam, "Edge of the cuff that is sewn to the sleeve", 0)],
        fields: vec![
            Field::cm("cuffEdge", "Length of the Cuff, if You Don't Click It", 25.0, 8.0, 80.0),
            Field::cm("placket", "Less for What the Placket Adds", 0.5, -6.0, 6.0),
            Field::choice("way", "Take the Width out by", &[("darts", "Darts"), ("pleats", "Pleats"), ("seams", "The Sleeve Seams")]),
            Field::count("darts", "Number of Darts", 4.0, 1.0, 12.0).with("way", 0),
            Field::cm("dartHigh", "Length of a Dart", 6.0, 1.0, 25.0).with("way", 0),
            Field::count("pleats", "Number of Pleats", 4.0, 1.0, 12.0).with("way", 1),
            Field::cm("pleatHigh", "Length of the Pleat Lines", 4.0, 1.0, 25.0).with("way", 1),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?.in_one()?;
    let mut out = Outcome::default();
    while Arm::fill(&mut arm.now.hem) {
        if out.notes.is_empty() {
            out.notes.push(DARTED);
        }
    }
    if w.all(1).iter().any(|t| t.piece == arm.number()) {
        return Err("The cuff must be a piece of its own".into());
    }
    let clicked: f64 = w.lengths(1).iter().sum();
    let cuff = if clicked > 0.0 { clicked } else { w.get("cuffEdge") };
    let open = cuff - w.get("placket");
    if open < 5.0 {
        return Err("The cuff is too short for a sleeve".into());
    }
    let hem = long(&arm.now.hem);
    let over = hem - open;
    out.say("Edge of the cuff", cuff, Unit::Cm);
    out.say("Hem before", hem, Unit::Cm);
    let mut lines = vec![];
    let mut notches = vec![];
    if over.abs() < 1e-6 {
        out.notes.push("The hem fits the cuff already");
    } else if over < 0.0 || w.count("way") == 2 {
        let by = hem_to(&mut arm, open)?;
        out.say(if by < 0.0 { "Each sleeve seam comes in at the hem by" } else { "Each sleeve seam swings out at the hem by" }, by.abs(), Unit::Cm);
    } else {
        let sewn_up = w.count("way") == 0;
        let (count, high) = if sewn_up { (w.count("darts"), w.get("dartHigh")) } else { (w.count("pleats"), w.get("pleatHigh")) };
        let (each, room) = (over / count as f64, hem / count as f64);
        let edge = arm.now.hem.clone();
        let up = arm.up();
        let area = arm.now.outline().to_path();
        let mut parts: Vec<Line> = vec![];
        let mut done = 0.0;
        for k in 0..count {
            let middle = room * (k as f64 + 0.5);
            let (a, b) = (middle - 0.5 * each, middle + 0.5 * each);
            let v = dart(&edge, a, b, high, up)?;
            let tip = v.nodes.get(1).map_or(arm.top, |n| n.p);
            if !inside(&area, tip) {
                return Err("The darts or pleats are too high for this sleeve".into());
            }
            if sewn_up {
                parts.push(piece_of(&edge, done, a)?);
                parts.push(v);
            } else {
                // The hem runs from the back to the front: each pleat is laid towards the back.
                let (p, q) = (on(&edge, a)?, on(&edge, b)?);
                let square: Vec2 = (tip - p.midpoint(q)).normalize() * high;
                lines.push(drawn(Line::polyline([p, p + square]), LAID, Look::Help));
                lines.push(drawn(Line::polyline([q, q + square]), FOLD, Look::Fold));
                lines.push(arrow(q + square * 0.4, p + square * 0.4));
                notches.extend([p, q]);
            }
            done = b;
        }
        if sewn_up {
            parts.push(piece_of(&edge, done, hem)?);
            arm.now.hem = chain(&parts.iter().collect::<Vec<_>>());
        }
        out.say(if sewn_up { "Width of a dart" } else { "Width of a pleat" }, each, Unit::Cm);
    }
    let folded = if lines.is_empty() { 0.0 } else { over };
    out.say("Hem when it is sewn", sewn(&arm.now.hem) - folded, Unit::Cm);
    arm.seams_said(&mut out);
    out.notes.push("Set the slit first, and move a dart or pleat that meets it");
    let mut change = finished(&mut arm)?;
    (change.lines, change.notches) = (lines, notches);
    out.changes.push(change);
    Ok(out)
}

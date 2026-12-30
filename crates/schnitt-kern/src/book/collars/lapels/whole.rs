//! The lapel collar with the shapes that are drawn by their measures.

use super::super::more::common::{Halves, Res, layers, whole};
use super::super::more::folded::put;
use super::drawn::{Cut, Plan, collar_parts, front, tell};
use crate::book::{Outcome, Unit, Work};

/// What the seam of the collar is swung out by depends on where the front folds.
const SWING: &str = "Long lapels and narrow collars need less longer outer edge, short lapels and broad collars more";

pub fn lapel(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let plan = Plan::new(&h.body, Cut::of(w))?;
    let behind = h.necks_behind();
    let c = plan.collar(behind)?;
    let mut parts = collar_parts(&plan, &c, &layers(w), (h.body.frame, ""))?;
    let more = if w.on("upper") { w.get("roll") } else { 0.0 };
    let (change, faced) = front(&mut h, &plan, w.on("facing").then_some(more))?;
    parts.extend(faced);
    tell(&mut out, &plan, &c, behind);
    out.say("The fold crosses the centre front below the neck by", plan.at_centre().y, Unit::Cm);
    out.notes.push(SWING);
    put(&mut out, &h, change, parts);
    whole(out)
}

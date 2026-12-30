//! A tab cut on the hem of the sleeve that is folded back over the gap in the cuff.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, drawn, finished, on, piece_of};
use crate::book::arms::fitting::{DARTED, read::any};
use crate::book::arms::set_in::Arm;
use crate::book::arms::swapped;
use crate::book::details::draw::{button, fold, rect};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{chain, far_along, long};
use crate::shape::Line;

pub const KEY: &str = "tabOverCuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Tab Folded Back over the Cuff",
        chapter: CHAPTER,
        about: "A tab grows out of the hem and is folded back and buttoned; the cuff leaves a gap for it.",
        asks: vec![Ask::one(Pick::Edge, "Place at the hem where the tab goes")],
        fields: vec![
            Field::cm("tabWide", "Width of the Tab", 4.0, 1.5, 12.0),
            Field::cm("tabFold", "Length of the Tab When It Is Folded", 6.1, 2.0, 15.0),
            Field::cm("tabCuff", "Height of the Cuff", 6.0, 2.0, 15.0),
            Field::cm("tabButton", "Buttons from the Fold and from the Hem", 1.5, 0.5, 5.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = any(w, 0)?;
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(DARTED);
    }
    let at = w.taken(0).map_or(arm.middle, |(t, _)| t.at);
    let hem = arm.now.hem.clone();
    if hem.nearest(at).is_none_or(|n| n.distance > 1.0) {
        return Err("Click the hem of the sleeve, where the middle of the tab goes".into());
    }
    let (wide, deep, from) = (w.get("tabWide"), w.get("tabFold"), w.get("tabButton"));
    let (whole, middle) = (long(&hem), far_along(&hem, at));
    let (a, b) = (middle - 0.5 * wide, middle + 0.5 * wide);
    if a < 1.0 || b > whole - 1.0 {
        return Err("The tab has no room here: click farther from the sleeve seam or make it narrower".into());
    }
    if 2.0 * from > deep - 0.5 {
        return Err("The buttons have no room on the tab: set them nearer to its ends".into());
    }
    let (p, q) = (on(&hem, a)?, on(&hem, b)?);
    let across = (q - p).normalize();
    let square = Vec2::new(-across.y, across.x);
    let down = if square.dot(arm.up()) > 0.0 { -square } else { square };
    let far = [p + down * (2.0 * deep), q + down * (2.0 * deep)];
    arm.now.hem = chain(&[&piece_of(&hem, 0.0, a)?, &Line::polyline([p, far[0], far[1], q]), &piece_of(&hem, b, whole)?]);
    let mut change = finished(&mut arm)?;
    change.lines.push(fold(p + down * deep, q + down * deep));
    change.lines.push(drawn(Line::polyline([p, q]), "Ansatzlinie", Look::Help));
    let half = p.midpoint(q);
    for d in [from, deep - from, deep + from, 2.0 * deep - from] {
        change.lines.extend(button(half + down * d, across));
    }
    change.notches = vec![p, q];
    let high = w.get("tabCuff");
    let mut part = Part::new("Stulpe", rect(whole - wide, 2.0 * high));
    part.lines.push(fold(Point::new(0.0, high), Point::new(whole - wide, high)));
    // Where the seam of the sleeve meets it: the cuff begins beside the tab.
    part.notches = vec![Point::new(a, 0.0)];
    part.count = 2;
    part.grain = Some((Point::new(0.5 * (whole - wide), high), Vec2::new(1.0, 0.0)));
    out.say("Hem of the sleeve", whole, Unit::Cm);
    out.say("Hem beside the tab", a + whole - b, Unit::Cm);
    out.say("Edge of the cuff", whole - wide, Unit::Cm);
    out.changes.push(change);
    out.parts.push(part);
    out.notes.push("The tab needs an underside: cut it once more as a facing");
    if arm.is_part() {
        out.notes.push("The cuff is only for the hem of this part: lengthen it by the hem of the under sleeve");
    }
    Ok(out)
}

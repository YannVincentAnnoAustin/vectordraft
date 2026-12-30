//! What closes a garment and what finishes it: slits and plackets, zips, vents, pockets, tabs, casings,
//! ribbing, yokes, and the marks for buttons, drill holes and easing.

use super::{Group, NO_ROOM, Outcome, Work};
use crate::shape::crosses_itself;

pub(super) mod draw;
pub(super) mod edge;
mod fronts;
mod hems;
mod marks;
pub(super) mod pockets;
mod press;
mod slits;
mod tabs;
mod vent;
mod yoke;
mod zips;

pub(super) fn group() -> Group {
    let kinds = [
        slits::kinds(),
        zips::kinds(),
        vent::kinds(),
        pockets::kinds(),
        tabs::kinds(),
        hems::kinds(),
        yoke::kinds(),
        marks::kinds(),
        press::kinds(),
        fronts::kinds(),
    ];
    Group { key: "details", label: "Closures and Details", kinds: kinds.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let made = make(w)?;
    let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
    if outlines.into_iter().any(crosses_itself) { Err(NO_ROOM.into()) } else { Ok(made) }
}

fn make(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = fronts::run(w) {
        return made;
    }
    match w.kind.key {
        "sleeveSlit" => slits::sleeve(w),
        "neckSlit" => slits::neck(w),
        "frontBand" => slits::band(w),
        "hiddenPlacket" => zips::hidden(w),
        "fly" => zips::fly(w),
        "zip" => zips::zip(w),
        "vent" => vent::vent(w),
        "cargo" => pockets::cargo(w),
        "pleatPocket" => pockets::pleat(w),
        "buttons" => marks::buttons(w),
        "drill" => marks::drills(w),
        "ease" => marks::ease(w),
        press::KEY => press::run(w),
        "tab" => tabs::tab(w),
        "epaulette" => tabs::epaulette(w),
        "backBelt" => tabs::back_belt(w),
        "loops" => tabs::loops(w),
        "casing" => hems::casing(w),
        "ribbing" => hems::ribbing(w),
        "yoke" => yoke::yoke(w),
        _ => Err(NO_ROOM.into()),
    }
}

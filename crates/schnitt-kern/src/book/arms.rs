//! Sleeve shapes and yokes: the sleeves that are laid on front and back, from [`crate::lay_on`], and what
//! becomes of a set-in sleeve when it is opened, divided or drawn anew.

use super::{Ask, Field, Group, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::{self, Key};

mod caps;
mod cut_on;
mod elbow;
pub(super) mod fitting;
mod found;
mod fuller;
mod hems;
mod laid;
mod names;
mod origin;
mod pad;
mod plain;
mod reshape;
pub(super) mod set_in;
mod top;
pub(super) mod walk;

const FRONT: &str = "Armhole of the front";
const BACK: &str = "Armhole of the back";
const CAP: &str = "Cap of the sleeve";

pub(super) fn group() -> Group {
    let kinds = lay_on::Kind::ALL
        .into_iter()
        .map(laid_kind)
        .chain([reshape::kind()])
        .chain(plain::kinds())
        .chain([cut_on::kinds(), caps::kinds(), hems::kinds(), fitting::kinds()].into_iter().flatten());
    Group { key: "arms", label: "Sleeve Shapes and Yokes", kinds: kinds.collect(), run }
}

/// Where the notches come from, for the kinds that need them.
fn notches(armholes: bool) -> [Field; 3] {
    const FROM: &[(&str, &str)] = &[("pieces", "From the Pieces"), ("share", "As a Part of the Armhole")];
    const FROM_CAP: &[(&str, &str)] = &[("pieces", "From the Pieces"), ("share", "As a Part of Half the Cap")];
    let part = |key, label, at: f64| Field::number(key, label, Unit::Percent, (100.0 * at).round(), 10.0, 60.0).with("notches", 1);
    [
        Field::choice("notches", "Notches", if armholes { FROM } else { FROM_CAP }),
        part("notchFront", "Front Notch Above the Underarm", found::NOTCH[0]),
        part("notchBack", "Back Notch Above the Underarm", found::NOTCH[1]),
    ]
}

fn swapped() -> Field {
    Field::tick("swapped", "Front and Back of the Sleeve Swapped", false)
}

fn share(w: &Work<'_>) -> found::Share {
    (w.count("notches") == 1).then(|| [0.01 * w.get("notchFront"), 0.01 * w.get("notchBack")])
}

fn laid_kind(k: lay_on::Kind) -> Kind {
    let (key, label, chapter, about) = names::kind(k);
    let mut asks = vec![];
    if k.needs_body() {
        asks.extend([Ask::one(Pick::Seam, FRONT), Ask::one(Pick::Seam, BACK)]);
    }
    if k.needs_sleeve() {
        // Two when it is divided along the upper arm.
        let most = if k.needs_body() { 2 } else { 1 };
        asks.push(Ask { most, ..Ask::one(Pick::Seam, CAP) });
    }
    let seam = k.measures().iter().any(|m| m.key == Key::Seam);
    let field = |m: &lay_on::Measure| {
        let (key, label) = names::measure(m.key);
        match m.key.unit() {
            lay_on::Unit::Cm => {
                let f = Field::cm(key, label, m.start, m.range.0, m.range.1);
                // A pleat takes the place of the seam.
                if seam && matches!(m.key, Key::Pleat | Key::PleatHem) { f.with("seam", 0) } else { f }
            }
            lay_on::Unit::Share => Field::number(key, label, Unit::Percent, percent(m.start), percent(m.range.0), percent(m.range.1)),
            lay_on::Unit::Yes => Field::tick(key, label, m.start > 0.5),
            lay_on::Unit::Choice => Field::choice(key, label, names::ways(k, m.key)),
        }
    };
    let measures = k.measures().iter().map(|m| cut_on::suited(k, m.key, field(m)));
    let mut fields: Vec<Field> = cut_on::wear(k).into_iter().chain(measures).collect();
    if k.needs_sleeve() {
        fields.extend(notches(k.needs_body()));
        fields.push(swapped());
    }
    Kind { key, label, chapter, about, asks, fields }
}

fn percent(share: f64) -> f64 {
    (100.0 * share).round()
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = [cut_on::run, caps::run, hems::run, fitting::run].into_iter().find_map(|f| f(w)) {
        return made;
    }
    if w.kind.key == reshape::KEY {
        return reshape::run(w);
    }
    match lay_on::Kind::ALL.into_iter().find(|k| names::kind(*k).0 == w.kind.key) {
        Some(k) => laid::run(w, k),
        None => plain::run(w),
    }
    .map_err(|e: String| if e.is_empty() { NO_ROOM.into() } else { e })
}

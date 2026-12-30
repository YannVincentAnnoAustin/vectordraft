//! Width moved from the front to the back of a shirt or the other way, for a flat or a strong chest.

use kurbo::{Affine, Vec2};

use super::super::common::{BACK_HOLE, CAPS, FRONT_HOLE, apart, below_yoke, holes, side, tell_holes, tell_pair};
use super::super::form::{Form, HEM, HOLE, SIDEWAY, hem_moved, level, open_in};
use super::SHIRTS;
use crate::book::arms::fitting::read::{bent, noded, soft};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::level as height;
use crate::book::{Field, Kind, NO_ROOM, Outcome, Unit, Work};
use crate::lay_on::run::far_along;

pub const KEY: &str = "shirtChest";

const CHESTS: &[(&str, &str)] = &[("flat", "Flat Chest, Round Back"), ("strong", "Strong Chest, Flat Back")];
/// The armhole has moved all the way from this part of its height above the underarm on.
const FULL: f64 = 0.25;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Shirt for a Flat or Strong Chest",
        chapter: SHIRTS,
        about: "Armhole and side seam move to the front or to the back, so that one gets as much narrower as the other gets wider.",
        asks: vec![FRONT_HOLE, BACK_HOLE, CAPS],
        fields: vec![
            Field::choice("bodyChest", "Body Form", CHESTS),
            Field::cm("shift", "Move by (Slight 0.5, Medium 1, Strong 1.5)", 1.0, 0.1, 3.0),
        ],
    }
}

/// Armhole, side seam and hem `by` farther out, the shoulder and the centre as they are.
fn moved(f: &mut Form<'_>, by: f64) -> Res<()> {
    let hole = f.run(HOLE);
    let (top, under) = (f.begin(HOLE).y, f.finish(HOLE).y);
    let full = far_along(&hole, height(&hole, under - FULL * (under - top)).ok_or(NO_ROOM)?);
    if full < 2.0 * by.abs() || f.finish(HOLE).x + by < f.begin(HEM).x.min(f.finish(HEM).x) + 5.0 {
        return Err(NO_ROOM.into());
    }
    let new = bent(&noded(&hole, &[0.33 * full, 0.67 * full, full]), |cm| Vec2::new(by * soft(cm / full), 0.0));
    let out = Affine::translate((by, 0.0));
    let (side, hem) = (f.run(SIDEWAY), f.run(HEM));
    let hem = hem_moved(&hem, &open_in(&f.line(), &hem), Vec2::new(by, 0.0), Vec2::ZERO)?;
    f.along(&side, out);
    f.put(HOLE, new);
    f.put(SIDEWAY, side.turned(out));
    f.put(HEM, hem);
    Ok(())
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (mut front, mut back) = (Form::body(w, 0)?, Form::body(w, 1)?);
    apart(&[&front, &back])?;
    if back.long(SIDEWAY) < 8.0 || front.long(SIDEWAY) < 8.0 {
        return Err("Click the armholes of the pieces that reach down to the side seam, not that of the yoke".into());
    }
    let before = holes(&[&front, &back]);
    let wide = |f: &Form<'_>| level(&f.line(), f.finish(HOLE).y + 0.5).map(|[a, b]| a.distance(b));
    let was = [wide(&front)?, wide(&back)?];
    let by = if w.count("bodyChest") == 0 { w.get("shift") } else { -w.get("shift") };
    moved(&mut front, -by)?;
    moved(&mut back, by)?;
    let mut out = Outcome::default();
    out.say("Front at the underarm before", was[0], Unit::Cm);
    out.say("Front at the underarm", wide(&front)?, Unit::Cm);
    out.say("Back at the underarm before", was[1], Unit::Cm);
    out.say("Back at the underarm", wide(&back)?, Unit::Cm);
    tell_pair(&mut out, ["Side seam, front", "Side seam, back"], [side(&front), side(&back)]);
    // Below a yoke a part of the armhole is missing here.
    tell_holes(w, (!below_yoke(&back)).then_some(2), &mut out, before, holes(&[&front, &back]));
    out.changes = vec![front.change(), back.change()];
    Ok(out)
}

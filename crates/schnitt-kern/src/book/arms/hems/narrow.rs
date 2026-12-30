//! A narrow cuff with a point, and a fold in the hem in place of a slit.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::HEM;
use crate::book::arms::fitting::read::{FOLD, LAID, Res, arrow, drawn, finished, hem_to, on, whole};
use crate::book::arms::swapped;
use crate::book::details::draw::{button, hole};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{far_along, long, straight};
use crate::shape::Line;

pub const KEY: &str = "pointedCuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Narrow Cuff with a Point",
        chapter: CHAPTER,
        about: "A narrow cuff ends in a point; closed, it lays the hem into a fold, so the sleeve needs no slit.",
        asks: vec![Ask::one(Pick::Seam, HEM)],
        fields: vec![
            Field::cm("closed", "Around the Wrist When It Is Closed", 23.0, 12.0, 60.0),
            Field::cm("cuffTall", "Height of the Cuff", 3.0, 1.5, 12.0),
            Field::cm("lap", "Longer on the Side with the Button", 1.5, 0.5, 6.0),
            Field::cm("tip", "Point Stands out by", 1.8, 0.0, 8.0),
            Field::cm("free", "Hem Left Free for the Fold", 4.0, 1.0, 12.0),
            Field::cm("behind", "Point behind the Middle of the Sleeve by", 4.0, 0.0, 12.0),
            Field::cm("buttonhole", "Length of the Buttonhole", 1.7, 0.6, 4.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = whole(w, 0, &mut out)?;
    let (closed, high, lap, tip) = (w.get("closed"), w.get("cuffTall"), w.get("lap"), w.get("tip"));
    let (free, behind) = (w.get("free"), w.get("behind"));
    let sewn = closed + lap;
    let before = long(&arm.now.hem);
    let out_by = hem_to(&mut arm, sewn + free)?;
    let hem = arm.now.hem.clone();
    // The hem runs from the back to the front.
    let upper = far_along(&hem, arm.middle) - behind;
    let under = upper - free;
    if under < 0.5 {
        return Err("The fold has no room behind the middle of the sleeve: make it smaller or set it nearer to the middle".into());
    }
    let (p, q) = (on(&hem, upper)?, on(&hem, under)?);
    let up = arm.up();
    let mut change = finished(&mut arm)?;
    let line = |from: Point, name, look| drawn(straight(from, from + up * 6.0), name, look);
    change.lines = vec![line(p, FOLD, Look::Fold), line(q, LAID, Look::Help), arrow(p + up * 2.5, q + up * 2.5)];
    change.notches = vec![p, q];
    out.changes.push(change);
    let half = 0.5 * high;
    let mut edge = vec![(-lap, 0.0), (closed, 0.0)];
    if tip > 0.0 {
        edge.push((closed + tip, half));
    }
    edge.extend([(closed, high), (-lap, high)]);
    let mut part = Part::new("Manschette", Line::polygon(edge));
    part.lines.extend(button(Point::new(0.0, half), Vec2::new(1.0, 0.0)));
    part.lines.push(hole(Point::new(closed, half), Vec2::new(1.0, 0.0), w.get("buttonhole")));
    part.count = 4;
    part.grain = Some((Point::new(0.5 * closed, half), Vec2::new(1.0, 0.0)));
    out.parts.push(part);
    out.say("Hem before", before, Unit::Cm);
    out.say("Hem", long(&hem), Unit::Cm);
    out.say("Hem without the fold", long(&hem) - free, Unit::Cm);
    out.say("Edge of the cuff", sewn, Unit::Cm);
    out.say(
        if out_by < 0.0 { "Each sleeve seam comes in at the hem by" } else { "Each sleeve seam swings out at the hem by" },
        out_by.abs(),
        Unit::Cm,
    );
    arm.seams_said(&mut out);
    out.notes.push("Sew the cuff on from one notch round to the other; the hem between them is only neatened");
    Ok(out)
}

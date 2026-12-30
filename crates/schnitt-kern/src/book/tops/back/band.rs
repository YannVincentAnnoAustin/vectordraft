//! A band that lies over the armhole seam from the front to the back.

use kurbo::{Point, Vec2};

use super::cloth::drawn;
use crate::book::darts::shared::Res;
use crate::book::details::draw::{cut, kind, other_piece, rect};
use crate::book::shape::torso::{Role, Torso, bare};
use crate::book::{Ask, Change, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{far_along, straight};

pub fn kind_of() -> Kind {
    kind(
        ("armholeBand", "Band over the Armhole"),
        super::OVERLAID,
        "A narrow band that is sewn over the upper armhole, as long as the armhole from the front over the shoulder to the back.",
        vec![Ask::one(Pick::Edge, "End of the band on the front armhole"), Ask::one(Pick::Edge, "End of the band on the back armhole")],
        vec![Field::cm("bandWide", "Finished Width", 2.0, 0.5, 15.0), Field::tick("bandFold", "Doubled, with a Fold along One Edge", true)],
    )
}

/// The armhole of one piece from the shoulder down to the click, and what is marked on the piece.
fn upper(w: &Work<'_>, i: usize) -> Res<(f64, Change)> {
    let t = Torso::of(w, i, None)?;
    let p = w.taken(i).map(|(c, _)| t.to * c.at).ok_or(NO_ROOM)?;
    let hole = t.run(Role::Armhole);
    let on = hole.nearest(p).filter(|n| n.distance < 2.0).ok_or("Click on the armhole, where the band ends")?.p;
    let [above, _] = crate::lay_on::run::cut(&hole, far_along(&hole, on)).ok_or(NO_ROOM)?;
    let long = bare(&t.line, &above);
    if long < 3.0 {
        return Err("The band is too short: click farther down the armhole".into());
    }
    Ok((long, Change { piece: t.base.index, notches: vec![t.to.inverse() * on], ..Change::default() }))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (Some((a, _)), Some((b, _))) = (w.taken(0), w.taken(1)) else { return Err(NO_ROOM.into()) };
    other_piece(a, b).map_err(|_| "Front and back must be two pieces")?;
    let ((front, one), (back, two)) = (upper(w, 0)?, upper(w, 1)?);
    let (wide, doubled) = (w.get("bandWide"), w.on("bandFold"));
    let (all, high) = (if doubled { 2.0 * wide } else { wide }, front + back);
    let mut band = Part::new("Blende Armloch", rect(all, high));
    // The front lies below the shoulder, the back above it.
    band.lines.push(drawn(straight(Point::new(0.0, back), Point::new(all, back)), "Schulterlinie", Look::Plain));
    if doubled {
        band.lines.push(drawn(straight(Point::new(wide, 0.0), Point::new(wide, high)), "Umbruch", Look::Fold));
    }
    band.notches = vec![Point::new(0.0, back), Point::new(all, back)];
    let mut out = Outcome { changes: vec![one, two], ..Outcome::default() };
    out.parts.push(cut(band, 2, Vec2::new(0.0, 1.0)));
    out.say("Armhole of the front under the band", front, Unit::Cm);
    out.say("Armhole of the back under the band", back, Unit::Cm);
    out.say("Length of the band", high, Unit::Cm);
    out.notes.push("The line across the band lies on the shoulder seam: the part above it belongs to the back, the part below it to the front");
    Ok(out)
}

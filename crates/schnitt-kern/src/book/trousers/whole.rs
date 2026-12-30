//! Dungarees and overalls on the base of trousers.

use kurbo::Point;

use super::super::{Ask, Drawn, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use super::{BACK, FRONT, Made, kind, pair, part};
use crate::shape::Line;
use crate::trousers::TrouserError;
use crate::trousers::bib::{Bib, bib};
use crate::trousers::overall::{Bodice, Set, Whole, overall};

const CHAPTER: &str = "Dungarees and Overalls";

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            CHAPTER,
            "dungarees",
            "Bib and Straps for Dungarees",
            "A bib in front and behind, as long as the waist of the trousers with its darts closed, and the straps.",
            vec![FRONT, BACK],
            vec![
                Field::choice(
                    "bibForm",
                    "Form of the Bib",
                    &[("curved", "Curved to the Side"), ("slanted", "Slanted to the Side, with a Waistband")],
                ),
                Field::cm("front", "Bib in Front, Height", 23.0, 8.0, 45.0),
                Field::cm("frontTop", "Bib in Front, Half Its Upper Edge", 11.0, 4.0, 25.0).starting("bibForm", &[11.0, 14.0]),
                Field::cm("back", "Bib Behind, Height", 27.0, 5.0, 50.0),
                Field::cm("backTop", "Bib Behind, Half Its Upper Edge", 6.5, 2.0, 25.0),
                Field::cm("side", "Height at the Side", 3.5, 1.0, 15.0).with("bibForm", 0),
                Field::cm("band", "Height of the Waistband", 3.5, 1.5, 10.0).with("bibForm", 1),
                Field::cm("bandIn", "Bib In at the Side by", 0.5, 0.0, 4.0).with("bibForm", 1),
                Field::cm("strap", "Length of the Straps", 55.0, 15.0, 120.0),
                Field::cm("strapWide", "Width of the Straps", 3.0, 1.0, 10.0),
            ],
        ),
        kind(
            CHAPTER,
            "overall",
            "Overall",
            "A bodice is set on the trousers and the side is drawn anew; it needs more length to move in, at the waist or at the crotch.",
            vec![FRONT, BACK, Ask::one(Pick::Seam, "Waist of the bodice's front"), Ask::one(Pick::Seam, "Waist of the bodice's back")],
            vec![
                Field::choice(
                    "wear",
                    "Fit and Straps",
                    &[
                        ("plain", "Plain"),
                        ("adjusted", "Loose, the Straps Can Be Adjusted"),
                        ("fixed", "Loose, with Fixed Straps"),
                        ("close", "Close to the Body"),
                    ],
                ),
                Field::cm("longer", "Longer at the Waist by", 0.0, 0.0, 10.0).starting("wear", &[0.0, 1.0, 2.5, 3.0]),
                Field::cm("centreMore", "At the Centre Back Still Longer by", 0.0, 0.0, 6.0).starting("wear", &[0.0, 1.0, 1.0, 1.0]),
                Field::cm("deeper", "Crotch Deeper by", 1.5, 0.0, 4.0).starting("wear", &[1.5, 4.0, 2.5, 2.0]),
                Field::cm("wider", "Crotch Wider by", 0.0, 0.0, 4.0).starting("wear", &[0.0, 2.0, 1.0, 1.0]),
                Field::cm("takenIn", "Side Taken In at the Waist by", 1.0, -3.0, 6.0).starting("wear", &[1.0, 1.0, 1.0, 2.0]),
                Field::tick("joinDarts", "Join the Darts of Bodice and Trousers", false).starting("wear", &[0.0, 1.0, 1.0, 1.0]),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    match w.kind.key {
        "dungarees" => Some(dungarees(w)),
        "overall" => Some(whole(w)),
        _ => None,
    }
}

fn dungarees(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (_, legs) = pair(w)?;
    let (front, back) = (legs.front.waist_width(), legs.back.waist_width());
    let (side, slanted) = (w.get("side"), w.count("bibForm") == 1);
    let half = |name: &str, waist: f64, high: f64, top: f64| {
        let line = if slanted {
            let foot = waist - w.get("bandIn");
            if top > foot - 1.0 {
                return Err(TrouserError::NoRoom);
            }
            Line::polygon([(0.0, 0.0), (0.0, -high), (top, -high), (foot, 0.0)])
        } else {
            bib(&Bib { waist, high, side, top })?
        };
        let mut p = Part::new(name, line);
        (p.fold, p.grain) = (true, Some((Point::new(0.5 * top, -0.5 * high), kurbo::Vec2::new(0.0, 1.0))));
        p.lines.push(Drawn { line: Line::polyline([(0.0, 0.0), (0.0, -high)]), name: "Stoffbruch", look: Look::Fold });
        Ok(p)
    };
    let (long, wide) = (w.get("strap"), w.get("strapWide"));
    let mut strap = Part::new("Träger", Line::polygon([(0.0, 0.0), (2.0 * wide, 0.0), (2.0 * wide, long), (0.0, long)])).upright();
    strap.count = 2;
    strap.lines.push(Drawn { line: Line::polyline([(wide, 0.0), (wide, long)]), name: "Umbruch", look: Look::Fold });
    let mut out = Outcome::default();
    let foot = |waist: f64| if slanted { waist - w.get("bandIn") } else { waist };
    out.say("Waist, front", front, Unit::Cm);
    out.say("Lower edge of the bib in front", foot(front), Unit::Cm);
    out.say("Waist, back", back, Unit::Cm);
    out.say("Lower edge of the bib behind", foot(back), Unit::Cm);
    let (high, top) = (w.get("front"), w.get("frontTop"));
    out.parts = vec![half("Latz vorne", front, high, top)?, half("Latz hinten", back, w.get("back"), w.get("backTop"))?, strap];
    if slanted {
        let high = w.get("band");
        let band = |name: &str, waist: f64| {
            // Its upper edge is as long as the bib, its lower one as the waist.
            let mut p = Part::new(name, Line::polygon([(0.0, 0.0), (0.0, -high), (foot(waist), -high), (waist, 0.0)]));
            (p.fold, p.grain) = (true, Some((Point::new(0.5 * waist, -0.5 * high), kurbo::Vec2::new(1.0, 0.0))));
            p.lines.push(Drawn { line: Line::polyline([(0.0, 0.0), (0.0, -high)]), name: "Stoffbruch", look: Look::Fold });
            p
        };
        out.parts.extend([band("Bund vorne", front), band("Bund hinten", back)]);
        out.notes.push("Cut the waistband double; its lower edge goes on the trousers, its upper one on the bib");
    }
    // Side by side, so that the preview shows each of them.
    let mut at = 0.0;
    for p in &mut out.parts {
        let b = kurbo::Shape::bounding_box(&p.outline.to_path());
        *p = p.clone().turned(kurbo::Affine::translate((at - b.x0, -b.y1)));
        at += b.width() + 4.0;
    }
    let on = legs.front.home() * Point::new(0.0, legs.front.waist.start().y);
    out.parts.iter_mut().for_each(|p| *p = p.clone().turned(kurbo::Affine::translate((on.x, on.y - 8.0))));
    out.notes.push("Leave the side open for about 14 cm below the waist to get in, with an underlap 3 cm wide");
    out.notes.push("For more room to move make the crotch wider and deeper first");
    Ok(out)
}

fn whole(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let bodice = |i: usize| {
        let (t, given) = w.taken(i).ok_or(TrouserError::NoWaist)?;
        Ok((t.piece, Bodice::read(&given.piece, t.seam)?))
    };
    let ((f, front), (b, back)) = (bodice(2)?, bodice(3)?);
    if f == b || pieces.contains(&f) || pieces.contains(&b) {
        return Err(TrouserError::FourPieces);
    }
    let (deeper, wider) = (w.get("deeper"), w.get("wider"));
    let legs = if deeper > 0.0 || wider > 0.0 { before.crotch([wider, wider], deeper)? } else { before };
    let longer = w.get("longer");
    let joined = w.on("joinDarts");
    let made = overall(&legs, [&front, &back], &Set { longer: [longer, longer], taken: w.get("takenIn"), centre: w.get("centreMore"), joined })?;
    let mut out = Outcome::default();
    let [one, two] = &made;
    let (one_side, two_side) = (one.side, two.side);
    out.say("Side seam, front", one.side, Unit::Cm);
    out.say("Side seam, back", two.side, Unit::Cm);
    out.say("Inner seam, front", legs.front.inseam.length(), Unit::Cm);
    out.say("Inner seam, back", legs.back.inseam.length(), Unit::Cm);
    out.say("From neck to crotch, front", one.centre, Unit::Cm);
    out.say("From neck to crotch, back", two.centre, Unit::Cm);
    out.say("Leg at the hem", legs.hem_width(), Unit::Cm);
    let both = made.iter().all(|m| m.darts.iter().any(|d| d.closed));
    let left = made.iter().any(|m| m.darts.iter().any(|d| !d.closed));
    for (i, (m, name)) in made.into_iter().zip(["Overall vorne", "Overall hinten"]).enumerate() {
        let leg = if i == 0 { &legs.front } else { &legs.back };
        let Whole { outline, darts, waist, .. } = m;
        let home = leg.home();
        let line = |l: Line, name, look| Drawn { line: l.turned(home), name, look };
        let mut p = part(name, outline.line.turned(home), home * Point::new(0.0, 0.5 * leg.crotch().y));
        p.grain = p.grain.map(|(at, _)| (at, home * Point::new(0.0, 1.0) - home * Point::ZERO));
        p.lines.extend(darts.into_iter().map(|d| line(d, "Abnäher", Look::Plain)));
        p.lines.push(line(waist, "Taille", Look::Help));
        p.from = Some((pieces.get(i).copied().unwrap_or(0), outline.from));
        out.parts.push(p);
    }
    if longer < 1.0 && deeper < 1.0 {
        out.notes.push("An overall needs 1 to 2 cm more length: at the crotch or at the waist");
    }
    if (one_side - two_side).abs() > 0.2 {
        out.notes.push("Side seams of front and back differ: even them out at the armhole");
    }
    if joined && !both {
        out.notes.push("No pair of darts to join: bodice and trousers both need one at the waist");
    } else if joined && left {
        out.notes.push("A dart without a partner ends open at the waist: take its width off at the side, or turn it elsewhere first");
    }
    Ok(out)
}

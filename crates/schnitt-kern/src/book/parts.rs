//! Pieces from measures, from [`crate::made`].

use super::{Ask, Drawn, Entry, Field, Group, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::made::{self, Base, Input, Made, Need, Role, Values, make};

pub(super) fn group() -> Group {
    Group { key: "parts", label: "Pieces from Measures", kinds: made::Kind::ALL.into_iter().map(kind).collect(), run }
}

fn kind(k: made::Kind) -> Kind {
    let mut asks = vec![];
    for need in k.needs() {
        match need {
            Need::Lengths(label) => asks.push(Ask::some(Pick::Seam, label, 0)),
            Need::Piece { label, seams } => asks.extend(seams.iter().map(|seam| Ask::one(Pick::Seam, both(label, seam)))),
        }
    }
    let field = |m: &made::Measure| {
        let number = |unit| Entry::Number { unit, start: m.start, least: m.least, most: m.most };
        let entry = match m.unit {
            made::Unit::Cm => number(Unit::Cm),
            made::Unit::Factor => number(Unit::Factor),
            made::Unit::Count => number(Unit::Count),
            made::Unit::Flag => Entry::Tick(m.start > 0.5),
        };
        let with = matches!(m.key, "over" | "shorter").then_some(("elastic", 1));
        Field { key: m.key, label: m.label, entry, with, starts: None }
    };
    let (chapter, about) = said(k);
    Kind { key: k.key(), label: k.label(), chapter, about, asks, fields: k.measures().iter().map(field).collect() }
}

/// A seam of a piece in one label.
fn both(piece: &'static str, seam: &'static str) -> &'static str {
    match (piece, seam) {
        ("Front", "Centre front") => "Centre of the front",
        ("Front", "Armhole") => "Armhole of the front",
        ("Back", "Centre back") => "Centre of the back",
        ("Back", "Armhole") => "Armhole of the back",
        ("Front skirt", "Waist") => "Waist of the front skirt",
        ("Front skirt", "Centre front") => "Centre of the front skirt",
        ("Back skirt", "Waist") => "Waist of the back skirt",
        ("Back skirt", "Centre back") => "Centre of the back skirt",
        ("Sleeve", "Hem") => "Hem of the sleeve",
        (_, seam) => seam,
    }
}

fn said(k: made::Kind) -> (&'static str, &'static str) {
    use made::Kind as K;
    let (flounce, cuff, band, skirt, top) = ("Flounces and Godets", "Sleeves and Cuffs", "Waistbands and Strips", "Skirts", "Bodices");
    match k {
        K::FlounceCircle => (flounce, "A flounce from whole rings, as long inside as its seam."),
        K::FlounceHalf => (flounce, "A flounce from half rings; it falls more quietly."),
        K::FlounceSpiral => (flounce, "A flounce cut as a spiral, without joins."),
        K::Godet => (flounce, "A wedge that is set into a slit."),
        K::Tiers => (flounce, "Strips that are gathered one onto the other."),
        K::Culottes => (skirt, "A skirt becomes culottes: the crotch is drawn on in front and behind."),
        K::Sleeve => (cuff, "A plain sleeve, from measures of the armhole and the arm."),
        K::Cuff => (cuff, "A straight cuff with overlap."),
        K::CuffTurned => (cuff, "A cuff that is turned back, twice as high."),
        K::CuffShaped => (cuff, "A cuff that gets wider to the top."),
        K::TurnUp => (cuff, "The hem of a sleeve is turned up."),
        K::Band => (band, "A straight waistband with overlap."),
        K::BandPointed => (band, "A waistband that comes to a point."),
        K::BandContour => (band, "A shaped waistband, cut from the skirt with its darts closed."),
        K::Bias => (band, "A strip on the bias, to bind an edge."),
        K::SkirtFlared => (skirt, "A flared skirt from waist and length."),
        K::SkirtHalf => (skirt, "A skirt from half a circle."),
        K::SkirtCircle => (skirt, "A skirt from a whole circle."),
        K::Fitted => (top, "The bodice made close-fitting, as lining for a dress without straps."),
        K::Dirndl => (top, "The bodice of a dirndl with its seams."),
        K::Peplum => (top, "The pleated strip at the waist of a dirndl bodice."),
        K::Corset => (top, "A corset with its seams, from front and back."),
    }
}

/// What a piece is called in the document.
fn german(name: &str) -> &str {
    match name {
        "Bias strip" => "Schrägstreifen",
        "Cuff" => "Manschette",
        "Elastic" => "Gummiband",
        "Flounce" => "Volant",
        "Godet" => "Godet",
        "Peplum" => "Schößchen",
        "Skirt" => "Rock",
        "Front skirt" => "Vorderrock",
        "Back skirt" => "Hinterrock",
        "Front culottes" => "Hosenrock vorne",
        "Back culottes" => "Hosenrock hinten",
        "Sleeve" => "Ärmel",
        "Tier" => "Stufe",
        "Turn-up facing" => "Beleg Aufschlag",
        "Waistband" => "Bund",
        "Front band" => "Formbund vorne",
        "Back band" => "Formbund hinten",
        "Front" => "Vorderteil",
        "Centre front" => "Vordere Mitte",
        "Side front" => "Seitenteil vorne",
        "Centre back" => "Rückwärtige Mitte",
        "Middle back" => "Mittleres Rückenteil",
        "Side back" => "Seitenteil hinten",
        other => other,
    }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let kind = made::Kind::from_key(w.kind.key).ok_or(NO_ROOM)?;
    let mut input = Input::default();
    let mut ask = 0;
    let mut out = Outcome::default();
    for need in kind.needs() {
        match need {
            Need::Lengths(_) => {
                input.lengths = w.lengths(ask);
                ask += 1;
                if !input.lengths.is_empty() {
                    out.say("Length of the seams clicked", input.lengths.iter().sum(), Unit::Cm);
                }
            }
            Need::Piece { seams, .. } => {
                let taken: Vec<_> = (0..seams.len()).filter_map(|k| w.taken(ask + k)).collect();
                ask += seams.len();
                let Some((first, given)) = taken.first() else { return Err(NO_ROOM.into()) };
                if taken.iter().any(|(t, _)| t.piece != first.piece) {
                    return Err("These two seams must be on the same piece".into());
                }
                input.pieces.push(Base { piece: given.piece.clone(), seams: taken.iter().map(|(t, _)| t.seam).collect() });
            }
        }
    }
    let mut values = Values::default();
    w.kind.fields.iter().for_each(|f| values.set(f.key, w.values.get(f)));
    let made = make(kind, &values, &input).map_err(|e| e.to_string())?;
    let sewn: f64 = made.iter().flat_map(|m| &m.sewn).map(crate::measure::length).sum();
    if sewn > 0.0 && !input.lengths.is_empty() {
        out.say("Its seam on the new pieces", sewn, Unit::Cm);
    }
    out.parts = made.into_iter().map(part).collect();
    Ok(out)
}

fn part(m: Made) -> Part {
    let name = if m.number > 0 { format!("{} {}", german(m.name), m.number) } else { german(m.name).to_owned() };
    let mut out = Part::new(name, m.outline);
    out.lines = m.lines.into_iter().map(|(line, role)| line_of(line, role)).collect();
    out.notches = m.notches;
    out.grain = m.grain.as_ref().and_then(|l| {
        // Its ends are the second and the fifth point, whatever the arrow.
        let (a, b) = (l.nodes.get(1)?.p, l.nodes.get(4)?.p);
        Some((a.midpoint(b), b - a))
    });
    (out.count, out.fold) = (m.cutting.count, m.cutting.fold.is_some());
    out
}

fn line_of(line: crate::shape::Line, role: Role) -> Drawn {
    let (name, look) = match role {
        Role::Fold => ("Umbruch", Look::Fold),
        Role::Dart => ("Abnäher", Look::Plain),
        Role::Seam => ("Ansatzlinie", Look::Plain),
        Role::Gathering => ("Reihlinie", Look::Help),
        Role::Button => ("Knöpfe", Look::Plain),
        Role::Buttonhole => ("Knopflöcher", Look::Plain),
        Role::Kept => ("Hilfslinie", Look::Plain),
    };
    Drawn { line, name, look }
}

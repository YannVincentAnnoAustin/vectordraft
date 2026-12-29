//! Knickerbockers and stirrup pants from measures, and trousers opened at the crease for a very wide hem.

use kurbo::{Affine, Point, Shape, Vec2};

use super::super::{Drawn, Field, Kind, Look, Outcome, Part, Unit, Work};
use super::{BACK, FRONT, Made, both, kind, pair, part, tell};
use crate::shape::Line;
use crate::trousers::opened::Wider;
use crate::trousers::special::{self, Knickers, Stirrups, knickers, stirrups};
use crate::trousers::{Leg, TrouserError};

const BLOCKS: &str = "Blocks from Measures";
const SHAPE: &str = "Shape of the Legs";
/// The closing below the knee is so long (cm).
const SLIT: f64 = 7.0;

const FULL: &[(&str, &str)] = &[("darts", "Two Darts in Each Piece"), ("gathers", "Gathers")];

fn body() -> Vec<Field> {
    vec![
        Field::cm("waist", "Waist", 76.0, 45.0, 160.0),
        Field::cm("hip", "Hip", 100.0, 60.0, 180.0),
        Field::cm("side", "Waist to Sole at the Side", 106.0, 60.0, 135.0),
        Field::cm("rise", "Waist to Crotch", 26.5, 15.0, 45.0),
    ]
}

pub(super) fn kinds() -> Vec<Kind> {
    let with = |more: Vec<Field>| [body(), more].concat();
    vec![
        kind(
            BLOCKS,
            "blockKnickers",
            "Knickerbockers with a Band",
            "Front and back that end below the knee, with darts or gathers at the hem, and the band they are sewn to.",
            vec![],
            with(vec![
                Field::cm("band", "Round the Leg below the Knee", 36.0, 24.0, 60.0),
                Field::cm("below", "Ends Below the Knee by", 11.0, 4.0, 22.0),
                Field::choice("full", "Width at the Hem", FULL),
                Field::cm("dart", "Each Dart", 1.5, 0.0, 3.0).with("full", 0),
                Field::cm("dartLong", "Length of the Darts", 4.5, 2.0, 9.0).with("full", 0),
                Field::cm("gather", "Gathers in Each Piece", 4.0, 0.0, 12.0).with("full", 1),
                Field::cm("bandWide", "Width of the Knee Band", 3.0, 1.5, 10.0),
                Field::cm("over", "Overlap of the Knee Band", 5.0, 0.0, 10.0),
                Field::cm("under", "Underlap of the Knee Band", 2.5, 0.0, 6.0),
            ]),
        ),
        kind(
            BLOCKS,
            "blockStirrup",
            "Stirrup Pants",
            "Tight trousers of stretching cloth with a stirrup under the sole; they are cut shorter by what the cloth stretches.",
            vec![],
            with(vec![
                Field::cm("calf", "Calf with 3 to 4 cm Room", 38.0, 24.0, 65.0),
                Field::cm("ankle", "Ankle with 1 to 2 cm Room", 26.0, 18.0, 45.0),
                Field::number("shorter", "Shorter for the Stretch by", Unit::Percent, 5.0, 0.0, 12.0),
                Field::cm("strap", "Length of the Stirrup in Each Piece", 3.5, 1.0, 8.0),
                Field::cm("wide", "Width of the Stirrup", 3.0, 1.5, 5.0),
                Field::cm("instep", "Cut Out over the Instep", 8.5, 2.0, 14.0),
                Field::cm("heel", "Cut Out over the Heel", 3.5, 1.0, 8.0),
            ]),
        ),
        kind(
            SHAPE,
            "openedCrease",
            "Wide Trousers Opened at the Crease",
            "A dart at the waist closes and the leg opens at the crease down to the hem, so that the width falls all round.",
            vec![FRONT, BACK],
            vec![
                Field::cm("crease", "Open Each Piece at the Hem by", 10.0, 0.0, 30.0),
                Field::cm("seams", "Widen at Each Seam by", 5.0, 0.0, 15.0),
                Field::cm("over", "Shorter at the Centre by", 0.5, 0.0, 1.5),
                Field::cm("deeper", "Crotch Deeper by", 1.0, 0.0, 3.0),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    match w.kind.key {
        "blockKnickers" => Some(knee(w)),
        "blockStirrup" => Some(stirrup(w)),
        "openedCrease" => Some(opened(w)),
        _ => None,
    }
}

/// Both pieces of a block with their lines, beside each other.
fn drawn(m: special::Made, hip: f64) -> Vec<Part> {
    let [front, back] = m.drawn;
    let far = front.crease.nodes.first().map_or(0.0, |n| n.p.x) + 0.5 * hip + 12.0;
    let to = |d: crate::trousers::draft::Drawn, darts: Vec<Line>, name: &str, by: f64| {
        let ends = (d.crease.nodes.first().map(|n| n.p).unwrap_or_default(), d.crease.nodes.last().map(|n| n.p).unwrap_or_default());
        let mut p = part(name, d.outline, ends.0.lerp(ends.1, 0.55));
        let line = |line: Line, name, look| Drawn { line, name, look };
        p.lines.push(line(d.seat, "Gesäßlinie", Look::Help));
        p.lines.push(line(d.crotch, "Leibhöhenlinie", Look::Help));
        p.lines.extend(d.knee.map(|l| line(l, "Knielinie", Look::Help)));
        p.lines.push(line(d.crease, "Bügelfalte", Look::Fold));
        p.lines.extend(darts.into_iter().map(|l| line(l, "Abnäher", Look::Plain)));
        p.turned(Affine::translate((by, 0.0)))
    };
    let [one, two] = m.darts;
    vec![to(front, one, "Vorderhose", 0.0), to(back, two, "Hinterhose", far)]
}

fn knee(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let darts = w.count("full") == 0;
    let full = if darts { 2.0 * w.get("dart") } else { w.get("gather") };
    let band = w.get("band");
    let made = knickers(&Knickers {
        waist: w.get("waist"),
        hip: w.get("hip"),
        side: w.get("side"),
        rise: w.get("rise"),
        band,
        below: w.get("below"),
        full,
        darts,
        dart_long: w.get("dartLong"),
    })?;
    let mut out = Outcome::default();
    tell(&mut out, &made.legs);
    out.say(if darts { "Hem with the darts closed" } else { "Hem once it is gathered" }, made.legs.hem_width() - 2.0 * full, Unit::Cm);
    out.say("Band from notch to notch", band, Unit::Cm);
    // The closing at the side begins here.
    let slits = [&made.legs.front, &made.legs.back].map(|l| l.side.along(SLIT).map(|p| l.home() * p.p));
    out.parts = drawn(made, w.get("hip"));
    let by = out.parts.iter().map(|p| p.grain.map_or(0.0, |g| g.0.x)).collect::<Vec<_>>();
    let move_back = by.get(1).zip(by.first()).map_or(0.0, |(b, a)| b - a);
    for ((p, slit), x) in out.parts.iter_mut().zip(slits).zip([0.0, move_back]) {
        p.notches.extend(slit.map(|s| s + Vec2::new(x, 0.0)));
    }
    let low = out.parts.iter().map(|p| p.outline.to_path().bounding_box().y1).fold(0.0, f64::max);
    out.parts.push(knee_band(w, band).turned(Affine::translate((0.0, low + 6.0))));
    out.notes.push("The notches at the side show where the closing begins: cut its underlap on with Vent or Side Slit");
    if darts {
        out.notes.push("Lay the darts at the hem and even out the edge");
    }
    Ok(out)
}

/// The band in one with its inside.
fn knee_band(w: &Work<'_>, long: f64) -> Part {
    let (wide, over, under) = (w.get("bandWide"), w.get("over"), w.get("under"));
    let whole = over + long + under;
    let mut p = Part::new("Kniebund", Line::polygon([(0.0, 0.0), (whole, 0.0), (whole, 2.0 * wide), (0.0, 2.0 * wide)]));
    p.lines.push(Drawn { line: Line::polyline([(0.0, wide), (whole, wide)]), name: "Umbruch", look: Look::Fold });
    p.notches = [over, over + long].map(|x| Point::new(x, 0.0)).to_vec();
    (p.count, p.grain) = (2, Some((Point::new(0.5 * whole, wide), Vec2::new(1.0, 0.0))));
    p
}

fn stirrup(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let made = stirrups(&Stirrups {
        waist: w.get("waist"),
        hip: w.get("hip"),
        side: w.get("side"),
        rise: w.get("rise"),
        calf: w.get("calf"),
        ankle: w.get("ankle"),
        shorter: 0.01 * w.get("shorter"),
        strap: w.get("strap"),
        wide: w.get("wide"),
        instep: w.get("instep"),
        heel: w.get("heel"),
    })?;
    let mut out = Outcome::default();
    let strap = w.get("strap");
    let l = &made.legs;
    let side = |l: &Leg| [l.side.length(), l.inseam.length()];
    for (label, value) in [
        ("Side seam, front", side(&l.front)[0]),
        ("Side seam, back", side(&l.back)[0]),
        ("Inner seam, front", side(&l.front)[1]),
        ("Inner seam, back", side(&l.back)[1]),
        ("Side with the stretch, without the stirrup", w.get("side") * (1.0 - 0.01 * w.get("shorter"))),
        ("Leg at the ankle", l.front.wide(l.front.side.start().y - strap - 1e-6) + l.back.wide(l.back.side.start().y - strap - 1e-6)),
        ("Stirrup under the sole", 2.0 * strap),
    ] {
        out.say(label, value, Unit::Cm);
    }
    out.parts = drawn(made, w.get("hip"));
    out.notes.push("Only for cloth that stretches lengthwise: the more it stretches, the shorter cut it");
    out.notes.push("The ends of the stirrups meet under the sole and are sewn onto a strip of firm cloth");
    Ok(out)
}

/// Where the notches of a leg go on its side, its inner seam and its centre: as far along the seam as they were.
fn notches(w: &Work<'_>, piece: usize, was: &Leg, now: &Leg) -> Vec<(Line, Affine)> {
    let all = w.input.pieces.get(piece).map_or(&[][..], |g| &g.notches);
    let home = was.home();
    let runs = [(&was.side, &now.side), (&was.inseam, &now.inseam), (&was.centre, &now.centre)];
    let one = |n: &Point| {
        let p = home.inverse() * *n;
        let (at, (old, new)) = runs.iter().find_map(|r| Some((r.0.line.nearest(p).filter(|n| n.distance < 0.2)?, r)))?;
        let to = new.along(old.split(&at).0.length() / old.length() * new.length())?.p;
        let box_at = |q: Point| Line::polygon([(-0.6, -0.6), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)].map(|(x, y)| q + Vec2::new(x, y)));
        Some((box_at(home * to), Affine::translate(home * to - home * p)))
    };
    all.iter().filter_map(one).collect()
}

fn opened(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let deeper = w.get("deeper");
    let base = if deeper > 0.0 { before.clone().crotch([0.0, 0.0], deeper)? } else { before.clone() };
    let now = base.opened_at_crease(Wider { crease: w.get("crease"), seams: w.get("seams"), over: w.get("over") })?;
    let waists = [&before.front, &now.front, &before.back, &now.back].map(Leg::waist_width);
    let hem = before.hem_width();
    let had = [&before.front, &before.back].iter().any(|l| !l.darts().is_empty());
    let carried = [(pieces[0], &before.front, &now.front), (pieces[1], &before.back, &now.back)].map(|(i, was, is)| notches(w, i, was, is));
    let mut out = both(w, pieces, &before, now);
    for (c, mut first) in out.changes.iter_mut().zip(carried) {
        first.append(&mut c.moved);
        c.moved = first;
    }
    out.say("Leg at the hem before", hem, Unit::Cm);
    for (label, value) in ["Waist before, front", "Waist, front", "Waist before, back", "Waist, back"].into_iter().zip(waists) {
        out.say(label, value, Unit::Cm);
    }
    if had {
        out.notes.push("The dart next to the crease is closed: the waist is as long as with it sewn");
    }
    out.notes.push("The new crease and the grain lie in the middle of the opened width at the crease");
    Ok(out)
}

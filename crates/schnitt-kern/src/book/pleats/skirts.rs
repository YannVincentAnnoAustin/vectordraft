//! Pleated skirts and kilts from measures.

use kurbo::Shape;

use super::super::{Drawn, Look, Part};
use super::common::{drawn, side};
use super::{Field, Kind, NO_ROOM, Outcome, SIDES, SKIRTS, Unit, Work};
use crate::pleats::{self, SkirtMeasures, skirt};
use crate::shape::Line;

pub(super) fn kinds() -> Vec<Kind> {
    let cm = Field::cm;
    let measures = |width: f64, waist: f64, count: f64, cloth: f64, panels: f64| {
        vec![
            cm("width", "Finished Width at the Hip", width, 20.0, 400.0),
            cm("waist", "Finished Width at the Waist", waist, 20.0, 400.0),
            Field::count("count", "Number of Pleats", count, 2.0, 200.0),
            cm("length", "Skirt Length", 60.0, 20.0, 150.0),
            cm("hip", "Waist to Hip", 20.0, 10.0, 30.0),
            cm("cloth", "Usable Cloth Width", cloth, 40.0, 400.0),
            Field::count("panels", "Number of Cloth Widths", panels, 1.0, 10.0),
            Field::choice("way", "Kind of Pleat", &[("oneWay", "One-Way Pleat"), ("inverted", "Inverted Pleat")]),
            Field::choice("toward", "Fold Is Laid Toward", SIDES).with("way", 0),
            Field::tick("auto", "Pleats as Deep as the Cloth Allows", true),
            cm("depth", "Depth of Each Pleat", 9.0, 1.0, 40.0).with("auto", 0),
            cm("stitched", "Stitched Down From the Waist", 15.0, 0.0, 30.0),
            cm("flare", "Each Pleat Wider at the Hem by", 0.0, 0.0, 2.0),
        ]
    };
    let mut kilt = measures(75.0, 53.0, 22.0, 280.0, 1.0);
    kilt.push(cm("plain", "Flat Wrap Part at Each End", 30.0, 10.0, 60.0));
    kilt.push(cm("fringe", "Fringe at the Outer Edges", 5.0, 0.0, 10.0));
    let kind = |key, label, about, fields| Kind { key, label, chapter: SKIRTS, about, asks: vec![], fields };
    vec![
        kind(
            "skirt",
            "Skirt Pleated All Round",
            "The panels of a pleated skirt with every fold, from a few measures.",
            measures(104.0, 78.0, 20.0, 146.0, 2.0),
        ),
        kind("kilt", "Kilt", "A flat wrap part at both ends and pleats between them.", kilt),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let kilt = w.kind.key == "kilt";
    let (plain, fringe) = if kilt { (w.get("plain"), w.get("fringe")) } else { (0.0, 0.0) };
    let (top, foot) = (kurbo::Point::ZERO, kurbo::Point::new(0.0, 1.0));
    let kind = if w.on("way") { pleats::Kind::Inverted } else { pleats::Kind::OneWay { under: side(top, foot, w.on("toward")).other() } };
    let waist = w.get("waist");
    let width = w.get("width");
    if waist > width {
        return Err("The waist must not be wider than the hip".into());
    }
    let measures = SkirtMeasures {
        width,
        waist,
        count: w.count("count"),
        length: w.get("length"),
        hip: w.get("hip"),
        cloth: w.get("cloth"),
        panels: w.count("panels"),
        depth: (!w.on("auto")).then(|| w.get("depth")),
        // The fringe is cut on the flat part.
        plain: if kilt { [plain + fringe; 2] } else { [0.0; 2] },
        edge: 0.0,
        flare: w.get("flare"),
        stitched: w.get("stitched"),
        kind,
    };
    let made = skirt(&measures).map_err(|e| e.to_string())?;
    let mut out = Outcome::default();
    let count = made.panels.len();
    let mut widest: f64 = 0.0;
    let mut laid = [0.0; 2];
    for (i, p) in made.panels.iter().enumerate() {
        let name = if count > 1 { format!("Faltenbahn {}", i + 1) } else { "Faltenbahn".to_owned() };
        let mut part = Part::new(name, p.outline.clone()).upright();
        part.lines = drawn(&p.marks, &p.arrows);
        part.notches.clone_from(&p.notches);
        let wide = p.outline.to_path().bounding_box().width();
        widest = widest.max(wide);
        for (x, outer) in [(fringe, i == 0), (wide - fringe, i + 1 == count)] {
            if fringe > 0.0 && outer {
                let line = Line::polyline([(x, 0.0), (x, measures.length)]);
                part.lines.push(Drawn { line, name: "Fransenkante", look: Look::Help });
            }
        }
        laid = [laid[0] + p.laid[0], laid[1] + p.laid[1]];
        // Beside each other, so that they don't lie on top of one another.
        let by = (widest + 4.0) * i as f64;
        out.parts.push(part.turned(kurbo::Affine::translate((by, 0.0))));
    }
    if out.parts.is_empty() {
        return Err(NO_ROOM.into());
    }
    let fringes = 2.0 * fringe;
    out.say("Waist with the pleats laid", laid[0] - fringes, Unit::Cm);
    out.say("Hip with the pleats laid", laid[1] - fringes, Unit::Cm);
    out.say("Each pleat is seen this wide", made.visible, Unit::Cm);
    out.say("Depth of each pleat", made.depth, Unit::Cm);
    out.say("Pleats to fold", made.folded as f64, Unit::Count);
    out.say("Widest panel", widest, Unit::Cm);
    out.notes.push("Add hem and waist allowance; the panel seams lie hidden in a pleat");
    if made.depth < made.visible {
        out.notes.push("The pleats are shallow; more cloth widths make them deeper");
    }
    if kilt {
        out.notes.push("Take the waist darts of the flat parts and the pleat at the wrap edge by hand");
    } else {
        out.notes.push("Cut the waist 1 to 1.5 cm lower at centre front and back if the figure needs it");
    }
    Ok(out)
}

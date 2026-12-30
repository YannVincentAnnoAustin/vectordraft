//! Blocks of trousers and leggings from measures.

use kurbo::Point;

use super::super::{Drawn, Field, Kind, Look, Outcome, Unit, Work};
use super::{Made, kind, part, percent, tell};
use crate::measure::seams;
use crate::shape::{Line, Piece};
use crate::trousers::draft::{self, Body, Rules, block};
use crate::trousers::leggings::{Figure, Leggings, leggings};
use crate::trousers::legs::Pair;
use crate::trousers::{Leg, TrouserError};

const CHAPTER: &str = "Blocks from Measures";

/// A block with what its form starts with: the hem of the whole leg, and how much shorter it is.
struct Form {
    key: &'static str,
    label: &'static str,
    about: &'static str,
    rules: Rules,
    hem: f64,
    shorter: f64,
}

const FORMS: [Form; 6] = [
    Form {
        key: "block",
        label: "Trouser Block",
        about: "Front and back of plain trousers from your measures, the base for most others.",
        rules: Rules::STANDARD,
        hem: 42.0,
        shorter: 3.5,
    },
    Form {
        key: "blockLarge",
        label: "Trouser Block for Large Sizes",
        about: "The block with more room at crotch and thigh and a smaller dart in front.",
        rules: Rules::LARGE,
        hem: 48.0,
        shorter: 1.0,
    },
    Form {
        key: "blockJeans",
        label: "Slim Block for Jeans",
        about: "A tight block: the centre front is slanted instead of a dart, and the back is longer over the seat.",
        rules: Rules::JEANS,
        hem: 34.0,
        shorter: 9.0,
    },
    Form {
        key: "blockPleated",
        label: "Block for Trousers with Pleats",
        about: "The block with more width in front, which is laid in two pleats at the waist.",
        rules: Rules::PLEATED,
        hem: 40.0,
        shorter: 3.5,
    },
    Form {
        key: "blockWide",
        label: "Block for Wide Trousers",
        about: "Wide straight legs with pleats at the waist and a flatter back.",
        rules: Rules::WIDE,
        hem: 54.0,
        shorter: 0.0,
    },
    Form {
        key: "blockShort",
        label: "Block for Bermuda Shorts",
        about: "The block for trousers that end above the knee.",
        rules: Rules::SHORT,
        hem: 0.0,
        shorter: 8.0,
    },
];

fn form(f: &Form) -> Kind {
    let short = f.rules.ends_at_knee.is_some();
    let r = &f.rules;
    let mut fields = vec![
        Field::cm("waist", "Waist", 76.0, 45.0, 160.0),
        Field::cm("hip", "Hip", 100.0, 60.0, 180.0),
        Field::cm("side", "Waist to Sole at the Side", 106.0, 60.0, 135.0),
        Field::cm("rise", "Waist to Crotch", 26.5, 15.0, 45.0),
    ];
    if short {
        fields.push(Field::cm("shorter", "Ends Above the Knee by", f.shorter, -4.0, 25.0));
    } else {
        fields.push(Field::cm("hem", "Width of the Leg at the Hem", f.hem, 24.0, 90.0));
        fields.push(Field::cm("shorter", "Hem Above the Sole by", f.shorter, -5.0, 40.0));
        fields.push(Field::cm("knee", "Take In at the Knee by", r.knee, 0.0, 2.5));
    }
    if r.front_dart > 0.0 {
        fields.push(Field::cm("dart", "Dart in Front", r.front_dart, 0.0, 3.0));
    }
    if r.pleats > 0.0 {
        fields.push(Field::cm("pleats", "Width for Pleats", r.pleats, 1.0, 6.5));
    }
    fields.push(Field::cm("backDart", "Dart Behind", r.back_dart.0, 0.0, 6.0));
    fields.push(Field::cm("tilt", "Raise the Seat Line at the Side by", r.tilt, 1.0, 6.0));
    fields.push(Field::cm("crease", "Move the Back's Crease by", r.crease, 0.0, 2.0));
    kind(CHAPTER, f.key, f.label, f.about, vec![], fields)
}

pub(super) fn kinds() -> Vec<Kind> {
    let mut all: Vec<Kind> = FORMS.iter().map(form).collect();
    all.push(kind(
        CHAPTER,
        "leggings",
        "Leggings",
        "Front and back in one piece without a side seam, smaller than the body by what the cloth stretches.",
        vec![],
        vec![
            Field::choice("figure", "Waist", &[("regular", "Regular"), ("belly", "Over a Belly"), ("under", "Under the Belly")]),
            Field::cm("waist", "Waist at the Upper Edge", 124.0, 60.0, 200.0).with("figure", 1),
            Field::cm("hip", "Hip", 100.0, 60.0, 180.0).starting("figure", &[100.0, 122.0, 122.0]),
            Field::cm("calf", "Calf", 35.0, 20.0, 60.0).starting("figure", &[35.0, 42.5, 42.5]),
            Field::cm("ankle", "Ankle with the Heel", 24.0, 15.0, 45.0).starting("figure", &[24.0, 28.5, 28.5]),
            Field::cm("side", "Waist to Sole at the Side", 106.0, 60.0, 135.0),
            Field::cm("rise", "Waist to Crotch", 26.5, 15.0, 45.0).starting("figure", &[26.5, 28.5, 28.5]),
            percent("stretch", "Smaller for the Stretch by", 20.0).starting("figure", &[20.0, 15.0, 15.0]),
            Field::cm("shorter", "Hem Above the Sole by", 7.0, 0.0, 75.0),
            Field::cm("elastic", "Casing for the Elastic", 2.5, 0.0, 8.0),
        ],
    ));
    all
}

pub(super) fn run(w: &Work<'_>) -> Made {
    if w.kind.key == "leggings" {
        return Some(tights(w));
    }
    FORMS.iter().find(|f| f.key == w.kind.key).map(|f| draw(w, f))
}

fn draw(w: &Work<'_>, f: &Form) -> Result<Outcome, TrouserError> {
    let (waist, hip, side, rise) = (w.get("waist"), w.get("hip"), w.get("side"), w.get("rise"));
    let body = Body { waist, hip, side, rise, hem: w.get("hem"), shorter: w.get("shorter") };
    let or = |key: &str, v: f64| if w.kind.field(key).is_some() { w.get(key) } else { v };
    let r = f.rules;
    let rules = Rules {
        knee: or("knee", r.knee),
        front_dart: or("dart", r.front_dart),
        pleats: or("pleats", r.pleats),
        back_dart: (w.get("backDart"), r.back_dart.1),
        tilt: w.get("tilt"),
        crease: w.get("crease"),
        ..r
    };
    let [front, back] = block(&body, &rules)?;
    let mut out = Outcome::default();
    let read = |d: &draft::Drawn| {
        let at = seams(&d.outline).iter().position(|s| s.start.distance(d.tip) < 1e-6).ok_or(TrouserError::NoRoom)?;
        let inner = [Some(&d.seat), d.knee.as_ref()].into_iter().flatten().cloned().collect();
        Leg::read(&Piece { outline: d.outline.clone(), inner }, at).map_err(|_| TrouserError::NoRoom)
    };
    let pair = Pair { front: read(&front)?, back: read(&back)? };
    tell(&mut out, &pair);
    out.say("Waist of front and back", pair.front.waist_width() + pair.back.waist_width(), Unit::Cm);
    out.say("Thigh of the leg", pair.front.thigh() + pair.back.thigh(), Unit::Cm);
    out.say("Crotch width, front and back", pair.front.crotch_width() + pair.back.crotch_width(), Unit::Cm);
    out.say("A quarter of the hip less 5", 0.25 * hip - 5.0, Unit::Cm);
    out.notes.push("The back's inner seam is a little shorter: stretch it when you sew");
    if rules.pleats > 0.0 {
        out.notes.push("Lay the pleats at the waist and even out the edge");
    }
    let far = front.crease.nodes.first().map_or(0.0, |n| n.p.x) + 0.5 * hip + 12.0;
    let to = |d: draft::Drawn, name: &str, by: f64| {
        let turn = kurbo::Affine::translate((by, 0.0));
        let (top, low) = (d.crease.nodes.first().map(|n| n.p).unwrap_or_default(), d.crease.nodes.last().map(|n| n.p).unwrap_or_default());
        let mut p = part(name, d.outline, top.lerp(low, 0.55));
        let line = |line: Line, name, look| Drawn { line, name, look };
        p.lines.push(line(d.seat, "Gesäßlinie", Look::Help));
        p.lines.push(line(d.crotch, "Leibhöhenlinie", Look::Help));
        p.lines.extend(d.knee.map(|l| line(l, "Knielinie", Look::Help)));
        p.lines.push(line(d.crease, "Bügelfalte", Look::Fold));
        p.lines.extend(d.pleats.into_iter().map(|l| line(l, "Falte", Look::Fold)));
        p.turned(turn)
    };
    out.parts = vec![to(front, "Vorderhose", 0.0), to(back, "Hinterhose", far)];
    Ok(out)
}

fn tights(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let m = Leggings {
        hip: w.get("hip"),
        calf: w.get("calf"),
        ankle: w.get("ankle"),
        side: w.get("side"),
        rise: w.get("rise"),
        stretch: w.get("stretch") / 100.0,
        shorter: w.get("shorter"),
        elastic: w.get("elastic"),
        figure: match w.count("figure") {
            0 => Figure::Regular,
            1 => Figure::Belly(w.get("waist")),
            _ => Figure::Under,
        },
    };
    let d = leggings(&m)?;
    let mut out = Outcome::default();
    out.say("Inner seam, front", d.inseams[0], Unit::Cm);
    out.say("Inner seam, back", d.inseams[1], Unit::Cm);
    out.say("Centre seam, front", d.centres[0], Unit::Cm);
    out.say("Centre seam, back", d.centres[1], Unit::Cm);
    out.say("Width at the hip", d.widths[0], Unit::Cm);
    if m.figure != Figure::Regular {
        out.say("Upper edge of one leg", d.waist.length(), Unit::Cm);
    }
    out.say("Leg at the knee", d.widths[1], Unit::Cm);
    out.say("Leg at the hem", d.widths[2], Unit::Cm);
    let mut p = part("Leggings", d.outline.line, Point::new(0.0, d.crotch + 0.3 * m.side));
    if m.elastic > 0.05 {
        p.lines.push(Drawn { line: d.waist.line, name: "Umbruch", look: Look::Fold });
    }
    out.parts.push(p);
    out.notes.push("Only for cloth that stretches both ways: try its stretch first");
    Ok(out)
}

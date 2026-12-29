//! A finished model in other sizes, and brought to other measures, from [`crate::grade`].

use std::sync::LazyLock;

use kurbo::{Affine, Point, Shape, Vec2};

use super::{Ask, Change, Drawn, Field, Group, Inner, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::grade::{self, Class, Graded, Model, Steps, Told};
use crate::shape::Line;

/// No larger step at once than this (cm).
const AT_ONCE: f64 = 4.0;
/// Seams that keep their difference to this are right (cm).
const RIGHT: f64 = 1e-3;

mod table;

pub(super) fn group() -> Group {
    let asks = || {
        vec![
            Ask::some(Pick::Piece, "All pieces of the model", 1),
            Ask::some(Pick::Piece, "Sleeves, if they were not found", 0),
            Ask::some(Pick::Piece, "Collars, cuffs and facings, if they were not found", 0),
        ]
    };
    let s = Steps::default();
    let sizes = Kind {
        key: "grade",
        label: "Other Sizes",
        chapter: "Finished Models",
        about: "Draws all pieces of a finished model in smaller and larger sizes; the seams still fit each other.",
        asks: asks(),
        fields: vec![
            Field::count("base", "Size of the Pieces", 38.0, 0.0, 400.0),
            Field::count("apart", "From One Size to the Next", 2.0, 1.0, 20.0),
            Field::count("smaller", "Sizes Smaller", 1.0, 0.0, 6.0),
            Field::count("larger", "Sizes Larger", 2.0, 0.0, 6.0),
            BODY,
            Field::choice(
                "show",
                "What Is Drawn",
                &[("each", "Each Size by Itself"), ("nested", "All Sizes in One Another"), ("both", "Pieces and Lines")],
            ),
        ]
        .into_iter()
        .chain(measures(&s, 0.0, 12.0))
        .chain([DARTS])
        .collect(),
    };
    // Three centimetres more around the body, and the rest as it goes with that.
    let more = Steps {
        bust: 3.0,
        waist: 3.0,
        hip: 3.0,
        shoulder: 0.2,
        neck: 0.6,
        armhole: 0.4,
        back: 0.4,
        length: 2.0,
        arm: 0.9,
        cuff: 0.4,
        sleeve: 0.4,
        darts: false,
    };
    let fit = Kind {
        key: "measure",
        label: "To Other Measures",
        chapter: "Finished Models",
        about: "Makes a finished model wider or longer by what you say and spreads it over all its pieces.",
        asks: asks(),
        fields: std::iter::once(BODY).chain(measures(&more, -20.0, 20.0)).chain([DARTS]).collect(),
    };
    Group { key: "sizes", label: "Sizes", kinds: [sizes, fit].into_iter().chain(table::kinds()).collect(), run }
}

const BODY: Field = Field::choice("body", "The Pieces Are", &[("half", "Half the Body"), ("whole", "The Whole Body")]);
const DARTS: Field = Field::tick("darts", "Darts Get Wider, Too", false);

fn measures(s: &Steps, least: f64, most: f64) -> Vec<Field> {
    let one = |key, label, start| Field::cm(key, label, start, least, most);
    vec![
        one("bust", "More Around the Bust", s.bust),
        one("waist", "More Around the Waist", s.waist),
        one("hip", "More Around the Hip", s.hip),
        one("shoulder", "Longer Shoulder", s.shoulder),
        one("neck", "More Around the Neck", s.neck),
        one("armhole", "Deeper Armhole", s.armhole),
        one("back", "Longer down to the Waist", s.back),
        one("length", "Longer down to the Hem", s.length),
        one("arm", "More Around the Sleeve", s.arm),
        one("cuff", "More Around the Sleeve's Hem", s.cuff),
        one("sleeve", "Longer Sleeve", s.sleeve),
    ]
}

/// The numbers of the pieces clicked, each once, and the model they make.
fn model(w: &Work<'_>) -> Result<(Vec<usize>, Model), String> {
    let mut which: Vec<usize> = vec![];
    for t in (0..w.kind.asks.len()).flat_map(|i| w.all(i)) {
        if !which.contains(&t.piece) {
            which.push(t.piece);
        }
    }
    let said =
        |i: usize| [(1, Class::Sleeve), (2, Class::Follows)].into_iter().find(|(ask, _)| w.all(*ask).iter().any(|t| t.piece == i)).map(|(_, c)| c);
    let part = |i: &usize| {
        let g = w.input.pieces.get(*i)?;
        Some(grade::Part { piece: g.piece.clone(), notches: g.notches.clone(), class: said(*i), up: g.up })
    };
    let parts: Vec<grade::Part> = which.iter().filter_map(part).collect();
    let model = Model::of(&parts, w.count("body") == 1).map_err(|e| e.to_string())?;
    Ok((which, model))
}

fn steps(w: &Work<'_>) -> Steps {
    Steps {
        bust: w.get("bust"),
        waist: w.get("waist"),
        hip: w.get("hip"),
        shoulder: w.get("shoulder"),
        neck: w.get("neck"),
        armhole: w.get("armhole"),
        back: w.get("back"),
        length: w.get("length"),
        arm: w.get("arm"),
        cuff: w.get("cuff"),
        sleeve: w.get("sleeve"),
        darts: w.on("darts"),
    }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = table::run(w) {
        return made;
    }
    let (which, model) = model(w)?;
    let mut out = if w.kind.key == "measure" { fit(w, &which, &model)? } else { sizes(w, &which, &model)? };
    found(&mut out, &which, &model);
    Ok(out)
}

/// What was found out about the pieces, and what to look out for.
fn found(out: &mut Outcome, which: &[usize], model: &Model) {
    let count = |of: &dyn Fn(usize) -> bool| (0..which.len()).filter(|i| of(*i)).count();
    let body = count(&|i| model.class(i) == Some(Class::Body));
    let stays = count(&|i| model.stays(i));
    let all = [
        ("Pieces around the body", body),
        ("Pieces of sleeves", count(&|i| model.class(i) == Some(Class::Sleeve))),
        ("Pieces that go along with a seam", count(&|i| model.class(i) == Some(Class::Follows) && !model.stays(i))),
        ("Pieces that stay as they are", stays),
    ];
    for (label, n) in all.into_iter().filter(|(_, n)| *n > 0) {
        out.say(label, n as f64, Unit::Count);
    }
    if stays > 0 {
        out.notes.push("Some pieces are as long as no seam here, so they stay as they are");
    }
    if model.loose_cap() {
        out.notes.push("The sleeve fits none of the armholes, so its cap is not matched to them");
    }
    if body > 1 && model.pairs().iter().all(|(a, b)| a == b) {
        out.notes.push("No sides were found that are sewn together; check that all pieces lie upright");
    }
    out.notes.push("This comes from the shapes alone and does not know the figure; try on the smallest and the largest size");
}

fn told(out: &mut Outcome, t: &Told) {
    let around = [("Around the bust", t.bust), ("Around the waist", t.waist), ("Around the hip", t.hip)];
    let rest = [("Length", t.length), ("Around the sleeve", t.arm), ("Length of the sleeve", t.sleeve)];
    for (label, value) in around.into_iter().chain(rest) {
        if let Some(v) = value {
            out.say(label, v, Unit::Cm);
        }
    }
}

fn differ(out: &mut Outcome, most: f64) {
    out.say("Seams sewn together differ more than before by", most, Unit::Cm);
    if most > RIGHT {
        out.notes.push("Some seams that are sewn together no longer fit each other with these values");
    }
}

fn numbered(size: i64) -> Option<&'static str> {
    static ALL: LazyLock<Vec<String>> = LazyLock::new(|| (0..=520).map(|n| format!("Gr. {n}")).collect());
    ALL.get(usize::try_from(size).ok()?).map(String::as_str)
}

fn sizes(w: &Work<'_>, which: &[usize], model: &Model) -> Result<Outcome, String> {
    let (smaller, larger) = (w.count("smaller") as i32, w.count("larger") as i32);
    let name = |n: i32| numbered(w.count("base") as i64 + i64::from(n) * w.count("apart") as i64).ok_or("There is no size below 0");
    let steps = steps(w);
    let mut all = vec![];
    for n in -smaller..=larger {
        let (pieces, told) = model.grade(&steps, n).map_err(|e| e.to_string())?;
        all.push((n, name(n)?, pieces, told));
    }
    let mut out = Outcome::default();
    // With many sizes the two outer ones and the one it began with say enough.
    let many = all.len() > 4;
    for (n, _, _, t) in all.iter().filter(|(n, ..)| !many || *n == 0 || *n == -smaller || *n == larger) {
        out.say("Size", w.get("base") + f64::from(*n) * w.get("apart"), Unit::Count);
        told(&mut out, t);
    }
    differ(&mut out, all.iter().map(|(.., t)| t.off).fold(0.0, f64::max));
    let show = w.count("show");
    if show != 1 {
        for (_, size, pieces, _) in all.iter().filter(|(n, ..)| *n != 0) {
            out.parts.extend(pieces.iter().zip(which).enumerate().map(|(i, (g, from))| part(model.class(i), i, g, *from, size)));
        }
    }
    if show != 0 {
        out.parts.extend((0..which.len()).filter_map(|i| {
            let of: Vec<(&'static str, &Graded)> = all.iter().filter_map(|(_, size, pieces, _)| Some((*size, pieces.get(i)?))).collect();
            nested(model.class(i), i, &of)
        }));
    }
    if out.parts.is_empty() {
        return Err("Choose at least one size that is smaller or larger".into());
    }
    if smaller.max(larger) > 3 {
        out.notes.push("More than three sizes away a pattern should be checked piece by piece");
    }
    Ok(out)
}

/// A name for a piece that has none.
fn called(class: Option<Class>, i: usize) -> String {
    let what = if class == Some(Class::Sleeve) { "Ärmel" } else { "Teil" };
    format!("{what} {}", i + 1)
}

fn plain(line: &Line, name: &'static str) -> Drawn {
    Drawn { line: line.clone(), name, look: Look::Plain }
}

fn part(class: Option<Class>, i: usize, g: &Graded, from: usize, size: &str) -> Part {
    let outline = g.piece.outline.clone();
    let segments = (0..outline.segments()).map(Some).collect();
    let mut out = Part::new(format!("{} {size}", called(class, i)), outline).upright();
    out.lines = g.piece.inner.iter().map(|l| plain(l, "Linie")).collect();
    out.notches.clone_from(&g.notches);
    (out.count, out.from, out.after) = (0, Some((from, segments)), Some(format!(" {size}")));
    out
}

/// One piece in all sizes, as they lie on each other: the largest is its outline, the others are lines on it.
fn nested(class: Option<Class>, i: usize, all: &[(&'static str, &Graded)]) -> Option<Part> {
    let ((_, largest), smaller) = all.split_last()?;
    let mut out = Part::new(format!("{} alle Größen", called(class, i)), largest.piece.outline.clone()).upright();
    out.lines = smaller.iter().rev().map(|(size, g)| plain(&g.piece.outline, size)).collect();
    (out.count, out.after) = (0, Some(" alle Größen".into()));
    Some(out)
}

fn fit(w: &Work<'_>, which: &[usize], model: &Model) -> Result<Outcome, String> {
    let steps = steps(w);
    if steps.most() == 0.0 {
        return Err("Set at least one value".into());
    }
    let count = (steps.most() / AT_ONCE).ceil().max(1.0);
    // Narrower is what wider undoes, so that both ways lead to the same pieces.
    let sum = [steps.bust, steps.waist, steps.hip].iter().sum::<f64>();
    let sign = if sum < 0.0 || (sum == 0.0 && steps.length < 0.0) { -1.0 } else { 1.0 };
    let (_, before) = model.grade(&steps, 0).map_err(|e| e.to_string())?;
    let (pieces, after) = model.grade(&steps.times(sign / count), (sign * count) as i32).map_err(|e| e.to_string())?;
    let mut out = Outcome::default();
    let pairs = [
        ("Around the bust, before", before.bust, "Around the bust, now", after.bust),
        ("Around the waist, before", before.waist, "Around the waist, now", after.waist),
        ("Around the hip, before", before.hip, "Around the hip, now", after.hip),
        ("Length, before", before.length, "Length, now", after.length),
        ("Around the sleeve, before", before.arm, "Around the sleeve, now", after.arm),
        ("Length of the sleeve, before", before.sleeve, "Length of the sleeve, now", after.sleeve),
    ];
    for (was, a, now, b) in pairs {
        if let (Some(a), Some(b)) = (a, b) {
            out.say(was, a, Unit::Cm);
            out.say(now, b, Unit::Cm);
        }
    }
    differ(&mut out, after.off);
    for (g, i) in pieces.into_iter().zip(which) {
        let given = w.input.pieces.get(*i).ok_or(NO_ROOM)?;
        out.changes.push(change(*i, g, &given.piece.outline, &given.notches));
    }
    Ok(out)
}

fn change(piece: usize, g: Graded, old: &Line, notches: &[Point]) -> Change {
    let outline = g.piece.outline;
    // Notches go with their place on the seam; the grain and the label with the middle of the piece.
    let around = |p: Point| Line::polygon([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| p + Vec2::new(x, y)));
    let mut moved: Vec<(Line, Affine)> = notches.iter().zip(&g.notches).map(|(was, now)| (around(*now), Affine::translate(*now - *was))).collect();
    let middle = |l: &Line| l.to_path().bounding_box().center();
    moved.push((outline.clone(), Affine::translate(middle(&outline) - middle(old))));
    let inner = g.piece.inner.into_iter().enumerate().map(|(from, line)| Inner { line, from, divided: false }).collect();
    Change { piece, segments: (0..outline.segments()).map(Some).collect(), outline: Some(outline), inner: Some(inner), moved, ..Change::default() }
}

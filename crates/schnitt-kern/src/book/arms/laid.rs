//! The sleeves of [`crate::lay_on`], from clicks to pieces.

use super::found::{self, BodyAt, SleeveAt};
use super::{names, share};
use crate::book::clicks::within;
use crate::book::{Drawn, Look, Outcome, Part, Unit, Work};
use crate::lay_on::{self, Key, Kind, Made, Measures, Note, Role, SleeveError, Unit as U};
use crate::measure::directions;
use crate::shape::Line;

/// What is moved for a sleeve first.
pub const FRONT_DART: &str =
    "The dart of the front was in the way: it was moved out of the armhole, the shoulder and the neck. Move it on to where you want it";
pub const BACK_DART: &str =
    "The dart of the back was in the way: it was moved out of the armhole, the shoulder and the neck. Move it on to where you want it";
pub const NO_NOTCH: &str =
    "There is no notch on the armhole, so it was set where the book usually has it. Set notches there, or set them by the values";
const NOT_OPENED: &str =
    "The armhole was opened only where a dart is large enough for it. Turn a part of the dart into the armhole first if you need more room";
const NARROW: &str = "There is hardly room for two seam allowances between the seams under the arm";
const WAIST: &str = "The piece in one ends at the waist and needs a seam there";

const AT_CENTRE: &str = "The back of the sleeve reaches the centre back: cut it with a seam there, or on the fold";
const ARMHOLE: &str = "The sleeve ends at the notches: face the armhole below them";
const FACINGS: &str = "The yoke lies loose on the body: face its free edges and the armhole below it";

const THROUGH: &str = "The seam of the yoke runs through a dart: make the yoke higher, in front or behind, until the whole dart lies in it";
const PUSHED: &str = "Sleeve and piece overlapped at the gusset, so the sleeve was pushed in at the shoulder until they were clear. With a part of the bust dart in the armhole there is more room";
const FLAT: &str = "The parts would cross each other: use a sleeve without an elbow dart, or smaller values";
/// By how much it is pushed in at a time (cm).
const STEP: f64 = 0.25;

/// The clicks for the armholes. Front and back have to be two pieces.
pub fn bodies(w: &Work<'_>, turn: usize) -> Result<[BodyAt; 2], String> {
    let (Some((f, gf)), Some((b, gb))) = (w.taken(0), w.taken(1)) else { return Err(String::new()) };
    if f.piece == b.piece {
        return Err("Front and back must be two pieces".into());
    }
    Ok([found::body(f, gf, 0, share(w), turn)?, found::body(b, gb, 1, share(w), turn)?])
}

/// The sleeve clicked for the ask `i`.
pub fn sleeve(w: &Work<'_>, i: usize, bodies: Option<&[BodyAt; 2]>) -> Result<SleeveAt, String> {
    let clicks: Vec<_> = w.all(i).iter().filter_map(|t| Some((t.clone(), w.input.pieces.get(t.piece)?.clone()))).collect();
    if (0..i).any(|k| w.taken(k).is_some_and(|(b, _)| clicks.iter().any(|(t, _)| t.piece == b.piece))) {
        return Err("The sleeve must be a piece of its own".into());
    }
    found::sleeve(&clicks, bodies.map(|[f, b]| [f.low, b.low]), share(w), w.on("swapped"))
}

/// Notes on what was changed or guessed on the way.
pub fn noted(w: &Work<'_>, bodies: &[BodyAt; 2], out: &mut Outcome) {
    for (b, note) in bodies.iter().zip([FRONT_DART, BACK_DART]) {
        if !b.shifts.is_empty() {
            out.notes.push(note);
        }
    }
    if share(w).is_none() && bodies.iter().any(|b| !b.on_piece) {
        out.notes.push(NO_NOTCH);
    }
}

/// Both armholes and the cap that is set into them.
pub fn eased(bodies: &[BodyAt; 2], cap: f64, out: &mut Outcome) {
    let [f, b] = bodies.each_ref().map(|b| b.armhole);
    out.say("Armhole, front", f, Unit::Cm);
    out.say("Armhole, back", b, Unit::Cm);
    out.say("Cap of the sleeve", cap, Unit::Cm);
    out.say("Ease of the cap", cap - f - b, Unit::Cm);
}

fn measures(w: &Work<'_>, kind: Kind) -> Measures {
    let mut m = Measures::new(kind);
    for of in kind.measures() {
        let Some(f) = w.kind.field(names::measure(of.key).0) else { continue };
        let v = w.values.get(f);
        let v = match of.key.unit() {
            U::Share => (0.01 * v).clamp(of.range.0, of.range.1),
            _ if !w.kind.shows(f, w.values) => 0.0,
            _ => v,
        };
        m.set(of.key, v);
    }
    m
}

pub fn run(w: &Work<'_>, kind: Kind) -> Result<Outcome, String> {
    if !kind.needs_body() {
        let arm = sleeve(w, 0, None)?;
        let whole = arm.whole().ok_or_else(|| SleeveError::Divided.to_string())?;
        let made = lay_on::alone(&whole, &measures(w, kind)).map_err(|e| match e {
            SleeveError::Overlaps => FLAT.to_string(),
            e => e.to_string(),
        })?;
        let mut out = Outcome::default();
        out.say("Cap of the sleeve", arm.cap(), Unit::Cm);
        return Ok(told(made, None, Some(&arm), out));
    }
    // A dart that was moved may be in the way again: then it goes elsewhere.
    let mut first = None;
    for turn in 0..3 {
        match laid(w, kind, turn) {
            Err(e) => {
                let moved = bodies(w, turn).is_ok_and(|b| b.iter().any(|b| !b.shifts.is_empty()));
                first.get_or_insert(e);
                if !moved {
                    break;
                }
            }
            made => return made,
        }
    }
    Err(first.unwrap_or_default())
}

fn laid(w: &Work<'_>, kind: Kind, turn: usize) -> Result<Outcome, String> {
    let mut at = bodies(w, turn)?;
    let arm = if kind.needs_sleeve() { Some(sleeve(w, 2, Some(&at))?) } else { None };
    let mut m = measures(w, kind);
    let make = |at: &[BodyAt; 2], m: &Measures| lay_on::sleeve(&at[0].body(), &at[1].body(), arm.as_ref().map(SleeveAt::sleeve).as_ref(), m);
    let mut made = make(&at, &m);
    let mut out = Outcome::default();
    // A dart that is too small for it is left alone, first at the back.
    for i in [1, 0] {
        if made == Err(SleeveError::SmallDart) {
            at[i].dart = None;
            made = make(&at, &m);
        }
    }
    // Without a dart to open the armhole, the sleeve has to go in at the shoulder to clear the gusset.
    let asked = m.get(Key::Gap);
    let lowest = kind.measures().iter().find(|of| of.key == Key::Gap).map_or(asked, |of| of.range.0);
    while made == Err(SleeveError::Overlaps) && m.get(Key::Gap) - STEP >= lowest {
        m.set(Key::Gap, m.get(Key::Gap) - STEP);
        made = make(&at, &m);
    }
    if made.is_ok() && m.get(Key::Gap) < asked {
        out.say("Pushed in at the shoulder by", -m.get(Key::Gap), Unit::Cm);
        out.notes.push(PUSHED);
    }
    let through = kind.measures().iter().any(|of| of.key == Key::Yoke) && at.iter().any(|b| !b.shifts.is_empty());
    let made = made.map_err(|e| if e == SleeveError::Overlaps && through { THROUGH.to_string() } else { e.to_string() })?;
    if let Some(arm) = &arm {
        eased(&at, arm.cap(), &mut out);
        noted(w, &at, &mut out);
    } else {
        noted_darts(&at, &mut out);
    }
    Ok(told(made, Some(&at), arm.as_ref(), out))
}

fn noted_darts(bodies: &[BodyAt; 2], out: &mut Outcome) {
    let of = bodies.iter().zip([FRONT_DART, BACK_DART]).filter(|(b, _)| !b.shifts.is_empty());
    out.notes.extend(of.map(|(_, n)| n));
}

fn told(made: Made, bodies: Option<&[BodyAt; 2]>, arm: Option<&SleeveAt>, mut out: Outcome) -> Outcome {
    for s in &made.sewn {
        let (label, more) = names::joint(s.joint);
        // Darts within the seam are sewn first.
        let (a, b) = (sewn(&s.first.1), sewn(&s.second.1));
        out.say(label, a, Unit::Cm);
        if (a - b).abs() > 1e-3 {
            // The front comes first among the pieces.
            out.say(more, b - a, Unit::Cm);
        }
    }
    for note in &made.notes {
        let note = match note {
            Note::NotOpened => NOT_OPENED,
            Note::Narrow(_) => NARROW,
            Note::WaistSeam => WAIST,
            Note::AtCentre => AT_CENTRE,
            Note::Facings => FACINGS,
            Note::Armhole => ARMHOLE,
            Note::Length(what, cm) => {
                out.say(what, *cm, Unit::Cm);
                continue;
            }
        };
        if !out.notes.contains(&note) {
            out.notes.push(note);
        }
    }
    let of =
        |i: usize| made.sewn.iter().flat_map(|s| [(s.joint, &s.first), (s.joint, &s.second)]).filter(move |(_, s)| s.0 == i).map(|(j, s)| (j, &s.1));
    out.parts = made
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut part = Part::new(names::role(p.role), p.piece.outline.clone());
            part.lines = p.piece.inner.iter().map(|l| Drawn { line: l.clone(), name: "Hilfslinie", look: Look::Plain }).collect();
            part.lines.extend(p.folds.iter().map(|l| Drawn { line: l.clone(), name: "Faltenbruch", look: Look::Fold }));
            part.notches.clone_from(&p.marks);
            let front = matches!(p.role, Role::Front | Role::FrontSleeve | Role::FrontYoke | Role::FrontPanel | Role::FrontCuff | Role::Whole);
            let on_arm = matches!(p.role, Role::FrontSleeve | Role::BackSleeve | Role::Sleeve);
            if on_arm {
                part.count = 2;
                if let Some(arm) = arm {
                    let sewn: Vec<_> = of(i).collect();
                    super::origin::from_arm(&mut part, arm, &sewn, usize::from(!front), p.role == Role::Sleeve);
                }
            } else if let Some(b) = bodies.map(|b| &b[usize::from(!front)]).filter(|_| p.role != Role::Gusset) {
                part.count = if matches!(p.role, Role::FrontPanel | Role::BackPanel) { 2 } else { 0 };
                let sewn: Vec<_> = of(i).collect();
                let (from, down) = super::origin::from_body(&part.outline, b, &sewn);
                part.grain = Some((within(&part.outline), down));
                part.from = Some((b.number, from));
            } else {
                part.count = 2;
                part = part.upright();
            }
            part.grain = p.way.map(|way| (within(&part.outline), way)).or(part.grain);
            part
        })
        .collect();
    // Cuffs hang as the sleeve they are drawn on.
    let down = out.parts.iter().zip(&made.parts).find(|(_, p)| p.role == Role::Sleeve).and_then(|(part, _)| part.grain);
    for (part, _) in out.parts.iter_mut().zip(&made.parts).filter(|(_, p)| matches!(p.role, Role::FrontCuff | Role::BackCuff)) {
        part.grain = part.grain.zip(down).map(|((at, _), (_, way))| (at, way));
    }
    out
}

/// How long a seam is without the darts in it.
pub fn sewn(line: &Line) -> f64 {
    let sharp = |i: usize| matches!(directions(line, i), (Some(a), Some(b)) if a.dot(b) < -0.35);
    let inner = |i: usize| i > 0 && i + 1 < line.nodes.len() && sharp(i);
    (0..line.segments()).filter(|i| !inner(*i) && !inner(i + 1)).map(|i| crate::measure::segment_length(line, i)).sum()
}

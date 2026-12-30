//! Sizes by a table: each point of a shirt, a waistcoat or a jacket moves by a step of its own.

use kurbo::Vec2;

use super::{differ, found, nested, numbered, part, told};
use crate::book::{Ask, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::grade::table::{Jumps, Place, Said, Table, Tabled, half, with_levels};
use crate::grade::{self, Class, Graded};
use crate::shape::Line;

mod fields;

/// What the pieces are, by the number of what they were clicked for.
const FRONT: usize = 0;
const BACK: usize = 1;
const SLEEVE: usize = 2;
const COLLAR: usize = 3;
const CUFF: usize = 4;

pub(super) fn kinds() -> Vec<Kind> {
    vec![Kind {
        key: "table",
        label: "Sizes by a Table",
        chapter: "Finished Models",
        about: "Draws the pieces in smaller and larger sizes; each point moves by a step of its own that you can change. A step below 0 goes the other way.",
        asks: vec![
            Ask::some(Pick::Piece, "Fronts, one half", 1),
            Ask::some(Pick::Piece, "Back, side panel and yoke, one half", 1),
            Ask::some(Pick::Piece, "Sleeves", 0),
            Ask::some(Pick::Piece, "Collars, stands and facings", 0),
            Ask::some(Pick::Piece, "Cuffs", 0),
        ],
        fields: fields::all(),
    }]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    (w.kind.key == "table").then(|| sizes(w))
}

/// The pieces clicked, each once, and what they were clicked for.
fn clicked(w: &Work<'_>) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for (ask, t) in (0..w.kind.asks.len()).flat_map(|i| w.all(i).iter().map(move |t| (i, t))) {
        if out.iter().all(|(i, _)| *i != t.piece) {
            out.push((t.piece, ask));
        }
    }
    out
}

fn sizes(w: &Work<'_>) -> Result<Outcome, String> {
    let which = clicked(w);
    let tall = |i: usize| w.input.pieces.get(i).map_or(0.0, |g| height(&g.piece.outline, g.up));
    let front = which.iter().filter(|(_, ask)| *ask == FRONT).map(|(i, _)| tall(*i)).fold(0.0, f64::max);
    let given = |(i, ask): &(usize, usize)| {
        let g = w.input.pieces.get(*i)?;
        let class = match *ask {
            FRONT => Some(Class::Body),
            SLEEVE => Some(Class::Sleeve),
            COLLAR | CUFF => Some(Class::Follows),
            // A yoke is found by its seams; everything longer goes down the body.
            _ => (tall(*i) > 0.5 * front).then_some(Class::Body),
        };
        Some(grade::Part { piece: g.piece.clone(), notches: g.notches.clone(), class, up: g.up })
    };
    let pieces: Vec<grade::Part> = which.iter().filter_map(given).collect();
    let made = with_levels(&pieces, w.get("waistAt")).map_err(|e| e.to_string())?;
    let model = half(&made.parts).map_err(|e| e.to_string())?;
    let said: Vec<Said> = which.iter().map(|(_, ask)| Said { front: *ask == FRONT, cuff: *ask == CUFF }).collect();
    let table = Table::of(&model, &said, fields::has_panel(w), w.get("waistAt")).map_err(|e| e.to_string())?;
    if which.iter().enumerate().any(|(i, (_, ask))| *ask == BACK && table.place(i) == Place::Elsewhere) {
        return Err("One of the back's pieces fits nowhere; a yoke is as long as the back below it and as the front's shoulder".into());
    }

    let (smaller, larger) = (w.count("smaller") as i32, w.count("larger") as i32);
    let mut all: Vec<(i32, &'static str, Tabled)> = vec![];
    for n in -smaller..=larger {
        let name = numbered(w.count("first") as i64 + i64::from(n) * w.count("each") as i64).ok_or("There is no size below 0")?;
        let steps: Jumps = fields::jumps(w, n < 0);
        let mut size = table.grade(&steps, n).map_err(|e| e.to_string())?;
        for (g, round) in size.pieces.iter_mut().zip(&made.rounded) {
            round.iter().for_each(|k| g.piece.outline.nodes.iter_mut().skip(*k).take(1).for_each(|p| p.divides = false));
        }
        all.push((n, name, size));
    }

    let mut out = Outcome::default();
    out.say("From the underarm down to the waist", table.waist(), Unit::Cm);
    let many = all.len() > 4;
    for (n, _, t) in all.iter().filter(|(n, ..)| !many || *n == 0 || *n == -smaller || *n == larger) {
        out.say("Size", w.get("first") + f64::from(*n) * w.get("each"), Unit::Count);
        told(&mut out, &t.told);
    }
    differ(&mut out, all.iter().map(|(.., t)| t.told.off).fold(0.0, f64::max));
    let show = w.count("show");
    if show != 1 {
        for (_, size, t) in all.iter().filter(|(n, ..)| *n != 0) {
            let one = |(i, (g, (from, _))): (usize, (&Graded, &(usize, usize)))| {
                let mut p: Part = part(model.class(i), i, g, *from, size);
                p.name = format!("{} {size}", name(&which, &table, i));
                if let (Some((_, segments)), Some(own)) = (&mut p.from, made.segments.get(i)) {
                    *segments = own.iter().copied().map(Some).collect();
                }
                p
            };
            out.parts.extend(t.pieces.iter().zip(&which).enumerate().map(one));
        }
    }
    if show != 0 {
        for i in 0..which.len() {
            let of: Vec<(&'static str, &Graded)> = all.iter().filter_map(|(_, size, t)| Some((*size, t.pieces.get(i)?))).collect();
            let mut p = nested(model.class(i), i, &of).ok_or(NO_ROOM)?;
            p.name = format!("{} alle Größen", name(&which, &table, i));
            out.parts.push(p);
        }
    }
    if out.parts.is_empty() {
        return Err("Choose at least one size that is smaller or larger".into());
    }
    let numbers: Vec<usize> = which.iter().map(|(i, _)| *i).collect();
    found(&mut out, &numbers, &model);
    if all.iter().any(|(.., t)| t.straightened) {
        out.notes.push("The side is nearly straight, so the waist grows less there than the table says; otherwise the side would bulge");
    }
    if fields::has_panel(w) && !table.has_panel() {
        out.notes.push("There is no side panel, so front and back get half of its step each");
    }
    out.notes.push("Buttonholes and pockets go along; check how far apart they are in the outer sizes");
    Ok(out)
}

/// How high a piece is along its grain.
fn height(line: &Line, up: Option<Vec2>) -> f64 {
    let up = up.filter(|v| v.hypot() > 1e-6).map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
    let at = || line.nodes.iter().map(|n| n.p.to_vec2().dot(up));
    at().fold(f64::MIN, f64::max) - at().fold(f64::MAX, f64::min)
}

/// A name for a piece that has none.
fn name(which: &[(usize, usize)], table: &Table<'_>, i: usize) -> String {
    let what = |i: usize| match (table.place(i), which.get(i).map(|(_, ask)| *ask)) {
        (Place::Front, _) => "Vorderteil",
        (Place::Panel, _) => "Seitenteil",
        (Place::Back, _) => "Rückenteil",
        (Place::Yoke, _) => "Schulterpasse",
        (Place::Facing, _) => "Beleg",
        (_, Some(SLEEVE)) => "Ärmel",
        (_, Some(COLLAR)) => "Kragen",
        (_, Some(CUFF)) => "Manschette",
        _ => "Teil",
    };
    let own = what(i);
    let same = |to: usize| (0..to).filter(|k| what(*k) == own).count();
    if same(which.len()) == 1 { own.into() } else { format!("{own} {}", same(i) + 1) }
}

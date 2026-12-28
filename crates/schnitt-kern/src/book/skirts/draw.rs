//! What the skirts have in common: reading the clicked waists, and bringing halves back as pieces.

use kurbo::{Affine, Point, Vec2};

use crate::book::{Change, Drawn, Inner, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::measure::length;
use crate::pleats::{Laid, Mark};
use crate::shape::Line;
use crate::skirts::{Half, Moves, Read, Role, SkirtError, read};

pub(super) type Made = Result<Outcome, String>;

pub(super) fn told(e: SkirtError) -> String {
    e.to_string()
}

/// The skirts whose waists were clicked, front and back. Without a click there is none.
pub(super) fn both(w: &Work<'_>) -> Result<[Option<(usize, Read)>; 2], String> {
    let one = |i: usize| w.taken(i).map(|(t, given)| Ok::<_, String>((t.piece, read(&given.piece, t.seam).map_err(told)?))).transpose();
    let out: [Option<(usize, Read)>; 2] = [one(0)?, one(1)?];
    if let [Some((a, _)), Some((b, _))] = &out
        && a == b
    {
        return Err("Front and back must be two pieces".into());
    }
    Ok(out)
}

/// The one skirt whose waist was clicked first.
pub(super) fn single(w: &Work<'_>) -> Result<(usize, Read), String> {
    let [one, _] = both(w)?;
    one.ok_or_else(|| NO_ROOM.into())
}

/// How far the hip is above the hem.
pub(super) fn above_hem(half: &Half, w: &Work<'_>) -> f64 {
    length(&half.centre) - w.get("hipDepth")
}

pub(super) fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

/// The piece as `half` makes it.
pub(super) fn change(piece: usize, of: &Read, half: &Half, moves: &Moves) -> Change {
    let made = of.changed(half, moves);
    let inner = made.inner.into_iter().map(|(line, from, divided)| Inner { line, from, divided }).collect();
    Change { piece, outline: Some(made.outline), segments: made.segments, inner: Some(inner), moved: made.moved, ..Change::default() }
}

/// A piece of its own from `half`, lying where the clicked one does. The edges `new` are none that one has.
/// The lines and places on it are still in the skirt's frame.
pub(super) struct Piece<'a> {
    pub name: String,
    pub piece: usize,
    pub of: &'a Read,
    pub new: &'a [Role],
    pub count: usize,
    pub fold: bool,
    pub lines: Vec<Drawn>,
    pub notches: Vec<Point>,
    /// Which way the grain runs in the frame.
    pub grain: Vec2,
    /// The lines that were on the piece come along.
    pub kept: bool,
}

impl<'a> Piece<'a> {
    pub fn new(name: impl Into<String>, (piece, of): &'a (usize, Read)) -> Self {
        Self {
            name: name.into(),
            piece: *piece,
            of,
            new: &[],
            count: 1,
            fold: false,
            lines: vec![],
            notches: vec![],
            grain: Vec2::new(0.0, 1.0),
            kept: true,
        }
    }

    pub fn part(self, half: &Half) -> Part {
        let (outline, segments) = self.of.back(half, self.new);
        let mut part = Part::new(self.name, half.outline());
        if self.kept {
            let on = self.of.carried(&part.outline, &Moves::default());
            part.lines.extend(on.into_iter().map(|(l, _, _)| drawn(l, "Hilfslinie", Look::Plain)));
        }
        part.lines.extend(self.lines);
        part.notches = self.notches;
        let mut part = part.upright();
        if let Some((_, way)) = part.grain.as_mut() {
            *way = self.grain;
        }
        let mut part = part.turned(self.of.to);
        part.outline = outline;
        (part.count, part.fold, part.from) = (self.count, self.fold, Some((self.piece, segments)));
        part
    }
}

/// The folds of pleats, where they are laid to, and which way.
pub(super) fn pleat_lines(laid: &[Laid]) -> Vec<Drawn> {
    laid.iter().flat_map(|l| fold_lines(&l.marks, &l.arrows)).collect()
}

pub(super) fn fold_lines(marks: &[(Mark, Line)], arrows: &[Line]) -> Vec<Drawn> {
    let named = |(mark, line): &(Mark, Line)| {
        let (name, look) = match mark {
            Mark::Fold => ("Faltenbruch", Look::Fold),
            Mark::Hidden => ("Faltenbruch innen", Look::Help),
            Mark::Place => ("Anlegelinie", Look::Plain),
            Mark::Stitch => ("Steppnaht", Look::Plain),
        };
        drawn(line.clone(), name, look)
    };
    marks.iter().map(named).chain(arrows.iter().map(|a| drawn(a.clone(), "Faltenrichtung", Look::Arrow))).collect()
}

/// A fold in a piece whose lines are still in the frame `to` leads from.
pub(super) fn turned(lines: Vec<Drawn>, to: Affine) -> Vec<Drawn> {
    lines.into_iter().map(|d| Drawn { line: d.line.turned(to), ..d }).collect()
}

/// The seams of front and back against each other, and what they make all round.
pub(super) fn say(out: &mut Outcome, front: Option<&Half>, back: Option<&Half>, up: impl Fn(&Half) -> f64) {
    let halves = [front, back];
    let waist = halves.iter().flatten().map(|h| h.sewn()).sum::<f64>();
    let hem = halves.iter().flatten().map(|h| length(&h.hem)).sum::<f64>();
    let hip = halves.iter().flatten().map(|h| h.width(up(h))).sum::<f64>();
    let whole = front.is_some() && back.is_some();
    let [a, b, c] = if whole {
        ["Waist, all round", "Hip, all round", "Hem, all round"]
    } else {
        ["Waist of this piece, both halves", "Hip of this piece, both halves", "Hem of this piece, both halves"]
    };
    for (label, value) in [(a, waist), (b, hip), (c, hem)] {
        out.say(label, 2.0 * value, Unit::Cm);
    }
    for (label, half) in ["Side seam, front", "Side seam, back"].into_iter().zip(halves) {
        if let Some(h) = half {
            out.say(label, length(&h.side), Unit::Cm);
        }
    }
    uneven(out, front, back);
}

/// A word about side seams that don't match.
pub(super) fn uneven(out: &mut Outcome, front: Option<&Half>, back: Option<&Half>) {
    if let (Some(a), Some(b)) = (front, back)
        && (length(&a.side) - length(&b.side)).abs() > 0.05
    {
        out.notes.push("The side seams of front and back are not as long as each other");
    }
}

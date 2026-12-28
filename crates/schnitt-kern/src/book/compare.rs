//! Comparing seams that are sewn together and putting notches on them, from [`crate::compare`].

use kurbo::{Point, Vec2};

use super::{Ask, Change, Field, Group, Kind, NO_ROOM, Outcome, Pick, Taken, Unit, Work};
use crate::compare::{self, Match, Strand, compare};
use crate::measure::Seam;
use crate::over::Seams;
use crate::seam::Stretch;
use crate::shape::Line;

/// A notch this far beside its partner does not meet it (cm).
const MEETS: f64 = 0.05;
/// Nearer than this to a notch that is there, no second one is set (cm).
const SAME_NOTCH: f64 = 0.2;
/// A click this near the middle of a seam says nothing about where it starts.
const MIDDLE: f64 = 0.1;

const OFF: [&str; 8] = [
    "Notch 1 is off by",
    "Notch 2 is off by",
    "Notch 3 is off by",
    "Notch 4 is off by",
    "Notch 5 is off by",
    "Notch 6 is off by",
    "Notch 7 is off by",
    "Notch 8 is off by",
];

const FIRST: &str = "Seams of the first side";
const SECOND: &str = "Seams of the second side";

pub(super) fn group() -> Group {
    let sides = || vec![Ask::some(Pick::Seam, FIRST, 1), Ask::some(Pick::Seam, SECOND, 1)];
    let flip = Field::tick("flip", "Count the Second Side from Its Other End", false);
    let how = Field::choice("match", "Notches Meet", &[("length", "Same Distance from the Start"), ("share", "Same Share of the Length")]);
    let kinds = vec![
        Kind {
            key: "seams",
            label: "Compare Two Seams",
            chapter: "Compare",
            about: "Tells how long both sides are, how much they differ and whether the notches meet.",
            asks: sides(),
            fields: vec![
                flip,
                how,
                Field::cm("easeFrom", "Ease Needed from a Difference of", 0.3, 0.0, 5.0),
                Field::tick("transfer", "Transfer Notches to the Second Side", false),
            ],
        },
        Kind {
            key: "notches",
            label: "Notches Evenly on Two Seams",
            chapter: "Notches",
            about: "Sets the same number of notches, evenly spaced, on both sides of a seam.",
            asks: sides(),
            fields: vec![Field::count("count", "Number of Notches", 2.0, 1.0, 12.0), flip, how],
        },
        Kind {
            key: "spaced",
            label: "Measure a Seam and Notch It",
            chapter: "Notches",
            about: "Measures a seam and sets notches along it, so many centimetres apart or in equal parts.",
            asks: vec![Ask::some(Pick::Seam, "Seam to measure", 1)],
            fields: vec![
                Field::choice("by", "Notches", &[("distance", "Every so Many cm"), ("parts", "In Equal Parts")]),
                Field::cm("spacing", "Distance", 10.0, 0.5, 200.0).with("by", 0),
                Field::count("parts", "Number of Parts", 4.0, 1.0, 40.0).with("by", 1),
                Field::tick("flip", "Start at the Other End", false),
            ],
        },
        Kind {
            key: "round",
            label: "Check Neck, Armhole or Waist All Round",
            chapter: "Compare",
            about: "Adds up all seams that together go round the neck, an armhole or the waist.",
            asks: vec![Ask::some(Pick::Seam, "All seams that go round", 1)],
            fields: vec![Field::cm("target", "Should Measure (0 for None)", 0.0, 0.0, 300.0), Field::tick("half", "The Pieces Are Halves", true)],
        },
    ];
    Group { key: "compare", label: "Compare Seams", kinds, run }
}

/// One clicked seam with what it goes on to beyond darts: its parts in the outline's order.
struct Clicked {
    piece: usize,
    parts: Vec<Seam>,
    at: Point,
}

impl Clicked {
    fn ends(&self) -> Option<(&Seam, &Seam)> {
        Some((self.parts.first()?, self.parts.last()?))
    }

    /// Does the click say that it starts at the end of the outline's way?
    fn backwards(&self) -> bool {
        let Some((first, last)) = self.ends() else { return false };
        let (a, b) = (first.start, last.end);
        let (to_a, to_b) = (self.at.distance(a), self.at.distance(b));
        if (to_a - to_b).abs() > MIDDLE * a.distance(b) {
            to_b < to_a
        } else {
            // Clicked in the middle: from the upper end, or else from the left one.
            if (a.y - b.y).abs() > 1e-6 { b.y < a.y } else { b.x < a.x }
        }
    }
}

fn clicked(w: &Work<'_>, ask: usize) -> Result<Vec<Clicked>, String> {
    let mut out: Vec<Clicked> = vec![];
    for t in w.all(ask) {
        let one = chain(w, t).ok_or(NO_ROOM)?;
        let new = |c: &Clicked| c.piece == one.piece && c.parts.iter().any(|s| one.parts.iter().any(|o| o.from == s.from));
        if !out.iter().any(new) {
            out.push(one);
        }
    }
    Ok(out)
}

/// The clicked seam and, over the darts that interrupt it, the rest of it.
fn chain(w: &Work<'_>, t: &Taken) -> Option<Clicked> {
    let given = w.input.pieces.get(t.piece)?;
    let at = Seams::of(&given.piece.outline);
    let mut order = vec![t.seam];
    at.all.get(t.seam)?;
    if !at.is_leg(t.seam) {
        for on in [true, false] {
            let mut i = t.seam;
            while let Some((_, next)) = at.beyond(i, on) {
                if order.contains(&next) {
                    break;
                }
                if on {
                    order.push(next)
                } else {
                    order.insert(0, next)
                }
                i = next;
            }
        }
    }
    let parts = order.iter().filter_map(|i| at.all.get(*i).copied()).collect();
    Some(Clicked { piece: t.piece, parts, at: t.at })
}

/// The strands of one side, each with the number of its piece.
fn side(w: &Work<'_>, ask: usize, flip: bool) -> Result<Vec<(usize, Strand)>, String> {
    let all = clicked(w, ask)?;
    let mut out: Vec<Vec<(usize, Strand)>> = vec![];
    // The corner of its piece at which the last one ended.
    let mut ended: Option<(usize, usize)> = None;
    for (k, c) in all.iter().enumerate() {
        let Some((first, last)) = c.ends() else { continue };
        let shares =
            |corner: usize| all.get(1).is_some_and(|n| n.piece == c.piece && n.ends().is_some_and(|(a, b)| a.from == corner || b.to == corner));
        let back = match ended {
            Some((p, corner)) if p == c.piece && corner == first.from => false,
            Some((p, corner)) if p == c.piece && corner == last.to => true,
            _ if k == 0 && shares(last.to) => false,
            _ if k == 0 && shares(first.from) => true,
            _ => c.backwards(),
        };
        ended = Some((c.piece, if back { first.from } else { last.to }));
        let given = w.input.pieces.get(c.piece).ok_or(NO_ROOM)?;
        let strand = |s: &Seam| {
            let stretch = Stretch { from: s.from, to: s.to };
            (c.piece, Strand { outline: given.piece.outline.clone(), stretch, back, notches: given.notches.clone() })
        };
        let mut parts: Vec<_> = c.parts.iter().map(strand).collect();
        if back {
            parts.reverse();
        }
        out.push(parts);
    }
    let mut out: Vec<_> = out.concat();
    if flip {
        out.reverse();
        out.iter_mut().for_each(|(_, s)| s.back = !s.back);
    }
    Ok(out)
}

fn strands(side: &[(usize, Strand)]) -> Vec<Strand> {
    side.iter().map(|s| s.1.clone()).collect()
}

/// Put a notch on the piece of strand `strand`, unless one is there already.
fn notch(out: &mut Outcome, w: &Work<'_>, side: &[(usize, Strand)], strand: usize, p: Point) -> bool {
    let Some((piece, _)) = side.get(strand) else { return false };
    let near = |q: &Point| q.distance(p) < SAME_NOTCH;
    if w.input.pieces.get(*piece).is_some_and(|g| g.notches.iter().any(near)) {
        return false;
    }
    match out.changes.iter_mut().find(|c| c.piece == *piece) {
        Some(c) if c.notches.iter().any(near) => return false,
        Some(c) => c.notches.push(p),
        None => out.changes.push(Change { piece: *piece, notches: vec![p], ..Change::default() }),
    }
    true
}

/// A short stroke across a seam, to show a place in the preview.
fn stroke(p: Point) -> Line {
    Line::polyline([p - Vec2::new(0.6, 0.6), p + Vec2::new(0.6, 0.6)])
}

fn how(w: &Work<'_>) -> Match {
    if w.count("match") == 1 { Match::Share } else { Match::Length }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    match w.kind.key {
        "seams" => two(w),
        "notches" => even(w),
        "spaced" => spaced(w),
        "round" => round(w),
        _ => Err(NO_ROOM.into()),
    }
}

fn two(w: &Work<'_>) -> Result<Outcome, String> {
    let (a, b) = (side(w, 0, false)?, side(w, 1, w.on("flip"))?);
    let made = compare(&strands(&a), &strands(&b), how(w)).map_err(|e| e.to_string())?;
    let mut out = Outcome::default();
    let [one, two] = &made.sides;
    out.say("Length of the first side", one.length, Unit::Cm);
    out.say("Length of the second side", two.length, Unit::Cm);
    out.say("First side longer by", made.difference, Unit::Cm);
    out.say("Difference in percent", made.percent, Unit::Percent);
    let limit = w.get("easeFrom");
    if made.difference.abs() <= limit.max(1e-3) {
        out.notes.push("The two sides are as long as each other.");
    } else if made.difference > 0.0 {
        out.notes.push("The first side is longer: ease it in, or make the seams the same length.");
    } else {
        out.notes.push("The second side is longer: ease it in, or make the seams the same length.");
    }
    for (label, (_, offset)) in OFF.iter().zip(one.marks.iter().filter_map(|m| m.notch)) {
        if offset.abs() > MEETS {
            out.say(label, offset, Unit::Cm);
        }
    }
    let off = one.marks.iter().any(|m| m.notch.is_some_and(|n| n.1.abs() > MEETS));
    if one.marks.len() != two.marks.len() {
        out.notes.push("The two sides don't have the same number of notches.");
    } else if off {
        out.notes.push("The notches don't meet: the numbers say how far the second side's notch is beside its place.");
    }
    out.shown = one.marks.iter().filter_map(|m| m.meets).map(|p| stroke(p.p)).collect();
    if w.on("transfer") {
        if one.marks.is_empty() {
            out.notes.push("The first side has no notches to transfer.");
        }
        let mut short = false;
        for m in &one.marks {
            match m.meets {
                Some(to) => {
                    notch(&mut out, w, &b, to.strand, to.p);
                }
                None => short = true,
            }
        }
        if short {
            out.notes.push("The second side is too short for one of the notches.");
        }
    }
    Ok(out)
}

fn even(w: &Work<'_>) -> Result<Outcome, String> {
    let (a, b) = (side(w, 0, false)?, side(w, 1, w.on("flip"))?);
    let (one, two) = (strands(&a), strands(&b));
    let long = |s: &[Strand]| compare::length(s).map_err(|e| e.to_string());
    let (l1, l2) = (long(&one)?, long(&two)?);
    let parts = w.count("count") + 1;
    let mut out = Outcome::default();
    out.say("Length of the first side", l1, Unit::Cm);
    out.say("Length of the second side", l2, Unit::Cm);
    out.say("Between the notches on the first side", l1 / parts as f64, Unit::Cm);
    let share = how(w) == Match::Share;
    out.say("Between the notches on the second side", if share { l2 } else { l1 } / parts as f64, Unit::Cm);
    let mut short = false;
    for k in 1..parts {
        let along = l1 * k as f64 / parts as f64;
        let on_second = if share { l2 * k as f64 / parts as f64 } else { along };
        for (strands, side, at) in [(&one, &a, along), (&two, &b, on_second)] {
            match compare::place(strands, at).map_err(|e| e.to_string())? {
                Some(p) => {
                    notch(&mut out, w, side, p.strand, p.p);
                }
                None => short = true,
            }
        }
    }
    if short {
        out.notes.push("The second side is too short for one of the notches.");
    }
    if (l1 - l2).abs() > 0.3 && !share {
        out.notes.push("The sides are not equally long: what is left over is at the end.");
    }
    Ok(out)
}

fn spaced(w: &Work<'_>) -> Result<Outcome, String> {
    let a = side(w, 0, w.on("flip"))?;
    let one = strands(&a);
    let length = compare::length(&one).map_err(|e| e.to_string())?;
    let step = if w.count("by") == 1 { length / w.count("parts").max(1) as f64 } else { w.get("spacing") };
    let mut out = Outcome::default();
    out.say("Length of the seam", length, Unit::Cm);
    out.say("From notch to notch", step.min(length), Unit::Cm);
    let mut last = 0.0;
    for k in 1..=200 {
        let along = step * f64::from(k);
        if along > length - 1e-3 {
            break;
        }
        if let Some(p) = compare::place(&one, along).map_err(|e| e.to_string())? {
            notch(&mut out, w, &a, p.strand, p.p);
        }
        last = along;
    }
    out.say("Left over at the end", length - last, Unit::Cm);
    Ok(out)
}

fn round(w: &Work<'_>) -> Result<Outcome, String> {
    let a = side(w, 0, false)?;
    let length = compare::length(&strands(&a)).map_err(|e| e.to_string())?;
    let mut out = Outcome::default();
    out.say("All seams clicked", length, Unit::Cm);
    let whole = if w.on("half") {
        out.say("Twice that, for the whole garment", 2.0 * length, Unit::Cm);
        2.0 * length
    } else {
        length
    };
    let target = w.get("target");
    if target > 0.0 {
        out.say("Longer than it should be by", whole - target, Unit::Cm);
    }
    Ok(out)
}

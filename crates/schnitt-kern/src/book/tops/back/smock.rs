//! Smocking by hand: the points that are pulled together, on a grid over a field of a piece or all of it.

use kurbo::{Affine, Point, Vec2};

use super::cloth::{drawn, no_room, turned};
use crate::book::darts::shared::{Res, on_cloth};
use crate::book::details::draw::{cut, frame, kind, on_piece, rect};
use crate::book::{Ask, Change, Drawn, Field, Given, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::bow_to;
use crate::shape::Line;

/// More places than this are no help to anybody.
const MOST: usize = 4000;
const SMALL: &str = "The field is too small for this pattern: take smaller squares or a larger field";

const PATTERNS: &[(&str, &str)] = &[("plait", "Plaits"), ("leaves", "Leaves"), ("roses", "Rosettes"), ("waves", "Waves")];

pub fn kind_of() -> Kind {
    let field = |f: Field| f.with("smockArea", 0);
    kind(
        ("smocking", "Smocking Pattern"),
        super::OVERLAID,
        "Points on a grid that are pulled together by hand: as a cloth with enough width for a field of the piece, or drawn on the piece.",
        vec![Ask::one(Pick::Place, "Middle of the field that is smocked")],
        vec![
            Field::choice("smock", "Pattern", PATTERNS),
            Field::cm("cell", "Size of the Squares", 1.0, 0.5, 5.0).starting("smock", &[1.0, 1.5, 1.0, 2.0]),
            Field::choice("smockArea", "Where", &[("field", "A Field around the Click"), ("whole", "The Whole Piece")]),
            field(Field::cm("smockWide", "Width of the Field", 20.0, 3.0, 150.0)),
            field(Field::cm("smockHigh", "Height of the Field", 12.0, 3.0, 150.0)),
            Field::choice(
                "smockOn",
                "Draw the Pattern",
                &[("cloth", "On a Cloth of Its Own, with the Width It Takes"), ("piece", "On the Piece, Which Has That Width Already")],
            ),
            Field::number("moreWide", "Cloth in the Width, Times", Unit::Factor, 2.0, 1.0, 5.0).with("smockOn", 0),
            Field::number("moreHigh", "Cloth in the Height, Times", Unit::Factor, 1.0, 1.0, 5.0).with("smockOn", 0),
        ],
    )
}

/// What the pattern consists of, in squares of the grid: places, and the threads between them with whether they
/// pull the cloth together.
#[derive(Default)]
struct Pattern {
    at: Vec<(i32, i32)>,
    threads: Vec<(Vec<(i32, i32)>, bool)>,
}

impl Pattern {
    /// Everything of a unit whose corner is at `x`, `y`.
    fn add(&mut self, (x, y): (i32, i32), threads: &[&[(i32, i32)]]) {
        for t in threads {
            let on: Vec<(i32, i32)> = t.iter().map(|(a, b)| (x + a, y + b)).collect();
            self.threads.push((on, true));
        }
    }

    /// Every place on a thread once.
    fn places(&mut self) {
        let all = self.threads.iter().flat_map(|(t, _)| {
            let step = |w: &[(i32, i32)]| match w {
                [a, b] => {
                    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs());
                    (0..=n).map(|k| (a.0 + (b.0 - a.0) * k / n.max(1), a.1 + (b.1 - a.1) * k / n.max(1))).collect::<Vec<_>>()
                }
                _ => vec![],
            };
            t.windows(2).flat_map(step)
        });
        self.at = all.collect();
        self.at.sort_unstable();
        self.at.dedup();
    }
}

/// How often something `wide` with `every` from one to the next fits `room`.
fn count(room: f64, wide: i32, every: i32) -> Res<i32> {
    let n = ((room - f64::from(wide)) / f64::from(every) + 1.0 + 1e-6).floor();
    if n < 1.0 { Err(SMALL.into()) } else { Ok(n as i32) }
}

/// The spiral of a rosette, from its lower right corner to its lower left one.
const ROSE: &[(i32, i32)] = &[(4, 4), (1, 4), (1, 1), (3, 1), (3, 2), (2, 2), (2, 3), (4, 3), (4, 0), (0, 0), (0, 4)];

/// The pattern on a field of so many squares, and how many of them it takes.
fn laid(which: usize, wide: f64, high: f64) -> Res<(Pattern, (i32, i32))> {
    // Units: how wide and high one is, and how far it is to the next.
    let ((w, h), (x, y)) = match which {
        0 => ((3, 1), (5, 2)),
        1 => ((2, 2), (3, 2)),
        2 => ((4, 4), (6, 6)),
        _ => ((1, 1), (2, 2)),
    };
    let (n, m) = (count(wide, w, x)?, count(high, h, y)?);
    if (n as usize).saturating_mul(m as usize) > MOST {
        return Err("There are too many points: take larger squares".into());
    }
    let mut out = Pattern::default();
    for (i, k) in (0..m).flat_map(|k| (0..n).map(move |i| (i, k))) {
        let at = (i * x, k * y);
        match which {
            0 => out.add(at, &[&[(0, 0), (1, 1), (2, 0), (3, 1)]]),
            1 if i % 2 == 0 => out.add(at, &[&[(0, 1), (1, 2)], &[(1, 1), (2, 0)]]),
            1 => out.add(at, &[&[(0, 2), (1, 1)], &[(1, 0), (2, 1)]]),
            2 => {
                out.add(at, &[ROSE]);
                if i > 0 {
                    out.add(at, &[&[(0, 4), (-2, 4)]]);
                }
            }
            _ => {
                out.add(at, &[&[(0, 0), (1, 0)]]);
                if i + 1 < n {
                    out.add(at, &[&[(1, 1), (2, 1)]]);
                }
                out.threads.push((vec![(at.0, at.1), (at.0, at.1 + 1)], false));
                out.threads.push((vec![(at.0 + 1, at.1), (at.0 + 1, at.1 + 1)], false));
            }
        }
    }
    out.places();
    Ok((out, (w + (n - 1) * x, h + (m - 1) * y)))
}

/// The lines of the pattern in the middle of a field `wide` and `high`, from its upper left corner.
fn lines(which: usize, cell: f64, wide: f64, high: f64) -> Res<Vec<Vec<Drawn>>> {
    let (pattern, (w, h)) = laid(which, wide / cell, high / cell)?;
    let from = Vec2::new(0.5 * (wide - cell * f64::from(w)), 0.5 * (high - cell * f64::from(h)));
    let p = |(x, y): (i32, i32)| Point::new(cell * f64::from(x), cell * f64::from(y)) + from;
    let r = 0.1 * cell;
    let mut out: Vec<Vec<Drawn>> = vec![];
    for (thread, pulls) in &pattern.threads {
        let all: Vec<Point> = thread.iter().map(|q| p(*q)).collect();
        let line = match (all.as_slice(), which) {
            // Pulled together along a bow, as it is shown for this one.
            ([a, b], 3) if *pulls => bow_to(*a, *b, Vec2::new(1.0, 0.8), -0.2 * cell),
            _ => Line::polyline(all),
        };
        out.push(vec![drawn(line, if *pulls { "Smoken" } else { "Nicht zusammenziehen" }, if *pulls { Look::Plain } else { Look::Help })]);
    }
    for q in pattern.at.iter().map(|q| p(*q)) {
        let cross = |v: Vec2| drawn(Line::polyline([q - v, q + v]), "Smokpunkt", Look::Plain);
        out.push(vec![cross(Vec2::new(r, 0.0)), cross(Vec2::new(0.0, r))]);
    }
    Ok(out)
}

/// The field on the page: from its frame there, how wide and how high it is.
fn field(w: &Work<'_>, at: Point, given: &Given) -> Res<(Affine, f64, f64)> {
    let up = given.up.filter(|u| u.is_finite() && u.hypot() > 1e-9).unwrap_or(Vec2::new(0.0, -1.0)).normalize();
    let right = Vec2::new(-up.y, up.x);
    if !on_piece(&given.piece.outline, &Line::polyline([at, at])) {
        return Err("Click a place on the piece".into());
    }
    if w.count("smockArea") == 0 {
        let (wide, high) = (w.get("smockWide"), w.get("smockHigh"));
        return Ok((frame(at - right * (0.5 * wide) + up * (0.5 * high), right, -up), wide, high));
    }
    let to = frame(at, right, -up);
    let b = given.piece.outline.turned(to.inverse()).to_path();
    let b = kurbo::Shape::bounding_box(&b);
    if b.width() < 1.0 || b.height() < 1.0 {
        return Err(no_room());
    }
    Ok((to * Affine::translate((b.x0, b.y0)), b.width(), b.height()))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or_else(no_room)?;
    let (to, wide, high) = field(w, t.at, given)?;
    let outline = &given.piece.outline;
    let (which, cell) = (w.count("smock"), w.get("cell"));
    let mut out = Outcome::default();
    let mut change = Change { piece: t.piece, ..Change::default() };
    if w.count("smockArea") == 0 {
        let edge = rect(wide, high).turned(to);
        let on = on_cloth(&edge, outline);
        change.lines.extend(on.into_iter().map(|l| drawn(l, "Smokfeld", Look::Plain)));
    }
    if w.count("smockOn") == 1 {
        let all = lines(which, cell, wide, high)?;
        let whole = |of: &Vec<Drawn>| of.iter().all(|d| on_piece(outline, &d.line));
        let kept: Vec<Drawn> = all.into_iter().map(|of| turned(of, to)).filter(whole).flatten().collect();
        if kept.is_empty() {
            return Err(SMALL.into());
        }
        change.lines.extend(kept);
        out.changes.push(change);
    } else {
        let (wider, higher) = (wide * w.get("moreWide"), high * w.get("moreHigh"));
        let on = to * Affine::translate((-0.5 * (wider - wide), -0.5 * (higher - high)));
        let part = Part::new("Stoff zum Smoken", rect(wider, higher).turned(on));
        let part = cut(part, 1, super::cloth::way(on, Vec2::new(0.0, 1.0)));
        out.parts.push(Part { lines: turned(lines(which, cell, wider, higher)?.into_iter().flatten().collect(), on), ..part });
        if !change.lines.is_empty() {
            out.changes.push(change);
        }
        out.say("Width of the field when it is smocked", wide, Unit::Cm);
        out.say("Width of the cloth before", wider, Unit::Cm);
        out.say("Height of the field when it is smocked", high, Unit::Cm);
        out.say("Height of the cloth before", higher, Unit::Cm);
    }
    out.notes.push("How much the cloth draws in depends on cloth and pattern: it takes at least twice as much, so smock a sample first");
    out.notes.push("You can also smock a large cloth first and then cut the piece out of it");
    Ok(out)
}

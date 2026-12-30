//! Marks: buttons and their holes along an edge, drill holes, and where a seam is eased, gathered or stretched.

use kurbo::{Point, Vec2};

use super::draw::{NO_SEAM, Res, button, drawn, drill, hole, kind, other, spaced};
use super::edge::{Edge, End, walk};
use crate::allowance::darts;
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Pick, Unit, Work};
use crate::measure::{directions, is_corner, length, seams};
use crate::shape::{Line, inside};

pub const CHAPTER: &str = "Marks on the Piece";

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("buttons", "Buttons along an Edge"),
            CHAPTER,
            "Buttons, buttonholes or both, evenly spaced beside an edge.",
            vec![Ask::one(Pick::Seam, "Edge with the buttons")],
            vec![
                Field::choice(
                    "set",
                    "What to Mark",
                    &[("both", "Buttons and Buttonholes"), ("holes", "Only Buttonholes"), ("buttons", "Only Buttons")],
                ),
                Field::choice("lie", "Buttonholes", &[("across", "Across the Edge"), ("along", "Along the Edge")]),
                Field::choice(
                    "spread",
                    "Spread by",
                    &[("number", "Number, from the First to the Last"), ("spacing", "Distance from Button to Button")],
                ),
                Field::count("count", "Number of Buttons", 5.0, 1.0, 40.0).with("spread", 0),
                Field::cm("spacing", "Distance", 8.0, 1.0, 40.0).with("spread", 1),
                Field::cm("first", "First Button from the Upper End", 1.5, 0.3, 100.0),
                Field::cm("last", "Last Button from the Other End, at Least", 8.0, 0.3, 150.0),
                Field::cm("beside", "Distance from the Edge", 1.5, 0.3, 30.0),
                Field::cm("size", "Width of a Button", 1.3, 0.5, 8.0),
                Field::cm("thick", "Thickness of a Button", 0.3, 0.0, 3.0),
                Field::cm("second", "Second Row, Farther in by", 0.0, 0.0, 40.0),
                Field::cm("centre", "Buttons Mirrored at a Centre Front This Far in", 0.0, 0.0, 30.0),
                other(),
            ],
        ),
        kind(
            ("drill", "Drill Holes"),
            CHAPTER,
            "Marks at the tips of the darts, inside the corners of drawn pockets, and where you click.",
            vec![Ask::one(Pick::Piece, "Piece"), Ask::some(Pick::Place, "More places for a hole", 0)],
            vec![
                Field::tick("darts", "At the Tips of the Darts", true),
                Field::cm("before", "Before the Tip by", 1.0, 0.0, 4.0).with("darts", 1),
                Field::tick("corners", "In the Corners of Closed Lines", true),
                Field::cm("within", "Inside the Corner by", 0.5, 0.0, 3.0).with("corners", 1),
                Field::cm("size", "Size of the Mark", 0.4, 0.1, 2.0),
            ],
        ),
        kind(
            ("ease", "Easing, Gathering, Stretching"),
            CHAPTER,
            "A mark along a part of a seam that is eased in, gathered or stretched with the iron.",
            vec![Ask::one(Pick::Seam, "Seam")],
            vec![
                Field::choice("what", "What Is Done", &[("ease", "Eased In"), ("gather", "Gather"), ("stretch", "Stretch")]),
                Field::cm("begin", "Begins from the Upper End", 2.0, 0.0, 200.0),
                Field::cm("end", "Ends before the Other End", 2.0, 0.0, 200.0),
                Field::cm("amount", "Shorter or Longer by", 1.0, 0.0, 200.0),
                other(),
            ],
        ),
    ]
}

pub fn buttons(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(NO_SEAM)?;
    let e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    let (first, last) = (w.get("first"), e.length - w.get("last"));
    if last < first {
        return Err("There is no room for these buttons".into());
    }
    let spacing = w.get("spacing");
    let count = if w.count("spread") == 0 { w.count("count") } else { ((last - first) / spacing + 1e-6).floor() as usize + 1 };
    let end = if w.count("spread") == 0 { last } else { first + spacing * (count - 1) as f64 };
    let long = w.get("size") + w.get("thick");
    let mut change = Change { piece: t.piece, ..Change::default() };
    let region = given.piece.outline.to_path();
    let (beside, centre) = (w.get("beside"), w.get("centre"));
    if centre > 0.0 && centre < beside {
        return Err("The buttons must lie between the edge and the centre front".into());
    }
    // How far in each row is, and whether it has buttonholes; the mirrored one shows only the buttons.
    let second = Some(w.get("second")).filter(|d| *d > 0.0);
    let own = [Some(beside), second.map(|d| beside + d)].into_iter().flatten();
    let rows: Vec<(f64, bool)> = own.flat_map(|d| [Some((d, true)), (centre > 0.0).then_some((2.0 * centre - d, false))]).flatten().collect();
    for (deep, holes) in rows {
        for d in spaced(first, end, count) {
            let (p, along) = e.at(d);
            let out = e.out(along);
            let p = p - out * deep;
            if !inside(&region, p) {
                return Err("A button would lie beside the piece".into());
            }
            if w.count("set") != 1 || !holes {
                change.lines.extend(button(p, along));
            }
            if w.count("set") != 2 && holes {
                change.lines.push(hole(p, if w.count("lie") == 0 { out } else { -along }, long));
            }
        }
    }
    let mut made = Outcome::default();
    made.changes.push(change);
    made.say("Buttons in a row", count as f64, Unit::Count);
    if count > 1 {
        made.say("From button to button", (end - first) / (count - 1) as f64, Unit::Cm);
    }
    made.say("Length of a buttonhole", long, Unit::Cm);
    if centre > 0.0 {
        made.say("Between the two rows", 2.0 * (centre - beside), Unit::Cm);
    }
    if w.get("beside") < 0.5 * w.get("size") {
        made.notes.push("The buttons reach over the edge. Move them farther in");
    }
    Ok(made)
}

pub fn drills(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(NO_SEAM)?;
    let outline = &given.piece.outline;
    let mut places: Vec<Point> = vec![];
    if w.on("darts") {
        let all = seams(outline);
        for d in darts(outline) {
            let ends = all.get(d.corner).zip(all.get((d.corner + 1) % all.len().max(1)));
            let Some((one, two)) = ends else { continue };
            // Between the legs, where the sewn dart hides it.
            places.push(d.tip + (one.start.midpoint(two.end) - d.tip).normalize() * w.get("before"));
        }
    }
    if w.on("corners") {
        for line in given.piece.inner.iter().filter(|l| l.closed) {
            places.extend((0..line.nodes.len()).filter(|i| is_corner(line, *i)).filter_map(|i| within(line, i, w.get("within"))));
        }
    }
    let region = outline.to_path();
    for more in w.all(1) {
        if more.piece != t.piece {
            return Err("All places must be on the same piece".into());
        }
        if !inside(&region, more.at) {
            return Err("A hole would lie beside the piece".into());
        }
        places.push(more.at);
    }
    if places.is_empty() {
        return Err("There is no dart and no closed line here. Click the places for the holes".into());
    }
    let lines = places.iter().flat_map(|p| drill(*p, w.get("size"), "Bohrloch")).collect();
    let mut out = Outcome::default();
    out.changes.push(Change { piece: t.piece, lines, ..Change::default() });
    out.say("Drill holes", places.len() as f64, Unit::Count);
    Ok(out)
}

/// The place inside the closed `line` that is `cm` from both edges at its corner `i`.
fn within(line: &Line, i: usize, cm: f64) -> Option<Point> {
    let (arrive, leave) = directions(line, i);
    let (a, b) = (-arrive?, leave?);
    let half = 0.5 * a.cross(b).atan2(a.dot(b)).abs();
    let p = line.nodes.get(i)?.p;
    // A corner that points inward has its middle on the other side.
    let way = [a + b, -(a + b)].into_iter().filter(|v| v.hypot() > 1e-6).map(Vec2::normalize);
    let region = line.to_path();
    way.map(|v| p + v * (cm / half.sin().max(0.2))).find(|q| cm < 1e-9 || inside(&region, *q))
}

pub fn ease(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(NO_SEAM)?;
    let e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    let (begin, end, amount) = (w.get("begin"), e.length - w.get("end"), w.get("amount"));
    if end - begin < 1.0 {
        return Err("Nothing is left of the seam between these ends".into());
    }
    let stretch = w.count("what") == 2;
    if !stretch && amount > 0.9 * (end - begin) {
        return Err("The seam is too short to lose this much".into());
    }
    let part = e.stretch(begin, end)?;
    let (name, tight) = match w.count("what") {
        0 => ("Einhalten", 0.8),
        1 => ("Reihen", 0.4),
        _ => ("Dehnen", 0.0),
    };
    let mark = if stretch {
        drawn(e.beside(&part, -0.6)?, name, Look::Arrow)
    } else {
        let long = length(&part);
        let count = (long / tight).round().max(2.0) as usize;
        let point = |k: usize| {
            let (p, along) = walk(&part, long * k as f64 / count as f64);
            p - e.out(along) * if k.is_multiple_of(2) { 0.4 } else { 0.8 }
        };
        drawn(Line::polyline((0..=count).map(point)), name, Look::Help)
    };
    let mut out = Outcome::default();
    let notches = vec![e.at(begin).0, e.at(end).0];
    out.changes.push(Change { piece: t.piece, lines: vec![mark], notches, ..Change::default() });
    out.say("Seam as it is cut", e.length, Unit::Cm);
    out.say("Seam once it is sewn", e.length + if stretch { amount } else { -amount }, Unit::Cm);
    out.say("Between the notches, cut", end - begin, Unit::Cm);
    out.say("Between the notches, sewn", end - begin + if stretch { amount } else { -amount }, Unit::Cm);
    Ok(out)
}

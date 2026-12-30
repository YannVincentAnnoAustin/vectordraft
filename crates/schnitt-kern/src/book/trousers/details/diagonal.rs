//! A long fold across the front: over the centre from the waist to the hip, or from the waist to the side seam.

use kurbo::{Affine, Point, Vec2};

use super::{FOLDS, FRONT, Field, Kind, Leg, Look, NARROW, Outcome, Part, Res, Run, Work, change, cm, cut_from, drawn, fold, kind, leg, line};
use super::{on_leg, said, whole_leg};
use crate::trousers::opened::evened;
use crate::trousers::run::{solved, unit};
use crate::trousers::strip::{dart_moved, fold_edge};

pub(super) fn kinds() -> Vec<Kind> {
    vec![kind(
        FOLDS,
        "diagonalFold",
        "Diagonal Fold in Front",
        "One front reaches slanted over the other at the waist, or a long fold runs from the waist down to the side seam and takes in the dart.",
        vec![FRONT],
        vec![
            Field::choice("run", "Fold Runs", &[("over", "Over the Centre Front to the Hip"), ("side", "From the Waist to the Side Seam")]),
            Field::cm("beyond", "Over the Centre at the Waist by", 7.5, 1.0, 20.0).with("run", 0),
            Field::cm("from", "From the Centre Front", 5.0, 1.0, 15.0).with("run", 1),
            Field::cm("above", "Ends Above the Knee by", 12.0, 0.0, 30.0).with("run", 1),
            Field::cm("deep", "Cloth in the Fold at the Waist", 6.0, 1.0, 16.0).with("run", 1),
            Field::cm("band", "Band Cut On Beside the Fold, 0 for None", 4.0, 0.0, 10.0).with("run", 1),
        ],
    )]
}

pub(super) fn run(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut before) = leg(w, 0).map_err(said)?;
    if w.count("run") == 0 {
        return over(w, piece, &before);
    }
    let was = before.clone();
    before.cut_darts();
    to_side(w, piece, &was, before)
}

/// The front that reaches over the centre, and the triangle that lines the slanted edge.
fn over(w: &Work<'_>, piece: usize, front: &Leg) -> Res<Outcome> {
    let beyond = w.get("beyond");
    let hip = front.centre.at_height(front.seat()).ok_or(NARROW)?;
    let (top, low) = front.centre.split(&hip);
    let c = front.centre.start();
    // The waist goes on over the centre as if the front were mirrored there.
    let axis = front.centre.out();
    let beside = front.clone().parts_of_waist().seams.pop().ok_or(NARROW)?;
    let mirrored = beside.back().turned(Affine::reflect(c, axis));
    if mirrored.length() < beyond + 0.5 {
        return Err("The front is too narrow between the centre and the dart for this".into());
    }
    let on = mirrored.split_along(beyond).0;
    let tip = on.end();
    let mut left = front.clone();
    let edge = Run::straight([tip, hip.p], front.centre.first());
    let slant = edge.length();
    left.waist = left.waist.then(on.clone());
    left.centre = edge.then(low);
    let mut out = Outcome::default();
    let mut part = whole_leg(piece, &left, "Vorderhose mit Diagonalfalte", 1);
    part.lines.extend(on_leg(front, [drawn(top.line.clone(), "Vordere Mitte", Look::Plain)]));
    // The piece under the slanted edge is what reaches over the centre, seen from the other side.
    let flap = Run::ring([on.clone(), Run::straight([tip, hip.p], None), top.back()]).turned(Affine::reflect(tip, hip.p - tip));
    let under = cut_from(piece, front, "Unterstoff Diagonalfalte", flap, 1);
    out.parts = vec![part, under];
    let mark = front.waist.split_along(front.waist.length() - beyond).0.end();
    let home = front.home();
    out.changes = vec![crate::book::Change {
        piece,
        lines: on_leg(front, [drawn(line([mark, hip.p]), "Kante der Diagonalfalte", Look::Help)]),
        notches: vec![home * mark],
        ..Default::default()
    }];
    cm(&mut out, "Slanted edge", slant);
    cm(&mut out, "Slanted edge of the piece under it", slant);
    cm(&mut out, "Waist over the centre", on.length());
    cm(&mut out, "From the centre to the notch on the other front", beyond);
    out.notes.push("Cut the front that was clicked once, mirrored, for the side that lies underneath");
    out.notes.push("The opening is in the side seam or behind: the centre front is sewn up to the hip");
    Ok(out)
}

/// The cloth in the fold along the waist.
struct Folded {
    /// Its two halves.
    edge: [Run; 2],
    /// Where the fold is seen, inside, and where it is laid.
    lines: [Point; 3],
}

/// `run` with its ends moved to `from` and `to`.
fn pulled(run: &Run, from: Point, to: Point) -> Run {
    let line = crate::lay_on::run::pulled_at_start(&run.line, from - run.start());
    Run { line: crate::lay_on::run::pulled(&line, to - run.end()), from: run.from.clone() }
}

fn to_side(w: &Work<'_>, piece: usize, was: &Leg, mut front: Leg) -> Res<Outcome> {
    let (from, deep, band) = (w.get("from"), w.get("deep"), w.get("band"));
    let knee = front.knee().ok_or("This leg has no knee")?;
    let waist = front.parts_of_waist();
    let long = waist.length();
    let mouth: f64 = waist.darts.iter().map(crate::trousers::waist::Dart::wide).sum();
    if deep < mouth + 0.2 {
        return Err("The dart needs a deeper fold than this".into());
    }
    let end = front.side.at_height(knee - w.get("above")).ok_or(NARROW)?;
    if end.p.y < front.seat() {
        return Err("The fold must end below the hip".into());
    }
    let (low, high) = front.side.split(&end);
    let s = end.p;
    let (left, right) = dart_moved(&waist, from).map_err(said)?;
    let q = right.start();
    // The part beside the fold turns about the end of the fold until it lies on the other one, then opens again.
    let (p, u) = (left.end() - s, q - s);
    let on_end = |a: Run, r: &Run| {
        let by = if a.line.nodes.is_empty() { Vec2::ZERO } else { a.end() - r.start() };
        a.then(r.moved(by))
    };
    let whole = waist.seams.iter().fold(Run::default(), on_end);
    let place = left.length();
    let half = 0.5 * deep / u.hypot();
    if half > 0.45 {
        return Err(NARROW.into());
    }
    let angle = 2.0 * half.asin();
    let shut = p.cross(u).atan2(p.dot(u));
    let up = front.side.length();
    // It turns a little more or less, so that the waist and the side seam stay as long as they were.
    let turned = |more: f64| {
        let by = Affine::rotate_about(shut + more - angle, s);
        let mut side = low.clone().then(high.turned(by));
        evened(&mut side, s);
        let side = side.with_length(up)?;
        let top = whole.split_along(place).0.turned(by);
        let top = pulled(&top, side.end(), Affine::rotate_about(-angle, s) * q);
        Some((top, side, by))
    };
    let more = solved(-0.06, 0.06, |x| turned(x).map_or(f64::NAN, |t| t.0.length() - place)).ok_or(NARROW)?;
    let (top, side, by) = turned(more).ok_or(NARROW)?;
    let made = folded(&top, s, angle)?;
    front.carry(&[(area(&whole, &high, s, place), by)]);
    let [p, m, q] = made.lines;
    let [one, two] = made.edge.clone();
    let (hidden, top_long) = (two.length(), top.length());
    let mut seen = p;
    let mut lines = vec![drawn(line([m, s]), "Innenfalte", Look::Help), fold(q, s)];
    let mut parts = vec![];
    if band > 0.05 {
        let (on, above) = cut_on(&top, &made, s, band, (&side, angle))?;
        seen = above;
        lines.push(drawn(top.clone().then(one.clone()).line, "Taille", Look::Plain));
        front.side = side.clone().then(Run::straight([side.end(), on.start()], side.last()));
        front.waist = on.then(two).then(right.clone());
        let ray = unit(q - s);
        let across = right.out();
        let rise = band / (-ray.cross(across)).abs().max(0.3);
        let lean = (rise * ray).dot(across);
        let wide = [from + hidden, from + hidden - lean];
        let mut p = Part::new("Bund vorne Mitte", crate::shape::Line::polygon([(0.0, 0.0), (wide[1], 0.0), (wide[0], band), (0.0, band)]));
        p = p.upright();
        p.count = 4;
        p.lines.push(drawn(line([Point::ORIGIN, Point::new(0.0, band)]), "Vordere Mitte", Look::Plain));
        parts.push(p);
    } else {
        front.side = side.clone();
        front.waist = top.then(one).then(two).then(right.clone());
    }
    lines.push(fold(seen, s));
    if crate::shape::crosses_itself(&front.outline()) {
        return Err(NARROW.into());
    }
    let mut out = Outcome::default();
    let mut c = change(w, piece, was, front.clone());
    c.lines = on_leg(was, lines);
    c.notches = [seen, m, q].map(|p| was.home() * p).to_vec();
    let way = arrow(p, q, s);
    c.lines.extend(on_leg(was, [drawn(way, "Faltenrichtung", Look::Arrow)]));
    out.changes = vec![c];
    out.parts = parts;
    cm(&mut out, "Waist before, front", long);
    cm(&mut out, "Waist with the fold laid", top_long + right.length());
    if mouth > 0.0 {
        cm(&mut out, "Width of the dart in the fold", mouth);
    }
    cm(&mut out, "Side seam before", was.side.length());
    cm(&mut out, "Side seam up to the waist", side.length());
    if band > 0.05 {
        cm(&mut out, "Edge the band in the middle is sewn to", from + hidden);
        out.notes.push("The back needs a band of the same height, straight or cut on");
    }
    out.notes.push("Lay the fold towards the centre before you cut the upper edge");
    Ok(out)
}

/// The part beside the fold as it moved, for the lines on it.
fn area(waist: &Run, side: &Run, s: Point, place: f64) -> crate::shape::Line {
    let mut nodes = side.line.nodes.clone();
    nodes.extend(waist.split_along(place).0.line.nodes);
    nodes.push(crate::shape::Node::corner(s));
    crate::shape::Line { nodes, closed: true }.without_doubles()
}

fn folded(top: &Run, s: Point, angle: f64) -> Res<Folded> {
    let edge = fold_edge(&top.back(), s, angle).ok_or(NARROW)?;
    let [one, two] = &edge;
    let lines = [one.start(), one.end(), two.end()];
    Ok(Folded { edge, lines })
}

/// The upper edge of a band over the part beside the fold, over the half of the fold that is seen first, and down
/// the inner fold to the waist.
fn cut_on(top: &Run, made: &Folded, s: Point, up: f64, (side, angle): (&Run, f64)) -> Res<(Run, Point)> {
    let p = top.end();
    let ray = unit(p - s);
    let across = top.into_end();
    let rise = up / ray.cross(across).abs().max(0.3);
    let end = p + rise * ray;
    let out = top.out();
    let start = side.end() + up * Vec2::new(out.y, -out.x) - 0.05 * up * out;
    let edge = top.fitted(start, end);
    let [first, _] = fold_edge(&edge.back(), s, angle).ok_or(NARROW)?;
    let foot = made.edge.first().map_or(p, Run::end);
    let last = first.end();
    Ok((edge.then(first).then(Run::straight([last, foot], None)), end))
}

/// An arrow across the fold, a third of the way down.
fn arrow(p: Point, q: Point, s: Point) -> crate::shape::Line {
    line([p.lerp(s, 0.12), q.lerp(s, 0.12)])
}

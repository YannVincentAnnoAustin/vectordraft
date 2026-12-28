//! Linings, one or several.

use kurbo::{Point, Vec2};

use super::{beside, first_on, length_from, notches_on, on_piece, part, piece_of, seam_at, segments_of};
use crate::book::{NO_ROOM, Outcome, Part, Unit, Work};
use crate::facing::FacingError;
use crate::made::lining::{Lining, lining};
use crate::measure::{Seam, place_on, seam_line, seams};
use crate::shape::{Line, Node, crosses_itself};

/// The inner edge of the facing along seams `of` of piece `piece`, one edge for each run of seams that
/// follow each other.
fn edges(w: &Work<'_>, piece: usize, of: &[usize]) -> Result<Vec<Line>, String> {
    let given = piece_of(w, piece)?;
    let n = seams(&given.piece.outline).len().max(1);
    let mut of = of.to_vec();
    of.sort_unstable();
    of.dedup();
    let mut out = vec![];
    for start in of.iter().filter(|s| !of.contains(&((**s + n - 1) % n))) {
        let run: Vec<usize> = (0..n).map(|k| (start + k) % n).take_while(|i| of.contains(i)).collect();
        let made = super::facings::strip_of(&given.piece, &run, w.get("facing"))?;
        let m = made.segments.len().max(1);
        let new = |i: usize| made.segments.get(i % m).is_some_and(Option::is_none);
        let first = (0..m).find(|i| new(*i) && !new(i + m - 1)).ok_or(NO_ROOM)?;
        let count = (0..m).take_while(|k| new(first + k)).count();
        let mut nodes: Vec<Node> = (0..=count).filter_map(|k| made.piece.outline.nodes.get((first + k) % m).copied()).collect();
        let on = |k: &Node| given.piece.outline.nearest(k.p).is_some_and(|at| at.distance < 1e-3);
        if !nodes.first().is_some_and(on) || !nodes.last().is_some_and(on) {
            return Err(FacingError::DartStays.to_string());
        }
        if let Some(k) = nodes.first_mut() {
            *k = k.without_in();
        }
        if let Some(k) = nodes.last_mut() {
            *k = k.without_out();
        }
        out.push(Line { nodes, closed: false });
    }
    Ok(out)
}

/// The lining of piece `piece` as a part, with what it says about it.
fn made_of(w: &Work<'_>, piece: usize, set: &Lining, name: &str) -> Result<Part, String> {
    let given = piece_of(w, piece)?;
    let made = lining(&given.piece, set).map_err(|e| e.to_string())?;
    let segments = beside(&made.outline, &given.piece.outline, &set.without);
    // A notch goes along to the nearest place on its seam, as far out as that was moved.
    let near = |p: &Point| made.outline.nearest(*p).filter(|n| n.distance < 5.5).map(|n| n.p);
    let notches = given.notches.iter().filter_map(near).collect();
    let mut out = part(name, made, (piece, segments));
    out.notches = notches;
    // The grain runs along the centre, where one was clicked.
    if let Some(c) = set.centre.or_else(|| set.at.first().map(|a| a.0)) {
        let s = seam_at(&given.piece, c)?;
        out.grain = out.grain.map(|(at, _)| (at, (s.end - s.start).normalize()));
    }
    Ok(out)
}

/// Say how long seam `i` of the piece is and how long it is on the lining.
fn compare_seam(out: &mut Outcome, w: &Work<'_>, piece: usize, i: usize, labels: [&'static str; 2]) -> Result<(), String> {
    let given = piece_of(w, piece)?;
    let s = seam_at(&given.piece, i)?;
    let Some(made) = out.parts.last().and_then(|p| p.from.as_ref().map(|f| (p, &f.1))) else { return Ok(()) };
    let long = length_from(&made.0.outline, made.1, &segments_of(&given.piece.outline, &s));
    out.say(labels[0], s.length, Unit::Cm);
    out.say(labels[1], long, Unit::Cm);
    Ok(())
}

fn measures(w: &Work<'_>) -> Lining {
    Lining { pleat: w.get("pleat"), shorter: w.get("shorter"), ease: w.get("ease"), ..Lining::default() }
}

const HEM: [&str; 2] = ["Hem of the piece", "Hem of the lining"];
const CENTRE: [&str; 2] = ["Centre of the piece", "Centre of the lining"];

pub(super) fn one(w: &Work<'_>) -> Result<Outcome, String> {
    let piece = w.all(0).first().ok_or(NO_ROOM)?.piece;
    let centre = on_piece(w, 1, piece)?.first().copied();
    let hem = on_piece(w, 2, piece)?.first().copied();
    let faced = on_piece(w, 3, piece)?;
    if centre.is_some_and(|c| faced.contains(&c)) {
        return Err("A seam with a facing cannot have the pleat too".into());
    }
    let set = Lining { centre, hem, without: edges(w, piece, &faced)?, ..measures(w) };
    let mut out = Outcome::default();
    out.parts.push(made_of(w, piece, &set, "Futter")?);
    for (i, labels) in [(hem, HEM), (centre, CENTRE)] {
        if let Some(i) = i {
            compare_seam(&mut out, w, piece, i, labels)?;
        }
    }
    if hem.is_none() {
        out.notes.push("Click the hem to make the lining shorter there.");
    }
    if !crate::allowance::darts(&piece_of(w, piece)?.piece.outline).is_empty() {
        out.notes.push("The darts stay in the lining as they are.");
    }
    Ok(out)
}

pub(super) fn several(w: &Work<'_>) -> Result<Outcome, String> {
    let mut pieces: Vec<usize> = w.all(0).iter().map(|t| t.piece).collect();
    pieces.dedup();
    if w.all(1).iter().chain(w.all(2)).any(|t| !pieces.contains(&t.piece)) {
        return Err("A hem or centre seam is on a piece that was not clicked".into());
    }
    let mut out = Outcome::default();
    for (k, piece) in pieces.iter().enumerate() {
        let set = Lining { centre: first_on(w, 2, *piece), hem: first_on(w, 1, *piece), ..measures(w) };
        out.parts.push(made_of(w, *piece, &set, &format!("Futter {}", k + 1))?);
        if let Some(i) = set.hem {
            compare_seam(&mut out, w, *piece, i, HEM)?;
        }
    }
    Ok(out)
}

/// The end of the centre seam `s` that is not on the hem, and the way the seam runs to it.
fn top(s: &Seam, hem: &Seam) -> (Point, Vec2) {
    let shared = |p: Point| p.distance(hem.start) < 1e-6 || p.distance(hem.end) < 1e-6;
    let (up, down) = if shared(s.start) { (s.end, s.start) } else { (s.start, s.end) };
    (up, (up - down).normalize())
}

pub(super) fn skirt(w: &Work<'_>) -> Result<Outcome, String> {
    let (t, given) = w.taken(0).ok_or(NO_ROOM)?;
    let piece = t.piece;
    let hem = seam_at(&given.piece, t.seam)?;
    let centre = on_piece(w, 1, piece)?.first().copied();
    if centre == Some(t.seam) {
        return Err("Hem and centre must be two seams".into());
    }
    let at = centre.into_iter().map(|i| (i, w.get("centre"))).collect();
    let set = Lining { hem: Some(t.seam), shorter: w.get("shorter"), at, ..Lining::default() };
    let mut made = made_of(w, piece, &set, "Futter Rock")?;
    let mut out = Outcome::default();
    if let Some(i) = centre {
        let s = seam_at(&given.piece, i)?;
        let (up, way) = top(&s, &hem);
        // The corner of the lining that lies beside the upper end of the centre.
        let corner = (0..made.outline.nodes.len())
            .filter(|k| crate::measure::is_corner(&made.outline, *k))
            .min_by(|a, b| distance(&made.outline, *a, up).total_cmp(&distance(&made.outline, *b, up)))
            .ok_or(NO_ROOM)?;
        let raise = way * w.get("raise");
        if let Some(n) = made.outline.nodes.get_mut(corner) {
            (n.p, n.h_in, n.h_out) = (n.p + raise, n.h_in + raise, n.h_out + raise);
        }
        if crosses_itself(&made.outline) {
            return Err(NO_ROOM.into());
        }
        let zip = w.get("zip");
        let new = seams(&made.outline);
        let beside =
            new.iter().min_by(|a, b| apart(&made.outline, a, &given.piece.outline, &s).total_cmp(&apart(&made.outline, b, &given.piece.outline, &s)));
        if let Some(c) = beside.filter(|_| zip > 0.0) {
            // Measured from the waist, the seam begins 2 cm below the end of the zip.
            let from_start = c.start.distance(up) < c.end.distance(up);
            let down = zip + 2.0;
            if down < c.length {
                made.notches.push(place_on(&made.outline, c, if from_start { down } else { c.length - down }));
            }
        }
        out.say("Centre back of the skirt", s.length, Unit::Cm);
        out.say("Centre back of the lining", beside.map_or(0.0, |c| c.length), Unit::Cm);
        out.notes.push("The slit of the lining is not drawn: shape it left and right by hand.");
        made.count = 2;
    } else {
        out.notes.push("For the back, click the centre back seam too.");
    }
    made.notches = notches_on(&made.notches, &made.outline);
    out.say("Hem of the skirt", hem.length, Unit::Cm);
    if let Some(f) = &made.from {
        let long = length_from(&made.outline, &f.1, &segments_of(&given.piece.outline, &hem));
        out.say("Hem of the lining", long, Unit::Cm);
    }
    out.parts.push(made);
    Ok(out)
}

fn distance(line: &Line, i: usize, p: Point) -> f64 {
    line.nodes.get(i).map_or(f64::INFINITY, |n| n.p.distance(p))
}

/// How far the middle of seam `a` of `new` is from seam `b` of `old`.
fn apart(new: &Line, a: &Seam, old: &Line, b: &Seam) -> f64 {
    let p = place_on(new, a, 0.5 * a.length);
    seam_line(old, b).nearest(p).map_or(f64::INFINITY, |n| n.distance)
}

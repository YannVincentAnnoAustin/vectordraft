//! Interfacing, hems and bias binding.

use kurbo::{Affine, Point, Vec2};

use super::{beside, length_from, notches_on, on_piece, part, piece_of, seam_at, segments_of};
use crate::book::{Change, Drawn, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::facing::{Facing, facing, fold_out};
use crate::made::lining::interfacing as smaller;
use crate::measure::{Seam, length, seam_line, seams};
use crate::shape::{Line, Node, crosses_itself};

pub(super) fn interfacing(w: &Work<'_>) -> Result<Outcome, String> {
    let piece = w.all(0).first().ok_or(NO_ROOM)?.piece;
    let fold = on_piece(w, 1, piece)?.first().copied();
    let given = piece_of(w, piece)?;
    let made = smaller(&given.piece, w.get("inset"), fold).map_err(|e| e.to_string())?;
    let segments = beside(&made.outline, &given.piece.outline, &[]);
    let mut out = Outcome::default();
    out.say("Outline of the piece", length(&given.piece.outline), Unit::Cm);
    out.say("Outline of the interfacing", length(&made.outline), Unit::Cm);
    let mut made = part("Einlage", made, (piece, segments));
    if let Some((t, _)) = w.taken(2) {
        if t.piece != piece {
            return Err("Click the collar's point on the same piece".into());
        }
        // With a slanted grain it can't be cut on the fold: its halves meet in a seam there.
        made.grain = made.grain.map(|(p, _)| (p, (t.at - p).normalize()));
        if made.fold {
            (made.fold, made.count) = (false, 2);
            made.lines.retain(|l| l.look != Look::Fold);
            out.notes.push("The grain leads to the collar's point, so both halves meet in a seam at the centre back");
        }
    }
    out.parts.push(made);
    Ok(out)
}

pub(super) fn along(w: &Work<'_>) -> Result<Outcome, String> {
    let piece = w.all(0).first().ok_or(NO_ROOM)?.piece;
    let of = on_piece(w, 0, piece)?;
    let given = piece_of(w, piece)?;
    let strip = super::facings::strip_of(&given.piece, &of, w.get("width"))?;
    let mut old = vec![];
    let mut long = 0.0;
    for i in &of {
        let s = seam_at(&given.piece, *i)?;
        old.extend(segments_of(&given.piece.outline, &s));
        long += s.length;
    }
    let mut out = Outcome::default();
    out.say("Seams on the piece", long, Unit::Cm);
    let inset = w.get("inset");
    let mut made = if inset > 0.0 {
        let made = smaller(&strip.piece, inset, None).map_err(|e| e.to_string())?;
        let segments = beside(&made.outline, &given.piece.outline, &[]);
        part("Einlage", made, (piece, segments))
    } else {
        out.say("The same seams on the strip", length_from(&strip.piece.outline, &strip.segments, &old), Unit::Cm);
        let mut p = Part::new("Einlage", strip.piece.outline);
        p.from = Some((piece, strip.segments));
        p.upright()
    };
    made.notches = notches_on(&given.notches, &made.outline);
    out.parts.push(made);
    Ok(out)
}

pub(super) fn hem(w: &Work<'_>) -> Result<Outcome, String> {
    let (t, given) = w.taken(0).ok_or(NO_ROOM)?;
    let outline = &given.piece.outline;
    let s = seam_at(&given.piece, t.seam)?;
    let strip = facing(&given.piece, t.seam, w.get("depth")).map_err(|e| e.to_string())?;
    let own = segments_of(outline, &s);
    let mut out = Outcome::default();
    out.say("Hem of the piece", s.length, Unit::Cm);
    if w.count("how") == 1 {
        out.say("Hem of the facing", length_from(&strip.piece.outline, &strip.segments, &own), Unit::Cm);
        let mut p = Part::new("Saumbeleg", strip.piece.outline);
        p.notches = notches_on(&given.notches, &p.outline);
        p.from = Some((t.piece, strip.segments));
        out.parts.push(p.upright());
        return Ok(out);
    }
    let change = turned_up(&given.piece.outline, &s, strip).ok_or("This hem cannot be turned up. Make a facing cut on its own")?;
    out.say("Lower edge of the turn-up", turn_edge(&change, &s), Unit::Cm);
    out.changes.push(Change { piece: t.piece, ..change });
    out.notes.push("Fold the turn-up along the old hem line.");
    Ok(out)
}

/// The outline with the strip along the straight hem `s` mirrored out below it.
fn turned_up(outline: &Line, s: &Seam, strip: Facing) -> Option<Change> {
    let way = (s.end - s.start).normalize();
    let off = |p: Point| (p - s.start).cross(way).abs();
    if !seam_line(outline, s).iter_segments().all(|c| [c.p1, c.p2, c.p3].iter().all(|p| off(*p) < 0.01)) {
        return None;
    }
    // Run from the hem's end round to its start, so that the hem closes it.
    let n = outline.nodes.len();
    let count = (s.from + n - s.to) % n;
    let mut nodes: Vec<Node> = (0..=count).filter_map(|k| outline.nodes.get((s.to + k) % n).copied()).collect();
    let first = nodes.first_mut()?;
    if first.h_in != first.p && off(first.h_in) < 0.01 {
        first.h_in = first.p;
    }
    let mut segments: Vec<Option<usize>> = (0..=count).map(|k| Some((s.to + k) % n)).collect();
    // The strip's segments are numbered as the piece's; here they start at the hem's end.
    let rotated = strip.segments.iter().map(|i| i.map(|i| (i + n - s.to) % n).filter(|i| *i <= count)).collect();
    let strip = Facing { segments: rotated, ..strip };
    let mut whole = Line { nodes, closed: true };
    let (a, b) = (s.start, s.end);
    fold_out(&mut whole, &mut segments, &strip, [a, b])?;
    if crosses_itself(&whole) || whole.nodes.len() != segments.len() {
        return None;
    }
    let lines = vec![Drawn { line: Line::polyline([a, b]), name: "Umbruch", look: Look::Fold }];
    Some(Change { outline: Some(whole), segments, lines, ..Change::default() })
}

/// The new bottom edge: what mirrors the inner edge of the strip.
fn turn_edge(c: &Change, hem: &Seam) -> f64 {
    let Some(outline) = &c.outline else { return 0.0 };
    let mirror = Affine::reflect(hem.start, hem.end - hem.start);
    let way = (hem.end - hem.start).normalize();
    let below = |p: Point| (mirror * p - hem.start).cross(way).abs() > 0.1;
    let new = |i: usize| c.segments.get(i).is_some_and(Option::is_none) && outline.segment(i).is_some_and(|s| below(s.p0) && below(s.p3));
    (0..outline.segments()).filter(|i| new(*i)).map(|i| crate::measure::segment_length(outline, i)).sum()
}

pub(super) fn bias(w: &Work<'_>) -> Result<Outcome, String> {
    let mut long = 0.0;
    for t in w.all(0) {
        let given = piece_of(w, t.piece)?;
        long += seams(&given.piece.outline).get(t.seam).ok_or(NO_ROOM)?.length;
    }
    let wide = w.get("finished") * w.get("times");
    let cut = long * (1.0 - w.get("stretch") / 100.0) + w.get("join");
    let mut out = Outcome::default();
    out.say("Length of the edges", long, Unit::Cm);
    out.say("Cut the strip this long", cut, Unit::Cm);
    out.say("Strip width", wide, Unit::Cm);
    let at = w.all(0).first().map_or(Point::ZERO, |t| t.at);
    let strip = Line::polygon([at, at + Vec2::new(cut, 0.0), at + Vec2::new(cut, wide), at + Vec2::new(0.0, wide)]);
    let mut p = Part::new("Schrägstreifen", strip);
    p.grain = Some((at + Vec2::new(0.5 * cut, 0.5 * wide), Vec2::new(1.0, 1.0).normalize()));
    out.parts.push(p);
    out.notes.push("Cut the strip on the bias. Joined from pieces, it needs a little more.");
    Ok(out)
}

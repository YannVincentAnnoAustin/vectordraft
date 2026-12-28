//! Darts closed, drawn on, opened again: the help piece with closed darts, the way back, and a line that is
//! drawn over an open dart and led on across it.

use kurbo::Point;

use super::super::{Change, Drawn, Look, Outcome, Part, Unit, Work};
use super::help::{find, restored};
use super::shared::{Base, Closing, REACH, Res, dart_near, kept, length_on, names, on_cloth, replaced_segments, said, stays};
use crate::closed::{OpenDart, cut_out, open_darts, replaced};
use crate::measure::{Seam, area, length, seam_line};
use crate::shape::{Line, Piece, crosses_itself};
use crate::smooth::{ROUNDNESS, Way, two_lines};
use crate::split::{SplitError, crossings, darts, moved, split, trimmed};

const NOT_ACROSS: &str = "The line must run over the piece from edge to edge";

/// The lines that were clicked for ask `i`.
pub fn lines(w: &Work<'_>, i: usize) -> Vec<Line> {
    w.all(i).iter().filter_map(|t| t.line.clone()).collect()
}

/// The help piece with its darts closed.
pub fn close(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let mut some: Vec<OpenDart> = vec![];
    for t in w.all(1) {
        if t.piece != base.index {
            return Err("The darts must be on this piece".into());
        }
        let d = dart_near(&base.piece, t.at)?;
        if !some.contains(&d) {
            some.push(d);
        }
    }
    if some.is_empty() {
        some = open_darts(&base.piece.outline);
    }
    if some.is_empty() {
        return Err("This piece has no open dart".into());
    }
    let to = w.taken(2).map(|(t, _)| t.at);
    let closing = Closing::plan(&base.piece, &some, to)?;
    let c = &closing.closed;
    let mut part = Part::new("Hilfsteil, Abnäher zu", c.piece.outline.clone());
    part.count = 0;
    part.lines = c
        .inner
        .iter()
        .map(|i| if i.from.is_some() { kept(i.line.clone()) } else { Drawn { line: i.line.clone(), name: "Abnäher zu", look: Look::Help } })
        .collect();
    let mut out = Outcome::default();
    out.say("Darts closed", some.len() as f64, Unit::Count);
    out.say("Edge of the help piece without the opening", bare(&c.piece.outline, &closing), Unit::Cm);
    out.say("Edge of the piece without these darts", bare_open(&base.piece.outline, &some), Unit::Cm);
    out.notes.push("Draw on the help piece, then choose Open the Darts Again. The wedge that is open meanwhile is no cloth");
    out.parts.push(part);
    Ok(out)
}

/// The length of the edge of a closed piece without the legs of its temporary openings.
fn bare(outline: &Line, c: &Closing) -> f64 {
    let tips: Vec<Point> = c.darts().map(|d| c.closed.to_closed(d.tip)).collect();
    let all = open_darts(outline).into_iter().filter(|d| tips.iter().any(|t| t.distance(d.tip) < 1e-3)).collect::<Vec<_>>();
    bare_open(outline, &all)
}

/// The length of an edge without the legs of `darts`.
fn bare_open(outline: &Line, darts: &[OpenDart]) -> f64 {
    let leg = |i: usize| {
        let Some(s) = outline.segment(i) else { return 0.0 };
        // The run between a dart's end and its tip.
        let on = |d: &OpenDart| d.ends.iter().any(|e| Line::polyline([*e, d.tip]).nearest(s.p0.midpoint(s.p3)).is_some_and(|n| n.distance < 0.05));
        if darts.iter().any(|d| on(d) || (s.p0.distance(d.tip) < 1e-3 || s.p3.distance(d.tip) < 1e-3)) {
            0.0
        } else {
            length(&Line { nodes: vec![crate::shape::Node::new(s.p0, s.p0, s.p1), crate::shape::Node::new(s.p3, s.p2, s.p3)], closed: false })
        }
    };
    (0..outline.segments()).map(leg).sum()
}

/// What was drawn on a help piece, on the piece with its darts open.
pub fn open(w: &Work<'_>) -> Res<Outcome> {
    let (Some((t, _)), Some((h, help))) = (w.taken(0), w.taken(1)) else { return Err(super::super::NO_ROOM.into()) };
    if t.piece == h.piece {
        return Err("Click the piece with the open darts and then its help piece: these are two".into());
    }
    let base = Base::new(w, t.piece, &[])?;
    let found = find(&base.piece, &help.piece.outline)?;
    let plan = found.closing.closed.piece.outline.clone();
    let outline = restored(&help.piece.outline.turned(found.back), &plan);
    let changed = outline.nodes.len() != plan.nodes.len()
        || outline.nodes.iter().any(|n| !plan.nodes.iter().any(|m| m.p == n.p && m.h_in.distance(n.h_in) < 2e-3 && m.h_out.distance(n.h_out) < 2e-3));
    let drawn: Vec<Line> = lines(w, 2).iter().map(|l| l.turned(found.back)).collect();
    if !changed && drawn.is_empty() {
        return Err("Nothing is changed on the help piece yet: draw a line on it and click it, or change its edge".into());
    }
    Drawing { base: &base, closing: &found.closing, outline, lines: drawn }.back(w)
}

/// A line drawn over the open darts of a piece, led on across them as if they were closed.
pub fn across(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let drawn = lines(w, 1);
    let base = Base::new(w, t.piece, &drawn)?;
    let over = |d: &OpenDart| {
        let legs = d.ends.map(|e| Line::polyline([e, d.tip]));
        drawn.iter().any(|l| legs.iter().all(|leg| !crossings(l, leg).is_empty()))
    };
    let crossed: Vec<OpenDart> = open_darts(&base.piece.outline).into_iter().filter(over).collect();
    if crossed.is_empty() {
        return plainly(w, &base, drawn);
    }
    let count = base.piece.inner.len();
    let mut piece = base.piece.clone();
    piece.inner.extend(drawn.iter().cloned());
    let closing = Closing::beside(&piece, &crossed, &drawn)?;
    let c = &closing.closed;
    let led = |k: usize| {
        let parts = c.inner.iter().filter(|p| p.from == Some(count + k)).map(|p| p.line.clone()).collect();
        led(parts, w.on("round"))
    };
    let lines = (0..drawn.len()).map(led).collect::<Res<Vec<_>>>()?;
    let outline = c.piece.outline.clone();
    Drawing { base: &base, closing: &closing, outline, lines }.back(w)
}

/// One line of its parts on both sides of closed darts: they meet halfway on the closed dart.
fn led(parts: Vec<Line>, round: bool) -> Res<Line> {
    let mut parts = parts.into_iter();
    let mut all = parts.next().ok_or(NOT_ACROSS)?;
    for mut next in parts {
        let (Some(a), Some(b)) = (all.nodes.last().copied(), next.nodes.first().copied()) else { continue };
        let middle = a.p.midpoint(b.p);
        if let Some(n) = all.nodes.last_mut() {
            *n = moved(a, middle);
        }
        if let Some(n) = next.nodes.first_mut() {
            *n = moved(b, middle);
        }
        let last = all.segments().saturating_sub(1);
        let smooth = two_lines(&all, &next, [last, 0], Some(Way::Along), ROUNDNESS).ok().filter(|_| round);
        all = if let Some(s) = smooth {
            s.line
        } else {
            if let (Some(n), Some(first)) = (all.nodes.last_mut(), next.nodes.first()) {
                n.h_out = first.h_out;
                n.smooth = false;
            }
            all.nodes.extend(next.nodes.into_iter().skip(1));
            all
        };
    }
    Ok(all)
}

/// Lines and an outline drawn on a closed piece.
struct Drawing<'a> {
    base: &'a Base<'a>,
    closing: &'a Closing,
    outline: Line,
    lines: Vec<Line>,
}

/// What becomes of a drawn line.
const CUT: usize = 0;
const EDGE: usize = 1;

impl Drawing<'_> {
    /// Back to the open piece, as the choice `use` says.
    fn back(self, w: &Work<'_>) -> Res<Outcome> {
        let c = &self.closing.closed;
        match w.count("use") {
            CUT if !self.lines.is_empty() => {
                let there = |p: Point| vec![c.to_closed(p), p];
                let (made, seams) = divided(&self.outline, &self.lines)?;
                let mut parts = vec![];
                let mut gone = 0;
                for outline in made {
                    let (open, closed) = self.closing.open(&outline)?;
                    gone = gone.max(closed);
                    parts.push((open, if closed > 0 { Some(outline) } else { None }));
                }
                let mut out = told_parts(self.base, parts, &self.closing.closed, w.on("open"));
                for seam in &seams {
                    seams_told(&mut out, seam, &there);
                }
                if gone > 0 {
                    out.notes.push("The dart ends at the seam: the part beyond it has it closed for good");
                }
                Ok(out)
            }
            CUT | EDGE => {
                let (new, edges) = edged(&self.outline, &self.lines, w.on("other"))?;
                let (open, gone) = self.closing.open(&new)?;
                if gone > 0 {
                    return Err("The dart's tip would be cut off. Divide the piece there instead".into());
                }
                let there = |p: Point| vec![c.to_closed(p), p];
                let long = edges.iter().map(|l| length_on(&open, l, &there)).sum::<f64>();
                let mut out = changed(self.base, open, w.count("use") == EDGE && w.on("fresh"));
                if !edges.is_empty() {
                    out.say("New edge as drawn", edges.iter().map(length).sum(), Unit::Cm);
                    out.say("New edge on the piece", long, Unit::Cm);
                }
                Ok(out)
            }
            _ => {
                let o = c.open(&self.outline, &self.lines).map_err(said)?;
                let mut out = Outcome::default();
                let mut change = Change { piece: self.base.index, ..Change::default() };
                if o.piece.outline != self.base.piece.outline {
                    change = change_to(self.base, o.piece.outline);
                }
                out.say("Lines as drawn", self.lines.iter().map(length).sum(), Unit::Cm);
                out.say("Lines on the piece", o.drawn.iter().map(|d| length(&d.line)).sum(), Unit::Cm);
                if !o.over_opening.is_empty() {
                    out.notes.push("A line ran over the wedge that was open meanwhile: that part is left out");
                }
                change.lines = o.drawn.into_iter().map(|d| Drawn { line: d.line, name: "Linie", look: Look::Plain }).collect();
                if change.inner.is_none() {
                    // A clicked line on the piece itself is there in its new course now.
                    change.inner = Some(self.base.inner(&self.base.given.piece.outline));
                }
                out.changes.push(change);
                Ok(out)
            }
        }
    }
}

/// `outline` divided along `lines`, one after the other; and the seams that makes.
fn divided(outline: &Line, lines: &[Line]) -> Res<(Vec<Line>, Vec<Line>)> {
    let mut parts = vec![outline.clone()];
    let mut seams = vec![];
    for line in lines {
        let found = parts.iter().enumerate().find_map(|(i, p)| trimmed(p, line, REACH).map(|l| (i, l)));
        let (i, line) = found.ok_or(NOT_ACROSS)?;
        let piece = Piece { outline: parts.swap_remove(i), inner: vec![] };
        let halves = split(&piece, &line, REACH).map_err(|e| if e == SplitError::Crosses { NOT_ACROSS.to_owned() } else { e.to_string() })?;
        let seam = halves.first().map(|h| Seam {
            from: h.seam.from,
            to: h.seam.to % h.piece.outline.nodes.len().max(1),
            start: Point::ZERO,
            end: Point::ZERO,
            length: 0.0,
        });
        seams.extend(halves.first().zip(seam).map(|(h, s)| seam_line(&h.piece.outline, &s)));
        parts.extend(halves.map(|h| h.piece.outline));
    }
    Ok((parts, seams))
}

/// `outline` with `lines` as its edge. A line over the piece cuts the smaller part off, or the larger with `other`.
/// Comes with the new edges.
fn edged(outline: &Line, lines: &[Line], other: bool) -> Res<(Line, Vec<Line>)> {
    let mut now = outline.clone();
    let mut edges = vec![];
    for line in lines {
        now = match divided(&now, std::slice::from_ref(line)) {
            Ok((parts, seams)) => {
                edges.extend(seams);
                let by_area = |a: &Line, b: &Line| area(a).total_cmp(&area(b));
                let found = if other { parts.into_iter().min_by(by_area) } else { parts.into_iter().max_by(by_area) };
                found.ok_or(NOT_ACROSS)?
            }
            Err(_) => {
                edges.push(line.clone());
                replaced(&now, line, REACH).map_err(said)?
            }
        };
        if crosses_itself(&now) {
            return Err("The new edge crosses the rest of the outline".into());
        }
    }
    Ok((now, edges))
}

fn change_to(base: &Base<'_>, outline: Line) -> Change {
    Change {
        piece: base.index,
        segments: replaced_segments(&outline, &base.given.piece.outline),
        inner: Some(base.inner(&outline)),
        outline: Some(outline),
        ..Change::default()
    }
}

/// The piece with a new outline, or a new piece with it.
fn changed(base: &Base<'_>, outline: Line, fresh: bool) -> Outcome {
    let mut out = Outcome::default();
    let old = &base.given.piece.outline;
    if fresh {
        let mut part = base.part("Neues Teil", outline, vec![], &stays);
        part.lines = base.lines_on(&part.outline);
        part.from = Some((base.index, replaced_segments(&part.outline, old)));
        out.parts.push(part);
    } else {
        out.changes.push(change_to(base, outline));
    }
    out
}

/// The parts a piece was divided into. A part whose dart stays closed comes with its outline as it lies closed.
fn told_parts(base: &Base<'_>, parts: Vec<(Line, Option<Line>)>, c: &crate::closed::Closed, cut: bool) -> Outcome {
    let mut out = Outcome::default();
    let outlines: Vec<Line> = parts.iter().map(|p| p.0.clone()).collect();
    let mut wedges = 0;
    for (name, (open, closed)) in names(&outlines).into_iter().zip(parts) {
        let part = if closed.is_some() {
            let lines = c
                .inner
                .iter()
                .filter(|i| i.from.is_some_and(|k| k < base.piece.inner.len()))
                .flat_map(|i| on_cloth(&i.line, &open))
                .map(kept)
                .collect();
            base.part(name, open, lines, &|p| c.to_open(p).into_iter().chain([p]).collect())
        } else {
            let (open, count) = if cut { opened_wedges(base, &open) } else { (open, 0) };
            wedges += count;
            let lines = base.lines_on(&open);
            base.part(name, open, lines, &stays)
        };
        out.parts.push(part);
    }
    if wedges > 0 {
        out.notes.push("A drawn dart that the seam runs through is open at the seam now, on both parts");
    }
    out
}

/// `outline` with what it has of the darts that are drawn on the piece cut out, where they end at its edge now.
pub fn opened_wedges(base: &Base<'_>, outline: &Line) -> (Line, usize) {
    let mut piece = Piece { outline: outline.clone(), inner: base.piece.inner.iter().flat_map(|l| on_cloth(l, outline)).collect() };
    let whole = darts(&base.piece);
    let mut count = 0;
    for d in darts(&piece).iter().filter(|d| d.other.is_none() && whole.iter().any(|o| o.tips().any(|t| t.distance(d.tip) < 0.02))) {
        if let Ok(made) = cut_out(&piece, d) {
            piece = made;
            count += 1;
        }
    }
    (piece.outline, count)
}

/// How long the seam along `line` is on each of the parts.
pub fn seams_told(out: &mut Outcome, line: &Line, there: &dyn Fn(Point) -> Vec<Point>) {
    let long: Vec<f64> = out.parts.iter().map(|p| length_on(&p.outline, line, there)).filter(|l| *l > 0.1).collect();
    for (label, l) in ["New seam on the first part", "New seam on the second part"].into_iter().zip(long) {
        out.say(label, l, Unit::Cm);
    }
}

/// A line that runs over no open dart.
fn plainly(w: &Work<'_>, base: &Base<'_>, lines: Vec<Line>) -> Res<Outcome> {
    let outline = &base.piece.outline;
    match w.count("use") {
        CUT => {
            let mut out = Outcome::default();
            let (mut parts, seams) = divided(outline, &lines)?;
            let mut wedges = 0;
            if w.on("open") {
                parts = parts
                    .iter()
                    .map(|p| opened_wedges(base, p))
                    .map(|(p, n)| {
                        wedges += n;
                        p
                    })
                    .collect();
            }
            for (name, p) in names(&parts).into_iter().zip(&parts) {
                out.parts.push(base.part(name, p.clone(), base.lines_on(p), &stays));
            }
            seams.iter().for_each(|l| seams_told(&mut out, l, &stays));
            if wedges > 0 {
                out.notes.push("A drawn dart that the seam runs through is open at the seam now, on both parts");
            }
            Ok(out)
        }
        EDGE => {
            let (new, edges) = edged(outline, &lines, w.on("other"))?;
            let long = edges.iter().map(|l| length_on(&new, l, &stays)).sum::<f64>();
            let mut out = changed(base, new, w.on("fresh"));
            out.say("New edge as drawn", edges.iter().map(length).sum(), Unit::Cm);
            out.say("New edge on the piece", long, Unit::Cm);
            Ok(out)
        }
        _ => Err("This line crosses no open dart: it stays as it is drawn".into()),
    }
}

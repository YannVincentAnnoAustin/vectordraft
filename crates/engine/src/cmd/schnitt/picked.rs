//! A piece copied out of a draft by the lines that go around it.

use craft_geom::Point;
use schnitt_kern::draft::off;
use schnitt_kern::measure::area;
use schnitt_kern::picked::{Around, PickError};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::to_pt;
use vectorcraft_tools::schnitt::copy::lines::{NO_LINE, Strokes};
use vectorcraft_tools::schnitt::draft::{Construction, Draft, DraftPiece, constructions, dressed};

/// The piece that the lines at `places` (pt) go around, and the lines that lie on it: those picked that are
/// not its edge, and with `with_lines` the draft's that are for it.
pub(super) fn piece_of_lines(
    d: &Document,
    isolation: Option<NodeId>,
    draft: &Draft,
    places: &[Point],
    reach: f64,
    with_lines: bool,
) -> Result<(DraftPiece, Vec<Construction>), String> {
    let first = places.first().ok_or(NO_LINE)?;
    let strokes = Strokes::on(d, isolation, *first);
    let mut picked: Vec<usize> = vec![];
    for p in places {
        let i = strokes.at(*p, reach).ok_or(NO_LINE)?;
        if !picked.contains(&i) {
            picked.push(i);
        }
    }
    let made = strokes.around(&picked).map_err(|e| told(&e))?;
    let known = known(draft, &made);
    let drawn = constructions(d, &strokes.lines);
    let chosen = Chosen { strokes: &strokes, picked: &picked, made: &made, drawn: &drawn };
    let names = match known.and_then(|p| p.known_as.clone()) {
        Some(name) => vec![name],
        None => chosen.pieces(),
    };
    let mut lines = if with_lines { chosen.all_for(&names) } else { vec![] };
    lines.extend(chosen.on_it());
    let mut piece = known.cloned().unwrap_or(DraftPiece {
        name: None,
        known_as: None,
        edge: None,
        outline: made.outline.clone(),
        inner: vec![],
        notches: vec![],
        finished: false,
    });
    piece.outline = made.outline;
    Ok((dressed(d, piece, &drawn), lines))
}

/// Why there is no piece, with the places where it is open: there is no canvas to mark them on.
fn told(e: &PickError) -> String {
    match e {
        PickError::Open(at) if !at.is_empty() => {
            let at: Vec<String> = at.iter().map(|p| to_pt(*p)).map(|p| format!("[{:.2}, {:.2}]", p.x, p.y)).collect();
            format!("{e}: {} pt", at.join(", "))
        }
        _ => e.to_string(),
    }
}

/// The piece that the draft knows by the same outline.
fn known<'a>(draft: &'a Draft, made: &Around) -> Option<&'a DraftPiece> {
    let on = |a: &schnitt_kern::Line, b: &schnitt_kern::Line| off(a, std::slice::from_ref(b)) == 0;
    let same = draft.pieces.iter().filter(|p| on(&p.outline, &made.outline) && on(&made.outline, &p.outline));
    let apart = |p: &DraftPiece| (area(&p.outline) - area(&made.outline)).abs();
    same.min_by(|a, b| apart(a).total_cmp(&apart(b)))
}

/// The lines picked, and what they make.
struct Chosen<'a> {
    strokes: &'a Strokes,
    picked: &'a [usize],
    made: &'a Around,
    /// The lines of [`Strokes::lines`] as they are drawn.
    drawn: &'a [Construction],
}

impl Chosen<'_> {
    /// For each line picked: its number in `drawn`, the line as the outline has it, and whether it is an edge.
    fn each(&self) -> impl Iterator<Item = (usize, &schnitt_kern::Line, bool)> {
        let of = |i: &usize| self.strokes.all.get(*i).map(|s| s.of);
        self.picked.iter().zip(&self.made.lines).zip(&self.made.edge).filter_map(move |((i, line), edge)| Some((of(i)?, line, *edge)))
    }

    /// The names of the pieces that the whole outline runs along the lines of, however the lines picked are
    /// named: where two pieces lie on each other, an edge may be the other one's too. When there is none,
    /// the pieces that all edges are for, or else that any is for.
    fn pieces(&self) -> Vec<String> {
        let mut all: Vec<&String> = self.drawn.iter().flat_map(|l| &l.of).collect();
        all.sort();
        all.dedup();
        let whole = |name: &String| {
            let own: Vec<_> = self.drawn.iter().filter(|l| l.of.is_empty() || l.of.contains(name)).map(|l| l.line.clone()).collect();
            off(&self.made.outline, &own) == 0
        };
        let along: Vec<String> = all.into_iter().filter(|name| whole(name)).cloned().collect();
        if !along.is_empty() {
            return along;
        }
        let noted: Vec<&Vec<String>> =
            self.each().filter(|e| e.2).filter_map(|e| self.drawn.get(e.0)).map(|l| &l.of).filter(|of| !of.is_empty()).collect();
        let any: Vec<String> = noted.iter().flat_map(|of| of.iter().cloned()).collect();
        let shared: Vec<String> = any.iter().filter(|name| noted.iter().all(|of| of.contains(name))).cloned().collect();
        if shared.is_empty() { any } else { shared }
    }

    /// The draft's lines that may lie on a piece called one of `names`.
    fn all_for(&self, names: &[String]) -> Vec<Construction> {
        let fits = |l: &&Construction| l.of.is_empty() || names.is_empty() || l.of.iter().any(|n| names.contains(n));
        let mut out = vec![];
        for (k, l) in self.drawn.iter().enumerate().filter(|(_, l)| fits(l)) {
            // Where a picked line was moved to meet another one, the drawn one is no line beside the edge.
            let moved: Vec<(usize, &schnitt_kern::Line)> = self
                .picked
                .iter()
                .copied()
                .zip(&self.made.lines)
                .filter(|(i, m)| self.strokes.all.get(*i).is_some_and(|s| s.of == k && s.line != **m))
                .collect();
            if moved.is_empty() {
                out.push(plain(l, &l.line));
                continue;
            }
            for (i, s) in self.strokes.all.iter().enumerate().filter(|(_, s)| s.of == k) {
                out.push(plain(l, moved.iter().find(|(m, _)| *m == i).map_or(&s.line, |(_, m)| *m)));
            }
        }
        out
    }

    /// The picked lines themselves, for the parts of them that lie on the piece. A closed line that is picked
    /// all around stays one.
    fn on_it(&self) -> Vec<Construction> {
        let mut out = vec![];
        for (k, line, _) in self.each() {
            let Some(l) = self.drawn.get(k) else { continue };
            let all = self.strokes.all.iter().filter(|s| s.of == k).count();
            let inside = self.each().filter(|e| e.0 == k && !e.2).count();
            out.push(plain(l, if l.line.closed && inside == all { &l.line } else { line }));
        }
        out
    }
}

/// `line` drawn as `like` is. Which pieces it is for is settled already.
fn plain(like: &Construction, line: &schnitt_kern::Line) -> Construction {
    Construction { line: line.clone(), of: vec![], ..like.clone() }
}

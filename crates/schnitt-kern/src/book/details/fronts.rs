//! The front edge: round or slanted, with two rows of buttons, or for a zip.

use kurbo::{Point, Vec2};

use super::draw::MOVE;
use super::edge::{Bit, Edge, End, walk};
use crate::book::darts::shared::{Base, on_cloth};
use crate::book::{Change, Drawn, Given, Kind, Look, Outcome, Taken, Work};
use crate::measure::seams;
use crate::over::Seams;
use crate::shape::{Line, SAME};

mod double;
mod shaped;
mod zipped;

const CHAPTER: &str = "Front Edges";
const NO_HEM: &str = "The piece has no hem below this edge";
const HEM_SHORT: &str = "The hem is too short for this";

pub(super) fn kinds() -> Vec<Kind> {
    vec![shaped::kind(), double::kind(), zipped::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    match w.kind.key {
        "frontEdge" => Some(shaped::run(w)),
        "doubleBreasted" => Some(double::run(w)),
        "zipEdge" => Some(zipped::run(w)),
        _ => None,
    }
}

/// The centre front of a piece from its upper end down, and the hem that goes on from its lower end.
struct Front {
    e: Edge,
    /// Down the lower end of the centre front, and off the piece there.
    down: Vec2,
    out: Vec2,
    hem: Bit,
    /// Where the hem ends, and whether a dart or a pleat opens into it there.
    far: Point,
    broken: bool,
}

impl Front {
    fn clicked(w: &Work<'_>, (t, given): (&Taken, &Given)) -> Result<Self, String> {
        let e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
        let down = walk(&e.seam, e.length).1;
        let all = seams(&e.line);
        let hem = all.iter().position(|s| s.start.distance(e.b) < 1e-6).ok_or(NO_HEM)?;
        let far = all.get(hem).ok_or(NO_HEM)?.end;
        let legs = Seams::of(&e.line);
        let broken = legs.is_leg((hem + 1) % all.len().max(1));
        if legs.is_leg(hem) || far.distance(e.a) < SAME {
            return Err(NO_HEM.into());
        }
        Ok(Self { down, out: e.out(down), hem: e.run(e.b, far)?, far, broken, e })
    }

    /// The whole hem can be drawn anew.
    fn whole_hem(&self) -> Result<(), String> {
        if self.broken { Err("A dart opens into the hem. Close it or move it away first".into()) } else { Ok(()) }
    }

    /// The centre front as it lies on the new outline.
    fn centre(&self, new: &Line) -> Vec<Drawn> {
        on_cloth(&self.e.seam, new).into_iter().map(|line| Drawn { line, name: "Vordere Mitte", look: Look::Plain }).collect()
    }
}

/// What becomes of the piece that was clicked once `e` has its new outline: lines that were cut off are gone.
pub(super) fn changed(w: &Work<'_>, t: &Taken, e: &Edge) -> Result<Change, String> {
    let mut change = e.change(t.piece);
    let new = change.outline.as_ref().ok_or(MOVE)?;
    let inner = Base::new(w, t.piece, &[])?.inner(new);
    let given = w.input.pieces.get(t.piece).ok_or(MOVE)?;
    if inner.len() != given.piece.inner.len() || inner.iter().any(|i| i.divided) {
        change.inner = Some(inner);
    }
    Ok(change)
}

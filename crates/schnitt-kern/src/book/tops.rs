//! Blouses and tops: gathers, wraps and insets in front, open backs, peplums and pleats over a whole piece.

use super::{Group, NO_ROOM, Outcome, Work};
use crate::shape::crosses_itself;

mod back;
mod front;

pub(super) fn group() -> Group {
    let kinds = [front::kinds(), back::kinds()];
    Group { key: "tops", label: "Blouses and Tops", kinds: kinds.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let made = [front::run, back::run].into_iter().find_map(|f| f(w)).ok_or(NO_ROOM)??;
    let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
    if outlines.into_iter().any(crosses_itself) { Err(NO_ROOM.into()) } else { Ok(made) }
}

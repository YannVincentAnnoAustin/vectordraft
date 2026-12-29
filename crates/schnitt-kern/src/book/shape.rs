//! What changes the shape of a piece without a dart or a seam of its own: the neck, the length, the centre.

use super::{Group, NO_ROOM, Outcome, Work};
use crate::shape::crosses_itself;

pub(super) mod body;
pub(super) mod legs;
pub(super) mod star;
pub(super) mod torso;

pub(super) fn group() -> Group {
    let kinds = [body::kinds()];
    Group { key: "shape", label: "Shape and Length", kinds: kinds.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let made = [body::run].into_iter().find_map(|f| f(w)).ok_or(NO_ROOM)??;
    let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
    if outlines.into_iter().any(crosses_itself) { Err(NO_ROOM.into()) } else { Ok(made) }
}

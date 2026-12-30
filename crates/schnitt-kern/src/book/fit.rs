//! A finished pattern fitted to a figure: posture, shoulders, back, collar and trousers.

use super::{Group, NO_ROOM, Outcome, Work};
use crate::shape::crosses_itself;

mod body;
mod common;
mod form;
mod hem;
mod legs;
mod shirt;

pub(super) fn group() -> Group {
    let kinds = [body::kinds(), shirt::kinds(), legs::kinds()];
    Group { key: "fit", label: "Fitting a Figure", kinds: kinds.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let made = [body::run, shirt::run, legs::run].into_iter().find_map(|f| f(w)).ok_or(NO_ROOM)??;
    let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
    if outlines.into_iter().any(crosses_itself) { Err(NO_ROOM.into()) } else { Ok(made) }
}

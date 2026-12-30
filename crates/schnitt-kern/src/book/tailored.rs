//! Jackets, waistcoats and shirts: what is changed on a finished block of them.

use super::{Group, NO_ROOM, Outcome, Work};
use crate::shape::crosses_itself;

mod jacket;
mod outdoor;
mod shirt;

pub(super) fn group() -> Group {
    let kinds = [jacket::kinds(), shirt::kinds(), outdoor::kinds()];
    Group { key: "tailored", label: "Jackets, Waistcoats and Shirts", kinds: kinds.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let made = [jacket::run, shirt::run, outdoor::run].into_iter().find_map(|f| f(w)).ok_or(NO_ROOM)??;
    let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
    if outlines.into_iter().any(crosses_itself) && std::env::var("DBG").is_err() { Err(NO_ROOM.into()) } else { Ok(made) }
}

//! Sleeves cut in one with the body in shapes that [`crate::lay_on`] does not have, and what the values of the
//! laid sleeves start with for one garment or another.

mod wear;

use crate::book::{Field, Kind, Outcome, Work};
use crate::lay_on::{self, Key};

pub(super) fn kinds() -> Vec<Kind> {
    vec![]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(_: &Work<'_>) -> Option<Result<Outcome, String>> {
    None
}

/// The choice of what the sleeve is made for, where there is one.
pub(super) fn wear(kind: lay_on::Kind) -> Option<Field> {
    wear::field(kind)
}

/// The field of the measure `key`, where a choice before it decides where it starts or whether it is asked for.
pub(super) fn suited(kind: lay_on::Kind, key: Key, field: Field) -> Field {
    use lay_on::Kind as K;
    let field = match wear::starts(kind, key) {
        Some(all) => field.starting("wear", all),
        None => field,
    };
    match (kind, key) {
        (K::LooseYokes, Key::Yoke) => field.starting("form", &[14.0, 14.0, 4.5]),
        (K::LooseYokes, Key::YokeBack) => field.starting("form", &[19.0, 14.0, 4.5]),
        (K::LooseYokes, Key::Inset) => field.with("form", 2),
        (K::LooseYokes, Key::Folds) => field.starting("form", &[0.0, 0.0, 4.0]).with("form", 2),
        (K::LooseYokes, Key::Slim) => field.starting("form", &[0.0, 0.0, 1.0]),
        (K::LooseYokes, Key::Seam) => field.starting("form", &[1.0, 1.0, 0.0]),
        (K::Raglan, Key::Neck | Key::BackMore) => field.with("line", 0),
        (K::Raglan, Key::PartFront) => field.starting("line", &[33.0, 33.0, 42.0]).with("line", Field::NOT_FIRST),
        (K::Raglan, Key::PartBack) => field.starting("line", &[50.0, 50.0, 40.0]).with("line", Field::NOT_FIRST),
        (K::Raglan, Key::Bow) => field.starting("line", &[1.25, 1.25, 1.5]),
        (K::YokeSleeve, Key::YokeBack | Key::Behind) => field.with("line", 1),
        (K::YokeSleeve, Key::Inset | Key::Gap) => field.with("line", 0),
        _ => field,
    }
}

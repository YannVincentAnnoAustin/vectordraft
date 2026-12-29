use crate::book::darts::shared::Res;
use crate::book::{Kind, Outcome, Work};
pub fn kinds() -> Vec<Kind> {
    vec![]
}
pub fn fold(_: &Work<'_>) -> Res<Outcome> {
    Err(String::new())
}

use crate::book::darts::shared::Res;
use crate::book::{Kind, Outcome, Work};
pub fn kinds() -> Vec<Kind> {
    vec![]
}
pub fn longer(_: &Work<'_>) -> Res<Outcome> {
    Err(String::new())
}
pub fn flare(_: &Work<'_>) -> Res<Outcome> {
    Err(String::new())
}

//! Calculations of pattern cutting: pieces, cutting and turning them, measuring their seams.
//!
//! Everything is in centimetres. The crate knows nothing of the program that draws the pieces, so
//! the results can be checked on their own.

#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

pub mod allowance;
pub mod areas;
pub mod block;
pub mod book;
pub mod booklet;
pub mod bridge;
pub mod change;
pub mod closed;
pub mod collar;
pub mod compare;
pub mod cut;
pub mod draft;
pub mod dxf;
pub mod facing;
pub mod flat;
pub mod grade;
pub mod lapel;
pub mod lay;
pub mod lay_on;
pub mod made;
pub mod marks;
pub mod measure;
pub mod meet;
mod origins;
pub mod over;
pub mod overlap;
pub mod picked;
pub mod placket;
pub mod pleats;
pub mod pocket;
pub mod points;
pub mod recipe;
pub mod sample;
pub mod seam;
pub mod shape;
pub mod skirts;
pub mod sleeve;
pub mod smooth;
pub mod split;
pub mod spread;
pub mod trousers;
pub mod unfold;

pub use cut::{Amount, Cut, CutError, Dart, DrawnError, InnerPart, Side, Turned, dart_tips, drawn_cut};
pub use shape::{Line, Node, Piece};

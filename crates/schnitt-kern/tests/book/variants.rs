//! The invented pieces mirrored, turned and run the other way, and clicks that find their seams on them.

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{place_on, seams};
use schnitt_kern::shape::backwards;
use schnitt_kern::{Line, Piece};

/// How a piece lies: moved, and perhaps with its outline run the other way.
#[derive(Clone, Copy)]
pub struct Way(pub Affine, pub bool);

pub fn ways() -> [Way; 4] {
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Way(Affine::IDENTITY, false), Way(mirror, false), Way(Affine::IDENTITY, true), Way(Affine::rotate(1.3), false)]
}

pub fn laid(p: &Piece, way: Way) -> Piece {
    let outline = p.outline.turned(way.0);
    let outline = if way.1 { Line { closed: true, ..backwards(&outline) } } else { outline };
    Piece { outline, inner: p.inner.clone() }
}

/// A click on the seam number `seam` of `of` (as drawn), at `share` of its length, on the piece laid `way`.
pub fn click(piece: usize, of: &Piece, seam: usize, share: f64, way: Way) -> Taken {
    let s = seams(&of.outline)[seam];
    let at = way.0 * place_on(&of.outline, &s, share * s.length);
    let new = laid(of, way);
    Taken { piece, seam: seam_at(&new.outline, way.0 * place_on(&of.outline, &s, 0.5 * s.length)), at, line: None }
}

pub fn seam_at(outline: &Line, p: Point) -> usize {
    let all = seams(outline);
    let far = |s: &schnitt_kern::measure::Seam| schnitt_kern::measure::seam_line(outline, s).nearest(p).map_or(f64::INFINITY, |n| n.distance);
    (0..all.len()).min_by(|a, b| far(&all[*a]).total_cmp(&far(&all[*b]))).unwrap()
}

pub fn input(pieces: &[Piece], taken: Vec<Vec<Taken>>) -> Input {
    Input { pieces: pieces.iter().map(|p| Given { piece: p.clone(), notches: vec![], up: None }).collect(), taken }
}

pub fn set(kind: &Kind, all: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    for (key, value) in all {
        v.set(kind.field(key).unwrap(), *value);
    }
    v
}

pub fn said(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

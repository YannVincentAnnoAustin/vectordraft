//! Sizes by a table. The garments are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, ParamCurveDeriv, Point, Shape, Vec2};
use schnitt_kern::book::*;
use schnitt_kern::measure::{Seam, place_on, seam_line, seams};
use schnitt_kern::shape::{backwards, crosses_itself};
use schnitt_kern::{Line, Piece};

#[path = "book_groessen/garments.rs"]
mod garments;
#[path = "book/show.rs"]
mod show;
use garments::*;

fn kind() -> (&'static Group, &'static Kind) {
    let g = Group::of("sizes").unwrap();
    (g, g.kind("table").unwrap())
}

fn values(all: &[(&str, f64)]) -> Values {
    let mut out = Values::default();
    all.iter().for_each(|(k, v)| out.set(kind().1.field(k).unwrap(), *v));
    out
}

/// The clicks on `g`, each piece laid `by` and run through the other way when `back`, with a notch on every seam.
fn clicked(g: &Garment, by: Affine, back: bool) -> Input {
    let up = by * Point::new(0.0, -1.0) - by * Point::ZERO;
    let mut taken = vec![vec![]; kind().1.asks.len()];
    let mut pieces = vec![];
    for (piece, (p, ask)) in g.pieces.iter().enumerate() {
        taken[*ask].push(Taken { piece, ..Taken::default() });
        let notches = seams(&p.outline).iter().map(|s| by * place_on(&p.outline, s, 0.4 * s.length)).collect();
        let line = p.outline.turned(by);
        let outline = if back { backwards(&line) } else { line };
        pieces.push(Given { piece: Piece { outline, inner: p.inner.iter().map(|l| l.turned(by)).collect() }, notches, up: Some(up) });
    }
    Input { pieces, taken }
}

fn work(input: &Input, all: &[(&str, f64)]) -> Result<Outcome, String> {
    let (g, k) = kind();
    g.work(k, &values(all), input)
}

fn all() -> Vec<Garment> {
    vec![shirt(), waistcoat(), Garment { table: 2.0, name: "waistcoat with a straight edge", ..waistcoat() }, jacket(false), jacket(true)]
}

/// The seam of `line` nearest to `p`, by the middle of what it is.
fn seam_at(line: &Line, p: Point) -> (usize, Seam) {
    let far = |s: &Seam| seam_line(line, s).nearest(p).unwrap().distance;
    seams(line).into_iter().enumerate().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).unwrap()
}

#[test]
fn pictures() {
    for g in all() {
        let input = clicked(&g, Affine::IDENTITY, false);
        for show in [0.0, 1.0] {
            let made = work(&input, &[("garment", g.table), ("smaller", 3.0), ("larger", 4.0), ("show", show)]).unwrap_or_else(|e| panic!("{}: {e}", g.name));
            show::show(&format!("t_{}_{show}", g.name.replace(' ', "_")), &input, &made);
        }
    }
    let _ = (crosses_itself, Vec2::ZERO, Point::ZERO, seam_at);
    let _ = |l: &Line| l.to_path().bounding_box();
    let _ = |c: kurbo::CubicBez| (c.eval(0.0), c.deriv().eval(0.0));
}

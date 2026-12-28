//! Invented pieces with darts, and how they are clicked.

#![allow(dead_code)]

use kurbo::{Affine, Point};
use schnitt_kern::book::{Given, Group, Input, Outcome, Taken, Values};
use schnitt_kern::closed::{OpenDart, open_darts};
use schnitt_kern::sample::{TIP, front};
use schnitt_kern::shape::backwards;
use schnitt_kern::unfold::unfold;
use schnitt_kern::{Amount, Cut, Line, Node, Piece, Side as Part, measure::seams};

/// A front down to the waist with a shoulder dart, its centre on the left.
pub fn shoulder() -> Piece {
    let (mut p, _) = front();
    p.inner.truncate(1);
    p
}

/// The same with a second dart from the waist to the same tip.
pub fn both() -> Piece {
    let cut = Cut::plan(&shoulder(), Point::new(9.5, 43.0), TIP, 1e-3).unwrap();
    cut.turn(Part::A, cut.angle_for(Amount::Percent(40.0), Part::A).unwrap()).into_piece()
}

/// A long front with a shoulder dart and a dart drawn at the waist, a little below its tip.
pub fn dress() -> Piece {
    let mut p = shoulder();
    for n in p.outline.nodes.iter_mut().filter(|n| n.p.y > 42.0) {
        *n = Node::corner((if n.p.x > 1.0 { n.p.x + 3.0 } else { n.p.x }, 98.0));
    }
    p.inner.push(Line::polyline([(10.5, 28.0), (9.0, 42.0), (10.5, 57.0)]));
    p.inner.push(Line::polyline([(10.5, 28.0), (12.0, 42.0), (10.5, 57.0)]));
    p
}

/// A back with its centre on the right and a dart at the shoulder.
pub fn back() -> Piece {
    let bare = Piece {
        outline: Line {
            nodes: vec![
                Node::new((40.0, 2.0), (40.0, 2.0), (36.0, 2.0)),
                Node::new((33.0, 0.0), (33.6, 1.6), (33.0, 0.0)),
                Node::new((20.2, 4.0), (20.2, 4.0), (23.4, 11.0)),
                Node::new((17.0, 22.516_040_952_941_516), (23.0, 21.5), (17.0, 22.516_040_952_941_516)),
                Node::corner((18.0, 43.0)),
                Node::corner((40.0, 43.0)),
            ],
            closed: true,
        },
        inner: vec![],
    };
    // Opened a little from the shoulder to a point within.
    let (tip, by) = (Point::new(28.5, 11.0), 0.055_f64);
    let mut line = bare.outline;
    let at = line.nodes[1].p.lerp(line.nodes[2].p, 0.36);
    let far = Affine::rotate_about(-by, tip) * at;
    let end = Affine::translate(far - at) * line.nodes[2].p;
    line.nodes[2] = Node { p: end, h_in: end, ..line.nodes[2] };
    line.nodes.splice(2..2, [Node::corner(at), Node::corner(tip), Node::corner(far)]);
    Piece { outline: line, inner: vec![] }
}

/// The whole front of [`both`], unfolded at the centre.
pub fn whole() -> Piece {
    let p = both();
    let centre = seams(&p.outline).iter().position(|s| s.start.x.abs() < 1e-9 && s.end.x.abs() < 1e-9).unwrap();
    unfold(&p, centre).unwrap().piece
}

/// The piece as it is, the other way round, turned over and slanted, with the motion of each.
pub fn others(p: &Piece) -> Vec<(Piece, Affine)> {
    let of = |by: Affine, back: bool| {
        let l = p.outline.turned(by);
        (Piece { outline: if back { backwards(&l) } else { l }, inner: p.inner.iter().map(|l| l.turned(by)).collect() }, by)
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.5)].into_iter().flat_map(|by| [of(by, false), of(by, true)]).collect()
}

pub fn dart(p: &Piece, up: bool) -> OpenDart {
    open_darts(&p.outline).into_iter().find(|d| (d.ends[0].y < d.tip.y) == up).unwrap()
}

/// A click: on piece `piece` at a place, or on a line.
pub fn at(piece: usize, p: Point) -> Taken {
    Taken { piece, seam: 0, at: p, line: None }
}

pub fn on(line: &Line) -> Taken {
    Taken { piece: 0, seam: 0, at: line.nodes[0].p, line: Some(line.clone()) }
}

/// The seam of piece `piece` that runs by `p`.
pub fn seam(piece: usize, of: &Piece, p: Point) -> Taken {
    let far = |s: &schnitt_kern::measure::Seam| schnitt_kern::measure::seam_line(&of.outline, s).nearest(p).unwrap().distance;
    let all = seams(&of.outline);
    let i = (0..all.len()).min_by(|a, b| far(&all[*a]).total_cmp(&far(&all[*b]))).unwrap();
    Taken { piece, seam: i, at: p, line: None }
}

pub fn work(kind: &str, pieces: &[&Piece], taken: Vec<Vec<Taken>>, set: &[(&str, f64)]) -> Result<Outcome, String> {
    let g = Group::of("darts").unwrap();
    let k = g.kind(kind).unwrap();
    let mut values = Values::default();
    for (key, v) in set {
        assert!(k.field(key).is_some(), "{kind} {key}");
        values.set(k.field(key).unwrap(), *v);
    }
    let pieces = pieces.iter().map(|p| Given { piece: (*p).clone(), notches: vec![], up: None }).collect();
    g.work(k, &values, &Input { pieces, taken })
}

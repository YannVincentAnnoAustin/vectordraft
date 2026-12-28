//! Invented pieces to make others from; their measures are no real ones.

use kurbo::{Affine, Point};
use schnitt_kern::made::{Base, Input};
use schnitt_kern::measure::seams;
use schnitt_kern::{Line, Node, Piece};

pub const TIP: Point = Point::new(10.0, 27.0);

/// The seam of `line` nearest to `p`.
pub fn seam_at(line: &Line, p: (f64, f64)) -> usize {
    let far = |i: usize| schnitt_kern::measure::seam_line(line, &seams(line)[i]).nearest(p.into()).unwrap().distance;
    (0..seams(line).len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap()
}

/// A front with its bust dart in the shoulder, `deep` long at the centre front.
pub fn front(deep: f64) -> Base {
    let mouth = Point::new(10.5, 1.9);
    let turn = Affine::rotate_about(0.24, TIP);
    let second = turn * mouth;
    let shoulder = second + (7.6, 3.6);
    let under = shoulder + (3.4, 17.0);
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.0, 8.0)),
            Node::new((7.0, 0.4), (6.6, 5.0), (7.0, 0.4)),
            Node::corner(mouth),
            Node::corner(TIP),
            Node::corner(second),
            Node::new(shoulder, shoulder, shoulder + (-3.2, 6.5)),
            Node::new(under, under + (-5.0, 0.4), under),
            Node::corner((under.x, deep)),
            Node::corner((0.0, deep)),
        ],
        closed: true,
    };
    let seams = vec![seam_at(&outline, (0.0, 20.0)), seam_at(&outline, (shoulder.x - 1.6, shoulder.y + 9.0))];
    Base { piece: Piece { outline, inner: vec![] }, seams }
}

/// The back that goes with it, its side seam as long as the front's.
pub fn back(deep: f64, dart: bool) -> Base {
    let side = front(deep).piece.outline.nodes[6].p.y;
    let mut nodes = vec![Node::new((0.0, 1.8), (0.0, 1.8), (4.0, 1.8)), Node::new((7.0, 0.0), (6.0, 1.6), (7.0, 0.0))];
    if dart {
        nodes.extend([(11.0, 1.2), (11.4, 9.0), (12.4, 1.6)].map(Node::corner));
    }
    let shoulder = Point::new(20.0, 4.0);
    let under = Point::new(24.0, side);
    nodes.extend([
        Node::new(shoulder, shoulder, (17.6, 10.0)),
        Node::new(under, (20.0, side + 0.3), under),
        Node::corner((24.0, deep)),
        Node::corner((0.0, deep)),
    ]);
    let outline = Line { nodes, closed: true };
    let seams = vec![seam_at(&outline, (0.0, 20.0)), seam_at(&outline, (18.0, 12.0))];
    Base { piece: Piece { outline, inner: vec![] }, seams }
}

pub fn bodice(deep: f64, dart: bool) -> Input {
    Input { lengths: vec![], pieces: vec![front(deep), back(deep, dart)] }
}

/// A quarter of a skirt with one or two darts at the waist. Its seams are the waist and the centre, or for
/// culottes the centre alone.
pub fn skirt(darts: usize) -> Base {
    let mut nodes = vec![Node::corner((0.0, 60.0)), Node::corner((0.0, 1.0))];
    let mut x = 7.0;
    for _ in 0..darts {
        nodes.extend([(x, 0.8), (x + 1.2, 12.0), (x + 2.4, 0.8)].map(Node::corner));
        x += 6.0;
    }
    nodes.extend([
        Node::new((22.0, 0.0), (22.0, 0.0), (23.5, 7.0)),
        Node { smooth: true, ..Node::new((25.0, 20.0), (25.0, 14.0), (25.0, 20.0)) },
        Node::corner((25.0, 60.0)),
    ]);
    let outline = Line { nodes, closed: true };
    let seams = vec![seam_at(&outline, (3.0, 0.9)), seam_at(&outline, (0.0, 30.0))];
    Base { piece: Piece { outline, inner: vec![] }, seams }
}

/// A short sleeve whose seams come in towards the hem, which sags. Its seam is the hem.
pub fn sleeve() -> Base {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 14.0), (0.0, 14.0), (6.0, 13.0)),
            Node { smooth: true, ..Node::new((16.0, 0.0), (10.0, 0.0), (22.0, 0.0)) },
            Node::new((32.0, 14.0), (26.0, 13.0), (32.0, 14.0)),
            Node::new((30.0, 30.0), (30.0, 30.0), (22.0, 31.5)),
            Node::new((2.0, 30.0), (10.0, 31.5), (2.0, 30.0)),
        ],
        closed: true,
    };
    let seams = vec![seam_at(&outline, (16.0, 31.0))];
    Base { piece: Piece { outline, inner: vec![] }, seams }
}

/// `base` turned, its outline run the other way, or both.
pub fn others(base: &Base) -> Vec<Base> {
    let of = |by: Affine, back: bool| {
        let l = base.piece.outline.turned(by);
        let outline = if back { schnitt_kern::shape::backwards(&l) } else { l };
        let old = seams(&base.piece.outline);
        let seam = |i: &usize| {
            let p = by * schnitt_kern::measure::place_on(&base.piece.outline, &old[*i], 0.4 * old[*i].length);
            seam_at(&outline, (p.x, p.y))
        };
        let seams = base.seams.iter().map(seam).collect();
        Base { piece: Piece { outline, inner: vec![] }, seams }
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 5.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.2)].into_iter().flat_map(|by| [of(by, false), of(by, true)]).collect()
}

pub fn centre_only(base: Base) -> Base {
    Base { seams: vec![base.seams[1]], ..base }
}

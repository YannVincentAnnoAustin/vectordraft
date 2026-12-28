//! Invented shapes for the tests of pieces laid together: a front, a back and a sleeve.

#![allow(clippy::unwrap_used, dead_code)]

use kurbo::{Affine, Point};
use schnitt_kern::lay_on::{Body, Joint, Key, Made, Measures, Sleeve, SleeveError, SleeveHalf, WholeSleeve, sleeve};
use schnitt_kern::measure::length;
use schnitt_kern::shape::backwards;
use schnitt_kern::{Line, Node, Piece};

/// A piece with the points marked on it: for a body neck, shoulder, notch, underarm, hem; for a sleeve
/// top, notches, underarms, hems.
#[derive(Clone)]
pub struct Marked {
    pub piece: Piece,
    pub at: Vec<Point>,
    pub dart: Option<Point>,
}

impl Marked {
    pub fn turned(&self, by: Affine, back: bool) -> Self {
        let line = self.piece.outline.turned(by);
        let outline = if back { backwards(&line) } else { line };
        let inner = self.piece.inner.iter().map(|l| l.turned(by)).collect();
        Self { piece: Piece { outline, inner }, at: self.at.iter().map(|p| by * *p).collect(), dart: self.dart.map(|p| by * p) }
    }

    pub fn body(&self) -> Body<'_> {
        let [neck, shoulder, notch, underarm, hem] = self.at[..].try_into().unwrap();
        Body { piece: &self.piece, neck, shoulder, notch, underarm, hem, dart: self.dart }
    }

    pub fn sleeve(&self) -> Sleeve<'_> {
        Sleeve::Whole(self.whole())
    }

    pub fn whole(&self) -> WholeSleeve<'_> {
        let [top, a, b, c, d, e, f] = self.at[..].try_into().unwrap();
        WholeSleeve { piece: &self.piece, top, notches: [a, b], underarms: [c, d], hems: [e, f], middle: None }
    }

    pub fn half(&self) -> SleeveHalf<'_> {
        let [top, hem, notch, underarm, hem_under] = self.at[..].try_into().unwrap();
        SleeveHalf { piece: &self.piece, top, hem, notch, underarm, hem_under }
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// The armhole of the front from the shoulder to the side, and that of the back.
fn armholes() -> [Vec<Node>; 2] {
    let front = vec![
        Node::new((19.5, 4.5), (19.5, 4.5), (18.4, 8.5)),
        Node { smooth: true, ..Node::new((17.9, 14.5), (17.9, 11.5), (17.9, 18.6)) },
        Node::new((23.5, 21.0), (20.2, 21.0), (23.5, 21.0)),
    ];
    let back = vec![
        Node::new((39.8, 3.2), (39.8, 3.2), (41.0, 7.2)),
        Node { smooth: true, ..Node::new((41.4, 14.2), (41.4, 10.4), (41.4, 18.4)) },
        Node::new((35.3, 21.0), (38.5, 21.0), (35.3, 21.0)),
    ];
    [front, back]
}

/// The sleeve that is set into them.
fn set_in(dart: bool) -> schnitt_kern::sleeve::Sleeve {
    let [front, back] = armholes().map(|nodes| Line { nodes, closed: false });
    schnitt_kern::sleeve::sleeve(&front, &back, &schnitt_kern::sleeve::Measures { length: 58.0, dart, ..Default::default() }).unwrap()
}

pub fn front() -> Marked {
    let [hole, _] = armholes();
    let nodes = vec![
        Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
        Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
        hole[0],
        hole[1],
        Node { h_out: p(23.3, 25.0), ..hole[2] },
        Node { smooth: true, ..Node::new((22.5, 38.0), (22.5, 32.0), (22.5, 45.0)) },
        Node::new((24.5, 60.0), (24.5, 54.0), (24.5, 60.0)),
        Node::corner((0.0, 60.0)),
    ];
    let inner = vec![Line::polyline([p(0.0, 38.0), p(22.5, 38.0)]), Line::polyline([p(9.0, 3.0), p(12.0, 14.0)])];
    let at = vec![p(7.0, 0.0), p(19.5, 4.5), set_in(false).on_front, p(23.5, 21.0), p(24.5, 60.0)];
    Marked { piece: Piece { outline: Line { nodes, closed: true }, inner }, at, dart: None }
}

/// The same with a dart from the hem up to the bust.
pub fn front_with_dart() -> Marked {
    let mut made = front();
    let nodes = &mut made.piece.outline.nodes;
    nodes.splice(7..7, [Node::corner((14.5, 60.0)), Node::corner((10.5, 24.0)), Node::corner((6.5, 60.0))]);
    made.dart = Some(p(10.5, 24.0));
    made
}

/// Its centre is on the right, as backs are drawn beside their fronts.
pub fn back() -> Marked {
    let [_, hole] = armholes();
    let nodes = vec![
        Node::new((60.0, 1.5), (60.0, 1.5), (56.0, 1.5)),
        Node::new((52.6, -1.0), (53.0, 0.6), (52.6, -1.0)),
        hole[0],
        hole[1],
        Node { h_out: p(35.5, 25.0), ..hole[2] },
        Node { smooth: true, ..Node::new((36.3, 38.0), (36.3, 32.0), (36.3, 45.0)) },
        Node::new((34.3, 60.0), (34.3, 54.0), (34.3, 60.0)),
        Node::corner((60.0, 60.0)),
    ];
    let at = vec![p(52.6, -1.0), p(39.8, 3.2), set_in(false).on_back, p(35.3, 21.0), p(34.3, 60.0)];
    let inner = vec![Line::polyline([p(60.0, 38.0), p(36.3, 38.0)])];
    Marked { piece: Piece { outline: Line { nodes, closed: true }, inner }, at, dart: None }
}

/// The set-in sleeve that belongs to the two armholes; its marks are theirs, too.
pub fn arm() -> Marked {
    drawn_arm(false)
}

/// A short one.
pub fn short_arm() -> Marked {
    let nodes = vec![
        Node { smooth: true, ..Node::new((117.5, 1.5), (112.6, 1.5), (121.9, 1.5)) },
        Node { smooth: true, ..Node::new((125.8, 9.8), (124.2, 6.6), (127.6, 13.4)) },
        Node::new((133.5, 16.0), (130.2, 16.0), (133.5, 16.0)),
        Node::corner((132.0, 31.0)),
        Node::corner((103.0, 31.0)),
        Node::new((101.5, 16.0), (101.5, 16.0), (104.1, 16.0)),
        Node { smooth: true, ..Node::new((107.0, 11.9), (106.0, 14.4), (109.4, 5.9)) },
    ];
    let at = vec![p(117.5, 1.5), p(107.0, 11.9), p(125.8, 9.8), p(101.5, 16.0), p(133.5, 16.0), p(103.0, 31.0), p(132.0, 31.0)];
    let inner = vec![Line::polyline([p(117.5, 3.0), p(117.5, 29.0)])];
    Marked { piece: Piece { outline: Line { nodes, closed: true }, inner }, at, dart: None }
}

/// The same with a dart from the hem to the elbow.
pub fn arm_with_dart() -> Marked {
    drawn_arm(true)
}

fn drawn_arm(dart: bool) -> Marked {
    let made = set_in(dart);
    let mark = |name: &str| made.marks.iter().find(|m| m.name == name).unwrap().at;
    let ends = |far: f64| {
        // The corners under the arm and at the hem on one side.
        let mut nodes: Vec<Point> = made.piece.outline.nodes.iter().map(|n| n.p).collect();
        nodes.sort_by(|a, b| (far * b.x).total_cmp(&(far * a.x)));
        let low = |p: &&Point| p.y > 50.0;
        (nodes[0], *nodes.iter().find(low).unwrap())
    };
    let ((under_f, hem_f), (under_b, hem_b)) = (ends(-1.0), ends(1.0));
    let at = vec![mark("Schulter"), mark("Äe"), mark("h.Äe"), under_f, under_b, hem_f, hem_b];
    Marked { piece: made.piece, at, dart: None }.turned(Affine::translate((110.0, 0.0)), false)
}

/// The pieces as they are, slanted, and each turned over or run the other way.
pub fn all_ways(f: &Marked) -> Vec<[Marked; 3]> {
    let (b, a) = (back(), arm());
    let flip = Affine::FLIP_X;
    let same = Affine::IDENTITY;
    vec![
        [f.clone(), b.clone(), a.clone()],
        [f.turned(same, true), b.turned(flip, false), a.turned(flip, true)],
        [f.turned(flip, true), b.turned(Affine::rotate(0.3), true), a.turned(Affine::rotate(1.4), false)],
    ]
}

/// What the back's shoulder is longer than the front's, raised as `m` says.
pub fn shoulders(m: &Measures) -> f64 {
    let raise = m.get(Key::Raise);
    let long = |at: &[Point]| at[0].distance(at[1]).hypot(raise);
    long(&back().at) - long(&front().at)
}

pub fn made(m: &Measures) -> Result<Made, SleeveError> {
    sleeve(&front().body(), &back().body(), Some(&arm().sleeve()), m)
}

/// What every sleeve has to keep: seams that are sewn together are as long as each other except for what
/// the shoulders differed by, both lie on the edges of their pieces, and no piece crosses itself.
pub fn holds(made: &Made, m: &Measures) {
    let (what, shoulders) = (m.kind, shoulders(m));
    assert!(!made.sewn.is_empty(), "{what:?}");
    for s in &made.sewn {
        let ease = s.ease();
        let allowed = matches!(s.joint, Joint::UpperArm | Joint::Shoulder) && (ease - shoulders).abs() < 1e-5;
        assert!(ease.abs() < 1e-5 || allowed, "{what:?} {:?}: {:?}", s.joint, s.lengths());
        for (part, line) in [&s.first, &s.second] {
            let outline = &made.parts[*part].piece.outline;
            for c in line.iter_segments() {
                for t in [0.0, 0.3, 0.7, 1.0] {
                    let q = kurbo::ParamCurve::eval(&c, t);
                    let off = outline.nearest(q).unwrap().distance;
                    assert!(off < 1e-5, "{what:?} {:?} {:?}: {q:?} is {off} off", s.joint, made.parts[*part].role);
                }
            }
        }
    }
    for part in &made.parts {
        let outline = &part.piece.outline;
        assert!(!schnitt_kern::shape::crosses_itself(outline), "{what:?} {:?}", part.role);
        assert!(schnitt_kern::overlap::overlaps(outline).is_empty(), "{what:?} {:?}", part.role);
        assert!(outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite()));
        assert_eq!(part.marks.len(), part.notches.len(), "{what:?} {:?}", part.role);
        assert!(length(outline) > 20.0);
    }
}

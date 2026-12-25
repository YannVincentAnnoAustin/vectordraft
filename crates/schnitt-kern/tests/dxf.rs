//! Pieces as a DXF file: read back here by the rules of the format, the measures are the piece's.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Point, Shape as _};
use schnitt_kern::dxf::{Part, fold_of, write};
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::unfold::unfold;
use schnitt_kern::{Line, Piece, sample};

/// An entity: its name and its pairs.
type Entity = (String, Vec<(u16, String)>);

struct Block {
    name: String,
    inside: Vec<Entity>,
}

fn read(text: &str) -> (Vec<Block>, Vec<Entity>) {
    let lines: Vec<&str> = text.split("\r\n").collect();
    assert_eq!(lines.last(), Some(&""));
    let mut all: Vec<Entity> = vec![];
    for pair in lines[..lines.len() - 1].chunks(2) {
        let (code, value) = (pair[0].trim().parse::<u16>().unwrap(), pair[1].to_owned());
        match all.last_mut() {
            Some((_, pairs)) if code != 0 => pairs.push((code, value)),
            _ => all.push((value, vec![])),
        }
    }
    assert_eq!(all.last().unwrap().0, "EOF");
    let (mut blocks, mut entities) = (vec![], vec![]);
    let mut section = String::new();
    let mut open: Option<Block> = None;
    for e in all {
        match e.0.as_str() {
            "SECTION" => section = get(&e, 2).to_owned(),
            "BLOCK" => open = Some(Block { name: get(&e, 2).to_owned(), inside: vec![] }),
            "ENDBLK" => blocks.extend(open.take()),
            _ if section == "BLOCKS" => open.iter_mut().for_each(|b| b.inside.push(e.clone())),
            _ if section == "ENTITIES" => entities.push(e),
            _ => {}
        }
    }
    (blocks, entities)
}

fn get(e: &Entity, code: u16) -> &str {
    e.1.iter().find(|(c, _)| *c == code).map_or("", |(_, v)| v.as_str())
}

fn at(e: &Entity, x: u16) -> Point {
    Point::new(get(e, x).parse().unwrap(), get(e, x + 10).parse().unwrap())
}

impl Block {
    /// The polylines on a layer, closed or not, in millimetres.
    fn lines(&self, layer: u8) -> Vec<Line> {
        let mut out: Vec<Line> = vec![];
        for e in &self.inside {
            match e.0.as_str() {
                "POLYLINE" if get(e, 8) == layer.to_string() => out.push(Line { nodes: vec![], closed: get(e, 70) == "1" }),
                "VERTEX" if get(e, 8) == layer.to_string() => out.last_mut().unwrap().nodes.push(schnitt_kern::Node::corner(at(e, 10))),
                _ => {}
            }
        }
        out
    }

    fn points(&self, layer: u8) -> Vec<Point> {
        self.inside.iter().filter(|e| e.0 == "POINT" && get(e, 8) == layer.to_string()).map(|e| at(e, 10)).collect()
    }

    fn says(&self, text: &str) -> bool {
        self.inside.iter().any(|e| e.0 == "TEXT" && get(e, 1) == text)
    }
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

fn front() -> Part {
    let piece = sample::front().0;
    let armhole = piece.outline.segment(5).unwrap().eval(0.4);
    Part {
        name: "Vorderteil Größe „M“".into(),
        size: "M".into(),
        count: 2,
        note: "Länge prüfen\nzweite Zeile".into(),
        edge: piece.outline,
        notches: vec![armhole, Point::new(0.0, 20.0)],
        grain: Some([Point::new(4.0, 12.0), Point::new(4.0, 40.0)]),
        inner: piece.inner,
        ..Part::default()
    }
}

#[test]
fn the_edge_has_the_measures_of_the_piece_and_is_not_mirrored() {
    let part = front();
    let (blocks, entities) = read(&write("Kleid", std::slice::from_ref(&part)));
    assert_eq!((blocks.len(), entities.iter().filter(|e| e.0 == "INSERT").count()), (1, 1));
    let edges = blocks[0].lines(1);
    assert!(edges.len() == 1 && edges[0].closed);
    near(length(&edges[0]), 10.0 * length(&part.edge), 0.1);
    near(area(&edges[0]), 100.0 * area(&part.edge), 10.0);
    // y points up there: the same way round for the eye is the other way round in numbers.
    assert!(edges[0].signed_area() * part.edge.signed_area() < 0.0);
    // The centre front is on the left, the shoulder at the top.
    let there = |x: f64, y: f64| Point::new(10.0 * x, 10.0 * (43.0 - y));
    for (x, y) in [(0.0, 8.0), (7.0, 0.0), (10.5, 25.0), (0.0, 43.0)] {
        assert!(edges[0].nodes.iter().any(|n| n.p.distance(there(x, y)) < 1e-3), "{x} {y}");
    }
    // No place of the curves is farther than 0.05 mm from the straight lines.
    let far = part.edge.iter_segments().flat_map(|c| (0..=500).map(move |k| c.eval(f64::from(k) / 500.0)));
    let far = far.map(|p| edges[0].nearest(there(p.x, p.y)).unwrap().distance).fold(0.0, f64::max);
    assert!(far < 0.05, "{far} mm");
}

#[test]
fn every_point_says_what_it_is_and_notches_lie_on_points() {
    let mut part = front();
    // A circle of 6 mm is a hole to be drilled.
    let circle = kurbo::Circle::new((5.0, 30.0), 0.3).to_path(1e-4);
    let mut nodes: Vec<schnitt_kern::Node> = vec![];
    for s in circle.segments() {
        let c = s.to_cubic();
        nodes.push(schnitt_kern::Node::new(c.p0, c.p0, c.p1));
        nodes.push(schnitt_kern::Node::new(c.p3, c.p2, c.p3));
    }
    part.inner.push(Line { nodes, closed: true }.without_doubles());
    let (blocks, entities) = read(&write("Kleid", std::slice::from_ref(&part)));
    let b = &blocks[0];
    let edge = &b.lines(1)[0];
    let (turns, curves, notches) = (b.points(2), b.points(3), b.points(4));
    let on = |all: &[Point], p: Point| all.iter().any(|q| q.distance(p) < 1e-9);
    assert_eq!(turns.len(), part.edge.nodes.len(), "every corner turns");
    assert!(curves.len() > 10);
    assert_eq!(notches.len(), 2);
    for n in &notches {
        assert!(edge.nodes.iter().any(|v| v.p.distance(*n) < 1e-9), "{n:?}");
    }
    // Only the notch on the straight centre front is neither.
    let neither: Vec<_> = edge.nodes.iter().filter(|n| !on(&turns, n.p) && !on(&curves, n.p)).collect();
    assert!(neither.len() == 1 && neither[0].p.distance(Point::new(0.0, 230.0)) < 1e-6, "{neither:?}");
    assert_eq!(b.lines(8).len(), 3);
    assert_eq!((b.lines(14).len(), b.points(13).len()), (0, 1));
    assert!(b.points(13)[0].distance(Point::new(50.0, 130.0)) < 1e-3);
    let grain = b.inside.iter().find(|e| e.0 == "LINE").unwrap();
    assert_eq!(get(grain, 8), "7");
    near(at(grain, 10).distance(at(grain, 11)), 280.0, 1e-3);
    // Umlauts are written out, and nothing else is in the file.
    assert!(b.says("Piece Name: Vorderteil Groesse \"M\"") && b.says("Quantity: 2") && b.says("Size: M"));
    assert!(b.says("Annotation: Laenge pruefen zweite Zeile"));
    assert!(entities.iter().any(|e| get(e, 1) == "Style Name: Kleid"));
    assert!(entities.iter().any(|e| get(e, 1) == "Units: METRIC"));
    assert!(write("Kleid", &[part]).is_ascii());
}

/// A curve that goes on without a corner stays a curve there; where it becomes a straight line it turns.
#[test]
fn a_smooth_joint_is_a_curve_only_between_curves() {
    let node = |p: (f64, f64), i: (f64, f64), o: (f64, f64)| schnitt_kern::Node { smooth: true, ..schnitt_kern::Node::new(p, i, o) };
    let edge = Line {
        nodes: vec![
            schnitt_kern::Node::corner((0.0, 0.0)),
            node((10.0, 0.0), (10.0, 0.0), (13.0, 0.0)),
            node((18.0, 4.0), (16.0, 2.0), (20.0, 6.0)),
            schnitt_kern::Node::new((22.0, 14.0), (22.0, 10.0), (22.0, 14.0)),
            schnitt_kern::Node::corner((11.0, 14.0)),
            schnitt_kern::Node::corner((0.0, 14.0)),
        ],
        closed: true,
    };
    let (blocks, _) = read(&write("", &[Part { edge, ..Part::default() }]));
    let (turns, curves) = (blocks[0].points(2), blocks[0].points(3));
    let on = |all: &[Point], x: f64, y: f64| all.iter().any(|q| q.distance(Point::new(10.0 * x, 10.0 * (14.0 - y))) < 1e-3);
    assert!(on(&turns, 10.0, 0.0) && !on(&turns, 18.0, 4.0) && on(&curves, 18.0, 4.0));
    assert!(!on(&turns, 11.0, 14.0) && !on(&curves, 11.0, 14.0) && on(&turns, 0.0, 14.0));
}

/// Two pieces keep their distance, each has a block, and equal names are told apart.
#[test]
fn pieces_lie_as_they_did_and_have_blocks_of_their_own() {
    let mut right = front();
    let by = kurbo::Affine::translate((30.0, 5.0));
    right.edge = right.edge.turned(by);
    right.sewing = Some(front().edge.turned(by));
    right.notches.clear();
    let (blocks, _) = read(&write("", &[front(), right]));
    assert_ne!(blocks[0].name, blocks[1].name);
    let left =
        |b: &Block| b.lines(1)[0].nodes.iter().map(|n| n.p).fold(Point::new(f64::MAX, f64::MAX), |a, p| Point::new(a.x.min(p.x), a.y.min(p.y)));
    near((left(&blocks[1]) - left(&blocks[0])).x, 300.0, 1e-3);
    near((left(&blocks[1]) - left(&blocks[0])).y, -50.0, 1e-3);
    assert_eq!(blocks[1].lines(14).len(), 1);
}

/// The fold is the straight seam without width, or the one along the grain line; else it is not guessed.
#[test]
fn the_fold_is_found_only_when_there_is_no_doubt() {
    let piece = Piece { outline: sample::front().0.outline, inner: vec![] };
    let all = seams(&piece.outline);
    let fold = all.iter().position(|s| s.start.x == 0.0 && s.end.x == 0.0).unwrap();
    let hem = all.iter().position(|s| s.start.y == 43.0 && s.end.y == 43.0).unwrap();
    let mut widths: Vec<f64> = schnitt_kern::allowance::keep::first(&piece.outline).iter().map(|g| g.width).collect();
    let grain = Some([Point::new(4.0, 12.0), Point::new(4.0, 40.0)]);
    // Without a width of 0 but at the dart, only the grain line tells.
    assert_eq!(fold_of(&piece, Some(&widths), None), None);
    assert_eq!(fold_of(&piece, Some(&widths), grain), Some(fold));
    assert_eq!(fold_of(&piece, None, grain), Some(fold));
    widths[hem] = 0.0;
    assert_eq!(fold_of(&piece, Some(&widths), grain), Some(hem), "the only one that was given none");
    widths[fold] = 0.0;
    assert_eq!(fold_of(&piece, Some(&widths), None), None);
    assert_eq!(fold_of(&piece, Some(&widths), grain), Some(fold));
    // Two edges along the grain line: no guess.
    let strip = Piece { outline: Line::polygon([(0.0, 0.0), (5.0, 0.0), (5.0, 30.0), (0.0, 30.0)]), inner: vec![] };
    assert_eq!(fold_of(&strip, None, Some([Point::new(2.0, 5.0), Point::new(2.0, 25.0)])), None);
    assert!(unfold(&piece, fold).is_ok());
}

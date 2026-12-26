//! Points that lie on each other, as other programs write them.

#![allow(clippy::unwrap_used)]

use kurbo::Point;
use schnitt_kern::measure::{area, seams};
use schnitt_kern::{Line, Node, sample};

#[test]
fn points_on_each_other_are_one() {
    let (p, _) = sample::front();
    for gap in [0.0, 1e-5, 1e-4, 1e-3] {
        for i in 0..p.outline.nodes.len() {
            let mut line = p.outline.clone();
            let n = line.nodes[i];
            line.nodes[i] = Node { h_out: n.p, ..n };
            line.nodes.insert(
                i + 1,
                Node {
                    p: n.p + (gap, 0.0),
                    h_in: n.p + (gap, 0.0),
                    h_out: if n.h_out == n.p { n.p + (gap, 0.0) } else { n.h_out },
                    smooth: false,
                    divides: false,
                },
            );
            let one = line.without_doubles();
            assert_eq!(one.nodes.len(), p.outline.nodes.len(), "{i} {gap}");
            assert_eq!(seams(&one).len(), seams(&p.outline).len(), "{i} {gap}");
            assert!((area(&one) - area(&p.outline)).abs() < 0.05);
            assert!(one.nodes.iter().zip(&p.outline.nodes).filter(|(a, b)| a.p.distance(b.p) > 0.0011).count() == 0);
        }
    }
}

#[test]
fn a_short_edge_that_is_meant_stays() {
    let line = Line::polygon([Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 0.01), Point::new(0.0, 8.0)]);
    assert_eq!(line.clone().without_doubles(), line);
}

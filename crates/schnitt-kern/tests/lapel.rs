//! The lapel collar, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::lapel::{Collar, LapelError, Measures, Shape, back, lapel};
use schnitt_kern::measure::{length, seam_line, seams, segment_length};
use schnitt_kern::shape::{backwards, crosses_itself, inside};
use schnitt_kern::{Line, Node, Piece};

fn front() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
            Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
            Node::new((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
            Node::new((23.0, 21.0), (17.0, 20.0), (23.0, 21.0)),
            Node::corner((22.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![] }
}

fn behind() -> Piece {
    let outline = Line {
        nodes: vec![
            Node::new((0.0, 2.0), (0.0, 2.0), (4.0, 2.0)),
            Node::new((7.0, 0.0), (6.4, 1.6), (7.0, 0.0)),
            Node::corner((19.0, 4.0)),
            Node::corner((23.0, 21.0)),
            Node::corner((22.0, 43.0)),
            Node::corner((0.0, 43.0)),
        ],
        closed: true,
    };
    Piece { outline, inner: vec![] }
}

/// The piece as it is, the other way round, turned over and slanted a little.
fn others(piece: &Piece) -> Vec<Piece> {
    let of = |by: Affine, back: bool| {
        let l = piece.outline.turned(by);
        Piece { outline: if back { backwards(&l) } else { l }, inner: vec![] }
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.2)].into_iter().flat_map(|by| [of(by, false), of(by, true)]).collect()
}

fn long_seam(piece: &Piece, long: f64) -> usize {
    seams(&piece.outline).iter().position(|s| (s.length - long).abs() < 1e-6).unwrap()
}

/// The seam of the collar from its centre back to its front end.
fn sewn(c: &Collar, ends: Point) -> f64 {
    let all = seams(&c.outline);
    let n = all.len();
    let i = all.iter().position(|s| c.at_shoulder.distance(seam_line(&c.outline, s).nearest(c.at_shoulder).unwrap().p) < 1e-6).unwrap();
    // The neck and the gorge, whichever way it runs.
    let gorge = [(i + 1) % n, (i + n - 1) % n].into_iter().find(|k| all[*k].start.distance(ends) < 1e-6 || all[*k].end.distance(ends) < 1e-6);
    all[i].length + all[gorge.unwrap()].length
}

#[test]
fn the_collar_is_as_long_as_the_necks_whatever_way_the_piece_lies() {
    let neck = back(&behind(), 0, 0.0).unwrap().neck;
    for piece in others(&front()) {
        for shape in Shape::ALL {
            for (gorge, round) in [(4.0, 0.0), (6.0, 0.0), (6.0, 1.5)] {
                let m = Measures { shape, gorge, round, ..Measures::default() };
                let made = lapel(&piece, long_seam(&piece, 35.0), 18.0, neck, &m).unwrap();
                for collar in [&made.under, &made.upper] {
                    let long = sewn(collar, made.ends);
                    assert!((long - neck - made.neck).abs() < 1e-5, "{shape:?} {gorge}: {long} {neck} {}", made.neck);
                }
                assert_eq!(made.segments.len(), made.outline.segments());
                // The rest of the piece is as it was, on the same segments.
                for (i, from) in made.segments.iter().enumerate() {
                    let c = made.outline.segment(i).unwrap();
                    let lies = piece.outline.nearest(kurbo::ParamCurve::eval(&c, 0.5)).unwrap();
                    if lies.distance < 1e-6 {
                        assert_eq!(Some(lies.seg), *from);
                    }
                }
                let f = made.facing.unwrap();
                assert_eq!(f.segments.len(), f.piece.outline.segments());
                assert!(!crosses_itself(&f.piece.outline));
            }
        }
    }
}

#[test]
fn every_measure_is_the_one_typed() {
    for shape in Shape::ALL {
        let piece = front();
        let m = Measures { shape, gorge: 6.0, width: 8.0, ..Measures::default() };
        let made = lapel(&piece, 5, 18.0, 9.0, &m).unwrap();
        let has = |line: &Line, p: Point| line.nodes.iter().any(|n| n.p.distance(p) < 1e-6);
        // The front goes on 2 cm past its centre front.
        assert!(has(&made.outline, Point::new(-2.0, 43.0)) && has(&made.outline, Point::new(-2.0, 26.0)), "{:?}", made.outline);
        let (from, to) = (made.roll.nodes[0].p, made.roll.nodes[1].p);
        let square = |p: Point| ((p - from).cross(to - from) / (to - from).hypot()).abs();
        let out = made.outline.nodes.iter().filter(|n| n.p.y < 26.0 && n.p.x < -2.0).map(|n| square(n.p)).fold(0.0, f64::max);
        assert!((out - 8.0).abs() < 1e-6, "{out}");
        // Stand and collar at the centre back, and what the upper collar has more.
        for (collar, more) in [(&made.under, 0.0), (&made.upper, m.roll)] {
            let fold = collar.roll.nodes[1].p;
            let on = seams(&collar.outline).into_iter().find(|s| (s.length - 6.5 - more).abs() < 1e-6).unwrap();
            let (a, b) = (fold.distance(on.start), fold.distance(on.end));
            assert!((a.min(b) - 2.5).abs() < 1e-6 && (a.max(b) - 4.0 - more).abs() < 1e-6, "{a} {b}");
            assert!(inside(&collar.outline.to_path(), collar.middle));
        }
        assert!(length(&made.upper.outline) > length(&made.under.outline));
        // The first button is where the lapel begins, all of them 8 cm apart.
        assert_eq!((made.crosses.len(), made.holes.len()), (4, 2));
    }
}

#[test]
fn a_wider_neck_takes_the_same_off_both_shoulders() {
    for piece in others(&behind()) {
        let seam = seams(&piece.outline).iter().position(|s| (7.0..8.0).contains(&s.length)).unwrap();
        let was = back(&piece, seam, 0.0).unwrap();
        assert_eq!(was.outline, piece.outline);
        let made = back(&piece, seam, 1.0).unwrap();
        assert!(made.neck > was.neck + 0.3, "{}", made.neck);
        let long = |l: &Line, seg: usize, from: &[Option<usize>]| -> f64 {
            (0..l.segments()).filter(|i| from[*i] == Some(seg)).map(|i| segment_length(l, i)).sum()
        };
        let own: Vec<_> = (0..piece.outline.segments()).map(Some).collect();
        let shoulder = (0..piece.outline.segments()).find(|i| (segment_length(&piece.outline, *i) - 160f64.sqrt()).abs() < 1e-6).unwrap();
        let centre = (0..piece.outline.segments()).find(|i| (segment_length(&piece.outline, *i) - 41.0).abs() < 1e-6).unwrap();
        for (seg, less) in [(shoulder, 1.0), (centre, 0.5)] {
            let (a, b) = (long(&piece.outline, seg, &own), long(&made.outline, seg, &made.segments));
            assert!((a - b - less).abs() < 1e-6, "{a} {b}");
        }
    }
    let made = lapel(&front(), 5, 18.0, 9.0, &Measures { wider: 1.0, ..Measures::default() }).unwrap();
    let shoulder = (0..made.outline.segments()).find(|i| made.segments[*i] == Some(1) && made.outline.segment(*i).unwrap().p3.x > 18.0).unwrap();
    assert!((segment_length(&made.outline, shoulder) - 160f64.sqrt() + 1.0).abs() < 1e-6);
}

#[test]
fn what_does_not_fit_is_refused_with_a_reason() {
    let usual = Measures::default();
    let of = |seam, at, m: Measures| lapel(&front(), seam, at, 9.0, &m).map(|_| ());
    assert_eq!(of(0, 3.0, usual), Err(LapelError::NotStraight));
    assert_eq!(of(5, 34.8, usual), Err(LapelError::NearEnd));
    assert_eq!(of(5, 0.0, Measures { width: 12.0, ..usual }), Err(LapelError::NoRoom));
    assert_eq!(of(5, 18.0, Measures { width: 2.0, ..usual }), Err(LapelError::NoSeam));
    assert_eq!(of(5, 18.0, Measures { wider: 13.0, ..usual }), Err(LapelError::ShortShoulder));
}

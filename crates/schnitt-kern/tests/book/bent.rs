//! Collars on a front whose centre bends at the chest and at the waist, as those for men do, and on one with a dart
//! still in its shoulder. The pieces are invented.

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

use super::bodies::{CENTRE, NECK, back, front};
use super::show;
use super::variants::{self, Way, click, laid, set, ways};

/// Where the centre bends.
const BENDS: [(f64, f64); 2] = [(0.8, 44.0), (0.5, 24.0)];

type Set = &'static [(&'static str, f64)];

fn jacket(bent: bool) -> [Piece; 2] {
    let [mut f, b] = [front(), back()].map(|mut p| {
        p.outline.nodes.iter_mut().filter(|n| n.p.y > 42.0).for_each(|n| *n = Node::corner((n.p.x, n.p.y + 26.0)));
        p
    });
    if bent {
        f.outline.nodes.extend(BENDS.map(Node::corner));
    }
    [f, b]
}

fn cases() -> Vec<(&'static str, Set)> {
    vec![
        ("lapel", &[]),
        ("lapelStand", &[]),
        ("lapel", &[("cut", 4.0)]),
        ("wideLapel", &[]),
        ("hollowLapel", &[]),
        ("shawl", &[]),
        ("doubleLapel", &[]),
        ("standingLapel", &[]),
        ("openFlap", &[]),
        ("notchedEdge", &[]),
        ("appliedLapel", &[]),
        ("mockLapel", &[]),
        ("spade", &[]),
        ("wideShawl", &[]),
        ("standOnFront", &[]),
        ("cutOnFront", &[]),
        ("hoodSide", &[]),
        ("yokeCollar", &[]),
    ]
}

fn made(key: &str, values: &[(&str, f64)], pieces: &[Piece; 2], way: Way) -> Result<(Input, Outcome), String> {
    let group = Group::of("collar").unwrap();
    let k = group.kind(key).unwrap();
    let count = k.asks.iter().filter(|a| a.least > 0).count();
    let given = pieces.each_ref().map(|p| laid(p, way));
    let taken = (0..count).map(|i| vec![click(i, &pieces[i], NECK, 0.5, way)]).collect();
    let input = variants::input(&given[..count], taken);
    let out = group.work(k, &set(k, values), &input)?;
    Ok((input, out))
}

fn outlines(o: &Outcome) -> impl Iterator<Item = &Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline))
}

/// Every collar and lapel comes out as on a straight centre, however the pieces lie: the pieces that don't touch the
/// edge are the same, and the others only bend along.
#[test]
fn a_centre_that_bends_takes_every_collar() {
    let mut bad = vec![];
    for (key, values) in cases() {
        let straight = made(key, values, &jacket(false), ways()[0]).unwrap().1;
        for (i, way) in ways().into_iter().enumerate() {
            if let Err(e) = made(key, values, &jacket(false), way) {
                bad.push(format!("{key} {values:?} {i} straight: {e}"));
            }
            let (input, out) = match made(key, values, &jacket(true), way) {
                Ok(all) => all,
                Err(e) => {
                    bad.push(format!("{key} {values:?} {i}: {e}"));
                    continue;
                }
            };
            if i == 0 {
                show::show(&format!("bent-{key}{}", values.len()), &input, &out);
            }
            let areas = |o: &Outcome| outlines(o).map(area).collect::<Vec<_>>();
            let (a, b) = (areas(&straight), areas(&out));
            // The front loses less than what lies between the straight centre and the bent one.
            if a.len() != b.len() || a.iter().zip(&b).any(|(a, b)| (a - b).abs() > 60.0) {
                bad.push(format!("{key} {i}: {a:?} {b:?}"));
            }
            if outlines(&out).any(crosses_itself) {
                bad.push(format!("{key} {i} crosses itself"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The edge of a lapel runs beside the bent centre at the same distance all the way down.
#[test]
fn the_edge_runs_beside_the_bent_centre() {
    let (_, out) = made("lapel", &[], &jacket(true), ways()[0]).unwrap();
    let edge = out.changes.iter().find(|c| c.piece == 0).unwrap().outline.clone().unwrap();
    let past = |x: f64, y: f64| edge.nearest(Point::new(x, y)).unwrap().distance;
    let [waist, chest] = BENDS;
    let foot = (0.0, 69.0);
    let at = [0.2, 0.5, 0.8].map(|t| past(waist.0 + (foot.0 - waist.0) * t, waist.1 + (foot.1 - waist.1) * t));
    assert!(chest.1 < waist.1 && at.iter().all(|d| (d - at[0]).abs() < 0.1 && *d > 1.0), "{at:?}");
}

/// A facing in one with the front can't be folded over along a bend.
#[test]
fn a_fold_along_a_bent_centre_is_told() {
    let group = Group::of("details").unwrap();
    let kind = group.kind("frontEdge").unwrap();
    let pieces = jacket(true);
    let input = variants::input(&pieces[..1], vec![vec![click(0, &pieces[0], CENTRE, 0.5, ways()[0])]]);
    assert!(group.work(kind, &Values::default(), &input).is_ok());
    let told = ["slipOn", "spade", "openFlap"].into_iter().flat_map(|key| {
        let k = Group::of("collar").unwrap().kind(key).unwrap();
        let cut_on = k.field("facing").map(|_| made(key, &[("facing", 1.0)], &pieces, ways()[0]));
        cut_on.and_then(Result::err)
    });
    told.for_each(|e| assert!(e.contains("bends"), "{e}"));
}

/// A dart in the shoulder leaves a collar no room there: that is what it has to say.
#[test]
fn a_dart_in_the_shoulder_is_told() {
    let [mut f, b] = jacket(false);
    f.outline.nodes.splice(2..2, [(9.0, 0.7), (12.0, 26.0), (13.0, 2.0)].map(Node::corner));
    assert_eq!(seams(&f.outline).len(), 9);
    for way in [ways()[0], Way(Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]), false)] {
        for key in ["flounceCollar", "mockLapel", "appliedLapel", "yokeCollar"] {
            let told = made(key, &[], &[f.clone(), b.clone()], way).map(|_| ()).err().unwrap();
            assert!(told.contains("dart lies in the shoulder"), "{key}: {told}");
        }
    }
}

/// The band along the front edge bends with the centre: it covers the edge from the neck to the hem.
#[test]
fn a_band_goes_along_a_bent_centre() {
    let group = Group::of("details").unwrap();
    let k = group.kind("frontBand").unwrap();
    let band = |bent: bool, values: &[(&str, f64)], way: Way| {
        let [f, _] = jacket(bent);
        let input = variants::input(&[laid(&f, way)], vec![vec![click(0, &f, CENTRE, 0.5, way)]]);
        (group.work(k, &set(k, values), &input).unwrap(), input)
    };
    for (n, values) in [&[][..], &[("way", 1.0)], &[("round", 1.0)]].into_iter().enumerate() {
        for (i, way) in ways().into_iter().enumerate() {
            let ((straight, _), (bent, input)) = (band(false, values, way), band(true, values, way));
            if i == 0 {
                show::show(&format!("bent-band{n}"), &input, &bent);
            }
            let (a, b) = (&straight.parts[0], &bent.parts[0]);
            let wide = |p: &Part| seams(&p.outline).iter().map(|s| s.length).fold(0.0, f64::max);
            assert!(!crosses_itself(&b.outline) && (wide(a) - wide(b)).abs() < 1.0, "{n} {i}: {} {}", wide(a), wide(b));
            // Two layers with a seam in place of the fold.
            assert!(b.outline.nodes.len() > a.outline.nodes.len() && !bent.notes.is_empty(), "{n} {i}");
            let folded = |p: &Part| p.lines.iter().any(|l| l.look == Look::Fold);
            assert!(!folded(b), "{n} {i}");
        }
    }
}

/// Plackets that are folded along the centre need a straight one, and say what to do instead.
#[test]
fn a_placket_on_a_bent_centre_is_told() {
    let group = Group::of("details").unwrap();
    let [f, _] = jacket(true);
    let input = variants::input(&[f.clone()], vec![vec![click(0, &f, CENTRE, 0.5, ways()[0])]]);
    for key in ["hiddenPlacket", "neckSlit"] {
        let told = group.work(group.kind(key).unwrap(), &Values::default(), &input).map(|_| ()).unwrap_err();
        assert!(told.contains("bends") && told.contains("front band"), "{key}: {told}");
    }
}

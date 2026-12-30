//! Sizes by a table. The garments are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, ParamCurveDeriv, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{place_on, seam_line, seams, segment_length};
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
    let straight = Garment { table: 2.0, name: "waistcoat with a straight edge", ..waistcoat() };
    let jackets = [jacket(false), jacket(true), jacket_with_sleeve(), jacket_with_step()];
    let others = [shirt(), waistcoat(), straight, waistcoat_with_open_dart(), waistcoat_in_parts(), blouse()];
    others.into_iter().chain(jackets).collect()
}

/// The sizes of `g`, three smaller and four larger, each with its pieces in their order.
fn sizes(g: &Garment, input: &Input, more: &[(&str, f64)]) -> Vec<Vec<Part>> {
    let mut v = vec![("garment", g.table), ("smaller", 3.0), ("larger", 4.0)];
    v.extend(more);
    let made = work(input, &v).unwrap_or_else(|e| panic!("{}: {e}", g.name));
    assert_eq!(made.parts.len(), 7 * g.pieces.len());
    made.parts.chunks(g.pieces.len()).map(<[Part]>::to_vec).collect()
}

/// The segments of the seam of `line` that is nearest to `p`.
fn seam_at(line: &Line, p: Point) -> Vec<usize> {
    let far = |s: &schnitt_kern::measure::Seam| seam_line(line, s).nearest(p).unwrap().distance;
    let s = seams(line).into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    let n = line.nodes.len();
    (0..(s.to + n - s.from - 1) % n + 1).map(|k| (s.from + k) % n).collect()
}

fn long(line: &Line, segs: impl Iterator<Item = usize>) -> f64 {
    segs.map(|s| segment_length(line, s)).sum()
}

/// The length of what `p` has made of the segments `segs` of the piece it came from.
fn made_of(p: &Part, segs: &[usize]) -> f64 {
    let from = &p.from.as_ref().unwrap().1;
    assert_eq!(from.len(), p.outline.segments());
    long(&p.outline, (0..from.len()).filter(|k| from[*k].is_some_and(|s| segs.contains(&s))))
}

/// How much a line sways: what it turns to and fro beyond what it turns in all.
fn sways(line: &Line) -> f64 {
    let ways = line.iter_segments().flat_map(|c| (0..=32).map(move |k| c.deriv().eval(f64::from(k) / 32.0).to_vec2()));
    let ways: Vec<_> = ways.filter(|v| v.hypot() > 1e-6).collect();
    let turns: Vec<f64> = ways.windows(2).map(|w| w[0].cross(w[1]).atan2(w[0].dot(w[1]))).collect();
    turns.iter().map(|t| t.abs()).sum::<f64>() - turns.iter().sum::<f64>().abs()
}

const TURNS: [f64; 4] = [0.0, 90.0, 180.0, 74.0];

#[test]
fn seams_sewn_together_stay_equal_in_every_size() {
    for g in all() {
        let input = clicked(&g, Affine::IDENTITY, false);
        for (n, size) in sizes(&g, &input, &[]).iter().enumerate() {
            for (a, b) in &g.sewn {
                let sum = |all: &Seams, new: bool| -> f64 {
                    let one = |(i, p): &(usize, (f64, f64))| {
                        let line = &g.pieces[*i].0.outline;
                        let segs = seam_at(line, Point::from(*p));
                        if new { made_of(&size[*i], &segs) } else { long(line, segs.into_iter()) }
                    };
                    all.iter().map(one).sum()
                };
                let (was, now) = (sum(a, false) - sum(b, false), sum(a, true) - sum(b, true));
                assert!((was - now).abs() < 1e-3, "{} size {n}: {a:?} and {b:?} differ by {now}, not {was}", g.name);
            }
        }
    }
}

#[test]
fn outlines_stay_closed_and_get_no_bumps() {
    for g in all() {
        for size in sizes(&g, &clicked(&g, Affine::IDENTITY, false), &[]) {
            for (p, (old, _)) in size.iter().zip(&g.pieces) {
                assert!(p.outline.closed && !crosses_itself(&p.outline), "{} {}", g.name, p.name);
                assert!(p.notches.iter().all(|q| p.outline.nearest(*q).unwrap().distance < 0.01), "{} {}", g.name, p.name);
                let from = &p.from.as_ref().unwrap().1;
                for s in seams(&old.outline) {
                    let n = old.outline.nodes.len();
                    let segs: Vec<usize> = (0..(s.to + n - s.from - 1) % n + 1).map(|k| (s.from + k) % n).collect();
                    // Points put in between make more segments of one; they follow each other.
                    let own = |k: usize| from[k % from.len()].is_some_and(|f| segs.contains(&f));
                    let first = (0..from.len()).find(|k| own(*k) && !own(k + from.len() - 1)).unwrap();
                    let nodes = (first..).take_while(|k| own(*k)).map(|k| p.outline.nodes[k % from.len()]);
                    let mut nodes: Vec<_> = nodes.collect();
                    nodes.push(p.outline.nodes[(first + nodes.len()) % from.len()]);
                    let more = sways(&Line { nodes, closed: false }) - sways(&seam_line(&old.outline, &s));
                    assert!(more < 0.1, "{} {} sways {more} more from {:?}", g.name, p.name, old.outline.nodes[s.from].p);
                }
            }
        }
    }
}

#[test]
fn every_position_makes_the_same_sizes() {
    for g in all() {
        let plain = sizes(&g, &clicked(&g, Affine::IDENTITY, false), &[]);
        for (flip, back) in [(false, true), (true, false), (true, true), (false, false)] {
            for turn in TURNS {
                let by = Affine::rotate(turn.to_radians()) * if flip { Affine::FLIP_X } else { Affine::IDENTITY };
                let made = sizes(&g, &clicked(&g, by, back), &[]);
                for (a, b) in plain.iter().flatten().zip(made.iter().flatten()) {
                    let b_there = b.outline.turned(by.inverse());
                    let far = a.outline.nodes.iter().map(|n| b_there.nearest(n.p).unwrap().distance).fold(0.0, f64::max);
                    assert!(far < 1e-3, "{} {} {flip} {back} {turn}: {far}", g.name, a.name);
                    assert_eq!(a.name, b.name);
                    assert!(!crosses_itself(&b.outline));
                }
            }
        }
    }
}

/// Where the point of `old` at `p` went on `new`.
fn went(old: &Line, new: &Part, p: (f64, f64)) -> kurbo::Vec2 {
    let k = old.nodes.iter().position(|n| n.p == Point::from(p)).unwrap();
    let from = &new.from.as_ref().unwrap().1;
    let at = from.iter().position(|f| *f == Some(k)).unwrap();
    new.outline.nodes[at].p - Point::from(p)
}

#[test]
fn points_go_by_their_steps() {
    let g = waistcoat();
    let steps = [("neckAhead", 0.1), ("neckUp", 0.9), ("lessNeckUp", 0.3), ("backNeckUp", 0.6), ("sideChest", 0.7), ("hemDown", 1.1)];
    let made = sizes(&g, &clicked(&g, Affine::IDENTITY, false), &steps);
    let (front, back) = (&g.pieces[0].0.outline, &g.pieces[1].0.outline);
    let is = |v: kurbo::Vec2, x: f64, y: f64| assert!((v.x - x).abs() < 0.05 && (v.y - y).abs() < 0.05, "{v:?}, not {x} {y}");
    // One size smaller, and two larger.
    let (less, more) = (&made[2], &made[4]);
    is(went(front, &more[0], (13.0, 0.0)), -0.2, -1.8);
    is(went(front, &less[0], (13.0, 0.0)), 0.4, 0.3);
    is(went(back, &more[1], (0.0, 1.6)), 0.0, -1.2);
    // The underarm stays at its height, and the centre of the back in its place.
    is(went(front, &more[0], (26.8, 27.0)), 1.4, 0.0);
    is(went(back, &more[1], (2.4, 57.0)), 0.0, 2.2);
}

#[test]
fn one_piece_shows_all_sizes() {
    let g = shirt();
    let input = clicked(&g, Affine::IDENTITY, false);
    let single = sizes(&g, &input, &[]);
    let made = work(&input, &[("smaller", 3.0), ("larger", 4.0), ("show", 1.0)]).unwrap();
    assert_eq!(made.parts.len(), g.pieces.len());
    for (p, largest) in made.parts.iter().zip(single.last().unwrap()) {
        assert_eq!(p.lines.len(), 7);
        assert_eq!(p.outline, largest.outline);
    }
    assert!(single[0][0].name.contains("37") && single[6][0].name.contains("44"));
    assert_eq!(single[0][0].after.as_deref().map(str::trim), Some("Gr. 37"));
}

#[test]
fn a_facing_goes_along_with_the_front() {
    let g = jacket_with_sleeve();
    let (front, facing) = (&g.pieces[0].0.outline, &g.pieces[5].0.outline);
    let far = |line: &Line, p: Point| line.nearest(p).unwrap().distance;
    for size in sizes(&g, &clicked(&g, Affine::IDENTITY, false), &[]) {
        assert!(size[5].name.starts_with("Beleg"));
        for n in facing.nodes.iter().filter(|n| far(front, n.p) < 1e-6) {
            let to = n.p + went(facing, &size[5], (n.p.x, n.p.y));
            assert!(far(&size[0].outline, to) < 0.02, "{} at {:?}: {}", size[5].name, n.p, far(&size[0].outline, to));
        }
    }
}

#[test]
fn what_does_not_fit_is_said() {
    let fails = |g: &Garment, v: &[(&str, f64)]| work(&clicked(g, Affine::IDENTITY, false), v).err().unwrap_or_default();
    let without = |i: usize| {
        let mut g = shirt();
        g.pieces.remove(i);
        g
    };
    let mut errors = vec![
        fails(&without(1), &[]),
        fails(&without(2), &[]),
        fails(&shirt(), &[("first", 2.0), ("smaller", 3.0)]),
        fails(&shirt(), &[("smaller", 0.0), ("larger", 0.0)]),
    ];
    // The yoke of another shirt.
    let mut g = shirt();
    g.pieces[2].0.outline = g.pieces[2].0.outline.turned(Affine::scale(1.1));
    errors.push(fails(&g, &[]));
    assert!(errors.iter().all(|e| !e.is_empty()), "{errors:?}");
    errors.iter().enumerate().for_each(|(i, e)| assert!(!errors[..i].contains(e), "{e}"));
}

#[test]
fn far_values_make_an_error_or_whole_pieces() {
    let turned = Affine::rotate(1.3) * Affine::FLIP_X;
    for (g, by) in [(shirt(), turned), (waistcoat_in_parts(), Affine::IDENTITY), (jacket_with_sleeve(), turned)] {
        let input = clicked(&g, by, false);
        for f in kind().1.fields.iter().filter(|f| !["garment", "page", "show", "first", "each"].contains(&f.key)) {
            let Entry::Number { least, most, .. } = f.entry else { continue };
            for v in [least, most] {
                let made = work(&input, &[("garment", g.table), ("smaller", 4.0), ("larger", 4.0), (f.key, v)]);
                for p in made.iter().flat_map(|m| &m.parts) {
                    let fine = p.outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite());
                    assert!(fine && !crosses_itself(&p.outline), "{} {} with {} {v}", g.name, p.name, f.key);
                }
            }
        }
    }
}

#[test]
fn pictures() {
    for g in all() {
        let input = clicked(&g, Affine::IDENTITY, false);
        for show in [0.0, 1.0] {
            let made = work(&input, &[("garment", g.table), ("smaller", 3.0), ("larger", 4.0), ("show", show)]).unwrap();
            show::show(&format!("t_{}_{show}", g.name.replace(' ', "_")), &input, &made);
        }
    }
}

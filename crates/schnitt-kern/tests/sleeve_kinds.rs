//! The kinds of sleeves, on invented armholes of several sizes.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Shape};
use schnitt_kern::allowance::darts;
use schnitt_kern::marks::{grain, notch};
use schnitt_kern::measure::{Seam, length, seam_line, seams};
use schnitt_kern::shape::{Line, Node, crosses_itself};
use schnitt_kern::sleeve::{Kind, Mark, Measures, Part, Plan, SleeveError, Sleeves, lower_for_arm, sleeve, sleeves};

/// The front armhole from the shoulder down to the side seam at its right, and the back one, `wide` and
/// `high` times as wide and high.
fn armholes(wide: f64, high: f64) -> [Line; 2] {
    let p = |x: f64, y: f64| (x * wide, y * high);
    let front = vec![
        Node::new(p(1.6, 0.0), p(1.6, 0.0), p(0.4, 4.0)),
        Node { smooth: true, ..Node::new(p(0.0, 10.5), p(0.0, 7.0), p(0.0, 14.2)) },
        Node::new(p(5.2, 16.6), p(2.0, 16.6), p(5.2, 16.6)),
    ];
    let back = vec![
        Node::new(p(-1.2, 0.0), p(-1.2, 0.0), p(-0.2, 4.0)),
        Node { smooth: true, ..Node::new(p(0.0, 11.0), p(0.1, 7.0), p(-0.1, 15.0)) },
        Node::new(p(-6.3, 17.9), p(-3.0, 17.9), p(-6.3, 17.9)),
    ];
    [front, back].map(|nodes| Line { nodes, closed: false })
}

const SIZES: [(f64, f64); 6] = [(1.0, 1.0), (0.85, 0.9), (1.2, 1.1), (1.4, 1.25), (1.0, 1.2), (1.15, 1.0)];

fn made(size: (f64, f64), p: &Plan) -> Sleeves {
    let [front, back] = armholes(size.0, size.1);
    sleeves(&front, &back, p).map_err(|e| format!("{size:?} {p:?}: {e}")).unwrap()
}

/// Plans of `kind` that differ in the cap, the length and the hem.
fn plans(kind: Kind) -> Vec<Plan> {
    let usual = Plan::of(kind);
    let hems: &[Option<f64>] = match kind {
        Kind::Half => &[Some(19.0), Some(21.0)],
        Kind::Narrow | Kind::Two => &[Some(16.0), Some(18.0), Some(19.5)],
        Kind::Cuff => &[None, Some(50.0), Some(62.0), Some(75.0)],
        Kind::Short => &[None, Some(47.0), Some(52.0)],
        Kind::ToElbow => &[None, Some(32.0), Some(48.0)],
    };
    let mut out = vec![];
    for (lower, less) in [(1.0, 0.5), (1.5, 0.0), (0.5, 1.0), (2.5, 0.3)] {
        for longer in [0.0, 2.5, 7.0] {
            out.extend(hems.iter().map(|hem| Plan { lower, less, length: usual.length + longer, hem: *hem, ..usual }));
        }
    }
    out
}

fn mark<'a>(part: &'a Part, name: &str) -> &'a Mark {
    part.marks.iter().find(|m| m.name == name).ok_or_else(|| format!("no {name} on {}", part.name)).unwrap()
}

/// The seam of `part` that goes over the place `at`.
fn seam_at(part: &Part, at: Point) -> Seam {
    let outline = &part.piece.outline;
    let off = |s: &Seam| seam_line(outline, s).nearest(at).unwrap().distance;
    seams(outline).into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap()
}

/// How long the edge of `outline` is from `a` to `b`, two of its points, in its own direction.
fn along(outline: &Line, a: Point, b: Point) -> f64 {
    let at = |p: Point| outline.nodes.iter().position(|n| n.p.distance(p) < 1e-6).unwrap();
    let (from, to, n) = (at(a), at(b), outline.nodes.len());
    (0..(to + n - from) % n).map(|k| schnitt_kern::measure::segment_length(outline, (from + k) % n)).sum()
}

/// The lowest edge of a one-piece sleeve: from the lower end of its back seam to that of its front seam.
fn hem_of(part: &Part) -> f64 {
    let cap = seam_at(part, mark(part, "Schulter").at);
    let all = seams(&part.piece.outline);
    let back = all.iter().find(|s| s.start == cap.end).unwrap().end;
    let front = all.iter().find(|s| s.end == cap.start).unwrap().start;
    along(&part.piece.outline, back, front)
}

fn body(s: &Sleeves) -> &Part {
    &s.parts[0]
}

#[test]
fn every_kind_fits_every_armhole() {
    for size in SIZES {
        let round = armholes(size.0, size.1).iter().map(length).sum::<f64>();
        for kind in Kind::ALL {
            for p in plans(kind) {
                let s = made(size, &p);
                let c = s.check;
                let what = format!("{size:?} {p:?} {c:?}");
                // The cap, on the pieces themselves, is the armhole and the ease.
                let mut cap = seam_at(body(&s), mark(body(&s), "Schulter").at).length;
                if kind == Kind::Two {
                    cap += seam_at(&s.parts[1], mark(&s.parts[1], "Seitennaht").at).length;
                }
                assert!((c.round - round).abs() < 1e-9 && (cap - round - c.ease).abs() < 0.01, "{cap} {what}");
                // Every kind has nearly the cap of the half-wide sleeve.
                let half = made(size, &Plan { lower: p.lower, less: p.less, ..Plan::of(Kind::Half) }).check;
                assert!((c.ease - half.ease).abs() < 0.12 && (c.cap - half.cap).abs() < 1e-9, "{half:?} {what}");
                if let Some(hem) = p.hem {
                    assert!((c.hem - hem).abs() < 1e-3, "{what}");
                }
                for part in &s.parts {
                    let outline = &part.piece.outline;
                    assert!(!crosses_itself(outline), "{what}");
                    assert_eq!(part.piece.inner.len(), part.names.len());
                    let region = outline.to_path();
                    for m in &part.marks {
                        assert!(outline.nearest(m.at).unwrap().distance < 1e-3, "{m:?} {what}");
                        assert!(notch(outline, None, m.at).is_some());
                    }
                    for c in part.piece.inner.iter().flat_map(Line::iter_segments) {
                        let middle = c.p0.midpoint(c.p3);
                        assert!(schnitt_kern::shape::inside(&region, middle), "{middle:?} {} {what}", part.name);
                    }
                    assert!(grain(outline, part.grain.0, part.grain.1).is_some(), "{} {what}", part.name);
                }
                // The pieces lie clear of each other.
                if let [a, b] = s.parts.as_slice() {
                    let (a, b) = (a.piece.outline.to_path().bounding_box(), b.piece.outline.to_path().bounding_box());
                    assert!(b.x0 > a.x1 + 1.0 || b.y0 > a.y1 + 1.0);
                }
            }
        }
    }
}

#[test]
fn the_half_wide_kind_is_the_sleeve_there_was() {
    for size in SIZES {
        let [front, back] = armholes(size.0, size.1);
        for dart in [true, false] {
            let old = sleeve(&front, &back, &Measures { dart, ..Measures::default() }).unwrap();
            let new = made(size, &Plan { dart, ..Plan::of(Kind::Half) });
            assert_eq!((&new.parts[0].piece, &new.parts[0].marks, new.check), (&old.piece, &old.marks, old.check));
        }
    }
}

#[test]
fn the_narrow_sleeve_has_a_dart_with_equal_legs_and_the_hem_asked_for() {
    for size in SIZES {
        for p in plans(Kind::Narrow) {
            let s = made(size, &p);
            let part = body(&s);
            let outline = &part.piece.outline;
            assert_eq!(darts(outline).len(), 1);
            let tip = part.piece.inner[0].nodes[2].p;
            let i = outline.nodes.iter().position(|n| n.p == tip).unwrap();
            let legs = [i - 1, i + 1].map(|k| outline.nodes[k].p.distance(tip));
            assert!((legs[0] - legs[1]).abs() < 1e-6, "{legs:?}");
            let around = hem_of(part) - legs[0] - legs[1];
            assert!((around - p.hem.unwrap()).abs() < 1e-3, "{around} {p:?}");
            // It is narrower than the half-wide one at the elbow.
            let half = made(size, &Plan { lower: p.lower, less: p.less, length: p.length, ..Plan::of(Kind::Half) });
            assert!(s.check.elbow < half.check.elbow - 1.0 && s.check.stretch > 0.0);
        }
    }
}

#[test]
fn the_two_parts_together_are_as_wide_as_the_sleeve_with_one_seam() {
    for size in SIZES {
        for p in plans(Kind::Two) {
            let s = made(size, &Plan { bend: 0.0, ..p });
            let hem = p.hem.unwrap();
            let one = made(size, &Plan { hem: Some(hem), lower: p.lower, less: p.less, length: p.length, ..Plan::of(Kind::Half) }).check;
            // The fold lines slant, so a level line over the unfolded sleeve is a trifle longer or shorter.
            assert!((s.check.arm - one.arm).abs() < 0.1, "{:?} {one:?}", s.check);
            assert!((s.check.elbow - one.elbow).abs() < 0.02, "{:?} {one:?}", s.check);
            assert!((s.check.hem - one.hem).abs() < 1e-3);
            // What the back seam bends out makes both parts wider, at the elbow and the hem nothing.
            let bent = made(size, &p).check;
            assert!(bent.arm > s.check.arm + 0.5 && (bent.elbow - s.check.elbow).abs() < 1e-9);
        }
    }
}

#[test]
fn the_seams_of_the_two_parts_differ_by_what_is_told() {
    for size in SIZES {
        for bend in [0.0, 0.8, 1.5] {
            let s = made(size, &Plan { bend, ..Plan::of(Kind::Two) });
            let [upper, under] = [&s.parts[0], &s.parts[1]].map(|part| {
                let outline = &part.piece.outline;
                let cap = seam_at(part, part.marks.iter().find(|m| m.name == "Schulter" || m.name == "Seitennaht").unwrap().at);
                let lowest = |from: bool| {
                    let n = &outline.nodes;
                    let k = n.iter().position(|n| n.p == if from { cap.end } else { cap.start }).unwrap();
                    n[(k + if from { 2 } else { n.len() - 2 }) % n.len()].p
                };
                (along(outline, cap.end, lowest(true)), along(outline, lowest(false), cap.start), along(outline, lowest(true), lowest(false)))
            });
            let c = s.check;
            assert!((upper.0 - under.0 - c.back_ease).abs() < 1e-6 && (under.1 - upper.1 - c.stretch).abs() < 1e-6, "{upper:?} {under:?} {c:?}");
            assert!((0.0..1.0).contains(&c.back_ease) && (0.0..1.0).contains(&c.stretch), "{c:?}");
            assert!((upper.2 + under.2 - 18.0).abs() < 1e-3);

            // The marks of a seam are as far from its ends on both parts.
            let far = |part: &Part, k: usize| {
                let on: Vec<Point> = part.marks.iter().filter(|m| m.name.starts_with("Naht")).map(|m| m.at).collect();
                let mut l = part.piece.outline.clone();
                for p in &on {
                    let near = l.nearest(*p).unwrap();
                    l.insert(near.seg, near.t).unwrap();
                }
                let cap = seam_at(part, part.marks.iter().find(|m| m.name == "Schulter" || m.name == "Seitennaht").unwrap().at);
                if k == 2 { along(&l, cap.end, on[2]) } else { along(&l, on[0], cap.start) }
            };
            for k in [0, 2] {
                assert!((far(&s.parts[0], k) - far(&s.parts[1], k)).abs() < 0.03, "{k}");
            }
        }
    }
}

#[test]
fn the_back_seam_bends_out_by_as_much_as_asked() {
    for bend in [0.5, 1.0, 1.5] {
        let s = made((1.0, 1.0), &Plan { bend, ..Plan::of(Kind::Two) });
        let straight = made((1.0, 1.0), &Plan { bend: 0.0, ..Plan::of(Kind::Two) });
        for (a, b) in s.parts.iter().zip(&straight.parts) {
            let edge = |part: &Part| {
                let end = part.marks.iter().filter(|m| m.name == "Naht oben").nth(1).unwrap().at;
                let c = part.piece.outline.nearest(end).unwrap();
                part.piece.outline.segment(c.seg).unwrap()
            };
            let (curve, chord) = (edge(a), edge(b));
            let v = (chord.p3 - chord.p0).normalize();
            let most = (0..=40).map(|k| v.cross(kurbo::ParamCurve::eval(&curve, f64::from(k) / 40.0) - curve.p0).abs()).fold(0.0, f64::max);
            assert!((most - bend).abs() < 0.03, "{most} {bend}");
        }
    }
}

#[test]
fn a_cuff_goes_around_the_wrist_and_laps_over() {
    for size in SIZES {
        for (cuff, lap, high) in [(19.0, 1.5, 5.0), (17.5, 2.0, 3.0), (21.0, 1.75, 8.0)] {
            let p = Plan { cuff, lap, high, ..Plan::of(Kind::Cuff) };
            let s = made(size, &p);
            let b = s.parts[1].piece.outline.to_path().bounding_box();
            assert!((b.width() - cuff - 2.0 * lap).abs() < 1e-9 && (b.height() - high).abs() < 1e-9);
            assert!((s.check.cuff - b.width()).abs() < 1e-9);
            let hem = hem_of(body(&s));
            assert!((s.check.gather - (hem - cuff)).abs() < 1e-3 && s.check.gather > 10.0, "{hem} {:?}", s.check);
            // The closing lines are as far apart as the cuff is around the wrist.
            let [a, b] = [0, 1].map(|i| s.parts[1].piece.inner[i].nodes[0].p);
            assert!((b.x - a.x - cuff).abs() < 1e-9);
            // The sleeve is shorter by half the cuff.
            let without = made(size, &Plan { high: 2.0, ..p });
            let low = |s: &Sleeves| body(s).piece.outline.to_path().bounding_box().y1;
            assert!((low(&without) - low(&s) - 0.5 * (high - 2.0)).abs() < 0.05);
        }
    }
}

#[test]
fn the_slit_starts_at_the_hem_and_is_as_long_as_asked() {
    for hem in [None, Some(50.0), Some(65.0)] {
        for slit in [5.0, 9.0] {
            let s = made((1.0, 1.0), &Plan { hem, slit, ..Plan::of(Kind::Cuff) });
            let part = body(&s);
            let i = part.names.iter().position(|n| *n == "Schlitz").unwrap();
            let line = &part.piece.inner[i];
            assert!((length(line) - slit).abs() < 1e-9);
            assert!(part.piece.outline.nearest(line.nodes[0].p).unwrap().distance < 1e-6);
            // Behind the middle of the sleeve, where the elbow is.
            assert!(line.nodes[0].p.x > mark(part, "Schulter").at.x + 4.0);
        }
        let s = made((1.0, 1.0), &Plan { hem, slit: 0.0, ..Plan::of(Kind::Cuff) });
        assert!(!body(&s).names.contains(&"Schlitz"));
    }
}

#[test]
fn opening_leaves_the_cap_and_widens_the_hem() {
    let straight = made((1.0, 1.0), &Plan { hem: Some(35.0), ..Plan::of(Kind::Cuff) });
    for hem in [40.0, 48.0, 60.0, 80.0] {
        let s = made((1.0, 1.0), &Plan { hem: Some(hem), ..Plan::of(Kind::Cuff) });
        assert!((hem_of(body(&s)) - hem).abs() < 1e-3);
        assert!((s.check.ease - straight.check.ease).abs() < 0.03, "{:?} {:?}", s.check, straight.check);
        assert!(s.check.arm > straight.check.arm && s.check.elbow > s.check.arm);
        // Both seams stay equally long.
        assert!(s.check.stretch.abs() < 1e-6);
    }
}

/// The angles of the hem with the front and the back seam, inside the piece (degrees).
fn hem_angles(part: &Part) -> [f64; 2] {
    let n = &part.piece.outline.nodes;
    let cap = seam_at(part, mark(part, "Schulter").at);
    let at = |p: Point| n.iter().position(|n| n.p.distance(p) < 1e-9).unwrap();
    let (back, front) = (at(cap.end) + 1, n.len() - 1);
    let toward = |i: usize, handle: Point, next: usize| if handle.distance(n[i].p) > 1e-9 { handle - n[i].p } else { n[next].p - n[i].p };
    let turn = |a: kurbo::Vec2, b: kurbo::Vec2| a.cross(b).atan2(a.dot(b)).abs().to_degrees();
    [turn(cap.start - n[front].p, toward(front, n[front].h_in, front - 1)), turn(cap.end - n[back].p, toward(back, n[back].h_out, back + 1))]
}

#[test]
fn a_short_sleeve_is_as_long_as_asked_and_its_seams_match() {
    for size in SIZES {
        for (kind, lengths) in [(Kind::Short, [23.0, 27.0]), (Kind::ToElbow, [36.0, 46.0])] {
            for length in lengths {
                for hem in [None, Some(47.0)] {
                    let s = made(size, &Plan { length, hem, ..Plan::of(kind) });
                    let part = body(&s);
                    let crown = mark(part, "Schulter").at;
                    let down = kurbo::Line::new(crown + (0.0, 1.0), crown + (0.0, 100.0));
                    let below = part.piece.outline.iter_segments().flat_map(|c| schnitt_kern::meet::hits(&c, down)).map(|h| 1.0 + 99.0 * h.on_line);
                    let below = below.fold(0.0, f64::max);
                    // The gap at the crown moves the hem down there by a trifle.
                    assert!((below - length).abs() < if hem.is_some() { 0.6 } else { 0.01 }, "{below} {length} {hem:?}");
                    assert!(s.check.stretch.abs() < 1e-6);
                    // Sewn together, the hem runs on over the seam without a corner.
                    let [a, b] = hem_angles(part);
                    assert!((a + b - 180.0).abs() < 1.0, "{a} {b} {kind:?} {hem:?}");
                }
            }
        }
        // The hem of the short one is square to the back fold line, the other falls 2 cm to the back.
        let s = made(size, &Plan::of(Kind::Short));
        let fold = |s: &Sleeves, name: &str| {
            let part = body(s);
            part.piece.inner[part.names.iter().position(|n| *n == name).unwrap()].nodes.iter().map(|n| n.p).collect::<Vec<_>>()
        };
        let (front, back) = (fold(&s, "Vordere Ärmelmitte"), fold(&s, "Hintere Ärmelmitte"));
        let off = (back[1] - back[0]).normalize().dot((back[1] - front[1]).normalize());
        assert!(off.abs() < 1e-6, "{off}");
        let s = made(size, &Plan::of(Kind::ToElbow));
        assert!((fold(&s, "Hintere Ärmelmitte")[1].y - fold(&s, "Vordere Ärmelmitte")[1].y - 2.0).abs() < 0.05);
    }
}

#[test]
fn the_hem_of_a_short_sleeve_can_be_narrower_and_wider_than_it_comes_out() {
    let free = made((1.0, 1.0), &Plan::of(Kind::Short)).check;
    for hem in [free.hem - 3.0, free.hem - 0.5, free.hem + 0.5, free.hem + 2.5, free.hem + 10.0] {
        let s = made((1.0, 1.0), &Plan { hem: Some(hem), ..Plan::of(Kind::Short) });
        assert!((hem_of(body(&s)) - hem).abs() < 1e-3, "{hem}");
    }
}

#[test]
fn the_upper_arm_can_be_asked_for() {
    for size in SIZES {
        let [front, back] = armholes(size.0, size.1);
        for kind in Kind::ALL {
            let usual = Plan::of(kind);
            let arm = made(size, &usual).check.arm;
            for more in [-1.0, 1.5] {
                let lower = lower_for_arm(&front, &back, &usual, arm + more).unwrap();
                let got = made(size, &Plan { lower, ..usual }).check.arm;
                assert!((got - arm - more).abs() < 0.01, "{kind:?} {size:?} {got}");
            }
            assert_eq!(lower_for_arm(&front, &back, &usual, 80.0), Err(SleeveError::ArmTooWide));
            assert_eq!(lower_for_arm(&front, &back, &usual, 5.0), Err(SleeveError::ArmTooNarrow));
        }
    }
}

#[test]
fn what_cannot_be_is_told_with_what_could() {
    let [front, back] = armholes(1.0, 1.0);
    let of = |p: Plan| sleeves(&front, &back, &p).map(|_| ()).unwrap_err();
    let kind = Plan::of;
    // The bound that is named works, a little beyond it does not.
    let bound = |p: Plan| match of(p) {
        SleeveError::HemAtLeast(v) => Plan { hem: Some(f64::from(v) / 10.0), ..p },
        SleeveError::HemAtMost(v) => Plan { hem: Some(f64::from(v) / 10.0), ..p },
        SleeveError::LongerThan(v) => Plan { length: f64::from(v) / 10.0, ..p },
        e => {
            assert_eq!(e, SleeveError::HemAtLeast(0), "no bound is named");
            p
        }
    };
    for p in [
        Plan { hem: Some(40.0), ..kind(Kind::Narrow) },
        Plan { hem: Some(5.0), ..kind(Kind::Narrow) },
        Plan { hem: Some(40.0), ..kind(Kind::Two) },
        Plan { hem: Some(20.0), ..kind(Kind::Cuff) },
        Plan { hem: Some(200.0), ..kind(Kind::Cuff) },
        Plan { hem: Some(15.0), ..kind(Kind::Short) },
        Plan { hem: Some(120.0), ..kind(Kind::Short) },
        Plan { hem: Some(8.0), ..kind(Kind::ToElbow) },
        Plan { length: 12.0, ..kind(Kind::Short) },
        Plan { length: 30.0, ..kind(Kind::Cuff) },
        Plan { length: 30.0, ..kind(Kind::Two) },
        Plan { length: 30.0, ..kind(Kind::Narrow) },
    ] {
        let near = bound(p);
        assert!(sleeves(&front, &back, &near).is_ok(), "{near:?}: {:?}", sleeves(&front, &back, &near).map(|_| ()));
    }
    assert_eq!(of(Plan { high: 12.0, ..kind(Kind::Cuff) }), SleeveError::NoCuff);
    assert_eq!(of(Plan { lap: 0.0, ..kind(Kind::Cuff) }), SleeveError::NoCuff);
    assert_eq!(of(Plan { cuff: 45.0, ..kind(Kind::Cuff) }), SleeveError::CuffTooWide);
    assert_eq!(of(Plan { slit: 30.0, ..kind(Kind::Cuff) }), SleeveError::SlitTooLong);
    assert_eq!(of(Plan { bend: 5.0, ..kind(Kind::Two) }), SleeveError::BendTooFar);
    for k in Kind::ALL {
        assert_eq!(of(Plan { less: 15.0, ..kind(k) }), SleeveError::NoSleeve);
        assert_eq!(of(Plan { length: f64::NAN, ..kind(k) }), SleeveError::NoSleeve);
        assert_eq!(sleeves(&Line::polyline([(0.0, 0.0), (0.0, 20.0)]), &back, &kind(k)), Err(SleeveError::NoArmhole));
        assert_eq!(Kind::from_key(k.key()), Some(k));
    }
}

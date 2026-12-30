//! Overalls, outdoor trousers and outdoor jackets, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point};
use schnitt_kern::book::*;
use schnitt_kern::measure::{area, length, seam_line, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
mod laid;
#[path = "book/overalls.rs"]
mod overalls;
#[path = "book_overall/pieces.rs"]
mod pieces;
#[path = "book/show.rs"]
mod show;
use bodies::{back_trousers, front_trousers};
use pieces::*;

fn cases() -> Vec<Case> {
    let [f, b] = legs();
    let [front, back] = whole();
    let deep = after(&case("vFront", &[], &[&front], &[&[NECK]]));
    let (arm, cap, hem) = sleeve();
    let [cap, hem] = [cap, hem].map(|p| (p.x, p.y));
    let [top, behind] = bodices();
    let waists: &[&[Click]] = &[&INNER[..1], &INNER[1..], &[(2, (3.0, 43.0))], &[(3, (3.0, 43.0))]];
    let both: &[&[Click]] = &[&INNER[..1], &INNER[1..]];
    vec![
        case("zipOff", &[], &[&f, &b], both),
        case("zipOff", &[("flap", 1.0), ("bowed", 0.0)], &[&f, &b], both),
        case("openTurnUp", &[], &[&f, &b], both),
        case("openTurnUp", &[("keepLong", 1.0), ("legHem", 44.0)], &[&f, &b], both),
        case("bentKnee", &[], &[&f, &b], both),
        case("bentKnee", &[("kneeForm", 1.0)], &[&f, &b], both),
        case("tabCuff", &[], &[&f, &b], both),
        case("tabCuff", &[("shorter", 0.0), ("studs", 2.0)], &[&f, &b], both),
        case("vFront", &[], &[&front], &[&[NECK]]),
        case("vFront", &[("sideLow", -6.0), ("strapFrom", 3.0)], &[&front], &[&[NECK]]),
        case("sidePanel", &[], &[&front, &back], &[&SIDES[..1], &SIDES[1..]]),
        case("lengthSeam", &[], &[&front, &back], &[&[NECK], &[NECK_BACK]]),
        case("overall", &[("wear", 1.0)], &[&f, &b, &top, &behind], waists),
        case("overall", &[("wear", 3.0)], &[&f, &b, &top, &behind], waists),
        case("dungarees", &[("bibForm", 1.0)], &[&f, &b], both),
        case("bentElbow", &[], &[&arm], &[&[(0, cap)]]),
        case("bentElbow", &[("across", 0.0), ("more", 2.0)], &[&arm], &[&[(0, cap)]]),
        case("thumbCuff", &[], &[&arm], &[&[(0, hem)]]),
        case("thumbCuff", &[("asHem", 0.0), ("seamAt", 0.0)], &[&arm], &[&[(0, hem)]]),
        case("zipNeck", &[], &[&pullover()], &[&[(0, (0.0, 20.0))]]),
        case("sidePanel", &[], &[&deep], &[&[(0, (23.0, 60.0))]]),
    ]
}

fn say(o: &Outcome, label: &str) -> f64 {
    o.says.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label}: {:?}", o.says)).value
}

fn outlines(o: &Outcome) -> Vec<&Line> {
    o.changes.iter().filter_map(|c| c.outline.as_ref()).chain(o.parts.iter().map(|p| &p.outline)).collect()
}

/// What must hold of any result.
fn sound(name: &str, o: &Outcome, input: &Input) {
    assert!(!o.changes.is_empty() || !o.parts.is_empty(), "{name}");
    for l in outlines(o) {
        assert!(l.closed && !crosses_itself(l) && area(l) > 1.0, "{name}: {}", area(l));
        assert!(seams(l).iter().all(|s| s.length > 0.02), "{name}: {:?}", seams(l));
    }
    for c in &o.changes {
        let Some(l) = &c.outline else { continue };
        let old = &input.pieces[c.piece].piece;
        assert_eq!(c.segments.len(), l.segments(), "{name}");
        assert!(c.segments.iter().flatten().all(|s| *s < old.outline.segments()), "{name}");
        assert!(c.inner.iter().flatten().all(|i| i.from < old.inner.len()), "{name}");
        assert!(c.notches.iter().all(|n| l.nearest(*n).unwrap().distance < 0.02), "{name}");
    }
    for p in &o.parts {
        if let Some((piece, from)) = &p.from {
            assert_eq!(from.len(), p.outline.segments(), "{name} {}", p.name);
            assert!(from.iter().flatten().all(|s| *s < input.pieces[*piece].piece.outline.segments()), "{name} {}", p.name);
        }
        let (at, way) = p.grain.unwrap();
        assert!(at.is_finite() && way.hypot() > 0.1 && p.count > 0, "{name} {}", p.name);
        for n in &p.notches {
            assert!(p.outline.nearest(*n).unwrap().distance < 0.02, "{name} {}: {n:?}", p.name);
        }
    }
    assert!(o.says.iter().all(|s| s.value.is_finite()), "{name} {:?}", o.says);
}

/// The areas, how long everything drawn is, and what is told.
fn measures(o: &Outcome) -> Vec<f64> {
    let sum = |lines: &[Drawn]| lines.iter().map(|d| length(&d.line)).sum::<f64>();
    let changes = o.changes.iter().flat_map(|c| [c.outline.as_ref().map_or(0.0, area), sum(&c.lines), c.notches.len() as f64]);
    let parts = o.parts.iter().flat_map(|p| [area(&p.outline), length(&p.outline), sum(&p.lines), p.notches.len() as f64]);
    changes.chain(parts).chain(o.says.iter().map(|s| s.value)).collect()
}

/// Every case, however its pieces lie: the same comes out, whole and without crossing itself.
#[test]
fn every_case_comes_out_the_same_whichever_way_the_pieces_lie() {
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    let mut bad = vec![];
    for c in cases() {
        let nr = count.entry(c.kind).or_default();
        *nr += 1;
        let name = format!("{}{nr}", c.kind);
        let first = match tried(&c, ways()[0]) {
            Ok(o) => o,
            Err(e) => {
                bad.push(format!("{name}: {e}"));
                continue;
            }
        };
        show::show(&name, &input(&c, ways()[0]), &first);
        sound(&name, &first, &input(&c, ways()[0]));
        for way in ways().into_iter().skip(1) {
            let o = tried(&c, way).unwrap_or_else(|e| panic!("{name} {way:?}: {e}"));
            sound(&name, &o, &input(&c, way));
            for (a, b) in measures(&first).into_iter().zip(measures(&o)) {
                assert!((a - b).abs() < 0.02, "{name} {way:?}: {a} {b}\n{:?}\n{:?}", first.says, o.says);
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The smallest and the largest value of every field gives a sound piece or a sentence.
#[test]
fn the_ends_of_every_value_give_a_piece_or_a_sentence() {
    for c in cases() {
        let k = kind(c.kind).1;
        for f in &k.fields {
            let ends = match f.entry {
                Entry::Number { least, most, .. } => vec![least, most],
                Entry::Tick(_) => vec![0.0, 1.0],
                Entry::Choice(all) => (0..all.len()).map(|i| i as f64).collect(),
            };
            for v in ends {
                let mut c = c.clone();
                c.set.retain(|(key, _)| *key != f.key);
                c.set.push((f.key, v));
                match tried(&c, ways()[0]) {
                    Ok(o) => sound(&format!("{} {:?}", c.kind, c.set), &o, &input(&c, ways()[0])),
                    Err(e) => assert!(!e.is_empty()),
                }
            }
        }
    }
}

const NEAR: f64 = 1e-3;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < NEAR, "{a} is not {b}");
}

fn part<'a>(o: &'a Outcome, name: &str) -> &'a Part {
    o.parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// The length of the seam of `line` that comes nearest to `at`.
fn seam(line: &Line, at: (f64, f64)) -> f64 {
    let far = |s: &schnitt_kern::measure::Seam| seam_line(line, s).nearest(Point::from(at)).unwrap().distance;
    seams(line).into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap().length
}

fn on_legs(kind: &'static str, set: &[(&'static str, f64)]) -> Outcome {
    let [f, b] = legs();
    made(&case(kind, set, &[&f, &b], &[&INNER[..1], &INNER[1..]]))
}

#[test]
fn the_parts_of_a_leg_with_a_zip_and_the_zip_are_as_long_as_the_leg() {
    let o = on_legs("zipOff", &[("flap", 1.0), ("bowed", 0.0)]);
    let old = legs().map(|b| seam(&b.piece.outline, (-11.3, 80.0)));
    for (i, end) in ["vorne", "hinten"].into_iter().enumerate() {
        let (up, low) = (&part(&o, &format!("Kurze Hose {end}")).outline, &part(&o, &format!("Unterbein {end}")).outline);
        let sides = seam(up, (-13.0, 40.0)) + seam(low, (-12.0, 80.0));
        assert!((sides + 1.5 - old[i]).abs() < 0.05, "{sides} {}", old[i]);
    }
}

#[test]
fn a_bent_knee_is_longer_in_the_middle_only() {
    for form in [0.0, 1.0] {
        let o = on_legs("bentKnee", &[("kneeForm", form)]);
        let old = legs().map(|b| seam(&b.piece.outline, (-11.3, 80.0)));
        near(say(&o, "Side seam of the front, darts closed"), old[0]);
        assert!(say(&o, "Longer over the knee by") > 2.0);
        near(say(&o, "New seam of the back, upper part"), say(&o, "New seam of the back, lower part"));
    }
}

#[test]
fn the_leg_cuff_is_as_long_as_both_hems() {
    let o = on_legs("tabCuff", &[]);
    let hems: f64 = o.changes.iter().map(|c| seam(c.outline.as_ref().unwrap(), (0.0, 104.0))).sum();
    let b = kurbo::Shape::bounding_box(&part(&o, "Beinbündchen").outline.to_path());
    near(b.width(), hems);
}

#[test]
fn a_v_front_leaves_the_legs_alone_and_loses_its_waist_dart() {
    let [front, _] = whole();
    let o = made(&case("vFront", &[], &[&front], &[&[NECK]]));
    let new = o.changes[0].outline.as_ref().unwrap();
    for p in [(-2.0, 90.0), (9.0, 135.5)] {
        near(seam(new, p), seam(&front.piece.outline, p));
    }
    near(seam(new, (14.0, -4.0)), 5.0);
    // The line at the hips stays, the diamond is gone.
    assert_eq!(o.changes[0].inner.as_ref().unwrap().len(), 1);
    // Only the narrow dart at the side is still open, and its legs are alike.
    let darts = schnitt_kern::closed::open_darts(new);
    assert_eq!(darts.len(), 1);
    near(darts[0].tip.distance(darts[0].ends[0]), darts[0].tip.distance(darts[0].ends[1]));
    assert!(area(new) < area(&front.piece.outline));
}

#[test]
fn the_side_panel_fits_the_front_and_the_back() {
    let [front, back] = whole();
    let deep = after(&case("vFront", &[], &[&front], &[&[NECK]]));
    // With an open dart in the side the panel is cut with the dart closed.
    let o = made(&case("sidePanel", &[], &[&deep], &[&[(0, (23.0, 60.0))]]));
    near(say(&o, "Side of the panel"), 13.0);
    let o = made(&case("sidePanel", &[], &[&front, &back], &[&SIDES[..1], &SIDES[1..]]));
    let panel = &o.parts[0].outline;
    let new = o.changes[0].outline.as_ref().unwrap();
    near(area(new) + area(panel), area(&front.piece.outline));
    near(seam(new, (22.0, 100.0)), say(&o, "Side seam of the back below the underlap"));
}

#[test]
fn the_seams_along_an_overall_fit_each_other() {
    let [front, back] = whole();
    let o = made(&case("lengthSeam", &[], &[&front, &back], &[&[NECK], &[NECK_BACK]]));
    let long = |way: &str, x: f64| ["Mitte", "Seite"].map(|p| seam(&part(&o, &format!("{way} {p}")).outline, (x, 115.0)));
    let [middle, side] = long("Rückenteil", -3.7);
    near(middle, side);
    // In front the side part goes on as the strap above the neckline.
    let [middle, side] = long("Vorderteil", 8.8);
    assert!(side > middle + 5.0);
    near(say(&o, "Seam in front down to the dart's tip, middle"), say(&o, "Seam in front down to the dart's tip, side, from the mark"));
    near(say(&o, "Seam behind down to the dart's tip, middle"), say(&o, "Seam behind down to the dart's tip, side"));
    let straps =
        ["Vorderteil Seite", "Rückenteil Seite"].map(|n| seams(&part(&o, n).outline).iter().filter(|s| (s.length - 5.0).abs() < NEAR).count());
    assert_eq!(straps, [1, 1]);
}

#[test]
fn a_bent_elbow_is_longer_there_and_nowhere_else() {
    let (arm, cap, _) = sleeve();
    for set in [vec![], vec![("across", 0.0)]] {
        let o = made(&case("bentElbow", &set, &[&arm], &[&[(0, (cap.x, cap.y))]]));
        let (upper, under) = (say(&o, "Seam at the elbow, upper sleeve"), say(&o, "Seam at the elbow, under sleeve"));
        near(upper, under);
        assert!((upper - say(&o, "Seam at the elbow, before") - 3.0).abs() < 0.2);
        near(say(&o, "Sleeve seam, front edge"), say(&o, "Sleeve seam, back edge"));
        // The upper and the under sleeve together are larger than the sleeve by the wedges.
        let all: f64 = o.parts.iter().map(|p| area(&p.outline)).sum();
        assert!(all > area(&arm.piece.outline) + 20.0);
    }
}

#[test]
fn the_cuff_and_the_strip_have_the_length_of_what_they_are_sewn_to() {
    let (arm, _, hem) = sleeve();
    let o = made(&case("thumbCuff", &[], &[&arm], &[&[(0, (hem.x, hem.y))]]));
    let longest = seams(&o.parts[0].outline).iter().map(|s| s.length).fold(0.0, f64::max);
    near(longest, seam(&arm.piece.outline, (hem.x, hem.y)));
    let o = made(&case("zipNeck", &[], &[&pullover()], &[&[(0, (0.0, 20.0))]]));
    near(say(&o, "Slit and collar"), say(&o, "Zip"));
    assert!(area(o.changes[0].outline.as_ref().unwrap()) < area(&pullover().piece.outline));
}

#[test]
fn a_wrong_click_is_told() {
    let [front, _] = whole();
    let wrong = |c: Case| tried(&c, ways()[0]).unwrap_err();
    assert!(wrong(case("vFront", &[], &[&front], &[&[(0, (22.9, 40.0))]])).contains("neck"));
    assert!(wrong(case("sidePanel", &[], &[&front], &[&[NECK]])).contains("side seam"));
    let [f, b] = legs();
    assert!(wrong(case("lengthSeam", &[], &[&f, &b], &[&[(0, (-6.0, 0.2))], &[(1, (-6.0, -1.0))]])).contains("overall"));
}

/// On a shoulder that is a little short the strap keeps its width and moves, and it says so.
#[test]
fn a_strap_keeps_its_width_on_a_short_shoulder() {
    let [front, _] = whole();
    let mut moved = 0;
    for from in (0..28).map(|k| 0.5 * f64::from(k)) {
        let Ok(o) = tried(&case("vFront", &[("strapFrom", from)], &[&front], &[&[NECK]]), ways()[0]) else { continue };
        near(say(&o, "Width of the strap"), 5.0);
        moved += usize::from(o.notes.iter().any(|n| n.contains("nearer to the neck")));
    }
    assert!((1..4).contains(&moved), "{moved}");
}

#[test]
fn the_darts_of_bodice_and_trousers_become_one() {
    let ([f, b], [top, behind]) = (legs(), bodices());
    let clicks: &[&[Click]] = &[&INNER[..1], &INNER[1..], &[(2, (3.0, 43.0))], &[(3, (3.0, 43.0))]];
    for wear in 1..4 {
        let o = made(&case("overall", &[("wear", f64::from(wear))], &[&f, &b, &top, &behind], clicks));
        // Behind the straight way may be longer already, and then it says so.
        let more = seam(&b.piece.outline, (-13.0, 80.0)) - seam(&f.piece.outline, (-11.5, 80.0));
        let off = say(&o, "Side seam, back") - say(&o, "Side seam, front") - more;
        assert!(off.abs() < NEAR || (off < 1.0 && o.notes.iter().any(|n| n.contains("even them out"))), "{wear}: {off}");
        for p in &o.parts {
            let piece = Piece { outline: p.outline.clone(), inner: p.lines.iter().map(|d| d.line.clone()).collect() };
            assert_eq!(schnitt_kern::split::darts(&piece).iter().filter(|d| d.other.is_some()).count(), 1, "{}", p.name);
        }
        // What comes out goes into the function for the V in front, too.
        let whole = bit(Piece { outline: o.parts[0].outline.clone(), inner: o.parts[0].lines.iter().map(|d| d.line.clone()).collect() });
        let neck = whole.piece.outline.nodes.iter().min_by(|a, b| a.p.y.total_cmp(&b.p.y)).unwrap().p;
        assert!(tried(&case("vFront", &[], &[&whole], &[&[(0, (neck.x + 0.3, neck.y + 1.0))]]), ways()[0]).is_err_and(|e| e.contains("bust")));
    }
}

#[test]
fn the_band_fits_the_bib_and_the_waist() {
    let o = on_legs("dungarees", &[("bibForm", 1.0)]);
    for (bib, band, waist) in [("Latz vorne", "Bund vorne", "Waist, front"), ("Latz hinten", "Bund hinten", "Waist, back")] {
        let foot = |p: &Part, low: bool| {
            let b = kurbo::Shape::bounding_box(&p.outline.to_path());
            seam(&p.outline, (b.center().x, if low { b.y1 } else { b.y0 }))
        };
        near(foot(part(&o, bib), true), foot(part(&o, band), false));
        near(foot(part(&o, band), true), say(&o, waist));
    }
}

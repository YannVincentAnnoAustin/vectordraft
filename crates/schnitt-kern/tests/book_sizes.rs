//! The sizes of a finished model as functions of the window. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{place_on, seams};
use schnitt_kern::shape::{crosses_itself, inside};
use schnitt_kern::{Line, Piece};

#[path = "grade/models.rs"]
mod models;
#[path = "grade/sewn.rs"]
mod sewn;
use sewn::{all, seam_at};

fn group() -> &'static Group {
    Group::of("sizes").unwrap()
}

/// All pieces clicked for the first ask, each with a notch in the middle of its first seam.
fn clicked(pieces: &[Piece]) -> Input {
    let notch = |p: &Piece| {
        let s = seams(&p.outline)[0];
        place_on(&p.outline, &s, 0.5 * s.length)
    };
    let given = pieces.iter().map(|p| Given { piece: p.clone(), notches: vec![notch(p)], up: None }).collect();
    let taken = (0..pieces.len()).map(|piece| Taken { piece, ..Taken::default() }).collect();
    Input { pieces: given, taken: vec![taken, vec![], vec![]] }
}

fn set(kind: &Kind, all: &[(&str, f64)]) -> Values {
    let mut out = Values::default();
    all.iter().for_each(|(k, v)| out.set(kind.field(k).unwrap(), *v));
    out
}

fn said(o: &Outcome, label: &str) -> Vec<f64> {
    o.says.iter().filter(|s| s.label == label).map(|s| s.value).collect()
}

#[test]
fn every_model_comes_in_all_sizes_with_the_values_it_starts_with() {
    let kind = group().kind("grade").unwrap();
    for m in all() {
        let input = clicked(&m.pieces);
        let made = group().work(kind, &Values::default(), &input).unwrap_or_else(|e| panic!("{}: {e}", m.name));
        // One size smaller and two larger; the pieces that were clicked stay.
        assert_eq!((made.parts.len(), made.changes.len()), (3 * m.pieces.len(), 0), "{}", m.name);
        for (size, parts) in ["Gr. 36", "Gr. 40", "Gr. 42"].into_iter().zip(made.parts.chunks(m.pieces.len())) {
            for (i, p) in parts.iter().enumerate() {
                assert!(p.name.ends_with(size) && p.after.as_ref().is_some_and(|a| a.trim() == size), "{} {}", m.name, p.name);
                assert!(p.outline.closed && !crosses_itself(&p.outline), "{} {}", m.name, p.name);
                assert_eq!(p.from.as_ref().map(|f| (f.0, f.1.len())), Some((i, p.outline.segments())));
                assert!(p.notches.iter().all(|n| p.outline.nearest(*n).unwrap().distance < 1e-3) && p.notches.len() == 1);
                assert_eq!(p.lines.len(), m.pieces[i].inner.len());
                assert!(p.grain.is_some_and(|(at, _)| inside(&p.outline.to_path(), at)));
            }
            let sum = |list: &sewn::Seams| list.iter().map(|(i, at)| seams(&parts[*i].outline)[seam_at(&m.pieces[*i], *at)].length).sum::<f64>();
            let old = |list: &sewn::Seams| list.iter().map(|(i, at)| seams(&m.pieces[*i].outline)[seam_at(&m.pieces[*i], *at)].length).sum::<f64>();
            assert!(m.seams.iter().all(|(a, b)| (sum(a) - sum(b) - old(a) + old(b)).abs() < 1e-3), "{} {size}", m.name);
        }
        assert_eq!(said(&made, "Size"), [36.0, 38.0, 40.0, 42.0]);
        assert!(said(&made, "Seams sewn together differ more than before by")[0] < 1e-3);
        assert!(said(&made, "Pieces that stay as they are").is_empty(), "{}", m.name);
    }
}

#[test]
fn the_window_tells_the_girth_of_every_size() {
    let kind = group().kind("grade").unwrap();
    let model = &all()[0];
    let made = group().work(kind, &set(kind, &[("bust", 6.0), ("smaller", 1.0), ("larger", 1.0)]), &clicked(&model.pieces)).unwrap();
    let bust = said(&made, "Around the bust");
    assert!(bust.len() == 3 && bust.windows(2).all(|w| (w[1] - w[0] - 6.0).abs() < 1e-6), "{bust:?}");
    assert_eq!(
        (said(&made, "Pieces around the body"), said(&made, "Pieces of sleeves"), said(&made, "Pieces that go along with a seam")),
        (vec![2.0], vec![1.0], vec![1.0])
    );
}

#[test]
fn all_sizes_lie_in_one_another() {
    let kind = group().kind("grade").unwrap();
    let model = &all()[1];
    let made = group().work(kind, &set(kind, &[("show", 1.0)]), &clicked(&model.pieces)).unwrap();
    assert_eq!(made.parts.len(), model.pieces.len());
    for (p, old) in made.parts.iter().zip(&model.pieces) {
        assert_eq!(p.lines.iter().map(|l| l.name).collect::<Vec<_>>(), ["Gr. 40", "Gr. 38", "Gr. 36"]);
        assert_eq!(p.lines[1].line, old.outline);
        let area = |l: &Line| l.signed_area().abs();
        assert!(area(&p.outline) > area(&p.lines[0].line) && area(&p.lines[1].line) > area(&p.lines[2].line));
    }
    let both = group().work(kind, &set(kind, &[("show", 2.0)]), &clicked(&model.pieces)).unwrap();
    assert_eq!(both.parts.len(), 4 * model.pieces.len());
}

#[test]
fn a_model_is_brought_to_other_measures_and_back() {
    let kind = group().kind("measure").unwrap();
    for m in all() {
        let input = clicked(&m.pieces);
        let made = group().work(kind, &Values::default(), &input).unwrap_or_else(|e| panic!("{}: {e}", m.name));
        assert!(made.parts.is_empty() && made.changes.len() == m.pieces.len());
        for part in ["bust", "hip"] {
            let (was, now) = (said(&made, &format!("Around the {part}, before")), said(&made, &format!("Around the {part}, now")));
            assert!(was.iter().zip(&now).all(|(a, b)| (b - a - 3.0).abs() < 0.05), "{} {part} {was:?} {now:?}", m.name);
        }
        for c in &made.changes {
            let (old, new) = (&m.pieces[c.piece], c.outline.as_ref().unwrap());
            assert_eq!((c.segments.len(), c.inner.as_ref().map(Vec::len)), (new.segments(), Some(old.inner.len())));
            // A notch goes with what is told for its place, everything else with the piece.
            let notch = input.pieces[c.piece].notches[0];
            let by = c.moved.iter().find(|(l, by)| inside(&l.turned(by.inverse()).to_path(), notch)).unwrap().1;
            assert!(new.nearest(by * notch).unwrap().distance < 1e-3, "{}", m.name);
        }
        // The same values taken off again.
        let wider: Vec<Piece> = made.changes.iter().map(|c| Piece { outline: c.outline.clone().unwrap(), inner: vec![] }).collect();
        let less: Vec<(&str, f64)> = kind.fields.iter().filter(|f| matches!(f.entry, Entry::Number { .. })).map(|f| (f.key, -f.start())).collect();
        let back = group().work(kind, &set(kind, &less), &clicked(&wider)).unwrap();
        for (c, old) in back.changes.iter().zip(&m.pieces) {
            let off = c.outline.as_ref().unwrap().nodes.iter().zip(&old.outline.nodes).map(|(a, b)| a.p.distance(b.p)).fold(0.0, f64::max);
            assert!(off < 5e-3, "{} {off}", m.name);
        }
    }
}

#[test]
fn large_changes_and_single_measures_work() {
    let kind = group().kind("measure").unwrap();
    let model = &all()[0];
    let none = ["bust", "waist", "hip", "shoulder", "neck", "armhole", "back", "length", "arm", "cuff", "sleeve"].map(|k| (k, 0.0));
    let with = |more: &[(&str, f64)]| group().work(kind, &set(kind, &[&none, more].concat()), &clicked(&model.pieces));
    assert!(with(&[]).unwrap_err().contains("at least one"));
    let wide = with(&[("bust", 14.0), ("waist", 14.0)]).unwrap();
    assert!((said(&wide, "Around the bust, now")[0] - said(&wide, "Around the bust, before")[0] - 14.0).abs() < 1e-6);
    let sleeve = with(&[("sleeve", 5.0)]).unwrap();
    assert!((said(&sleeve, "Length of the sleeve, now")[0] - said(&sleeve, "Length of the sleeve, before")[0] - 5.0).abs() < 1e-3);
    // The body has nothing to do with it.
    let still = |i: usize| {
        sleeve.changes[i].outline.as_ref().unwrap().nodes.iter().zip(&model.pieces[i].outline.nodes).all(|(a, b)| a.p.distance(b.p) < 1e-6)
    };
    assert!(still(0) && still(1) && !still(2));
}

#[test]
fn a_piece_can_be_named_as_a_sleeve_and_wrong_clicks_are_told() {
    let kind = group().kind("grade").unwrap();
    let model = &all()[0];
    let mut input = clicked(&model.pieces);
    // The sleeve only in its own list.
    let sleeve = input.taken[0].remove(2);
    input.taken[1].push(sleeve);
    let made = group().work(kind, &Values::default(), &input).unwrap();
    assert_eq!((made.parts.len(), said(&made, "Pieces of sleeves")), (12, vec![1.0]));
    let strip = Piece { outline: Line::polygon([(0.0, 0.0), (30.0, 0.0), (30.0, 5.0), (0.0, 5.0)]), inner: vec![] };
    assert!(group().work(kind, &Values::default(), &clicked(&[strip])).unwrap_err().contains("body"));
    let none = set(kind, &[("smaller", 0.0), ("larger", 0.0)]);
    assert!(group().work(kind, &none, &clicked(&model.pieces)).unwrap_err().contains("at least one size"));
    assert!(group().work(kind, &set(kind, &[("base", 0.0)]), &clicked(&model.pieces)).unwrap_err().contains("below 0"));
}

/// Seams on both sides of a mirrored model come out as those of the straight one.
#[test]
fn mirrored_pieces_grow_alike() {
    let kind = group().kind("grade").unwrap();
    let model = &all()[1];
    let flip = Affine::new([-1.0, 0.0, 0.0, 1.0, 90.0, 5.0]);
    let over: Vec<Piece> = model.pieces.iter().map(|p| models::turned_around(&models::moved(p, flip))).collect();
    let (a, b) =
        (group().work(kind, &Values::default(), &clicked(&model.pieces)).unwrap(), group().work(kind, &Values::default(), &clicked(&over)).unwrap());
    for (p, q) in a.parts.iter().zip(&b.parts) {
        assert!((p.outline.to_path().area().abs() - q.outline.to_path().area().abs()).abs() < 1e-3);
        let boxes = |l: &Line| l.to_path().bounding_box();
        let to: Point = flip * Point::new(boxes(&p.outline).x0, boxes(&p.outline).y0);
        assert!((boxes(&q.outline).x1 - to.x).abs() < 1e-3 && (boxes(&q.outline).y0 - to.y).abs() < 1e-3);
    }
}

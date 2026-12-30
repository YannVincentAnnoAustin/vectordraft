//! Every function of the books in its common shape. The pieces are invented.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Shape};
use schnitt_kern::book::*;
use schnitt_kern::measure::{length, seams};
use schnitt_kern::shape::crosses_itself;
use schnitt_kern::{Line, Node, Piece};

#[path = "book/bodies.rs"]
mod bodies;
use bodies::*;

/// Every key and label is there once, every number starts within its range, and every dependence names a field.
#[test]
fn every_kind_can_be_shown_in_a_window() {
    let mut keys = std::collections::BTreeSet::new();
    for g in groups() {
        assert!(keys.insert(g.key.to_owned()), "{}", g.key);
        for k in &g.kinds {
            assert!(keys.insert(format!("{}/{}", g.key, k.key)), "{}", k.key);
            assert!(!k.about.is_empty() && k.about.ends_with('.'), "{}", k.key);
            for (i, f) in k.fields.iter().enumerate() {
                assert!(k.fields.iter().skip(i + 1).all(|o| o.key != f.key && o.label != f.label), "{} {}", k.key, f.label);
                assert_eq!(f.clamped(f.start()), f.start(), "{} {}", k.key, f.key);
                assert!(!["kind", "ask", "do", "taken", "ready", "says", "notes", "error"].contains(&f.key), "{} {}", k.key, f.key);
                assert!(f.with.is_none_or(|(key, _)| k.field(key).is_some()), "{} {}", k.key, f.key);
                // One start for each of a choice, all of them within the range.
                let Some((by, all)) = f.starts else { continue };
                assert!(matches!(k.field(by).map(|c| c.entry), Some(Entry::Choice(names)) if names.len() == all.len()), "{} {}", k.key, f.key);
                assert!(all.iter().all(|v| f.clamped(*v) == *v), "{} {}", k.key, f.key);
            }
            assert!(k.asks.iter().all(|a| a.least <= a.most && a.most > 0));
        }
    }
}

/// What follows a choice goes along with it until it is set, and again once it is reset.
#[test]
fn a_value_follows_its_choice_until_somebody_sets_it() {
    let shirt = Group::of("collar").unwrap().kind("shirtStand").unwrap();
    let (form, stand) = (shirt.field("form").unwrap(), shirt.field("stand").unwrap());
    let start = |at: usize| stand.starts.unwrap().1[at];
    let mut v = Values::default();
    assert_eq!(v.get(stand), start(0));
    v.set(form, 5.0);
    assert_eq!(v.get(stand), start(5));
    v.set(stand, 3.3);
    v.set(form, 9.0);
    assert_eq!((v.get(stand), v.start(stand)), (3.3, start(9)));
    v.reset(stand);
    assert_eq!(v.get(stand), start(9));
}

#[test]
fn a_collar_is_as_long_as_the_necks_that_were_clicked() {
    let g = Group::of("collar").unwrap();
    let input = input(&[(&front(), &[NECK]), (&back(), &[NECK])]);
    let half: f64 = [front(), back()].iter().map(|p| seams(&p.outline)[NECK].length).sum();
    let made = g.work(g.kind("shirt").unwrap(), &Values::default(), &input).unwrap();
    let shirt = g.kind("shirt").unwrap();
    let overlap = Values::default().get(shirt.field("overlap").unwrap());
    assert!((made.says[2].value - overlap - half).abs() < 0.05, "{:?} {half}", made.says);
    assert_eq!(made.parts.len(), 2);
    let missing = Input { taken: vec![input.taken[0].clone(), vec![]], ..input.clone() };
    assert!(g.work(g.kind("shirt").unwrap(), &Values::default(), &missing).unwrap_err().contains("Neck of the back"));
}

/// All that need no piece, with the values they start with.
#[test]
fn pieces_from_measures_come_out_whole() {
    let g = Group::of("parts").unwrap();
    for k in g.kinds.iter().filter(|k| k.asks.iter().all(|a| a.least == 0)) {
        let made =
            g.work(k, &Values::default(), &Input { pieces: vec![], taken: vec![vec![]; k.asks.len()] }).unwrap_or_else(|e| panic!("{}: {e}", k.key));
        assert!(!made.parts.is_empty(), "{}", k.key);
        for p in &made.parts {
            assert!(p.outline.closed && !crosses_itself(&p.outline) && p.count > 0, "{} {}", k.key, p.name);
        }
    }
}

#[test]
fn a_piece_from_measures_takes_the_length_of_the_seams_clicked() {
    let g = Group::of("parts").unwrap();
    let k = g.kind("band").unwrap();
    let input = input(&[(&front(), &[SHOULDER]), (&back(), &[SHOULDER])]);
    let both = Input { taken: vec![input.taken.concat()], ..input };
    let made = g.work(k, &Values::default(), &both).unwrap();
    let long: f64 = [front(), back()].iter().map(|p| seams(&p.outline)[SHOULDER].length).sum();
    assert!((made.says[0].value - long).abs() < 1e-9);
    assert!(made.parts.iter().map(|p| length(&p.outline)).sum::<f64>() > long);
}

#[test]
fn a_grain_line_lies_on_the_cloth_of_a_bent_piece_too() {
    use schnitt_kern::shape::{inside, roomy};
    // An arch: its middle is beside it.
    let arch = Line {
        nodes: vec![
            Node::new((0.0, 20.0), (0.0, 20.0), (0.0, -6.0)),
            Node::new((40.0, 20.0), (40.0, -6.0), (40.0, 20.0)),
            Node::new((37.0, 20.0), (37.0, 20.0), (37.0, -2.0)),
            Node::new((3.0, 20.0), (3.0, -2.0), (3.0, 20.0)),
        ],
        closed: true,
    };
    let middle = arch.to_path().bounding_box().center();
    assert!(!inside(&arch.to_path(), middle));
    assert!(inside(&arch.to_path(), roomy(&arch, middle)));
}

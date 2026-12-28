//! Collars and hoods, on invented shapes.

#![allow(clippy::unwrap_used)]

use kurbo::{Affine, ParamCurve, Point, Shape};
use schnitt_kern::collar::{Changed, CollarError, Field, Half, Kind, Made, Mark, Part, Settings, Tick, What, collar};
use schnitt_kern::measure::{length, seams, segment_length};
use schnitt_kern::shape::{backwards, crosses_itself};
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
    Piece { outline, inner: vec![Line::polyline([(2.0, 30.0), (20.0, 30.0)])] }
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
        let turned = |l: &Line| l.turned(by);
        let l = turned(&piece.outline);
        Piece { outline: if back { backwards(&l) } else { l }, inner: piece.inner.iter().map(turned).collect() }
    };
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 0.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.2)].into_iter().flat_map(|by| [of(by, false), of(by, true)]).collect()
}

/// The seam as long as the first one of `like`, which is its neck.
fn neck_of(piece: &Piece, like: &Piece) -> usize {
    let long = seams(&like.outline)[0].length;
    seams(&piece.outline).iter().position(|s| (s.length - long).abs() < 1e-6).unwrap()
}

fn make(set: &Settings) -> Result<Made, CollarError> {
    let (f, b) = (front(), behind());
    collar(Half { piece: &f, neck: 0 }, Half { piece: &b, neck: 0 }, set)
}

fn with(kind: Kind, measures: &[(Field, f64)]) -> Settings {
    let mut set = Settings::of(kind);
    measures.iter().for_each(|(f, v)| set.set(*f, *v));
    set
}

fn area(line: &Line) -> f64 {
    line.to_path().area().abs()
}

fn off(line: &Line, p: Point) -> f64 {
    line.nearest(p).unwrap().distance
}

/// Does `part` lie on `whole` everywhere?
fn lies_on(part: &Line, whole: &Line) -> bool {
    part.iter_segments().all(|c| (0..=8).all(|k| off(whole, c.eval(f64::from(k) / 8.0)) < 1e-4))
}

fn collars(made: &Made) -> impl Iterator<Item = &Part> {
    made.parts.iter().filter(|p| matches!(p.what, What::Collar | What::UnderCollar | What::UpperCollar))
}

fn part(made: &Made, what: What) -> &Part {
    made.parts.iter().find(|p| p.what == what).unwrap()
}

fn mark(part: &Part, mark: Mark) -> Point {
    part.notches.iter().find(|(m, _)| *m == mark).unwrap().1
}

/// How far along the seam from the centre back a mark is.
fn far(part: &Part, m: Mark) -> f64 {
    let on = part.sewn.nearest(mark(part, m)).unwrap();
    assert!(on.distance < 1e-4);
    (0..on.seg).map(|i| segment_length(&part.sewn, i)).sum::<f64>() + part.sewn.into_segment(&on)
}

fn whole_neck(made: &Made) -> f64 {
    made.necks[0] + made.necks[1]
}

/// The kinds whose collar is sewn to both necks, and not cut in one with a piece.
fn has_whole_seam(kind: Kind) -> bool {
    !matches!(kind, Kind::Shawl | Kind::Cascade | Kind::CutOn | Kind::CutOnFront | Kind::Bolero)
}

/// The length that is sewn to the necks, without what laps over in front.
fn sewn(made: &Made, set: &Settings) -> f64 {
    let lap = if matches!(set.kind, Kind::StandClose | Kind::StandStraight | Kind::Chalice | Kind::Shirt | Kind::ShirtStand) {
        set.get(Field::Overlap)
    } else {
        0.0
    };
    match set.kind {
        Kind::OneSided => 0.5 * length(&collars(made).next().unwrap().sewn),
        Kind::ShirtStand => length(&part(made, What::Stand).sewn) - lap,
        Kind::HoodTwo => length(&part(made, What::Hood).sewn),
        Kind::HoodThree => length(&part(made, What::HoodSide).sewn) + length(&part(made, What::HoodStrip).sewn),
        _ => length(&collars(made).next().unwrap().sewn) - lap,
    }
}

#[test]
fn the_seam_is_as_long_as_the_necks_whatever_way_the_pieces_lie() {
    for kind in Kind::ALL.into_iter().filter(|k| has_whole_seam(*k)) {
        for (wider, lower) in [(0.0, 0.0), (0.7, 0.4), (2.0, 1.0)] {
            // Far out on the shoulder the neck has to be lower, too.
            let lower = if kind == Kind::Roof { 3.0 + lower } else { lower };
            let set = with(kind, &[(Field::Wider, wider), (Field::LowerFront, lower), (Field::LowerBack, lower)]);
            let plain = make(&set).unwrap();
            for (f, b) in others(&front()).iter().zip(others(&behind()).iter().rev()) {
                let made = collar(Half { piece: f, neck: neck_of(f, &front()) }, Half { piece: b, neck: neck_of(b, &behind()) }, &set).unwrap();
                assert!((sewn(&made, &set) - whole_neck(&made)).abs() < 1e-5, "{kind:?} {wider}: {} {}", sewn(&made, &set), whole_neck(&made));
                assert!((whole_neck(&made) - whole_neck(&plain)).abs() < 1e-5, "{kind:?} {wider}");
                for (p, q) in made.parts.iter().zip(&plain.parts) {
                    assert!((area(&p.outline) - area(&q.outline)).abs() < 1e-3, "{kind:?} {:?}", p.what);
                    assert!((length(&p.sewn) - length(&q.sewn)).abs() < 1e-5, "{kind:?} {:?}", p.what);
                }
            }
        }
    }
}

/// The seam that `new`, or the piece as it was, has for the collar.
fn taken(new: Option<&Changed>, old: &Piece) -> f64 {
    new.map_or(seams(&old.outline)[0].length, |c| length(&c.sewn))
}

#[test]
fn the_necks_told_are_those_of_the_pieces_given_back() {
    for kind in Kind::ALL.into_iter().filter(|k| has_whole_seam(*k)) {
        let made = make(&Settings::of(kind)).unwrap();
        let there = [taken(made.front.as_ref(), &front()), taken(made.back.as_ref(), &behind())];
        assert!(there.iter().zip(made.necks).all(|(a, b)| (a - b).abs() < 1e-5), "{kind:?} {there:?} {:?}", made.necks);
    }
}

#[test]
fn every_part_is_whole_and_its_lines_lie_on_it() {
    for kind in Kind::ALL {
        let made = make(&Settings::of(kind)).unwrap();
        for p in &made.parts {
            assert!(p.outline.closed && !crosses_itself(&p.outline), "{kind:?} {:?}", p.what);
            // A facing may end on the shoulder before the seam does.
            let edges = [(!matches!(p.what, What::FrontFacing | What::BackFacing)).then_some(&p.sewn), p.centre.as_ref(), p.joins.as_ref()];
            assert!(edges.into_iter().flatten().all(|l| lies_on(l, &p.outline)), "{kind:?} {:?}", p.what);
            assert!(p.notches.iter().all(|(_, q)| off(&p.outline, *q) < 1e-4), "{kind:?} {:?}", p.what);
            assert!((p.grain.hypot() - 1.0).abs() < 1e-9);
        }
        for (new, old) in [(&made.front, front()), (&made.back, behind())] {
            let Some(new) = new else { continue };
            assert!(!crosses_itself(&new.piece.outline) && lies_on(&new.sewn, &new.piece.outline), "{kind:?}");
            assert_eq!(new.segments.len(), new.piece.outline.segments());
            assert_eq!(new.piece.inner, old.inner);
            // Armhole, side and hem stay as they are.
            for i in 2..5 {
                assert!(new.segments.contains(&Some(i)), "{kind:?} {i}");
                if !(kind == Kind::Bolero && i == 4) {
                    assert!(lies_on(&line_of(&old.outline, i), &new.piece.outline), "{kind:?} {i}");
                }
            }
        }
    }
}

fn line_of(outline: &Line, i: usize) -> Line {
    let n = &outline.nodes;
    Line { nodes: vec![n[i], n[(i + 1) % n.len()]], closed: false }
}

#[test]
fn the_shoulder_is_marked_where_the_necks_meet() {
    for kind in Kind::ALL.into_iter().filter(|k| has_whole_seam(*k)) {
        let made = make(&Settings::of(kind)).unwrap();
        // The collar on a stand is sewn to that, not to the neck.
        let on_neck = |p: &&Part| p.what == What::Stand || p.what == What::Hood || (kind != Kind::ShirtStand && collars(&made).any(|c| c == *p));
        for p in made.parts.iter().filter(on_neck) {
            let at = if kind == Kind::OneSided { 2.0 * made.necks[1] } else { made.necks[1] };
            assert!((far(p, Mark::Shoulder) - at).abs() < 1e-3, "{kind:?} {:?}: {at}", p.what);
        }
    }
}

#[test]
fn the_upper_layer_is_larger_outside_and_the_same_at_the_seam() {
    for kind in Kind::ALL.into_iter().filter(|k| has_whole_seam(*k) && k.ticks().iter().any(|(t, _)| *t == Tick::Upper)) {
        let set = with(kind, &[(Field::Roll, 0.5)]);
        let made = make(&set).unwrap();
        let (under, upper) = (part(&made, What::UnderCollar), part(&made, What::UpperCollar));
        assert!((length(&under.sewn) - length(&upper.sewn)).abs() < 1e-9, "{kind:?}");
        assert!(area(&upper.outline) > area(&under.outline), "{kind:?}");
        if let (Some(a), Some(b), false) = (&under.centre, &upper.centre, kind == Kind::Trim) {
            assert!((length(b) - length(a) - 0.5).abs() < 1e-5, "{kind:?}: {} {}", length(a), length(b));
            assert!(upper.fold && !under.fold);
        }
        // Without the extra width the layers are the same, and without the tick there is one.
        let made = make(&with(kind, &[(Field::Roll, 0.0)])).unwrap();
        assert!((area(&part(&made, What::UnderCollar).outline) - area(&part(&made, What::UpperCollar).outline)).abs() < 1e-6, "{kind:?}");
        let mut one = set.clone();
        one.tick(Tick::Upper, false);
        let made = make(&one).unwrap();
        assert_eq!(collars(&made).map(|p| p.what).collect::<Vec<_>>(), [What::Collar], "{kind:?}");
    }
}

#[test]
fn a_collar_is_as_high_behind_as_was_asked() {
    let centre = |set: &Settings| length(collars(&make(set).unwrap()).next().unwrap().centre.as_ref().unwrap());
    for kind in [Kind::StandClose, Kind::StandStraight, Kind::Chalice] {
        for height in [2.0, 4.5] {
            assert!((centre(&with(kind, &[(Field::Height, height)])) - height).abs() < 1e-6, "{kind:?}");
        }
    }
    for kind in [Kind::Shirt, Kind::Convertible, Kind::Round] {
        for fall in [4.0, 6.5] {
            let set = with(kind, &[(Field::Fall, fall)]);
            assert!((centre(&set) - set.get(Field::Stand) - fall).abs() < 1e-5, "{kind:?}");
        }
    }
    // On the front the stand is a little higher behind than at the shoulder.
    for kind in [Kind::LayDown, Kind::RoundLaid, Kind::LongPoint, Kind::Sailor, Kind::Roof, Kind::WideLapel, Kind::HollowLapel] {
        let set = Settings::of(kind);
        let more = centre(&set) - set.get(Field::Stand) - set.get(Field::Fall);
        assert!((0.0..=0.5 + 1e-6).contains(&more), "{kind:?} {more}");
    }
}

#[test]
fn a_shirt_collar_fits_its_stand() {
    for (raise, stand) in [(2.0, 2.5), (3.0, 3.0), (5.0, 4.0)] {
        let made = make(&with(Kind::ShirtStand, &[(Field::Raise, raise), (Field::Stand, stand)])).unwrap();
        let band = part(&made, What::Stand);
        let edge = length(band.joins.as_ref().unwrap());
        assert!(edge < whole_neck(&made));
        assert!(collars(&made).all(|p| (length(&p.sewn) - edge).abs() < 1e-5));
        // It runs up from the centre front of the stand's edge, not from the end of what laps over.
        assert!(collars(&made).all(|p| (far(p, Mark::CentreFront) - edge).abs() < 1e-4));
    }
}

#[test]
fn a_hood_with_a_strip_is_the_one_with_two_halves_taken_apart() {
    for (strip, at_neck) in [(4.0, 0.0), (5.0, 1.0)] {
        let set = with(Kind::HoodThree, &[(Field::Strip, strip), (Field::StripIn, at_neck)]);
        let made = make(&set).unwrap();
        let (side, band) = (part(&made, What::HoodSide), part(&made, What::HoodStrip));
        // The seams between them have one length, with the notches as far along.
        let seam = |p: &Part| p.joins.clone().unwrap();
        assert!((length(&seam(side)) - length(&seam(band))).abs() < 1e-4, "{} {}", length(&seam(side)), length(&seam(band)));
        let places = |p: &Part| -> Vec<f64> {
            let l = seam(p);
            let at = |q: Point| {
                let on = l.nearest(q).unwrap();
                (0..on.seg).map(|i| segment_length(&l, i)).sum::<f64>() + l.into_segment(&on)
            };
            p.notches.iter().filter(|(m, _)| *m == Mark::Match).map(|(_, q)| at(*q)).collect()
        };
        let (a, b) = (places(side), places(band));
        assert!(!a.is_empty() && a.len() == b.len());
        assert!(a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 1e-3), "{a:?} {b:?}");
        // What the strip is narrower at the neck, the sides are wider there.
        let straight = make(&with(Kind::HoodThree, &[(Field::Strip, strip), (Field::StripIn, 0.0)])).unwrap();
        assert!((length(&part(&straight, What::HoodStrip).sewn) - length(&band.sewn) - at_neck).abs() < 1e-5);
    }
}

#[test]
fn a_collar_cut_in_one_with_the_front_is_as_long_as_the_back_neck() {
    for kind in [Kind::Shawl, Kind::Cascade, Kind::CutOnFront] {
        for (f, b) in others(&front()).iter().zip(others(&behind()).iter().rev()) {
            let made =
                collar(Half { piece: f, neck: neck_of(f, &front()) }, Half { piece: b, neck: neck_of(b, &behind()) }, &Settings::of(kind)).unwrap();
            let (front, back) = (made.front.unwrap(), made.back.unwrap());
            assert!((length(&front.sewn) - length(&back.sewn)).abs() < 1e-5, "{kind:?}");
            assert!(front.sewn.nodes.iter().any(|n| off(&f.outline, n.p) < 1e-4), "it begins on the shoulder");
            assert!((length(&made.parts[0].sewn) - made.necks[1]).abs() < 1e-5);
        }
    }
}

#[test]
fn a_shawls_facing_is_larger_outside_by_the_roll() {
    for kind in [Kind::Shawl, Kind::Cascade] {
        let made = |roll: f64| make(&with(kind, &[(Field::Roll, roll)])).unwrap();
        let (plain, larger) = (made(0.0), made(0.5));
        let centre = |m: &Made| length(m.parts[0].centre.as_ref().unwrap());
        assert!((centre(&larger) - centre(&plain) - 0.5).abs() < 1e-6);
        assert!(area(&larger.parts[0].outline) > area(&plain.parts[0].outline));
        assert_eq!(plain.front, larger.front, "the front itself stays");
    }
}

#[test]
fn a_collar_cut_in_one_with_both_has_one_shoulder_seam() {
    for kind in [Kind::CutOn, Kind::Bolero] {
        for round in [0.0, 1.0, 1.7] {
            let made = make(&with(kind, &[(Field::Round, round)])).unwrap();
            let (front, back) = (made.front.unwrap(), made.back.unwrap());
            assert!((length(&front.sewn) - length(&back.sewn)).abs() < 1e-3, "{kind:?} {round}");
        }
    }
}

#[test]
fn a_short_jacket_keeps_the_names_of_the_piece() {
    let long = make(&Settings::of(Kind::Bolero)).unwrap().front.unwrap();
    let short = make(&with(Kind::Bolero, &[(Field::Shorter, 9.0)])).unwrap();
    let front = short.front.unwrap();
    let low = |c: &Changed| c.piece.outline.to_path().bounding_box().y1;
    assert!((low(&long) - low(&front) - 9.0).abs() < 1e-3, "{} {}", low(&long), low(&front));
    assert_eq!(front.segments.len(), front.piece.outline.segments());
    assert_eq!(front.from.len(), front.piece.inner.len());
    for (i, from) in front.segments.iter().enumerate().filter(|(_, s)| matches!(s, Some(2 | 3))) {
        assert!(lies_on(&line_of(&front.piece.outline, i), &line_of(&self::front().outline, from.unwrap())));
    }
    // The hem is new, or the old one's place.
    assert!(front.segments.iter().filter(|s| s.is_none() || **s == Some(4)).count() > 0);
}

#[test]
fn opening_a_standing_collar_takes_from_the_dart() {
    let (f, b) = (schnitt_kern::sample::front().0, behind());
    let make = |kind: Kind, cm: f64| {
        let set = with(kind, &[(Field::Open, cm), (Field::FacingShoulder, 1.5)]);
        collar(Half { piece: &f, neck: 0 }, Half { piece: &b, neck: 0 }, &set).unwrap()
    };
    let mouth = |c: &Changed| {
        let nodes = &c.piece.outline.nodes;
        let tip = nodes.iter().position(|n| n.p.distance(schnitt_kern::sample::TIP) < 1e-6).unwrap();
        nodes[(tip + nodes.len() - 1) % nodes.len()].p.distance(nodes[(tip + 1) % nodes.len()].p)
    };
    for kind in [Kind::CutOn, Kind::CutOnFront] {
        let (plain, open) = (make(kind, 0.0).front.unwrap(), make(kind, 0.8).front.unwrap());
        assert!(mouth(&open) < mouth(&plain) - 0.1, "{kind:?}");
        // The seams stay, and the edge gets longer.
        assert!((length(&open.sewn) - length(&plain.sewn)).abs() < 1e-5, "{kind:?}");
        assert!(lies_on(&open.sewn, &open.piece.outline), "{kind:?}");
        let around = |c: &Changed| length(&c.piece.outline);
        assert!(around(&open) > around(&plain), "{kind:?} {} {}", around(&open), around(&plain));
        assert_eq!(open.segments.len(), open.piece.outline.segments());
    }
}

#[test]
fn it_says_why_there_is_no_collar() {
    let say = |set: &Settings| make(set).unwrap_err();
    assert_eq!(say(&with(Kind::CutOn, &[(Field::Open, 0.8)])), CollarError::NoDart);
    assert_eq!(say(&with(Kind::Round, &[(Field::Wider, 12.0)])), CollarError::ShortShoulder);
    assert_eq!(say(&with(Kind::HollowLapel, &[(Field::Gorge, 4.0)])), CollarError::HighGorge);
    assert_eq!(say(&with(Kind::Shawl, &[(Field::Begin, 50.0)])), CollarError::NoRoom);

    let (f, b) = (front(), behind());
    let of = |front: Half<'_>, kind: Kind| collar(front, Half { piece: &b, neck: 0 }, &Settings::of(kind)).map(|_| ());
    assert_eq!(of(Half { piece: &f, neck: 99 }, Kind::StandClose), Err(CollarError::NoOutline));
    // A whole front works for a collar that needs only the length of its neck.
    let whole = Piece {
        outline: Line {
            nodes: vec![
                Node::new((-7.0, 0.0), (-7.0, 0.0), (-6.0, 10.0)),
                Node::new((7.0, 0.0), (6.0, 10.0), (7.0, 0.0)),
                Node::corner((19.0, 4.0)),
                Node::corner((22.0, 43.0)),
                Node::corner((-22.0, 43.0)),
                Node::corner((-19.0, 4.0)),
            ],
            closed: true,
        },
        inner: vec![],
    };
    let made = collar(Half { piece: &whole, neck: 0 }, Half { piece: &b, neck: 0 }, &Settings::of(Kind::StandClose)).unwrap();
    assert!((made.necks[0] - 0.5 * seams(&whole.outline)[0].length).abs() < 1e-6);
    assert_eq!(of(Half { piece: &whole, neck: 0 }, Kind::LayDown), Err(CollarError::WholePiece));
}

#[test]
fn a_front_that_laps_over_already_counts_from_its_centre() {
    let mut lapped = front();
    lapped.outline.nodes.push(Node::corner((-2.0, 43.0)));
    lapped.outline.nodes[5] = Node::corner((0.0, 43.0));
    lapped.outline.nodes[0] = Node::new((0.0, 8.0), (-1.0, 8.0), (4.5, 8.0));
    lapped.outline.nodes[0].smooth = true;
    lapped.outline.nodes.push(Node::new((-2.0, 8.0), (-2.0, 8.0), (-1.0, 8.0)));
    lapped.outline.nodes.rotate_right(1);
    let b = behind();
    for kind in [Kind::StandStraight, Kind::LayDown] {
        let set = with(kind, &[(Field::Past, 2.0), (Field::LowerFront, 0.0), (Field::Wider, 0.0)]);
        let made = collar(Half { piece: &lapped, neck: 0 }, Half { piece: &b, neck: 0 }, &set).unwrap();
        let plain = make(&with(kind, &[(Field::LowerFront, 0.0), (Field::Wider, 0.0)])).unwrap();
        assert!((made.necks[0] - plain.necks[0]).abs() < 1e-5, "{kind:?} {:?} {:?}", made.necks, plain.necks);
        assert!((sewn(&made, &set) - whole_neck(&made)).abs() < 1e-5);
    }
}

#[test]
fn whatever_is_asked_there_is_a_collar_or_a_reason() {
    let long = |mut piece: Piece| {
        piece.outline.nodes[4..].iter_mut().for_each(|n| *n = Node::corner((n.p.x, 70.0)));
        piece
    };
    let (f, b) = (long(front()), long(behind()));
    let make = |set: &Settings| collar(Half { piece: &f, neck: 0 }, Half { piece: &b, neck: 0 }, set);
    // What the neck of the piece itself can stand in the way of.
    let depends = |e: CollarError| matches!(e, CollarError::NoDart | CollarError::HighGorge | CollarError::Lies);
    for kind in Kind::ALL {
        for entry in kind.fields() {
            let ((least, most), (from, to)) = (entry.field.range(), entry.usual);
            assert!(least <= from && from <= entry.value && entry.value <= to && to <= most, "{kind:?} {entry:?}");
            // At the ends of its range a measure may be refused, but the collar not come out wrong.
            for (v, usual) in [(from, true), (to, true), (least, false), (most, false)] {
                let set = with(kind, &[(entry.field, v)]);
                match make(&set) {
                    Ok(made) if has_whole_seam(kind) => {
                        assert!((sewn(&made, &set) - whole_neck(&made)).abs() < 1e-4, "{kind:?} {:?} {v}", entry.field);
                    }
                    Ok(_) => {}
                    Err(e) => assert!(!usual || depends(e), "{kind:?} {:?} {v}: {e}", entry.field),
                }
            }
        }
        for (tick, on) in kind.ticks() {
            let mut set = Settings::of(kind);
            set.tick(*tick, !on);
            assert!(make(&set).is_ok(), "{kind:?} {tick:?}");
        }
    }
}

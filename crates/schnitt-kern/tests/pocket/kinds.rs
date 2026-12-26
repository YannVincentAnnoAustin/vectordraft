use super::near;
use kurbo::{ParamCurve, ParamCurveArclen, Point, Shape, Vec2};
use schnitt_kern::allowance::darts;
use schnitt_kern::measure::{area, length, seams};
use schnitt_kern::meet::inside;
use schnitt_kern::pocket::{At, Corner, Field, Kind, Made, Part, PocketError, Settings, Tick, What, pocket};
use schnitt_kern::{Line, Node, Piece};

const DOWN: Vec2 = Vec2::new(0.0, 1.0);
/// The corner between waist and side of the invented skirt front.
const CORNER: Point = Point::new(21.0, 0.0);

/// Half a skirt front: the centre front at the left, the waist up to the corner, a rounded hip.
fn skirt(dart: Option<f64>) -> Piece {
    let mut nodes = vec![Node::corner((0.0, 1.0))];
    if let Some(x) = dart {
        nodes.extend([(x, 0.6), (x + 1.0, 9.0), (x + 2.0, 0.55)].map(Node::corner));
    }
    nodes.extend([
        Node::new(CORNER, CORNER, (22.5, 6.0)),
        Node { smooth: true, ..Node::new((24.0, 19.0), (24.0, 13.0), (24.0, 25.0)) },
        Node::corner((24.0, 54.0)),
        Node::corner((0.0, 54.0)),
    ]);
    Piece { outline: Line { nodes, closed: true }, inner: vec![Line::polyline([(0.0, 19.0), (24.0, 19.0)])] }
}

/// Half a trouser front with its crotch at the left.
fn trousers(dart: bool) -> Piece {
    let mut nodes = vec![Node::corner((2.0, 0.5))];
    if dart {
        nodes.extend([(12.0, 0.2), (13.0, 9.5), (14.0, 0.2)].map(Node::corner));
    }
    nodes.extend([
        Node::new((23.0, 0.0), (23.0, 0.0), (24.5, 7.0)),
        Node { smooth: true, ..Node::new((25.5, 18.0), (25.5, 13.0), (25.5, 24.0)) },
        Node::corner((22.0, 80.0)),
        Node::corner((4.0, 80.0)),
        Node::new((-4.0, 27.0), (0.0, 50.0), (0.5, 26.5)),
        Node { smooth: true, ..Node::new((1.0, 18.0), (0.9, 23.0), (1.2, 14.0)) },
    ]);
    Piece { outline: Line { nodes, closed: true }, inner: vec![] }
}

fn part(m: &Made, what: What) -> &Part {
    m.parts.iter().find(|p| p.what == what).unwrap()
}

/// How much of `line` runs along `edge`.
fn shared(line: &Line, edge: &Line) -> f64 {
    let on = |p: Point| edge.nearest(p).is_some_and(|n| n.distance < 1e-3);
    line.iter_segments()
        .enumerate()
        .filter(|(_, s)| [0.1, 0.5, 0.9].iter().all(|t| on(s.eval(*t))))
        .map(|(i, _)| schnitt_kern::measure::segment_length(line, i))
        .sum()
}

/// How long the seams along the waist are together.
fn upper_edge(bag: &Line) -> f64 {
    seams(bag).into_iter().filter(|s| s.start.y < 2.5 && s.end.y < 2.5).map(|s| s.length).sum()
}

fn opening(m: &Made) -> Line {
    part(m, What::LargeBag).lines.iter().find(|(w, _)| *w == What::Opening).unwrap().1.clone()
}

fn at_corner(piece: &Piece, set: &Settings) -> Result<Made, PocketError> {
    let (_, at) = Corner::nearest(piece, CORNER + (1.0, 1.0), DOWN)?;
    assert!(at.distance(CORNER) < 3.0);
    pocket(piece, At::Seams { waist: at + (-2.0, 0.0), side: at + (0.5, 3.0) }, set, DOWN)
}

fn with(kind: Kind, fields: &[(Field, f64)], ticks: &[(Tick, bool)]) -> Settings {
    let mut set = Settings::of(kind);
    fields.iter().for_each(|(f, v)| set.set(*f, *v));
    ticks.iter().for_each(|(t, on)| set.tick(*t, *on));
    set
}

/// What is sewn together is as long: the opening on front, small bag and facing; the waist and the side of
/// the corner on the large bag; and the front with the corner is the piece it was.
#[test]
fn what_is_sewn_together_is_as_long() {
    for kind in [Kind::Slant, Kind::Trousers, Kind::Round, Kind::Square, Kind::Jeans] {
        for piece in [skirt(None), trousers(false)] {
            let set = with(kind, &[], &[(Tick::Facing, true), (Tick::TurnIn, false), (Tick::Cloth, true)]);
            let m = at_corner(&piece, &set).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            let rest = m.rest.as_ref().unwrap();
            let open = opening(&m);
            for line in [&rest.piece.outline, &part(&m, What::SmallBag).outline, &part(&m, What::Facing).outline, &rest.corner] {
                near(shared(line, &open), length(&open), 1e-6);
            }
            near(area(&rest.piece.outline) + area(&rest.corner), area(&piece.outline), 1e-6);
            // The corner's waist and side seam are on the large bag, as long as asked for.
            let all = seams(&piece.outline);
            for (s, cm) in all.iter().take(2).zip([set.get(Field::Waist), set.get(Field::Side)]) {
                let edge = schnitt_kern::measure::seam_line(&piece.outline, s);
                near(shared(&rest.corner, &edge), cm, 1e-6);
                let on_bag = shared(&part(&m, What::LargeBag).outline, &edge);
                assert!(on_bag >= cm - 1e-6, "{kind:?}: {on_bag} of {cm}");
                near(shared(&rest.piece.outline, &edge), s.length - cm, 1e-6);
                near(shared(&part(&m, What::Cloth).outline, &edge).min(cm), cm, 1e-6);
            }
            // Below the opening both bags are the same.
            let (small, large) = (&part(&m, What::SmallBag).outline, &part(&m, What::LargeBag).outline);
            let below = set.get(Field::Below);
            let side = schnitt_kern::measure::seam_line(&piece.outline, &all[1]);
            near(shared(small, &side), below, 1e-6);
            near(shared(large, &side), set.get(Field::Side) + below, 1e-6);
            if kind != Kind::Trousers {
                near(area(large) - area(small), area(&rest.corner), 1e-6);
                near(large.to_path().bounding_box().height(), set.get(Field::Depth), 1.2);
            }
        }
    }
}

#[test]
fn a_turn_in_folds_back_onto_the_front() {
    let piece = skirt(None);
    let set = with(Kind::Slant, &[(Field::TurnInWidth, 2.5)], &[]);
    let m = at_corner(&piece, &set).unwrap();
    let rest = m.rest.as_ref().unwrap();
    let open = opening(&m);
    let added = area(&rest.piece.outline) + area(&rest.corner) - area(&piece.outline);
    // A strip 2.5 cm wide whose ends slant a little.
    assert!((added / (2.5 * length(&open)) - 1.0).abs() < 0.2, "{added}");
    let fold = &m.drawn.iter().find(|(w, _)| *w == What::Fold).unwrap().1[0];
    near(length(fold), length(&open), 1e-9);
    // Every corner of it lies on the front's edge or in the front once it is folded.
    let mirror = kurbo::Affine::reflect(open.nodes[0].p, open.nodes[1].p - open.nodes[0].p);
    let region = piece.outline.to_path();
    let beyond: Vec<Point> = rest
        .piece
        .outline
        .nodes
        .iter()
        .map(|n| n.p)
        .filter(|p| {
            open.nearest(*p).unwrap().distance > 1e-6 && inside(&rest.corner.to_path(), *p)
                || !inside(&region, *p) && piece.outline.nearest(*p).unwrap().distance > 1e-6
        })
        .collect();
    assert!(beyond.len() > 1);
    for p in beyond {
        let q = mirror * p;
        assert!(inside(&region, q) || piece.outline.nearest(q).unwrap().distance < 1e-3, "{p:?}");
        near(open.nearest(p).unwrap().distance, 2.5, 0.5);
    }
    // Each segment knows the one it lies on or mirrors.
    assert_eq!(rest.segments.len(), rest.piece.outline.segments());
}

/// A dart that lies in the corner goes with it, and is closed in the large bag. One beside the opening
/// stays in the front, and is closed in both bags.
#[test]
fn darts_in_the_bags_are_closed() {
    for (x, waist, in_front, kinds) in [(15.0, 9.0, 0, [Kind::Round, Kind::Square]), (10.5, 5.0, 1, [Kind::Slant, Kind::Round])] {
        let piece = skirt(Some(x));
        for kind in kinds {
            let set = with(kind, &[(Field::Waist, waist), (Field::Past, 5.0)], &[(Tick::Cloth, true)]);
            let m = at_corner(&piece, &set).unwrap_or_else(|e| panic!("{x} {kind:?}: {e}"));
            assert_eq!(darts(&m.rest.as_ref().unwrap().piece.outline).len(), in_front);
            for p in &m.parts {
                assert!(darts(&p.outline).is_empty(), "{kind:?} {:?}", p.what);
            }
            // The upper edge of the large bag is the sewn waist: the mouth of the dart doesn't count.
            near(upper_edge(&part(&m, What::LargeBag).outline), waist + 5.0, 0.05);
            // On the corner that came off the dart is open.
            let corner = &m.rest.as_ref().unwrap().corner;
            near(shared(corner, &piece.outline), waist + set.get(Field::Side) + if in_front == 0 { 2.0 * 8.5 } else { 0.0 }, 0.1);
        }
    }
}

#[test]
fn a_dart_drawn_as_lines_counts_like_one_in_the_outline() {
    let notched = skirt(Some(15.0));
    let mut drawn = skirt(None);
    let on = |x: f64| drawn.outline.nearest(Point::new(x, 0.0)).unwrap().p;
    let (a, b) = (on(15.0), on(17.0));
    drawn.inner.push(Line::polyline([a, Point::new(16.0, 9.0), b]));
    let set = with(Kind::Round, &[(Field::Waist, 9.0)], &[]);
    let [m, k] = [&notched, &drawn].map(|p| at_corner(p, &set).unwrap());
    let size = |m: &Made| area(&part(m, What::LargeBag).outline);
    near(size(&m), size(&k), 0.7);
    for m in [&m, &k] {
        near(upper_edge(&part(m, What::LargeBag).outline), 9.0 + 2.5, 0.05);
    }
}

/// Nothing is drawn wrong in silence: what can't be done has its reason.
#[test]
fn what_cannot_be_done_is_refused() {
    let front = |piece: &Piece, kind, fields: &[(Field, f64)]| at_corner(piece, &with(kind, fields, &[])).map(|_| ());
    // The opening would run through the dart.
    assert_eq!(front(&skirt(Some(15.0)), Kind::Slant, &[(Field::Waist, 4.5), (Field::Side, 20.0)]), Err(PocketError::ThroughDart));
    assert_eq!(front(&skirt(None), Kind::Slant, &[(Field::Waist, 25.0)]), Err(PocketError::SeamTooShort));
    assert_eq!(front(&skirt(None), Kind::Slant, &[(Field::Depth, 12.0)]), Err(PocketError::Shallow));
    let piece = skirt(None);
    let (waist, centre) = (Point::new(10.0, 0.5), Point::new(15.0, 0.3));
    let same = pocket(&piece, At::Seams { waist, side: centre }, &Settings::of(Kind::Slant), DOWN);
    assert_eq!(same, Err(PocketError::NoCorner));
    let hidden = pocket(&skirt(Some(8.0)), At::Seams { waist: Point::new(8.6, 5.0), side: Point::new(24.0, 15.0) }, &Settings::of(Kind::Slant), DOWN);
    assert_eq!(hidden, Err(PocketError::OnDart));
    let long = with(Kind::InSeam, &[(Field::Length, 60.0)], &[]);
    assert_eq!(pocket(&piece, At::Seam(1), &long, DOWN), Err(PocketError::SeamTooShort));
}

/// The same pocket comes out whichever way the outline runs.
#[test]
fn a_piece_drawn_the_other_way_round_gets_the_same_pocket() {
    let piece = skirt(Some(15.0));
    let turned = Piece { outline: schnitt_kern::shape::backwards(&piece.outline), inner: vec![] };
    for kind in [Kind::Square, Kind::Round] {
        let set = with(kind, &[(Field::Waist, 9.0)], &[]);
        let [a, b] = [&piece, &turned].map(|p| at_corner(p, &set).unwrap());
        assert_eq!(a.parts.len(), b.parts.len());
        for (a, b) in a.parts.iter().zip(&b.parts) {
            near(area(&a.outline), area(&b.outline), 1e-3);
            near(length(&a.outline), length(&b.outline), 1e-3);
        }
        near(area(&a.rest.unwrap().piece.outline), area(&b.rest.unwrap().piece.outline), 1e-6);
    }
}

#[test]
fn a_single_welt_has_its_width_and_length_and_hangs_with_the_grain() {
    let piece = skirt(None);
    let set = with(Kind::SingleWelt, &[(Field::Length, 14.0), (Field::Welt, 3.5)], &[(Tick::Doubled, false)]);
    let along = Vec2::new(4.0, 1.0);
    let m = pocket(&piece, At::Opening { start: Point::new(5.0, 8.0), along }, &set, DOWN).unwrap();
    let sides: Vec<f64> = seams(&part(&m, What::SingleWelt).outline).iter().map(|s| s.length).collect();
    for (a, b) in sides.iter().zip([14.0, 3.5, 14.0, 3.5]) {
        near(*a, b, 1e-9);
    }
    // Its ends run down with the grain, and so do the sides of the bag, whose lower edge is level.
    let welt = &part(&m, What::SingleWelt).outline.nodes;
    near(welt[1].p.x, welt[2].p.x, 1e-9);
    let bag = part(&m, What::Bag).outline.to_path().bounding_box();
    near(bag.width(), 14.0 * 4.0 / 17f64.sqrt(), 1e-9);
    near(bag.y1, 8.0 + 3.5 + 17.0, 1e-9);
    // Cut double it is twice the size, with the fold in its middle.
    let double = pocket(&piece, At::Opening { start: Point::new(5.0, 8.0), along }, &with(Kind::SingleWelt, &[], &[]), DOWN).unwrap();
    near(area(&part(&double, What::SingleWelt).outline), 2.0 * area(&part(&m, What::SingleWelt).outline), 1e-9);
    near(length(&part(&double, What::SingleWelt).lines[0].1), 14.0, 1e-9);
    // Drawn from the other end it is the same pocket.
    let end = Point::new(5.0, 8.0) + 14.0 * along.normalize();
    let back = pocket(&piece, At::Opening { start: end, along: -along }, &set, DOWN).unwrap();
    near(part(&back, What::Bag).outline.to_path().bounding_box().y1, bag.y1, 1e-9);
}

#[test]
fn a_flap_is_square_pointed_or_round() {
    let piece = skirt(None);
    let at = At::Opening { start: Point::new(6.0, 9.0), along: Vec2::new(1.0, 0.0) };
    let flap = |point: f64, round: f64| {
        let set = with(Kind::Flap, &[(Field::FlapHeight, 5.0), (Field::Point, point), (Field::Rounding, round)], &[]);
        part(&pocket(&piece, at, &set, DOWN).unwrap(), What::Flap).outline.clone()
    };
    near(area(&flap(0.0, 0.0)), 70.0, 1e-9);
    near(area(&flap(1.5, 0.0)), 70.0 + 0.5 * 14.0 * 1.5, 1e-9);
    assert!(area(&flap(0.0, 2.0)) < 70.0 - 1.0);
    near(flap(0.0, 2.0).to_path().bounding_box().height(), 5.0, 1e-6);
}

#[test]
fn a_patch_pocket_has_the_measures_typed_and_its_turn_in_fits_on_it() {
    let piece = skirt(None);
    let set = with(Kind::Patch, &[(Field::Length, 15.0), (Field::Bottom, 13.0), (Field::Height, 15.0), (Field::Point, 2.0)], &[]);
    let m = pocket(&piece, At::Opening { start: Point::new(3.0, 9.0), along: Vec2::new(1.0, 0.0) }, &set, DOWN).unwrap();
    let on = &m.drawn[0].1[0];
    let b = on.to_path().bounding_box();
    near(b.width(), 15.0, 1e-9);
    near(b.height(), 15.0, 1e-9);
    near(on.nodes[2].p.distance(on.nodes[4].p), 13.0, 1e-9);
    near(on.nodes[2].p.y, 9.0 + 13.0, 1e-9);
    let own = &part(&m, What::Patch).outline;
    near(own.to_path().bounding_box().height(), 18.0, 1e-9);
    // Folded over, its ends lie on the pocket's edges.
    for p in own.nodes.iter().map(|n| n.p).filter(|p| p.y < 8.9) {
        let folded = Point::new(p.x, 18.0 - p.y);
        near(on.nearest(folded).unwrap().distance, 0.0, 1e-9);
    }
    // With round corners it is only the corners that go.
    let mut round = set.clone();
    round.set(Field::Rounding, 2.0);
    let round = pocket(&piece, At::Opening { start: Point::new(3.0, 9.0), along: Vec2::new(1.0, 0.0) }, &round, DOWN).unwrap();
    let less = area(own) - area(&part(&round, What::Patch).outline);
    assert!(less > 0.1 && less < 2.0, "{less}");
}

#[test]
fn a_pocket_in_the_seam_opens_where_it_is_said_to() {
    for piece in [skirt(None), Piece { outline: schnitt_kern::shape::backwards(&skirt(None).outline), inner: vec![] }] {
        let all = seams(&piece.outline);
        let side = all.iter().position(|s| s.start.x > 20.0 && s.end.x > 20.0).unwrap();
        let set = with(Kind::InSeam, &[(Field::Top, 4.0), (Field::Length, 15.0)], &[]);
        let m = pocket(&piece, At::Seam(side), &set, DOWN).unwrap();
        assert!(m.rest.is_none() && !m.stands_out);
        let seam = schnitt_kern::measure::seam_line(&piece.outline, &all[side]);
        for what in [What::FrontBag, What::Facing] {
            near(shared(&part(&m, what).outline, &seam), 15.0, 1e-6);
        }
        near(area(&part(&m, What::FrontBag).outline), area(&part(&m, What::BackBag).outline), 1e-6);
        // Notches at both ends, the upper one 4 cm below the waist.
        assert_eq!(m.notches.len(), 2);
        let from_top: Vec<f64> = m
            .notches
            .iter()
            .map(|p| {
                let near = seam.nearest(*p).unwrap();
                let v: f64 = (0..near.seg).map(|i| schnitt_kern::measure::segment_length(&seam, i)).sum::<f64>() + seam.into_segment(&near);
                if seam.nodes[0].p.y < 1.0 { v } else { length(&seam) - v }
            })
            .collect();
        near(from_top[0], 4.0, 1e-6);
        near(from_top[1], 19.0, 1e-6);
    }
}

#[test]
fn a_pocket_that_stands_out_says_so() {
    let at = |x: f64| At::Opening { start: Point::new(x, 9.0), along: Vec2::new(1.0, 0.0) };
    for kind in [Kind::Welt, Kind::SingleWelt, Kind::Flap, Kind::Patch] {
        let out = |x: f64| pocket(&skirt(None), at(x), &Settings::of(kind), DOWN).unwrap().stands_out;
        assert!(!out(5.0) && out(12.0), "{kind:?}");
    }
}

#[test]
fn every_measure_and_part_has_its_own_name() {
    for kind in Kind::ALL {
        assert_eq!(Kind::from_key(kind.key()), Some(kind));
        for (f, v, part) in kind.fields() {
            let (least, most) = f.range();
            assert!((least..=most).contains(v), "{kind:?} {f:?}");
            assert_eq!(Field::from_key(f.key()), Some(*f));
            assert!(Tick::from_key(f.key()).is_none());
            assert!(part.is_none_or(|t| kind.ticks().iter().any(|(k, _)| *k == t)), "{kind:?} {f:?}");
        }
        for (t, _) in kind.ticks() {
            assert_eq!(Tick::from_key(t.key()), Some(*t));
        }
    }
}

/// The smooth edge through the lowest place of a bag, from corner to corner: how far it swings back
/// against the way it turns (degrees), how long it is and how low it comes.
fn free_edge(bag: &Line) -> (f64, f64, f64) {
    let all: Vec<_> = bag.iter_segments().filter(|s| s.p0.distance(s.p3) > 1e-4).collect();
    let n = all.len();
    let way = |i: usize, t: f64| (all[i].eval(t + 1e-4) - all[i].eval(t - 1e-4)).atan2();
    let turn = |a: f64, b: f64| ((b - a).to_degrees() + 540.0) % 360.0 - 180.0;
    let corner = |i: usize| turn(way(i, 0.999), way((i + 1) % n, 0.001)).abs() > 8.0;
    let low = |i: usize| (0..=20).map(|k| all[i].eval(f64::from(k) / 20.0).y).fold(f64::MIN, f64::max);
    let mut first = (0..n).max_by(|a, b| low(*a).total_cmp(&low(*b))).unwrap();
    let lowest = low(first);
    while !corner((first + n - 1) % n) {
        first = (first + n - 1) % n;
    }
    let mut run = vec![first];
    while !corner(run[run.len() - 1]) {
        run.push((run[run.len() - 1] + 1) % n);
    }
    let ways: Vec<f64> = run.iter().flat_map(|i| (0..=100).map(|k| way(*i, 0.001 + 0.00998 * f64::from(k)))).collect();
    let turns: Vec<f64> = ways.windows(2).map(|w| turn(w[0], w[1])).collect();
    let back = turns.iter().filter(|t| **t * turns.iter().sum::<f64>() < 0.0).map(|t| t.abs()).sum();
    (back, run.iter().map(|i| all[*i].arclen(1e-6)).sum(), lowest)
}

/// Closing a dart in a bag turns a part of it. The free edge stays one clean curve all the same, as long on
/// both bags, and comes down as far as before.
#[test]
fn a_closed_dart_leaves_no_dent_in_the_free_edge() {
    for (x, past, depth) in [(8.0, 7.0, 22.0), (9.0, 8.0, 22.0), (9.0, 8.0, 24.0), (10.0, 8.0, 23.0)] {
        for kind in [Kind::Slant, Kind::Round, Kind::Trousers] {
            let set = with(kind, &[(Field::Past, past), (Field::Depth, depth), (Field::Waist, 5.0)], &[]);
            let [dart, plain] = [Some(x), None].map(|d| at_corner(&skirt(d), &set).unwrap_or_else(|e| panic!("{x} {kind:?}: {e}")));
            let [large, small] = [What::LargeBag, What::SmallBag].map(|w| free_edge(&part(&dart, w).outline));
            let [large0, small0] = [What::LargeBag, What::SmallBag].map(|w| free_edge(&part(&plain, w).outline));
            for (now, before) in [(large, large0), (small, small0)] {
                assert!(now.0 <= before.0 + 1.0, "{x} {past} {depth} {kind:?}: swings back {} degrees, uncut {}", now.0, before.0);
                assert!(now.2 >= before.2 - 0.3, "{x} {past} {depth} {kind:?}: comes down to {}, uncut {}", now.2, before.2);
            }
            near(large.1 - small.1, large0.1 - small0.1, 0.05);
        }
    }
}

//! Pockets of the front that begin in a fold or in the dart: the part over the opening is cut in one with the bag.

use kurbo::{Affine, Point, Vec2};

use super::{FRONT, Field, Kind, Leg, Look, NARROW, Outcome, POCKETS, Part, Res, Run, Work};
use super::{across, at_crease, change, clipped, closed, cm, cut_from, drawn, fold, kind, leg, line, on_leg, said};
use crate::bridge::bridged;
use crate::lay_on::run::quarter;
use crate::shape::{Line, Node};
use crate::trousers::run::unit;
use crate::trousers::strip::closing;

const DOWN: Vec2 = Vec2::new(0.0, 1.0);

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            POCKETS,
            "foldPocket",
            "Pocket That Begins in a Fold",
            "A straight fold opens along the crease from the opening of a pocket down, and a hip piece with the pocket bag fills the front beside it.",
            vec![FRONT],
            vec![
                Field::cm("fold", "Cloth in the Fold", 4.0, 1.0, 12.0),
                Field::cm("start", "Fold Begins Below the Waist by", 18.0, 8.0, 26.0),
                Field::cm("atFold", "Opening Below the Waist, at the Fold", 7.5, 2.0, 20.0),
                Field::cm("atSide", "Opening Below the Waist, at the Side", 11.0, 2.0, 24.0),
                Field::cm("welt", "Width of the Welt", 3.0, 1.0, 6.0),
                Field::cm("bag", "Depth of the Bag Below the Welt", 18.0, 6.0, 26.0),
                Field::cm("round", "Round Corners of the Bag", 2.5, 0.5, 6.0),
            ],
        ),
        kind(
            POCKETS,
            "levelPocket",
            "Level Pocket That Ends in the Dart",
            "The opening runs almost level from the side into the dart; the side piece above it is cut in one with the bag and closes the dart.",
            vec![FRONT],
            vec![
                Field::cm("atSide", "Opening Below the Waist, at the Side", 8.0, 2.0, 20.0),
                Field::cm("atDart", "Opening Below the Waist, at the Dart", 5.0, 1.5, 16.0),
                Field::cm("bag", "Depth of the Bag", 26.0, 12.0, 36.0),
                Field::cm("beyond", "Bag Beyond the Dart at the Waist", 1.5, 0.5, 5.0),
            ],
        ),
    ]
}

/// A piece whose outline is `runs`, with the corners after its second and its third run rounded.
fn with_round(piece: usize, leg: &Leg, name: &str, runs: [Run; 4], reach: f64) -> Res<Part> {
    let [top, down, level, up] = runs;
    if down.length() < reach + 0.1 || up.length() < reach + 0.1 || level.length() < 2.0 * reach + 0.1 {
        return Err("The corners of the bag cannot be this round here".into());
    }
    let arc = |a: &Run, b: &Run| Run::of(quarter(a.end(), a.into_end(), b.start(), b.out()), None);
    let down = down.split_along(down.length() - reach).0;
    let level = level.split_along(reach).1;
    let level = level.split_along(level.length() - reach).0;
    let up = up.split_along(reach).1;
    let (one, two) = (arc(&down, &level), arc(&level, &up));
    Ok(cut_from(piece, leg, name, Run::ring([top, down, one, level, two, up]), 2))
}

pub(super) fn in_fold(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut front) = leg(w, 0).map_err(said)?;
    let before = front.clone();
    let wide = front.waist_width();
    let ([left, right], dart) = at_crease(&mut front, 3.0)?;
    let deep = w.get("start");
    let hem = front.hem_height();
    let x = dart.map_or(0.0, |d| d.tip.x);
    let (a, b) = (left.end(), right.start());
    let low = Point::new(x, a.y.max(b.y) + deep);
    if dart.is_some_and(|d| d.tip.y > low.y - 1.0) {
        return Err("The fold must begin below the point of the dart".into());
    }
    // The edges beside the cut, from the waist down to where the fold begins.
    let edge = |top: Point, foot: Point| Run::straight(std::iter::once(top).chain(dart.map(|d| d.tip)).chain([foot]), None);
    let (at_side, at_middle) = (edge(a, low), edge(b, low));
    let far = edge(a, Point::new(x, hem));
    let side_long = front.side.length();
    let (deep_in, deep_out) = (w.get("atFold"), w.get("atSide"));
    let (lower_side, upper_side) = front.side.split_along(side_long - deep_out);
    let p = far.split_along(deep_in).0.end();
    let q = upper_side.start();
    let welt = w.get("welt");
    let way = unit(p - q);
    let under = q + welt * Vec2::new(-way.y, way.x);
    let (at_p, at_q) = (across(&far, under, way).ok_or(NARROW)?, across(&front.side, under, way).ok_or(NARROW)?);
    if at_p.p.y > low.y - 1.0 || p.y > low.y - welt {
        return Err("The pocket must open above the beginning of the fold".into());
    }
    let foot = Point::new(x, 0.5 * (at_p.p.y + at_q.p.y) + w.get("bag"));
    let out_low = front.side.at_height(foot.y).ok_or(NARROW)?;
    if foot.y > hem - 20.0 {
        return Err(NARROW.into());
    }
    let down = |from: Point| far.part(far.far(from), far.far(foot));
    let up = front.side.split(&out_low).1;
    let level = Run::straight([foot, out_low.p], None);
    let opening = Run::straight([q, p], None);
    let hip = [left.clone(), down(a), level.clone(), up.clone()];
    let mut hip = with_round(piece, &front, "Hüftteil mit Taschenbeutel", hip, w.get("round"))?;
    let seam = line([q, p]);
    hip.lines = on_leg(&front, [drawn(seam, "Tascheneingriff", Look::Plain)]);
    let to_q = up.part(0.0, up.far(q));
    let over = [opening.clone(), down(p), level, to_q];
    let mut over = with_round(piece, &front, "Taschenbeutel oben", over, w.get("round"))?;
    over.lines = on_leg(&front, [drawn(line([at_q.p, at_p.p]), "Ansatz Leiste", Look::Help)]);
    let between = front.side.part(front.side.far(at_q.p), side_long - deep_out);
    let strip = Run::ring([opening.clone(), far.part(deep_in, far.far(at_p.p)), Run::straight([at_p.p, at_q.p], None), between]);
    let strip = cut_from(piece, &front, "Taschenleiste", strip, 2);
    // The side of the front moves out by the fold.
    let open = w.get("fold");
    let by = Affine::translate((-open, 0.0));
    let cut_hem = across(&front.hem, Point::new(x, 0.0), DOWN).ok_or(NARROW)?;
    let (inner, outer) = front.hem.split(&cut_hem);
    let mut nodes = front.side.line.nodes.clone();
    nodes.extend(left.line.nodes.iter().copied().chain([low, cut_hem.p].map(Node::corner)));
    front.carry(&[(Line { nodes, closed: true }.without_doubles(), by)]);
    let across_fold = |from: Point| Run::straight([from, by * from], None);
    front.hem = inner.then(across_fold(cut_hem.p)).then(outer.turned(by));
    front.side = lower_side.turned(by);
    let beside = opening.clone().then(at_side.part(deep_in, at_side.length())).turned(by);
    front.waist = beside.then(across_fold(by * low).back().turned(Affine::translate((open, 0.0)))).then(at_middle.back()).then(right.clone());
    clipped(&mut front);
    if crate::shape::crosses_itself(&front.outline()) {
        return Err(NARROW.into());
    }
    let half = Affine::translate((-0.5 * open, 0.0));
    let y = low.y + 3.0;
    let lines = vec![
        fold(low, cut_hem.p),
        fold(by * low, by * cut_hem.p),
        drawn(line([half * low, half * cut_hem.p]), "Faltenmitte", Look::Help),
        drawn(line([Point::new(x, y), Point::new(x - open, y)]), "Faltenrichtung", Look::Arrow),
    ];
    let mut c = change(w, piece, &before, front);
    c.lines = on_leg(&before, lines);
    c.notches = [cut_hem.p, half * cut_hem.p, by * cut_hem.p].map(|p| before.home() * p).to_vec();
    let mut out = Outcome { changes: vec![c], parts: vec![hip, strip, over], ..Outcome::default() };
    cm(&mut out, "Waist before, front", wide);
    cm(&mut out, "Waist of the front and the hip piece", closed(&left) + closed(&right));
    cm(&mut out, "Opening on the front", opening.length());
    cm(&mut out, "Length of the welt", opening.length());
    out.notes.push("The front lies on the hip piece from the waist to the opening");
    Ok(out)
}

pub(super) fn level(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut front) = leg(w, 0).map_err(said)?;
    let before = front.clone();
    let wide = front.waist_width();
    let ([left, right], dart) = at_crease(&mut front, 6.0)?;
    let (a, b) = (left.end(), right.start());
    let long = front.side.length();
    let (lower, upper) = front.side.split_along(long - w.get("atSide"));
    let q = upper.start();
    let deep = w.get("atDart");
    let (p, r) = match dart {
        Some(d) => {
            if deep > a.distance(d.tip) - 0.5 {
                return Err("The opening must end above the point of the dart".into());
            }
            let p = a + deep * unit(d.tip - a);
            let r = across(&Run::straight([b, d.tip], None), q, p - q).ok_or("The opening must end above the point of the dart")?;
            (p, r.p)
        }
        None => (a + deep * DOWN, a + deep * DOWN),
    };
    if q.x > p.x - 3.0 {
        return Err(NARROW.into());
    }
    let beyond = w.get("beyond");
    if closed(&right) < beyond + 1.0 {
        return Err(NARROW.into());
    }
    let more = right.split_along(beyond).0;
    let shut = dart.map_or(Affine::IDENTITY, |d| closing(d.a, d.tip, d.b).inverse());
    // The bag: slanted beyond the dart, round below, and into the side seam.
    let bag = w.get("bag");
    let top = a.midpoint(b);
    let (widest, lowest) = (Point::new(b.x + 4.0, top.y + 0.8 * bag), Point::new(b.x - 3.0, top.y + bag));
    let s = front.side.split_along(long - (0.62 * bag).max(w.get("atSide") + 3.0)).0;
    let up = front.side.split_along(s.length()).1;
    let around = |from: Point| {
        let way = widest - from;
        let one = Run::of(quarter(widest, way, lowest, Vec2::new(-1.0, 0.0)), None);
        let two = Run::of(quarter(lowest, Vec2::new(-1.0, 0.0), s.end(), up.out()), None);
        Run::straight([from, widest], None).then(one).then(two)
    };
    // Closing the dart leaves a small corner at the waist: it is evened out, and the edge stays as long.
    let edge = bridged(&[left.line.clone(), more.turned(shut).line], 2.0);
    let edge = Run::of(edge, left.first()).with_length(left.length() + beyond).ok_or(NARROW)?;
    let joint = edge.split_along(left.length()).0.end();
    let own = Run::ring([edge.clone(), around(edge.end()), up.clone()]);
    let rise = Run::straight([r, b], None);
    let opening = Run::straight([q, r], None);
    let over = Run::ring([opening.clone(), rise.clone(), more.clone(), around(more.end()), up.part(0.0, up.far(q))]);
    let outline = before.outline();
    let on = |r: &Run| crate::book::details::draw::on_piece(&outline, &Line::polyline(around(r.end()).line.iter_segments().map(|s| s.p3)));
    if !on(&more) {
        return Err(NARROW.into());
    }
    let mut own = cut_from(piece, &front, "Taschenbeutel mit Seitenteil", own, 2);
    own.lines = on_leg(&front, [drawn(line([q, p, joint]), "Tascheneingriff", Look::Plain)]);
    own.notches = vec![before.home() * joint];
    let over = cut_from(piece, &front, "Taschenbeutel oben", over, 2);
    front.side = lower;
    front.waist = opening.clone().then(rise).then(right.clone());
    clipped(&mut front);
    if [&front.outline(), &own.outline, &over.outline].iter().any(|l| crate::shape::crosses_itself(l)) {
        return Err(NARROW.into());
    }
    let c = change(w, piece, &before, front);
    let mut out = Outcome { changes: vec![c], parts: vec![own, over], ..Outcome::default() };
    cm(&mut out, "Waist before, front", wide);
    cm(&mut out, "Waist of the front and the side piece", closed(&left) + closed(&right));
    cm(&mut out, "Opening on the front", opening.length());
    cm(&mut out, "Opening on the side piece", q.distance(p));
    if dart.is_some() {
        out.notes.push("The opening of the front is a little longer: that is room for the hand");
    }
    Ok(out)
}

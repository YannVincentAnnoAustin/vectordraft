//! The block of a pinafore dress: bodice and skirt in one, front and back, drawn from measures.

use kurbo::{Affine, Point, Vec2};

use super::draw::{Made, drawn};
use super::edges::{along_to, halves};
use crate::book::{Drawn, Field, Given, Group, Input, Kind, Look, NO_ROOM, Outcome, Part, Say, Taken, Unit, Values, Work};
use crate::made::curve::{along, chain, closed, straight};
use crate::measure::length;
use crate::shape::{Line, Node, Piece, backwards, crosses_itself};
use crate::skirts::{first, last, leaves, through};
use crate::split::{Half, crossings, darts, split_at_darts};

const DOWN: Vec2 = Vec2::new(0.0, 1.0);
const OUT: Vec2 = Vec2::new(1.0, 0.0);
/// The most that a dart at the back takes in, and either side seam unless it has to be more (cm).
const DART: f64 = 3.5;
const SIDE: f64 = 1.25;

pub(super) fn kinds() -> Vec<Kind> {
    let cm = Field::cm;
    vec![Kind {
        key: "dress",
        label: "Pinafore Dress Block",
        chapter: "Dresses",
        about: "Front and back of a sleeveless dress with bust dart and shaped waist, drawn from measures.",
        asks: vec![],
        fields: vec![
            cm("bust", "Bust", 92.0, 60.0, 180.0),
            cm("waist", "Waist", 76.0, 40.0, 180.0),
            cm("hip", "Hip", 100.0, 60.0, 200.0),
            cm("backHigh", "Neck to Armhole Depth, at the Back", 20.5, 12.0, 32.0),
            cm("backLong", "Neck to Waist, at the Back", 41.8, 28.0, 55.0),
            cm("hipDepth", "Hip Below the Waist", 20.8, 12.0, 30.0),
            cm("long", "Waist to Hem", 75.0, 25.0, 120.0),
            cm("neck", "Width of the Back Neck", 6.8, 4.0, 10.0),
            cm("bustDeep", "Neck to Bust Point, in Front", 28.9, 18.0, 45.0),
            cm("frontLong", "Neck to Waist over the Bust", 45.9, 30.0, 62.0),
            cm("backWide", "Half the Back Width", 17.0, 10.0, 30.0),
            cm("armWide", "Width of the Armhole", 10.0, 5.0, 22.0),
            cm("bustWide", "Half the Front Width", 19.0, 11.0, 38.0),
            cm("shoulder", "Shoulder", 12.4, 7.0, 19.0),
            cm("bustEase", "Ease on Half the Bust", 5.5, 1.0, 12.0),
            cm("armEase", "Armhole Lower by", 2.5, 0.0, 6.0),
            cm("waistEase", "Ease on Half the Waist", 5.0, 1.0, 20.0),
            cm("hipEase", "Ease on Half the Hip", 3.0, 1.0, 15.0),
            cm("forward", "Move the Shoulder Seam Forward by", 1.0, 0.0, 2.5),
            Field::choice("cut", "Pieces", &[("whole", "Front and Back with Darts"), ("panels", "With Princess Seams")]),
            cm("flare", "Wider at Each Seam Edge by", 3.0, 0.0, 20.0).with("cut", 1),
            cm("side", "Wider at Each Side Seam by", 3.0, 0.0, 20.0).with("cut", 1),
        ],
    }]
}

/// The heights of the level lines, and what of the sides changes there.
struct Levels {
    chest: f64,
    waist: f64,
    hip: f64,
    hem: f64,
    /// Each side seam goes in at the waist and out at the hip.
    inwards: f64,
    out: f64,
}

pub(super) fn run(w: &Work<'_>) -> Made {
    let ease = w.get("bustEase") / 5.5;
    // Of the ease the back gets 1 part, the armhole 3 and the front 1.5.
    let (back_wide, arm, front_wide) = (w.get("backWide") + ease, w.get("armWide") + 3.0 * ease, w.get("bustWide") + 1.5 * ease);
    let (chest, waist) = (w.get("backHigh") + w.get("armEase"), w.get("backLong"));
    let hip = waist + w.get("hipDepth");
    let hem = waist + w.get("long");
    if chest > waist - 6.0 || hip > hem - 5.0 {
        return Err(NO_ROOM.into());
    }
    // The centre back runs in to the waist, and from there straight down.
    let centre = 2.0;
    let on_chest = centre * chest / waist;
    let (back_arm, front_arm) = (on_chest + back_wide, front_wide);
    let (back_side, front_side) = (back_arm + 2.0 / 3.0 * arm, front_arm + arm / 3.0);
    // What is too much at the waist: in front under the bust, the rest at the sides and in the back.
    let half = 0.5 * w.get("waist") + w.get("waistEase");
    let front_dart = (front_arm - (0.25 * w.get("waist") - 0.75)).clamp(0.0, 4.5);
    let left = front_side - front_dart + back_side - centre - half;
    let mut inwards = SIDE.min(0.5 * left);
    let mut back_dart = left - 2.0 * inwards;
    if back_dart > DART {
        inwards += 0.5 * (back_dart - DART);
        back_dart = DART;
    }
    let out = 0.5 * (0.5 * w.get("hip") + w.get("hipEase") - (front_side + back_side - centre));
    let at = Levels { chest, waist, hip, hem, inwards, out };

    let neck = w.get("neck");
    let wide = w.get("shoulder") + ease + 1.0;
    let forward = w.get("forward");
    let mut made = Outcome::default();

    // The back, its centre on the left.
    let drop = 1.25;
    let p = Point::new;
    let tip = p(neck + 0.2, -2.0);
    let slope = (p(back_arm, drop) - tip).normalize();
    let end = tip + slope * wide;
    let quarter = 0.25 * (chest - drop);
    let round = through(&[
        (end, (p(back_arm + 1.0, drop + 2.0 * quarter) - end + DOWN * 6.0).normalize()),
        (p(back_arm + 1.0, drop + 2.0 * quarter), DOWN),
        (p(back_arm + 1.3, chest - quarter), Vec2::new(0.18, 1.0)),
        (p(back_side, chest), OUT),
    ]);
    let back_neck = through(&[(p(0.0, 0.0), OUT), (p(2.0, 0.0), OUT), (tip, Vec2::new(0.55, -1.0))]);
    // The seam moves forward: the back goes on along its neck and its armhole.
    let up = Vec2::new(slope.y, -slope.x) * forward;
    let on = |from: Point, way: Vec2| {
        let far = straight(from - way.normalize() * 0.01, from + way.normalize() * 20.0);
        let edge = straight(tip + up - slope * 30.0, end + up + slope * 30.0);
        crossings(&far, &edge).into_iter().next().unwrap_or(from)
    };
    let (new_tip, new_end) = (on(tip, Vec2::new(0.55, -1.0)), on(end, -leaves(&round)));
    let grown = |l: Line, before: Option<Point>, after: Option<Point>| {
        let ends = (first(&l), last(&l));
        let mut parts = vec![];
        parts.extend(before.filter(|q| q.distance(ends.0) > 1e-3).map(|q| straight(q, ends.0)));
        parts.push(l);
        parts.extend(after.filter(|q| q.distance(ends.1) > 1e-3).map(|q| straight(ends.1, q)));
        chain(&parts)
    };
    let back_neck = grown(back_neck, None, Some(new_tip));
    let back_shoulder = straight(new_tip, new_end);
    let round = grown(round, Some(new_end), None);
    let back_seam = side(back_side, &at);
    let down = Line::polyline([p(centre, hem), p(centre, waist), p(0.0, 0.0)]);
    let bottom = straight(last(&back_seam), p(centre, hem));
    let mut back =
        Part::new("Kleiderrock hinten", closed(&[back_neck.clone(), back_shoulder.clone(), round.clone(), back_seam.clone(), bottom, down]));
    let x = centre + back_wide / 3.0 + 1.5;
    back.lines.extend(levels(&back.outline, &at));
    back.lines.extend(diamond(x, back_dart, [chest + 1.0, waist, hip - 5.0], "Abnäher hinten"));
    back.count = 2;

    // The front, its centre on the left as well.
    let bust = 0.1 * w.get("bust") + 0.75;
    let high = waist - w.get("frontLong");
    let point = p(bust, high + w.get("bustDeep"));
    let under = p(front_arm, chest);
    let reach = chest - drop - 1.25;
    let dart = 0.05 * w.get("bust") - 0.75;
    let turn = 2.0 * (0.5 * dart / reach).min(0.9).asin();
    let shoulder_end = under + reach * Vec2::new(turn.sin(), -turn.cos());
    // On the circle round the bust point, as far from there as the shoulder is long.
    let radius = w.get("bustDeep");
    let v = shoulder_end - point;
    let (d, long) = (v.hypot(), wide - 1.0);
    let cos = (radius * radius + d * d - long * long) / (2.0 * radius * d);
    if !(-1.0..1.0).contains(&cos) || point.y > waist - 3.0 {
        return Err("The front does not close at the shoulder: check bust point, front length and shoulder".into());
    }
    let turned = |v: Vec2, a: f64| Vec2::new(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
    let inner = point + turned(v, -cos.acos()) / d * radius;
    let start = p(neck + 0.2, high);
    let before = bust - start.x;
    if before < 0.5 || before > long - 1.0 || inner.x < bust + 0.3 {
        return Err("The front does not close at the shoulder: check bust point, front length and shoulder".into());
    }
    let right = inner + (shoulder_end - inner).normalize() * before;
    let left_top = point - DOWN * right.distance(point);
    let deep = high + neck + 1.75;
    let middle = p(0.0, high) + (under - p(0.0, high)).normalize() * (neck + 0.75);
    let front_neck =
        through(&[(p(0.0, deep), OUT), (middle, (start - p(0.0, deep) + Vec2::new(1.0, -0.6)).normalize()), (start, Vec2::new(0.1, -1.0))]);
    let hold = p(front_arm, chest - quarter);
    let bow = shoulder_end.midpoint(hold) + Vec2::new(-0.75, 0.0);
    let arm_round = through(&[
        (shoulder_end, (bow - shoulder_end + Vec2::new(-0.3, 0.0)).normalize()),
        (bow, (hold - shoulder_end).normalize()),
        (hold, Vec2::new(0.12, 1.0)),
        (p(front_side, chest), OUT),
    ]);
    // What the back got at the shoulder the front loses.
    let cut = |a: Point, b: Point| {
        let along = (b - a).normalize();
        let by = Vec2::new(-along.y, along.x) * forward;
        straight(a + by - along * 5.0, b + by + along * 5.0)
    };
    let (one, two) = (cut(start, left_top), cut(right, shoulder_end));
    let trim = |l: &Line, by: &Line| -> Result<[Line; 2], String> {
        let q = crossings(l, by).into_iter().next().ok_or(NO_ROOM)?;
        Ok(halves(l, along_to(l, q).ok_or(NO_ROOM)?))
    };
    let (front_neck, arm_round, legs) = if forward > 0.01 {
        let [neck, _] = trim(&front_neck, &one)?;
        let [_, round] = trim(&arm_round, &two)?;
        let [_, a] = trim(&straight(left_top, point), &one)?;
        let [_, b] = trim(&straight(right, point), &two)?;
        (neck, round, [a, b])
    } else {
        (front_neck, arm_round, [straight(left_top, point), straight(right, point)])
    };
    let shoulders = [straight(last(&front_neck), first(&legs[0])), straight(first(&legs[1]), first(&arm_round))];
    let front_seam = side(front_side, &at);
    let bottom = straight(last(&front_seam), p(0.0, hem));
    let outline = closed(&[
        front_neck.clone(),
        shoulders[0].clone(),
        legs[0].clone(),
        backwards(&legs[1]),
        shoulders[1].clone(),
        arm_round.clone(),
        front_seam.clone(),
        bottom,
        straight(p(0.0, hem), first(&front_neck)),
    ]);
    let mut front = Part::new("Kleiderrock vorne", outline);
    front.lines.extend(levels(&front.outline, &at));
    front.lines.extend(diamond(bust, front_dart, [point.y + 2.0, waist, hip - 6.0], "Abnäher vorne"));
    front.fold = true;
    if [&front, &back].iter().any(|p| crosses_itself(&p.outline)) {
        return Err(NO_ROOM.into());
    }
    let starts = [along(&arm_round, 0.45 * length(&arm_round)), along(&round, 0.45 * length(&round))];
    let sum = w.get("backWide") + w.get("armWide") + w.get("bustWide");
    let cm = Unit::Cm;
    let whole = vec![front.upright(), back.upright()];
    if w.on("cut") {
        let mouth = first(&legs[0]).midpoint(first(&legs[1]));
        made.parts = panels(w, &whole, starts, (mouth, bust, x), &at, &mut made.says)?;
    } else {
        made.parts = whole;
    }
    made.say("Side seam, front", length(&front_seam), cm);
    made.say("Side seam, back", length(&back_seam), cm);
    made.say("Shoulder, front, dart closed", shoulders.iter().map(length).sum(), cm);
    made.say("Shoulder, back", length(&back_shoulder), cm);
    made.say("Bust, all round", 2.0 * (front_side + back_side - on_chest), cm);
    made.say("Waist, all round, darts closed", 2.0 * (front_side + back_side - centre - 2.0 * at.inwards - front_dart - back_dart), cm);
    made.say("Hip, all round", 2.0 * (front_side + back_side - centre + 2.0 * at.out), cm);
    made.say("Armhole, front and back", length(&arm_round) + length(&round), cm);
    made.say("Dart at the waist in front", front_dart, cm);
    made.say("Dart at the waist at the back", back_dart.max(0.0), cm);
    if (sum - 0.5 * w.get("bust")).abs() > 0.6 {
        made.notes.push("Back width, armhole and front width should add up to half the bust");
    }
    made.notes.push("The back shoulder is a little longer: ease it in");
    if at.inwards > 3.0 || at.inwards < 0.0 || at.out < -0.5 {
        made.notes.push("The side seams are bent a lot by these measures: check them on the figure");
    }
    Ok(made)
}

/// Front and back divided from the armhole down through their darts, and wider to the hem.
fn panels(
    w: &Work<'_>,
    whole: &[Part],
    starts: [Point; 2],
    (mouth, bust, x): (Point, f64, f64),
    at: &Levels,
    says: &mut Vec<Say>,
) -> Result<Vec<Part>, String> {
    let [front, back] = whole else { return Err(NO_ROOM.into()) };
    let piece = |p: &Part| Piece { outline: p.outline.clone(), inner: p.lines.iter().map(|d| d.line.clone()).collect() };
    let tell = |label, value| Say { label, value, unit: Unit::Cm };
    // In front, the seam over the bust that every other piece gets as well.
    let click = |at: Point| vec![Taken { at, ..Taken::default() }];
    let input = Input { pieces: vec![Given { piece: piece(front), ..Given::default() }], taken: vec![click(mouth), click(starts[0]), vec![]] };
    let group = Group::of("darts").ok_or(NO_ROOM)?;
    let kind = group.kind("princess").ok_or(NO_ROOM)?;
    let made = group.work(kind, &Values::default(), &input)?;
    let mut out = vec![];
    for (names, parts, centre) in [
        (["Vorderteil Mitte", "Vorderteil Seite"], made.parts.into_iter().map(|p| p.outline).collect::<Vec<_>>(), 0.0),
        (["Rückenteil Mitte", "Rückenteil Seite"], divided(&piece(back), starts[1], x, at, says)?, 2.0),
    ] {
        let seam = if centre > 0.0 { x } else { bust };
        let near = |l: &Line| l.nearest(Point::new(centre, at.hem)).is_some_and(|n| n.distance < 0.01);
        for outline in parts {
            let middle = near(&outline);
            let edge = if middle { w.get("flare") } else { -w.get("flare") };
            let mut outline = swung(outline, Point::new(seam, at.hem), at.hip, edge)?;
            if !middle {
                let far = outline.nodes.iter().filter(|n| n.p.y > at.hem - 1.0).map(|n| n.p).max_by(|a, b| a.x.total_cmp(&b.x));
                outline = swung(outline, far.ok_or(NO_ROOM)?, at.hip, w.get("side"))?;
            }
            if crosses_itself(&outline) {
                return Err(NO_ROOM.into());
            }
            let mut part = Part::new(names[usize::from(!middle)], outline).upright();
            part.lines = levels(&part.outline, at);
            let across = if middle { centre + 0.5 * (seam - centre) } else { seam + 6.0 };
            part.grain = Some((Point::new(across, at.hip + 5.0), DOWN));
            (part.count, part.fold) = if middle && centre < 1.0 { (1, true) } else { (2, false) };
            out.push(part);
        }
    }
    for (label, name) in [("Seam in front, middle piece", "Vorderteil Mitte"), ("Seam in front, side piece", "Vorderteil Seite")] {
        let one = out.iter().find(|p| p.name == name).ok_or(NO_ROOM)?;
        says.push(tell(label, seam_up(&one.outline, bust, at)));
    }
    Ok(out)
}

/// The back in two along a line from `start` at the armhole through its dart at `x` and down.
fn divided(piece: &Piece, start: Point, x: f64, at: &Levels, says: &mut Vec<Say>) -> Result<Vec<Line>, String> {
    let [tip, low, foot] = [at.chest + 1.0, at.hip - 5.0, at.hem].map(|y| Point::new(x, y));
    let far = start.distance(tip);
    let mut nodes = vec![Node::new(start, start, start + Vec2::new(-0.45 * far, 0.12 * far)), Node::new(tip, tip - DOWN * (0.4 * far), tip)];
    nodes.extend([low, foot].map(Node::corner));
    let mut halves = split_at_darts(piece, &Line { nodes, closed: false }, 0.1, &darts(piece), 0.1).map_err(|e| e.to_string())?;
    let labels = ["Seam at the back, middle piece", "Seam at the back, side piece"];
    let middle = |h: &Half| h.piece.outline.nearest(Point::new(2.0, at.hem)).is_some_and(|n| n.distance < 0.01);
    if !middle(&halves[0]) {
        halves.swap(0, 1);
    }
    for (h, label) in halves.iter().zip(labels) {
        says.push(Say { label, value: crate::seam::length(&h.piece.outline, h.seam), unit: Unit::Cm });
    }
    Ok(halves.map(|h| h.piece.outline).into())
}

/// The corner of the hem at `corner` swung out by `out` round the place on its seam at the height `y`, so that
/// the seam stays as long. The hem meets it squarely.
fn swung(mut outline: Line, corner: Point, y: f64, out: f64) -> Result<Line, String> {
    let find = |l: &Line, p: Point| (0..l.nodes.len()).find(|i| l.nodes.get(*i).is_some_and(|n| n.p.distance(p) < 0.02));
    if out.abs() < 1e-6 {
        return Ok(outline);
    }
    let pivot = Point::new(corner.x, y);
    let on = outline.nearest(pivot).filter(|n| n.distance < 0.02).ok_or(NO_ROOM)?;
    outline.insert(on.seg, on.t).ok_or(NO_ROOM)?;
    let (i, n) = (find(&outline, corner).ok_or(NO_ROOM)?, outline.nodes.len());
    let far = corner.y - y;
    let angle = -2.0 * (0.5 * out / far).clamp(-0.6, 0.6).asin();
    let to = Affine::rotate_about(angle, pivot) * corner;
    let square = |v: Vec2, toward: f64| if v.x * toward < 0.0 { -v } else { v };
    let down = (to - pivot).normalize();
    let (before, after) = ((i + n - 1) % n, (i + 1) % n);
    let hem_after = outline.nodes.get(after).is_some_and(|k| (k.p.y - corner.y).abs() < 6.0 && (k.p.x - corner.x).abs() > 1.0);
    let other = outline.nodes.get(if hem_after { after } else { before }).ok_or(NO_ROOM)?.p;
    let long = 0.35 * other.distance(to);
    let handle = to + square(Vec2::new(-down.y, down.x), other.x - to.x) * long;
    if let Some(k) = outline.nodes.get_mut(i) {
        *k = if hem_after { Node::new(to, to, handle) } else { Node::new(to, handle, to) };
    }
    // The other end leaves its own seam squarely, too, unless it has its handle already.
    if let Some(k) = outline.nodes.get_mut(if hem_after { after } else { before }) {
        let level = other + Vec2::new((to.x - other.x).signum() * long, 0.0);
        if hem_after && k.h_in == k.p {
            k.h_in = level;
        } else if !hem_after && k.h_out == k.p {
            k.h_out = level;
        }
    }
    Ok(outline)
}

/// How long the seam of a panel is from the hem near `x` up to the armhole.
fn seam_up(outline: &Line, x: f64, at: &Levels) -> f64 {
    let n = outline.nodes.len();
    let foot = (0..n).filter(|i| outline.nodes.get(*i).is_some_and(|k| k.p.y > at.hem - 6.0));
    let node = |i: usize| outline.nodes.get(i % n).map_or(Point::ORIGIN, |k| k.p);
    let foot = foot.min_by(|a, b| (node(*a).x - x).abs().total_cmp(&(node(*b).x - x).abs())).unwrap_or(0);
    // Up from the hem, not along it.
    let up = node(foot + 1).y < node(foot + n - 1).y;
    let step = |k: usize| if up { foot + k } else { foot + n - k };
    let ends = (2..n).find(|k| crate::measure::bends(outline, step(*k) % n) && node(step(*k)).y < at.chest + 1.0).unwrap_or(1);
    (0..ends).map(|k| crate::measure::segment_length(outline, if up { (foot + k) % n } else { (foot + n - k - 1) % n })).sum()
}

/// The side seam that stands at `x` under the arm. It is narrowest a little above the waist.
fn side(x: f64, at: &Levels) -> Line {
    let p = Point::new;
    let tilt = |a: f64, b: f64| Vec2::new(a, b).normalize();
    let hip = p(x + at.out, at.hip);
    let slim = p(x - at.inwards, at.waist - 1.0);
    let into = tilt(-at.inwards, slim.y - at.chest);
    let away = tilt(hip.x - slim.x, 0.9 * (hip.y - slim.y));
    let curve = through(&[(p(x, at.chest), into), (slim, (into + away).normalize()), (hip, DOWN)]);
    chain(&[curve, straight(hip, p(hip.x, at.hem))])
}

/// The lines of bust, waist and hip on a piece.
fn levels(outline: &Line, at: &Levels) -> Vec<Drawn> {
    let line = |(y, name): (f64, &'static str)| {
        let all = crossings(outline, &straight(Point::new(-100.0, y), Point::new(300.0, y)));
        let from = all.iter().copied().min_by(|a, b| a.x.total_cmp(&b.x))?;
        let to = all.iter().copied().max_by(|a, b| a.x.total_cmp(&b.x))?;
        Some(drawn(straight(from, to), name, Look::Help))
    };
    [(at.chest, "Brustlinie"), (at.waist, "Taillenlinie"), (at.hip, "Hüftlinie")].into_iter().filter_map(line).collect()
}

/// A dart with a tip above and one below, `wide` at the waist.
fn diamond(x: f64, wide: f64, [above, waist, below]: [f64; 3], name: &'static str) -> Option<Drawn> {
    let p = Point::new;
    let corners = [p(x, above), p(x + 0.5 * wide, waist), p(x, below), p(x - 0.5 * wide, waist)];
    (wide > 0.3).then(|| drawn(Line::polygon(corners), name, Look::Plain))
}

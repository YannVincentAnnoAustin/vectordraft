//! Tabs, epaulettes, the belt across the back and belt loops.

use kurbo::{Point, Vec2};

use super::draw::{MOVE, Res, button, cut, drawn, fold, frame, hole, kind, on_piece, other, rect, same_piece};
use super::edge::{Edge, End, around, bit};
use crate::book::{Ask, Change, Field, Given, Kind, Look, Outcome, Part, Pick, Taken, Unit, Work};
use crate::made::curve::{along, bent, chain};
use crate::measure::length;
use crate::over::over;
use crate::shape::{Line, SAME, backwards, inside};
use crate::split::crossings;

const CHAPTER: &str = "Tabs and Loops";
/// From the end of half a back belt to the middle of its button (cm).
const INWARD: f64 = 1.8;
const MISS: &str = "The belt does not reach both seams at this height";
const ENDS: &[(&str, &str)] = &[("point", "Pointed"), ("round", "Round"), ("square", "Straight")];
/// How far the handles of a quarter circle reach, for a radius of 1.
const QUARTER: f64 = 0.552_284_749_830_793_6;

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("tab", "Tab or Strap"),
            CHAPTER,
            "A tab that is caught in a seam where you click, for a sleeve, a waist or a pocket.",
            vec![Ask::one(Pick::Seam, "Seam, where the tab begins")],
            vec![
                Field::cm("length", "Length", 12.0, 2.0, 80.0),
                Field::cm("width", "Width", 5.0, 1.0, 20.0),
                Field::choice("end", "Shape of the End", ENDS),
                Field::cm("tip", "Height of the End", 1.5, 0.0, 10.0),
                Field::choice("closing", "How It Closes", &[("hole", "Buttonhole in the Tab"), ("button", "Button on the Tab"), ("none", "Neither")]),
                Field::cm("inward", "Button before the End by", 2.5, 0.5, 20.0),
                Field::cm("move", "Moved along the Seam by", 0.0, -60.0, 60.0),
            ],
        ),
        kind(
            ("epaulette", "Epaulette"),
            CHAPTER,
            "A strap on the shoulder seam, from the armhole towards the neck.",
            vec![Ask::one(Pick::Seam, "Shoulder of the front"), Ask::maybe(Pick::Seam, "Shoulder of the back")],
            vec![
                Field::cm("clear", "Ends before the Neck by", 3.2, 0.0, 15.0),
                Field::cm("width", "Width", 4.4, 1.0, 12.0),
                Field::choice("end", "Shape of the End", ENDS),
                Field::cm("tip", "Height of the End", 1.5, 0.0, 6.0),
                Field::cm("inward", "Button before the End by", 2.5, 0.5, 10.0),
                Field::tick("loop", "Loop That Holds It", false),
                Field::cm("loopWidth", "Width of the Loop", 1.6, 0.5, 5.0).with("loop", 1),
                other(),
            ],
        ),
        kind(
            ("backBelt", "Back Belt"),
            CHAPTER,
            "A belt across the back between the side seams, in one or buttoned in the middle.",
            vec![Ask::one(Pick::Seam, "Side seam of the back, at the height of the belt"), Ask::one(Pick::Seam, "Centre of the back")],
            vec![
                Field::choice("way", "Belt", &[("whole", "In One, on the Fold"), ("halves", "Two Halves Buttoned in the Middle")]),
                Field::cm("width", "Width", 6.4, 1.5, 20.0),
                Field::cm("beyond", "Beyond the Centre by", 3.0, 1.0, 15.0).with("way", 1),
                Field::cm("move", "Moved Down by", 0.0, -60.0, 60.0),
                Field::cm("less", "Each Half Shorter Than the Back by", 0.0, 0.0, 6.0).with("way", 1),
                Field::choice("end", "Shape of the End", &[("point", "Pointed"), ("square", "Straight")]).with("way", 1),
                Field::choice("buttons", "Closed with", &[("one", "One Button"), ("two", "Two Buttons")]).with("way", 1),
            ],
        ),
        kind(
            ("loops", "Belt Loops"),
            CHAPTER,
            "Belt loops on the waist of trousers or a skirt, and one strip to cut them from.",
            vec![Ask::one(Pick::Seam, "Waist of the front, near the centre"), Ask::maybe(Pick::Seam, "Waist of the back, near the centre")],
            vec![
                Field::cm("width", "Finished Width", 1.0, 0.4, 6.0),
                Field::cm("length", "Cut Length of a Loop", 7.0, 2.0, 20.0),
                Field::cm("front", "In Front, from the Centre", 8.0, 0.5, 40.0),
                Field::cm("back", "Behind, from the Side", 4.5, 0.5, 40.0),
                Field::tick("centre", "One on the Centre of the Back", true),
                Field::choice("centreForm", "Loop on the Centre", &[("strip", "Like the Others"), ("tapered", "Wider at the Top")]).with("centre", 1),
                Field::cm("centreTop", "Half Its Upper Edge", 2.5, 0.5, 8.0).with("centreForm", 1),
                Field::cm("centreLow", "Half Its Lower Edge", 1.5, 0.3, 8.0).with("centreForm", 1),
                Field::cm("eye", "Loops in Front Longer by, as an Eye for a Hook", 0.0, 0.0, 10.0),
            ],
        ),
    ]
}

/// A strap from the origin down, sewn on at its upper edge, `end` as in [`ENDS`].
fn tongue(wide: f64, long: f64, end: usize, tip: f64) -> Line {
    let tip = tip.min(long - 0.5).max(0.0);
    if end == 2 || tip < 0.01 {
        return rect(wide, long);
    }
    let (half, side) = (0.5 * wide, long - tip);
    if end == 0 {
        return Line::polygon([(0.0, 0.0), (wide, 0.0), (wide, side), (half, long), (0.0, side)]);
    }
    let (a, b, c) = (Point::new(wide, side), Point::new(half, long), Point::new(0.0, side));
    let (d, r) = (Vec2::new(0.0, QUARTER * tip), Vec2::new(QUARTER * half, 0.0));
    let round = chain(&[bent(a, d, b, -r), bent(b, -r, c, -d)]);
    crate::made::curve::closed(&[Line::polyline([c, Point::ORIGIN, Point::new(wide, 0.0), a]), round])
}

pub fn tab(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let e = Edge::clicked((t, given), End::Upper, false)?;
    let (long, wide) = (w.get("length"), w.get("width"));
    let near = e.seam.nearest(t.at).ok_or(MOVE)?;
    let before: f64 = (0..near.seg).map(|i| crate::measure::segment_length(&e.seam, i)).sum();
    let middle = before + e.seam.into_segment(&near) + w.get("move");
    let (from, to) = (middle - 0.5 * wide, middle + 0.5 * wide);
    if wide > e.length {
        return Err("The tab is wider than this seam is long".into());
    }
    if from < 0.0 || to > e.length {
        return Err("The tab reaches beyond the end of the seam. Click farther in".into());
    }
    let (p, along) = e.at(middle);
    let on = frame(p - along * (0.5 * wide), along, -e.out(along));
    let mut tab = Part::new("Riegel", tongue(wide, long, w.count("end"), w.get("tip")));
    let mut change = Change { piece: t.piece, notches: vec![e.at(from).0, e.at(to).0], ..Change::default() };
    let laid = tab.outline.turned(on);
    let mut out = Outcome::default();
    if w.count("closing") < 2 {
        let at = Point::new(0.5 * wide, long - w.get("inward"));
        if at.y < 0.5 {
            return Err("The button is not on the tab any more".into());
        }
        let down = Vec2::new(0.0, 1.0);
        let on_it = button(on * at, along);
        if w.count("closing") == 0 {
            tab.lines.push(hole(at, down, 1.8));
            change.lines.extend(on_it);
        } else {
            tab.lines.extend(button(at, down));
        }
    }
    if on_piece(&given.piece.outline, &laid) {
        change.lines.push(drawn(laid, "Riegel", Look::Help));
    } else {
        change.lines.clear();
        out.notes.push("The tab is longer than this piece. It reaches over to the next one");
    }
    tab.notches = vec![Point::new(0.0, 0.0), Point::new(wide, 0.0)];
    out.parts.push(cut(tab, 2, Vec2::new(0.0, 1.0)).turned(on));
    out.notes.push("Two pieces make one tab. Cut four when both sides get one");
    out.changes.push(change);
    out.say("Edge of the tab in the seam", wide, Unit::Cm);
    out.say("From the upper end of the seam to the tab", from, Unit::Cm);
    Ok(out)
}

pub fn epaulette(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    // From the armhole to the neck.
    let e = Edge::clicked((t, given), End::Lower, w.on("other"))?;
    let (long, wide) = (e.length - w.get("clear"), w.get("width"));
    if long < w.get("inward") + 1.0 {
        return Err("The shoulder is too short for this epaulette".into());
    }
    let along = e.chord();
    let across = -e.out(along);
    let on = frame(e.a - across * (0.5 * wide), across, along);
    let mut strap = Part::new("Schulterklappe", tongue(wide, long, w.count("end"), w.get("tip")));
    let at = Point::new(0.5 * wide, long - w.get("inward"));
    strap.lines.push(hole(at, Vec2::new(0.0, 1.0), 1.8));
    strap.lines.push(drawn(Line::polyline([(0.5 * wide, 0.0), (0.5 * wide, long)]), "Schulterlinie", Look::Help));
    strap.notches.push(Point::new(0.5 * wide, 0.0));
    let mut out = Outcome::default();
    out.say("Shoulder of the front", e.length, Unit::Cm);
    out.changes.push(Change { piece: t.piece, lines: button(on * at, along).into(), ..Change::default() });
    if let Some((s, given)) = w.taken(1) {
        super::draw::other_piece(t, s)?;
        let b = Edge::clicked((s, given), End::Lower, w.on("other"))?;
        out.say("Shoulder of the back", b.length, Unit::Cm);
        let p = b.a + b.chord() * (long - w.get("inward"));
        out.changes.push(Change { piece: s.piece, lines: button(p, b.chord()).into(), ..Change::default() });
    }
    out.say("Length of the epaulette", long, Unit::Cm);
    out.parts.push(cut(strap, 4, Vec2::new(0.0, 1.0)).turned(on));
    if w.on("loop") {
        let (narrow, reach) = (w.get("loopWidth"), wide + 1.0);
        let mut strip = Part::new("Schlaufe Schulterklappe", rect(2.0 * narrow, reach));
        strip.lines.push(fold(Point::new(narrow, 0.0), Point::new(narrow, reach)));
        out.parts.push(cut(strip, 2, Vec2::new(0.0, 1.0)));
    }
    Ok(out)
}

pub fn back_belt(w: &Work<'_>) -> Res<Outcome> {
    let ((t, given), (c, centre)) = (w.taken(0).ok_or(MOVE)?, w.taken(1).ok_or(MOVE)?);
    same_piece(t, c)?;
    let side = Edge::clicked((t, given), End::Upper, false)?;
    let mid = Edge::clicked((c, centre), End::Upper, false)?;
    let wide = w.get("width");
    let mut down = mid.chord();
    let mut at = side.seam.nearest(t.at).ok_or(MOVE)?.p + down * w.get("move");
    let curved = mid.straight().is_err();
    let mut back = 1.0;
    if curved {
        // A shaped centre: square to it where the belt lies, and the middle of the belt is cut straight.
        let half = 0.5 * wide;
        let near = Line::polyline([at + mid.out(down) * 60.0, at - mid.out(down) * 60.0]);
        let p = crossings(&near, &mid.seam).into_iter().next().and_then(|p| mid.seam.nearest(p)).ok_or(MISS)?;
        let on: f64 = (0..p.seg).map(|i| crate::measure::segment_length(&mid.seam, i)).sum::<f64>() + mid.seam.into_segment(&p);
        let part = mid.stretch((on - half).max(0.0), (on + half).min(mid.length))?;
        let (first, last) = part.nodes.first().zip(part.nodes.last()).ok_or(MISS)?;
        down = (last.p - first.p).normalize();
        at = side.seam.nearest(t.at).ok_or(MOVE)?.p + down * w.get("move");
        back = 10.0;
    }
    let across = -mid.out(down);
    let reach = 2.0 * at.distance(mid.a) + 10.0;
    // Where a line square to the centre meets both seams.
    let level = |by: f64| {
        let c = mid.a + down * ((at - mid.a).dot(down) + by);
        let line = Line::polyline([c - across * back, c + across * reach]);
        let first = |seam: &Line| crossings(&line, seam).into_iter().min_by(|p, q| p.distance(c).total_cmp(&q.distance(c)));
        first(&mid.seam).zip(first(&side.seam)).ok_or(MISS)
    };
    let ((c1, s1), (c2, s2)) = (level(-0.5 * wide)?, level(0.5 * wide)?);
    let place = |p: Point| {
        side.seam.nearest(p).map(|n| (0..n.seg).map(|i| crate::measure::segment_length(&side.seam, i)).sum::<f64>() + side.seam.into_segment(&n))
    };
    let (from, to) = place(s1).zip(place(s2)).ok_or(MOVE)?;
    let edge = if from < to { side.stretch(from, to)? } else { backwards(&side.stretch(to, from)?) };
    let own = side.sides()[1];
    let mut bits = vec![bit(Line::polyline([c1, s1]), None), bit(edge.clone(), own), bit(Line::polyline([s2, c2]), None)];
    let halves = w.count("way") == 1;
    let beyond = w.get("beyond");
    let less = if halves { w.get("less") } else { 0.0 };
    if less > c1.distance(s1).min(c2.distance(s2)) - 1.0 {
        return Err(MISS.into());
    }
    // The halves meet this much before the centre of the back.
    let (d1, d2) = (c1 + across * less, c2 + across * less);
    let middle = d1.midpoint(d2);
    if halves && w.count("end") == 1 {
        let (a, b) = (d1 - across * beyond, d2 - across * beyond);
        bits =
            vec![bit(Line::polyline([a, s1]), None), bit(edge.clone(), own), bit(Line::polyline([s2, b]), None), bit(Line::polyline([b, a]), None)];
    } else if halves {
        let (a, b) = (d1 - across * (0.5 * beyond), d2 - across * (0.5 * beyond));
        if less > SAME {
            bits = vec![bit(Line::polyline([a, s1]), None), bit(edge.clone(), own), bit(Line::polyline([s2, b]), None)];
        } else {
            bits.push(bit(Line::polyline([c2, b]), None));
        }
        bits.push(bit(Line::polyline([b, middle - across * beyond, a]), None));
        if less <= SAME {
            bits.push(bit(Line::polyline([a, c1]), None));
        }
    } else {
        bits.push(bit(Line::polyline([c2, c1]), mid.sides()[1]));
    }
    let (outline, segments) = around(bits);
    let mut belt = Part::new("Rückenriegel", outline);
    belt.from = Some((t.piece, segments));
    if halves {
        belt.lines.push(drawn(Line::polyline([d1, d2]), if less > SAME { "Mitte Riegel" } else { "Hintere Mitte" }, Look::Plain));
        if w.count("buttons") == 0 {
            belt.lines.push(hole(middle, -across, 2.0));
        } else {
            // Each half has a hole near its end, which lies on the button of the other one.
            let off = across * (beyond - INWARD).max(0.5);
            belt.lines.push(hole(middle - off, -across, 2.0));
            belt.lines.extend(button(middle + off, across));
        }
    } else {
        belt.fold = true;
    }
    let mut belt = cut(belt, if halves { 4 } else { 2 }, across);
    belt.grain = Some((middle.midpoint(s1.midpoint(s2)), across));
    let mut out = Outcome::default();
    let lines = vec![drawn(Line::polyline([c1, s1]), "Ansatzlinie", Look::Help), drawn(Line::polyline([c2, s2]), "Ansatzlinie", Look::Help)];
    out.changes.push(Change { piece: t.piece, lines, notches: vec![s1, s2], ..Change::default() });
    out.say("Side seam behind the belt", (to - from).abs(), Unit::Cm);
    out.say("End of the belt in the side seam", length(&edge), Unit::Cm);
    out.say("Whole belt from side to side", 2.0 * 0.5 * (c1.distance(s1) + c2.distance(s2)) - 2.0 * less, Unit::Cm);
    out.parts.push(belt);
    Ok(out)
}

/// The waist from the end that was clicked, over its closed darts, and the place on the piece `cm` along it.
fn waist((t, given): (&Taken, &Given)) -> Res<(f64, impl Fn(f64) -> (Point, Vec2))> {
    let all = over(&given.piece.outline, t.seam).ok_or(MOVE)?;
    let own = all.parts.iter().map(|p| length(&p.0)).collect::<Vec<_>>();
    let line = all.line.clone();
    let long: f64 = own.iter().sum();
    let near = |n: Option<&crate::Node>| n.map_or(f64::INFINITY, |n| all.back(n.p).distance(t.at));
    let line = if near(line.nodes.last()) + 1e-6 < near(line.nodes.first()) { backwards(&line) } else { line };
    let region = given.piece.outline.to_path();
    let at = move |cm: f64| {
        let (a, b) = if cm > 0.2 { (along(&line, cm - 0.1), along(&line, cm)) } else { (along(&line, cm), along(&line, cm + 0.1)) };
        let p = all.back(if cm > 0.2 { b } else { a });
        let v = (all.back(b) - all.back(a)).normalize();
        let square = Vec2::new(-v.y, v.x);
        (p, if inside(&region, p + square * 0.3 + v * if cm > 0.2 { -0.1 } else { 0.1 }) { square } else { -square })
    };
    Ok((long, at))
}

pub fn loops(w: &Work<'_>) -> Res<Outcome> {
    let (wide, long, eye) = (w.get("width"), w.get("length"), w.get("eye"));
    let tapered = (w.count("centreForm") == 1).then(|| (w.get("centreTop"), w.get("centreLow")));
    let mut out = Outcome::default();
    // How long each of them is cut from the strip.
    let mut cuts: Vec<f64> = vec![];
    let mut middle = None;
    for k in 0..2 {
        let Some((t, given)) = w.taken(k) else { continue };
        let (whole, at) = waist((t, given))?;
        let place = if k == 0 { w.get("front") } else { whole - w.get("back") };
        if place < 0.5 * wide || place > whole - 0.5 * wide {
            return Err("A belt loop would lie beside the waist".into());
        }
        let mut change = Change { piece: t.piece, ..Change::default() };
        // Sewn on with about 1 cm at either end.
        let own = if k == 0 { long + eye } else { long };
        let low = |down: Vec2, own: f64| down * (own - 2.0).max(1.0);
        let mut one = |cm: f64| {
            let (p, down) = at(cm);
            let (side, low) = (Vec2::new(-down.y, down.x) * (0.5 * wide), low(down, own));
            let shape = Line::polyline([p + side, p + side + low, p - side + low, p - side]);
            change.lines.push(drawn(shape, "Gürtelschlaufe", Look::Plain));
        };
        one(place);
        cuts.extend([own; 2]);
        if k == 1 && w.on("centre") {
            let (p, down) = at(0.0);
            let low = low(down, long);
            let line = if let Some((top, foot)) = tapered {
                if top > whole {
                    return Err("A belt loop would lie beside the waist".into());
                }
                let in_from = Vec2::new(-down.y, down.x);
                let side = if in_from.dot(at(1.0).0 - p) > 0.0 { in_from } else { -in_from };
                middle = Some(Line::polygon([(-top, 0.0), (top, 0.0), (foot, long), (-foot, long)]));
                Line::polyline([p + side * top, p + side * foot + low, p + low])
            } else {
                cuts.push(long);
                Line::polyline([p, p + low])
            };
            change.lines.push(drawn(line, "Gürtelschlaufe", Look::Plain));
        }
        out.say(if k == 0 { "Waist of the front, darts closed" } else { "Waist of the back, darts closed" }, whole, Unit::Cm);
        out.changes.push(change);
    }
    let all: f64 = cuts.iter().sum();
    let mut strip = Part::new("Gürtelschlaufen", rect(2.0 * wide, all));
    strip.lines.push(fold(Point::new(wide, 0.0), Point::new(wide, all)));
    let mut y = 0.0;
    for one in cuts.iter().take(cuts.len().saturating_sub(1)) {
        y += one;
        strip.lines.push(drawn(Line::polyline([(0.0, y), (2.0 * wide, y)]), "Schnittlinie", Look::Cut));
    }
    let down = Vec2::new(0.0, 1.0);
    out.parts.push(cut(strip, 1, down));
    let count = cuts.len() + usize::from(middle.is_some());
    if let Some(line) = middle {
        out.parts.push(cut(Part::new("Schlaufe hintere Mitte", line), 2, down));
    }
    if eye > 0.0 {
        out.notes.push("The loops in front hang down below the waistband, so that a hook goes in there");
    }
    out.say("Belt loops", count as f64, Unit::Count);
    Ok(out)
}

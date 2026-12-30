//! Loose yokes that cross the centre: over a zip on the front, and over each other on the back.

use kurbo::{Affine, Point, Vec2};

use super::super::jacket::body::{half, waist};
use super::half::{Half, image, mirrored};
use crate::book::clicks::{seam_of, within};
use crate::book::darts::shared::{Base, Res, on_cloth};
use crate::book::shape::star::blended;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{arrives, between, bow_to, close, cut, end, far_along, leaves, long, pulled, pulled_at_start, right, start, straight};
use crate::measure::seams;
use crate::shape::{Line, backwards};
use crate::split::crossings;

pub fn zip_yoke() -> Kind {
    Kind {
        key: "zipYoke",
        label: "Loose Front Yoke with a Zip",
        chapter: "Shirts",
        about: "Draws a loose yoke from the other side seam across the whole chest to a slanted zip in this front, which is divided there.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front with the zip"), Ask::maybe(Pick::Edge, "Waist at the side of the front")],
        fields: vec![
            Field::cm("zipAt", "Zip on the Shoulder from the Neck", 7.0, 2.0, 14.0),
            Field::cm("zipLong", "Length of the Zip", 22.0, 8.0, 40.0),
            Field::cm("zipIn", "Lower End Beside the Centre", 7.0, 1.0, 18.0),
            Field::cm("tape", "Width of the Zip Between the Edges", 1.2, 0.0, 4.0),
            Field::cm("sideLow", "On the Other Side Seam Below the Waist", 10.0, -15.0, 30.0),
            Field::cm("bow", "Bow of the Lower Edge", 9.0, 0.0, 20.0),
        ],
    }
}

pub fn crossed_yoke() -> Kind {
    Kind {
        key: "crossedYoke",
        label: "Loose Back Yokes That Cross",
        chapter: "Shirts",
        about: "Draws a loose yoke for the back that reaches over the centre to the other shoulder; two of them lie over each other.",
        asks: vec![Ask::one(Pick::Seam, "Armhole of the back"), Ask::maybe(Pick::Seam, "Lower edge of the yoke, if the back has one")],
        fields: vec![
            Field::cm("holeUp", "On the Armhole, up from the Side", 6.5, 1.0, 20.0),
            Field::cm("shoulderOn", "On the Other Shoulder from the Neck", 5.0, 1.0, 14.0),
            Field::cm("bow", "Bow of the Lower Edge", 5.0, 0.0, 14.0),
            Field::cm("dartLong", "With a Yoke: Length of the Dart in the Back", 7.0, 3.0, 15.0),
        ],
    }
}

/// A curve from `a` to `b` that lies `by` to the right of the straight line halfway.
fn bowed(a: Point, b: Point, by: f64) -> Line {
    super::super::jacket::edge::hollow(a, b, by)
}

pub fn run_zip(w: &Work<'_>) -> Res<Outcome> {
    let h = Half::of(w, 0, Role::Centre)?;
    let (neck, shoulder, holes, side) = (h.run(Role::Neck), h.shoulder()?, h.run(Role::Armhole), h.run(Role::Side));
    let (hem, centre) = (h.run(Role::Hem), h.run(Role::Centre));
    let zip = w.get("zipLong");
    let [near, beyond] = cut(&shoulder, w.get("zipAt")).filter(|[_, b]| long(b) > 1.0).ok_or("The shoulder is too short for the zip there")?;
    let s = end(&near);
    let over = w.get("zipIn") - s.x;
    let deep = (zip * zip - over * over).max(0.0).sqrt();
    let z = Point::new(w.get("zipIn"), s.y + deep);
    let whole = close(&[&neck, &shoulder, &holes, &side, &hem, &centre]);
    let line = straight(s, z);
    if deep < 0.8 * zip
        || z.y < 2.0
        || z.y > start(&centre).y - 5.0
        || !crate::book::details::draw::on_piece(&whole, &line)
        || crossings(&line, &holes).len() > 1
    {
        return Err("The zip does not lie on this front with these measures".into());
    }
    let way = (z - s).normalize();
    let tape = right(way) * w.get("tape");
    let edge = straight(s + tape - way * 10.0, z + tape);
    let on = crossings(&edge, &shoulder).into_iter().next().filter(|p| far_along(&shoulder, *p) > 0.3);
    let on = on.ok_or("The zip lies too close to the neck")?;
    let own = cut(&shoulder, far_along(&shoulder, on)).ok_or(NO_ROOM)?[0].clone();
    let high = h.turn * waist(w, 1, &h.t)?;
    let far = far_along(&side, high) + w.get("sideLow");
    let upper = cut(&side, far).filter(|_| far > 2.0 && far < long(&side) - 1.0).ok_or("The lower edge of the yoke does not end on the side seam")?
        [0]
    .clone();
    // The other side is this one seen in the mirror; the lower edge goes on from the zip.
    let m = mirrored(0.0);
    let other = m * end(&upper);
    let bow = bow_to(other, z + tape, -way, w.get("bow"));
    let yoke = close(&[
        &bow,
        &straight(z + tape, on),
        &backwards(&own),
        &backwards(&neck),
        &neck.turned(m),
        &shoulder.turned(m),
        &holes.turned(m),
        &upper.turned(m),
    ]);
    let level = Point::new(0.0, z.y);
    let [low, top] = cut(&centre, start(&centre).y - z.y).ok_or(NO_ROOM)?;
    let across = Line::polyline([z, level]);
    let above = close(&[&neck, &near, &line, &across, &top]);
    let rest = close(&[&beyond, &holes, &side, &hem, &low, &backwards(&across), &backwards(&line)]);
    let mut parts = vec![
        h.part("Lose Vorderpasse", &backwards(&yoke), None, &[Affine::IDENTITY, m]),
        h.part("Vorderteil oben", &above, Some(&above), &[]),
        h.part("Vorderteil unten", &rest, Some(&rest), &[]),
    ];
    for (p, count) in parts.iter_mut().zip([2, 1, 1]) {
        p.count = count;
    }
    if let Some(p) = parts.first_mut() {
        let middle = straight(Point::new(0.0, -5.0), Point::new(0.0, start(&centre).y));
        p.lines.extend(on_cloth(&middle, &yoke).iter().map(|l| h.drawn(l, super::super::jacket::edge::CENTRE, Look::Help)));
    }
    let mut out = Outcome::default();
    out.say("Zip", long(&line), Unit::Cm);
    out.say("Edge of the yoke along the zip", on.distance(z + tape), Unit::Cm);
    out.say("Side seam of the yoke", long(&upper), Unit::Cm);
    out.say("Lower edge of the yoke", long(&bow), Unit::Cm);
    out.notes.push("The other front stays whole: the yoke is caught only in its shoulder, armhole and side seam");
    out.notes.push("Cut the yoke twice, once as the lining; the piece you clicked stays");
    let aside = Vec2::new(-(end(&holes).x + 10.0), 0.0);
    let mut all = parts.into_iter();
    out.parts.extend(all.next().map(|p| h.aside(p, aside)));
    // The two parts of the divided front lie apart.
    out.parts.extend(all.zip([-2.0, 2.0]).map(|(p, x)| h.aside(p, Vec2::new(x, x))));
    Ok(out)
}

/// Half a back seen from its centre, which is upright on the left: what the yoke is made of.
struct Back {
    neck: Line,
    shoulder: Line,
    /// The armhole of the yoke that is there already.
    top: Option<Line>,
    /// The armhole, or the rest of it.
    hole: Line,
}

/// A piece on the drawing whose origin is the place where back and yoke meet at the centre.
struct Laid {
    base: usize,
    to: Affine,
    /// From behind the clicked seam round to it, the way the outline of a back runs.
    line: Line,
}

/// `outline` with the origin at `p`, `down` running down and `out` to the right.
fn laid(base: usize, outline: &Line, p: Point, down: Vec2, out: Vec2) -> Laid {
    let down = down.normalize();
    let side = Vec2::new(down.y, -down.x);
    let side = if side.dot(out) < 0.0 { -side } else { side };
    let to = Affine::new([side.x, down.x, side.y, down.y, 0.0, 0.0]) * Affine::translate(-p.to_vec2());
    let line = outline.turned(to);
    Laid { base, to, line: if line.signed_area() < 0.0 { backwards(&line) } else { line } }
}

/// The seams of a closed line as open ones, from the one that begins or ends at `p` on.
fn around(line: &Line, first: impl Fn(&Line) -> bool) -> Option<Vec<Line>> {
    let mut all: Vec<Line> = seams(line).iter().map(|s| between(line, s.from, s.to)).collect();
    let i = all.iter().position(first)?;
    all.rotate_left(i);
    Some(all)
}

const YOKE: &str = "Click the lower edge of half a yoke that is as wide as the upper edge of this back";

/// The back below a yoke and the yoke, laid on each other at the centre.
fn joined(w: &Work<'_>) -> Res<(Back, Laid, Laid, Vec<Line>)> {
    let ((t, given), (y, yoke)) = w.taken(0).zip(w.taken(1)).ok_or(NO_ROOM)?;
    if t.piece == y.piece {
        return Err(YOKE.into());
    }
    let (own, low) = seam_of(t, given).zip(seam_of(y, yoke)).ok_or(YOKE)?;
    if !given.piece.outline.closed || !yoke.piece.outline.closed {
        return Err(YOKE.into());
    }
    let lines = |outline: &Line, from: usize| around(outline, |l| start(l).distance(outline.nodes.get(from).map_or(Point::ZERO, |n| n.p)) < 1e-9);
    // Of the back: the seam beside the armhole that lies across its length is the one the yoke is sewn to.
    let all = lines(&given.piece.outline, own.from).ok_or(YOKE)?;
    let (hole, after, before) = (all.first().ok_or(YOKE)?, all.get(1).ok_or(YOKE)?, all.last().ok_or(YOKE)?);
    let chord = |l: &Line| (end(l) - start(l)).normalize();
    let tilt = |l: &Line| chord(l).dot(chord(hole)).abs();
    let n = all.len();
    let (top, centre) = if tilt(after) < tilt(before) { (after.clone(), all.get(2)) } else { (backwards(before), all.get(n.saturating_sub(2))) };
    let centre = centre.ok_or(YOKE)?;
    // It runs from the armhole to the centre.
    let corner = end(&top);
    let down = if start(centre).distance(corner) < 1e-6 { leaves(centre) } else { -arrives(centre) };
    let back = laid(t.piece, &given.piece.outline, corner, down, start(&top) - corner);
    // Of the yoke: the neck is hollow, the shoulder straight.
    let all = lines(&yoke.piece.outline, low.from).ok_or(YOKE)?;
    if all.len() != 5 {
        return Err("Use half a yoke with a neck, a shoulder, an armhole, a lower edge and a centre".into());
    }
    let sag = |l: Option<&Line>| l.map_or(0.0, |l| crate::book::arms::walk::bulge(l, l).abs() / long(l).max(0.1));
    let turned = sag(all.get(2)) > sag(all.get(3));
    let seam = all.first().ok_or(YOKE)?;
    let (corner, out, middle) = if turned { (end(seam), start(seam), all.get(1)) } else { (start(seam), end(seam), all.get(4)) };
    let middle = middle.ok_or(YOKE)?;
    let down = if turned { -leaves(middle) } else { arrives(middle) };
    let yoke = laid(y.piece, &yoke.piece.outline, corner, down, out - corner);
    // On the drawing the yoke runs from the centre over neck, shoulder and armhole to its lower edge.
    let found = around(&yoke.line, |l| start(l).distance(Point::ZERO) < 1e-6).ok_or(YOKE)?;
    let [_, neck, shoulder, arm, _] = <[Line; 5]>::try_from(found).map_err(|_| YOKE)?;
    let below = around(&back.line, |l| start(l).distance(Point::ZERO) < 1e-6).ok_or(YOKE)?;
    let hole = below.get(1).cloned().ok_or(YOKE)?;
    let gap = end(&arm).distance(start(&hole));
    if gap > 4.0 || long(&arm) > 20.0 || long(&hole) < 6.0 || start(&neck).x.abs() > 0.3 {
        return Err(YOKE.into());
    }
    let rest = below.into_iter().skip(1).collect();
    Ok((Back { neck, shoulder, top: Some(arm), hole }, back, yoke, rest))
}

/// The loose yoke: its outline, what was turned at its shoulder, and how long its armhole is.
fn crossed(b: &Back, w: &Work<'_>) -> Res<(Line, Affine, [f64; 2], Line)> {
    let whole = long(&b.hole);
    let up = w.get("holeUp");
    let part = cut(&b.hole, whole - up).filter(|_| whole - up > 2.0).ok_or("The armhole is too short for that")?[0].clone();
    let want = long(&part) + b.top.as_ref().map_or(0.0, long);
    // What the seam of the old yoke took away at the armhole goes to the shoulder, two thirds, and to the lower edge.
    let gap = b.top.as_ref().map_or(0.0, |t| (start(&part).y - end(t).y).max(0.0));
    let sink = (gap * 2.0 / 3.0 / long(&b.shoulder)).clamp(0.0, 0.3).asin();
    let turn = Affine::rotate_about(sink, start(&b.shoulder));
    let shoulder = b.shoulder.turned(turn);
    let arm = match &b.top {
        None => part,
        Some(top) => {
            let middle = end(top).midpoint(start(&part));
            let upper = pulled(&pulled_at_start(top, end(&shoulder) - start(top)), middle - end(top));
            let lower = pulled(&pulled_at_start(&part, middle - start(&part)), Vec2::new(0.0, -gap / 3.0));
            stretched(&blended(&upper, &lower), want)
        }
    };
    if (long(&arm) - want).abs() > 1e-4 {
        return Err(NO_ROOM.into());
    }
    let on = w.get("shoulderOn");
    let other = cut(&shoulder, on).filter(|_| on < long(&shoulder) - 0.5).ok_or("The shoulder is too short for that")?[0].clone();
    let far = image(&other, 0.0);
    let bow = bowed(start(&far), end(&arm), w.get("bow"));
    let line = close(&[&far, &image(&b.neck, 0.0), &b.neck, &shoulder, &arm, &backwards(&bow)]);
    Ok((line, turn, [long(&arm), want], bow))
}

fn told(out: &mut Outcome, [arm, want]: [f64; 2], bow: &Line) {
    out.say("Armhole of the back above the lower edge of the yoke", want, Unit::Cm);
    out.say("Armhole of the loose yoke", arm, Unit::Cm);
    out.say("Lower edge of the yoke", long(bow), Unit::Cm);
    out.notes.push("Cut the yoke twice, the one the other way round: the two lie over each other at the centre");
    out.notes.push("The yokes are caught in the shoulders, the neck and the armholes only; the back below stays whole");
}

const LOW: &str = "Click the armhole of half a back; if its yoke is a piece of its own, click the lower edge of that too";
const MIDDLE: &str = "Hintere Mitte";
const NAME: &str = "Lose Rückenpasse";

pub fn run_crossed(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let axis = straight(Point::new(0.0, -60.0), Point::new(0.0, 120.0));
    if w.all(1).is_empty() {
        half(w, 0, Role::Armhole).map_err(|_| LOW)?;
        let h = Half::of(w, 0, Role::Armhole)?;
        let b = Back { neck: h.run(Role::Neck), shoulder: h.shoulder()?, top: None, hole: h.run(Role::Armhole) };
        let (line, _, arms, bow) = crossed(&b, w)?;
        let mut part = h.part(NAME, &line, None, &[Affine::IDENTITY, mirrored(0.0)]);
        part.count = 2;
        part.lines.extend(on_cloth(&axis, &line).iter().map(|l| h.drawn(l, MIDDLE, Look::Help)));
        out.parts.push(h.aside(part, Vec2::new(-(end(&b.hole).x + 10.0), 0.0)));
        told(&mut out, arms, &bow);
        return Ok(out);
    }
    let (b, back, yoke, rest) = joined(w)?;
    let (line, turn, arms, bow) = crossed(&b, w)?;
    let part = |l: &Laid, name: &str, line: &Line, ways: &[Affine]| -> Res<Part> {
        let from = l.to.inverse();
        let ways: Vec<Affine> = ways.iter().map(|m| from * *m * l.to).collect();
        let outline = line.turned(from);
        let base = Base::new(w, l.base, &[])?;
        let lines = base.lines_on(&outline);
        let mut p = base.part(name, outline, lines, &|p| ways.iter().map(|m| *m * p).collect());
        p.grain = Some((within(&p.outline), from * Point::new(0.0, 1.0) - from * Point::ZERO));
        Ok(p)
    };
    let aside = |l: &Laid, p: Part, x: f64| p.turned(Affine::translate(l.to.inverse() * Point::new(x, 0.0) - l.to.inverse() * Point::ZERO));
    let mut loose = part(&yoke, NAME, &line, &[Affine::IDENTITY, turn.inverse(), mirrored(0.0)])?;
    loose.lines =
        on_cloth(&axis, &line).iter().map(|l| crate::book::Drawn { line: l.turned(yoke.to.inverse()), name: MIDDLE, look: Look::Help }).collect();
    loose.count = 2;
    // The back is whole again; the seam of the old yoke is a dart from the armhole.
    let top = b.top.as_ref().ok_or(NO_ROOM)?;
    let (p, q) = (end(top), start(&b.hole));
    let mouth = q - p;
    let dart = if mouth.hypot() < 0.2 {
        straight(p, q)
    } else {
        let square = Vec2::new(-mouth.y, mouth.x).normalize();
        Line::polyline([p, p.midpoint(q) + square * w.get("dartLong"), q])
    };
    let mut around = vec![&b.neck, &b.shoulder, top, &dart];
    around.extend(rest.iter());
    let middle = straight(Point::ZERO, start(&b.neck));
    around.push(&middle);
    let mut whole = part(&back, "Rückenteil", &close(&around), &[Affine::IDENTITY])?;
    (whole.count, whole.fold) = (1, true);
    let wide = end(&b.hole).x;
    out.parts.push(aside(&yoke, loose, -(wide + 10.0)));
    out.parts.push(aside(&back, whole, wide + 10.0));
    told(&mut out, arms, &bow);
    out.say("Dart in the back where the yoke was", mouth.hypot(), Unit::Cm);
    Ok(out)
}

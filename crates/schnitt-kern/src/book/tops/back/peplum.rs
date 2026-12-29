//! The part of a top below the waist with more width at its hem: with a round seam in front and no side seam,
//! or cut on to the top without a seam at the waist.

use kurbo::{Affine, Point, Vec2};

use super::cloth::no_room;
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res};
use crate::book::details::draw::kind;
use crate::book::shape::torso::moved_parts;
use crate::book::{Ask, Change, Field, Kind, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, between, cut, end, far_along, leaves, long, start, straight};
use crate::shape::{Line, backwards};
use crate::skirts::through;
use crate::split::crossings;

const FORMS: &[(&str, &str)] = &[("arched", "Round Seam from the Waist to the Hem"), ("noSeam", "Cut On, without a Waist Seam")];
pub const FORM: &str = "form";
const NOT_ACROSS: &str = "Click the hem of a piece that goes on above the waist";

pub fn kind_of() -> Kind {
    let arched = |f: Field| f.with(FORM, 0);
    let cut_on = |f: Field| f.with(FORM, 1);
    kind(
        ("peplum", "Peplum with a Wide Hem"),
        super::PEPLUMS,
        "The part below the waist gets more width at the hem: with a round seam in front and no side seam, or cut on to the top without a waist seam.",
        vec![Ask::one(Pick::Seam, "Hem of the front, near the side seam"), Ask::maybe(Pick::Seam, "Hem of the back, near the side seam")],
        vec![
            Field::choice(FORM, "Shape", FORMS),
            arched(Field::cm("beside", "Second Cut beside the Dart", 3.0, 1.0, 12.0)),
            arched(Field::cm("openHem", "Each Cut Opens at the Hem by at Least", 3.0, 0.0, 12.0)),
            arched(Field::cm("rise", "Height of the Round Seam's Curve", 1.8, 0.0, 6.0)),
            arched(Field::cm("fromSide", "Round Seam Begins beside the Side Seam, 0 at the Dart", 0.0, 0.0, 30.0)),
            cut_on(Field::cm("drop", "The Cuts Drop at the Waist by", 1.5, 0.0, 4.0)),
            cut_on(Field::cm("sideOut", "Side Seam Wider at the Hem by", 2.0, 0.0, 10.0)),
            cut_on(Field::cm("waistUp", "Waist above the Hem, 0 Where the Piece Is Narrowest", 0.0, 0.0, 60.0)),
        ],
    )
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    if w.count(FORM) == 0 {
        return super::arch::run(w);
    }
    let mut out = Outcome::default();
    if let (Some((a, _)), Some((b, _))) = (w.taken(0), w.taken(1))
        && a.piece == b.piece
    {
        return Err("Front and back must be two pieces".into());
    }
    let labels = [
        ["Waist of the front piece", "Hem of the front before", "Hem of the front now"],
        ["Waist of the back piece", "Hem of the back before", "Hem of the back now"],
    ];
    for (i, [waist, before, now]) in labels.into_iter().enumerate() {
        if w.taken(i).is_none() {
            continue;
        }
        let made = cut_on(w, i)?;
        out.say(waist, made.waist, Unit::Cm);
        out.say(before, made.hems[0], Unit::Cm);
        out.say(now, made.hems[1], Unit::Cm);
        if made.crossed && !out.notes.contains(&LINES) {
            out.notes.push(LINES);
        }
        out.changes.push(made.change);
    }
    out.notes.push("The centre leans out below the waist now: it needs a seam or an opening, not a fold");
    Ok(out)
}

const LINES: &str = "Lines and darts drawn across the waist are divided there: look at them again";

/// The hem of parts that moved, given from the centre to the side as they were: through the middle of each one,
/// without corners, to the end of the last one or to the place `beyond`.
pub fn evened(parts: &[(Line, Affine)], beyond: Option<Point>) -> Res<Line> {
    let way = |by: Affine, v: Vec2| by * v.to_point() - by * Point::ZERO;
    let (Some((first, a)), Some((last, b))) = (parts.first(), parts.last()) else { return Err(no_room()) };
    let mut places = vec![(*a * start(first), way(*a, leaves(first)))];
    for (line, by) in parts.iter().filter(|(l, _)| long(l) > 1.5) {
        let [one, _] = cut(line, 0.5 * long(line)).ok_or_else(no_room)?;
        places.push((*by * end(&one), way(*by, arrives(&one))));
    }
    places.push(match (beyond, places.last()) {
        (Some(p), Some((from, v))) => {
            // An arc from the middle before it.
            let (chord, v) = ((p - *from).normalize(), v.normalize());
            (p, chord * (2.0 * chord.dot(v)) - v)
        }
        _ => (*b * end(last), way(*b, arrives(last))),
    });
    Ok(through(&places))
}

struct Made {
    change: Change,
    waist: f64,
    hems: [f64; 2],
    crossed: bool,
}

/// The outline of a piece from its hem on, upright, the side seam on the right.
struct Upright {
    /// From the centre to the side.
    hem: Line,
    /// All of the rest, from the side up and around to the centre.
    rest: Line,
    to: Affine,
    turned: bool,
}

fn upright(w: &Work<'_>, i: usize, base: &Base<'_>) -> Res<Upright> {
    let (t, given) = w.taken(i).ok_or_else(no_room)?;
    let seam = seam_of(t, given).ok_or_else(no_room)?;
    let outline = &given.piece.outline;
    let (a, b) = (seam.from, seam.to);
    if a == b {
        return Err(NOT_ACROSS.into());
    }
    let (hem, rest) = (between(outline, a, b), between(outline, b, a));
    // The side is the end that was clicked nearer to.
    let on = hem.nearest(t.at).map_or(t.at, |q| q.p);
    let turned = far_along(&hem, on) < 0.5 * long(&hem);
    let (hem, rest) = if turned { (backwards(&hem), backwards(&rest)) } else { (hem, rest) };
    let across = (end(&hem) - start(&hem)).normalize();
    let up = base.given.up.unwrap_or(Vec2::new(0.0, -1.0)).normalize();
    let square = {
        let v = Vec2::new(across.y, -across.x);
        let inward = rest.nodes.iter().map(|q| (q.p - start(&hem)).dot(v)).sum::<f64>();
        if inward < 0.0 { -v } else { v }
    };
    // The grain says what is up as long as it is about square to the hem.
    let up = if up.is_finite() && up.dot(square) > 0.9 { up } else { square };
    let right = Vec2::new(-up.y, up.x);
    let right = if right.dot(across) < 0.0 { -right } else { right };
    let o = start(&hem).to_vec2();
    let to = Affine::new([right.x, -up.x, right.y, -up.y, -right.dot(o), up.dot(o)]);
    Ok(Upright { hem: hem.turned(to), rest: rest.turned(to), to, turned })
}

impl Upright {
    /// How far along the rest it is up to the height `y`, along the side and along the centre.
    fn level(&self, y: f64) -> Option<[f64; 2]> {
        let hits: Vec<f64> = crossings(&self.rest, &Line::polyline([(-1e3, y), (1e3, y)])).into_iter().map(|p| far_along(&self.rest, p)).collect();
        let (a, b) = (hits.iter().copied().min_by(f64::total_cmp)?, hits.iter().copied().max_by(f64::total_cmp)?);
        (b > a + 1.0).then_some([a, b])
    }

    fn width(&self, y: f64) -> Option<f64> {
        let [a, b] = self.level(y)?;
        Some(at(&self.rest, a)?.x - at(&self.rest, b)?.x)
    }

    /// The height at which the piece is narrowest, going up from the hem.
    fn narrowest(&self) -> Option<f64> {
        const STEP: f64 = 0.05;
        const WIDER: f64 = 0.1;
        let low = start(&self.rest).y.min(end(&self.rest).y) - 3.0;
        let mut best = (low, self.width(low)?);
        for k in 1..1600 {
            let y = low - STEP * f64::from(k);
            let wide = self.width(y)?;
            if wide < best.1 - 1e-6 {
                best = (y, wide);
            } else if wide > best.1 + WIDER {
                return Some(best.0).filter(|y| *y < low - 1.0);
            }
        }
        None
    }
}

/// The piece opened below the waist: its thirds turn and drop there, the outline above it stays.
fn cut_on(w: &Work<'_>, i: usize) -> Res<Made> {
    let (t, _) = w.taken(i).ok_or_else(no_room)?;
    let base = Base::new(w, t.piece, &[])?;
    let on = upright(w, i, &base)?;
    let y = match w.get("waistUp") {
        up if up > 0.0 => start(&on.rest).y - up,
        _ => on.narrowest().ok_or("This piece has no narrowest place: say how far the waist is above the hem")?,
    };
    let [a, b] = on.level(y).ok_or(NOT_ACROSS)?;
    let place = |cm: f64| at(&on.rest, cm).ok_or_else(no_room);
    let (side, centre) = (place(a)?, place(b)?);
    let third = (side.x - centre.x) / 3.0;
    let drop = w.get("drop");
    if third < 1.5 * drop.max(0.5) || a < 3.0 || long(&on.rest) - b < 3.0 {
        return Err("The piece is too narrow or too short below the waist for this".into());
    }
    let angle = (drop / third).asin();
    let down = |x: f64| {
        let ray = Line::polyline([(x, y), (x, y + 200.0)]);
        crossings(&on.hem, &ray).into_iter().map(|p| far_along(&on.hem, p)).max_by(f64::total_cmp).ok_or(NOT_ACROSS)
    };
    let (one, two) = (down(centre.x + third)?, down(side.x - third)?);
    let bit = |from: f64, to: f64| crate::lay_on::run::part(&on.hem, from, to).filter(|_| to > from + 0.5).ok_or(NOT_ACROSS);
    let out = (w.get("sideOut") / side.distance(start(&on.rest))).min(0.8);
    let by =
        [Affine::rotate_about(angle, centre), Affine::translate(Vec2::new(0.0, drop)), Affine::rotate_about(-angle - 2.0 * (0.5 * out).asin(), side)];
    let hem = evened(&[(bit(0.0, one)?, by[0]), (bit(one, two)?, by[1]), (bit(two, long(&on.hem))?, by[2])], None)?;
    let [low, rest] = cut(&on.rest, a).ok_or_else(no_room)?;
    let [upper, last] = cut(&rest, b - a).ok_or_else(no_room)?;
    let new = crate::lay_on::run::close(&[&hem, &low.turned(by[2]), &upper, &last.turned(by[0])]);
    let page = on.to.inverse();
    let back = |l: &Line| if on.turned { backwards(&l.turned(page)) } else { l.turned(page) };
    let far = 60.0;
    let deep = on.hem.nodes.iter().map(|n| n.p.y).fold(y, f64::max) + far;
    let (p, q) = (centre.x + third, side.x - third);
    let region = |from: f64, to: f64| Line::polygon([(from, y), (to, y), (to, deep), (from, deep)]).turned(page);
    let ways = by.map(|m| page * m * on.to);
    let parts = [(region(centre.x - far, p), ways[0]), (region(p, q), ways[1]), (region(q, side.x + far), ways[2])];
    let level = straight(centre, side).turned(page);
    let crossed = base.given.piece.inner.iter().any(|l| !crossings(l, &level).is_empty());
    // The waist is where it was.
    let hems = [long(&on.hem), long(&hem)];
    Ok(Made { change: moved_parts(&base, back(&new), &with_top(&base, parts, page, y)), waist: side.x - centre.x, hems, crossed })
}

/// The parts, and what stays above the waist.
fn with_top(base: &Base<'_>, parts: [(Line, Affine); 3], page: Affine, y: f64) -> Vec<(Line, Affine)> {
    let far = 300.0;
    let mut out = parts.to_vec();
    let x = base.piece.outline.nodes.first().map_or(0.0, |n| (page.inverse() * n.p).x);
    out.push((Line::polygon([(x - far, y - far), (x + far, y - far), (x + far, y), (x - far, y)]).turned(page), Affine::IDENTITY));
    out
}

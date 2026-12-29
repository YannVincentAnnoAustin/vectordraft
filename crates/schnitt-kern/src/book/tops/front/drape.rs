//! A front that is draped from the shoulder to the side: two folds that meet on the shoulder, and cloth at the
//! side that is laid in small pleats.

use kurbo::{Affine, Point, Shape, Vec2};

use super::bust::{Bust, Moves, Open, REACH};
use super::cuts::{dot, region};
use super::gather::noted;
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Change, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::{Bit, Join, bridged, outline, wedge};
use crate::flat::divided;
use crate::lay_on::run::{arrives, at, end, far_along, hit, leaves, long, part, start, straight};
use crate::pleats::Fold;
use crate::shape::{Line, roomy};

/// The folds on the shoulder are drawn this long (cm).
const DRAWN: f64 = 10.0;

pub fn kind() -> Kind {
    Kind {
        key: "drapedFront",
        label: "Draped Front",
        chapter: BUST,
        about: "Opens the front into two folds on the shoulder and into small pleats at the side, so that the cloth is draped to the closing at the front edge.",
        asks: vec![Ask::one(Pick::Piece, FRONT), Ask::maybe(Pick::Place, "Closing at the front edge, if not halfway up the side")],
        fields: vec![
            Field::cm("beside", "Folds beside the Neck by", 2.8, 0.5, 12.0),
            Field::cm("front", "Extra Width in the Front Fold", 4.0, 0.0, 12.0),
            Field::count("cuts", "Number of Cuts at the Side", 3.0, 1.0, 5.0),
            Field::cm("open", "Open Each Cut by", 5.0, 0.5, 10.0),
            Field::cm("apart", "Distance of the Cuts at the Side", 7.0, 1.0, 15.0),
            Field::cm("near", "Distance of the Cuts at the Front Edge", 5.0, 0.5, 15.0),
        ],
    }
}

/// The cuts from the side to the front edge, from the top down, and how what lies between them moves.
struct Cuts {
    lines: Vec<Line>,
    zones: Vec<Affine>,
    /// Along the side, and up the front edge from its lower end.
    side: Vec<f64>,
    edge: Vec<f64>,
}

impl Cuts {
    /// Between which cuts does `p` lie?
    fn zone(&self, p: Point) -> Affine {
        let below = |l: &&Line| (end(l) - start(l)).cross(p - start(l)) < 0.0;
        let k = self.lines.iter().filter(below).count();
        self.zones.get(k).copied().unwrap_or(Affine::IDENTITY)
    }
}

fn cuts(w: &Work<'_>, side: &Line, edge: &Line, close: f64) -> Res<Cuts> {
    let n = w.count("cuts");
    let on = at(edge, close).ok_or(NO_ROOM)?;
    let level = hit(side, on, Vec2::new(1.0, 0.0)).ok_or("The closing has to lie at the height of the side seam")?;
    let (mut lines, mut zones, mut sides, mut edges) = (vec![], vec![Affine::IDENTITY], vec![], vec![]);
    let (mut turned, mut by) = (0.0, Affine::IDENTITY);
    for k in 0..n {
        let off = k as f64 - 0.5 * (n - 1) as f64;
        let (s, e) = (level + off * w.get("apart"), close - off * w.get("near"));
        if s < 0.8 || s > long(side) - 0.8 {
            return Err("The side seam is too short for these cuts. Set them closer, or the closing nearer to the middle".into());
        }
        if e < 1.0 || e > long(edge) - 1.0 {
            return Err("The front edge is too short for these cuts. Set them closer there".into());
        }
        let (a, z) = (at(side, s).ok_or(NO_ROOM)?, at(edge, e).ok_or(NO_ROOM)?);
        let turn = wedge(a, z, Vec2::new(0.0, 1.0), w.get("open")).ok_or("The piece can't be opened that far there")?;
        let [x, y, ..] = turn.as_coeffs();
        turned += y.atan2(x);
        by *= turn;
        lines.push(straight(a, z));
        zones.push(by);
        sides.push(s);
        edges.push(e);
    }
    // What is above and below the middle turns the same way apart.
    let even = Affine::rotate_about(-0.5 * turned, on);
    Ok(Cuts { lines, zones: zones.into_iter().map(|z| even * z).collect(), side: sides, edge: edges })
}

/// Where the hidden crease of a fold meets the edge: the cloth under the part with the `fold` ends where that does.
fn crease(fold: Point, place: Point, top: Point, along: Vec2) -> Point {
    let line = Fold::through(top, fold);
    let hidden = Fold::through(top, fold.midpoint(place));
    let under = hidden.turned(line.mirror());
    line.mirror() * under.meets(fold, fold + along)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let tip = b.tip;
    let ([s0, s1], [c0, c1]) = (b.role(Role::Shoulder), b.role(Role::Centre));
    let place = s0 + w.get("beside");
    if place > s1 - 1.0 {
        return Err("The shoulder is shorter than that: set the folds nearer to the neck".into());
    }
    let ([d0, d1], [h0, h1]) = (b.role(Role::Side), b.role(Role::Hem));
    let o = b.open(place, 0.5 * (h0 + h1))?;
    let (side, centre) = (o.arc(d0, d1)?, o.arc(c0, c1)?);
    let close = match w.taken(1) {
        Some((t, _)) => far_along(&centre, b.t.to * t.at),
        None => {
            let half = at(&side, 0.5 * long(&side)).ok_or(NO_ROOM)?;
            hit(&centre, half, Vec2::new(-1.0, 0.0)).ok_or(NO_ROOM)?
        }
    };
    let on = at(&centre, close).ok_or(NO_ROOM)?;
    let [front, outer] = o.mouth();
    // What lies before the second line turns about the closing.
    let before = wedge(front, on, Vec2::new(-1.0, 0.0), w.get("front")).ok_or("The piece can't be opened that far at the shoulder")?;
    let lower = part(&centre, 0.0, close).unwrap_or_default();
    let upper = part(&centre, close, long(&centre)).ok_or(NO_ROOM)?;
    let edge = crate::lay_on::run::chain(&[&lower, &upper.turned(before)]);
    let c = cuts(w, &side, &edge, close)?;
    let slit = straight(outer.midpoint(front), tip);
    if c.lines.iter().any(|l| !crate::split::crossings(l, &slit).is_empty()) || c.zone(tip) != c.zone(outer) {
        return Err("The upper cut has to run below the bust point. Set the cuts closer, or the closing lower".into());
    }
    let new = drawn(&b, &o, &Laid { c: &c, before, close, side: &side, edge: &edge, on })?;
    let mut out = Outcome::default();
    out.say("Side seam before", long(&side), Unit::Cm);
    out.say("Side seam now, laid in small pleats back to the old length", new.1, Unit::Cm);
    out.say("Fold on the shoulder toward the front", outer.distance(front), Unit::Cm);
    out.say("Fold on the shoulder toward the armhole", (before * front).distance(front), Unit::Cm);
    out.changes.push(new.0);
    out.notes.push("Lay the folds on the shoulder toward each other, and the extra length of the side in small pleats. Try it on the body");
    noted(&mut out, &b);
    Ok(out)
}

struct Laid<'a> {
    c: &'a Cuts,
    before: Affine,
    close: f64,
    side: &'a Line,
    edge: &'a Line,
    on: Point,
}

fn drawn(b: &Bust<'_>, o: &Open<'_>, l: &Laid<'_>) -> Res<(Change, f64)> {
    let (c, tip) = (l.c, b.tip);
    let first = c.zones.first().copied().unwrap_or(Affine::IDENTITY);
    let last = c.zones.last().copied().unwrap_or(Affine::IDENTITY);
    let strips = |line: &Line, at: &[f64], zones: &[Affine]| -> Res<Vec<Line>> {
        let mut ends = vec![0.0];
        ends.extend(at);
        ends.push(long(line));
        let one = |(p, z): (&[f64], &Affine)| part(line, *p.first()?, *p.last()?).map(|l| l.turned(*z));
        ends.windows(2).zip(zones).map(one).collect::<Option<Vec<_>>>().ok_or_else(|| NO_ROOM.to_owned())
    };
    let sides = bridged(&strips(l.side, &c.side, &c.zones)?, 5.0);
    let up: Vec<f64> = c.edge.iter().rev().copied().collect();
    let back: Vec<Affine> = c.zones.iter().rev().copied().collect();
    let edges = strips(l.edge, &up, &back)?;

    // Around, from the armhole side of the folds on the shoulder on.
    let ([d0, d1], [c0, _]) = (b.role(Role::Side), b.role(Role::Centre));
    let [front, outer] = o.mouth();
    let mut bits = o.bits(o.at, d0, first, Join::On)?;
    bits.push(Bit::new(sides.clone(), Join::On));
    bits.extend(o.bits(d1, c0, last, Join::On)?);
    let n = edges.len();
    bits.extend(edges.into_iter().enumerate().map(|(i, e)| Bit::new(e, if i + 1 < n { Join::Kept } else { Join::On })));
    let ahead = o.arc(o.at, b.role(Role::Shoulder)[1])?;
    let neck = o.arc(b.role(Role::Shoulder)[0], o.at)?;
    bits.extend(o.bits(0.0, o.at, first * l.before, Join::On)?);
    let fold = l.before * front;
    let toward = (l.before * (front - arrives(&neck))) - fold;
    let inner = [crease(fold, front, l.on, toward), crease(outer, front, tip, leaves(&ahead))];
    for (a, z) in [(fold, inner[0]), (inner[0], front), (front, inner[1]), (inner[1], outer)] {
        bits.push(Bit::new(straight(first * a, first * z), Join::On));
    }
    let new = outline(&bits, REACH);

    let mut moves: Moves = vec![];
    let tri = region(&[&o.arc(c0 + l.close, b.whole())?, &o.arc(0.0, o.at)?]);
    let rest = region(&[&o.arc(o.at, c0 + l.close)?, &dot(front), &dot(tip)]);
    for (r, by) in [(tri, l.before), (rest, Affine::IDENTITY)] {
        let mut all = vec![r.turned(by)];
        for cut in &c.lines {
            let way = (end(cut) - start(cut)).normalize();
            let over = straight(start(cut) - way * 0.5, end(cut) + way * 0.5);
            all = all.into_iter().flat_map(|p| divided(p, &over)).collect();
        }
        for p in all {
            let mid = roomy(&p, p.to_path().bounding_box().center());
            moves.extend(o.flat.refined(&p.turned(by.inverse()), c.zone(mid) * by));
        }
    }
    let mut change = b.change(&new, &moves);
    for (f, top, hidden) in [(fold, l.on, inner[0]), (outer, tip, inner[1])] {
        let to = |a: Point, z: Point| first * (a + (z - a).normalize() * DRAWN.min(0.8 * a.distance(z)));
        let mut draw = |a: Point, z: Point, name: &'static str, look: Look| change.lines.push(Drawn { line: b.on_page(&straight(a, z)), name, look });
        draw(first * f, to(f, top), "Faltenbruch", Look::Fold);
        draw(first * front, to(front, top), "Anlegelinie", Look::Plain);
        draw(first * hidden, to(hidden, top), "Innerer Faltenbruch", Look::Help);
        draw((first * f).lerp(to(f, top), 0.4), (first * front).lerp(to(front, top), 0.4), "Faltenpfeil", Look::Arrow);
    }
    change.notches.extend([fold, front, outer].map(|p| b.point_on_page(first * p)));
    Ok((change, long(&sides)))
}

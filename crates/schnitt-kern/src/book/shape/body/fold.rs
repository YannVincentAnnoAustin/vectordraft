//! A back whose centre is no seam any more, but the fold of the cloth.

use kurbo::{Affine, Point, Vec2};

use super::super::legs::{Hem, Hung, hem_between, led};
use super::super::torso::level;
use super::{CENTRE, kind};
use crate::book::darts::shared::Res;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{end, long, pulled, pulled_at_start, start, straight};
use crate::shape::{Line, SAME};

const WHERE: &[(&str, &str)] =
    &[("below", "At the Side, from the Waist Down"), ("whole", "Along the Whole Seam, at Every Height"), ("none", "Nowhere, the Piece Gets Wider")];

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        ("noCentreSeam", "Back without a Centre Seam"),
        CENTRE,
        "The centre back becomes straight, to be cut on the fold, and what that adds goes away at the side again.",
        vec![Ask::one(Pick::Seam, "Centre seam of the back"), Ask::maybe(Pick::Seam, "Seam of the next piece that is sewn to it")],
        vec![
            Field::cm("by", "New Centre beyond the Old One at the Hem by", 1.5, -5.0, 10.0),
            Field::choice("off", "Take the Width Off", WHERE),
            Field::number("share", "Of That at the Next Piece", Unit::Percent, 33.0, 0.0, 100.0).with("off", 0),
        ],
    )]
}

pub fn fold(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(NO_ROOM)?;
    let hung = Hung::of(w, t.piece)?;
    let centre = hung.view.leg(hung.seam(t)?)?;
    let hem_at = centre.before_hem();
    let sides = hung.view.beside_hem(hung.view.first(&centre.hem)?)?;
    let side = sides.iter().find(|l| !l.same(&centre)).ok_or(NO_ROOM)?;
    let neck = hung.view.above(&centre)?;
    let by = w.get("by");
    let (top, foot) = (start(&centre.line), end(&centre.line));
    let way = (foot + centre.out * by - top).normalize();
    let new = straight(top, top + way * top.distance(foot));

    let frame = Frame::of(top, way, centre.out, &centre.line);
    let mut hems: Vec<(Hem, Line)> = vec![(neck.clone(), squared(&neck.line, top, way))];
    let next = match w.taken(1) {
        None => None,
        Some((t, _)) if t.piece == hung.base.index => return Err("The second seam has to be on another piece".into()),
        Some((t, _)) => {
            let other = Hung::of(w, t.piece)?;
            let leg = other.view.leg(other.seam(t)?)?;
            Some((other, leg))
        }
    };
    let waist = side.waist().or_else(|| centre.waist()).unwrap_or(0.45 * long(&side.line));
    let mut out = Outcome::default();
    let mut changes = vec![];
    let new_side = match w.count("off") {
        0 => {
            let share = if next.is_some() { 0.01 * w.get("share") } else { 0.0 };
            if let Some((other, leg)) = &next {
                let line = leg.leaned(waist.min(long(&leg.line)), -by * share, false)?;
                let ends = Some((end(&line), None));
                let hem = if leg.before_hem() { hem_between(&leg.hem.line, ends, None) } else { hem_between(&leg.hem.line, None, ends) };
                changes.push(other.change(&[(leg, line)], &[(&leg.hem, hem)]));
            }
            side.leaned(waist, -by * (1.0 - share), false)?
        }
        1 => {
            let line = frame.moved(&side.line);
            // It is sewn to a seam that stays as it is.
            let line = led(&line, long(&side.line) - long(&line))?;
            let shift = start(&line) - start(&side.line);
            if shift.hypot() > 1e-9 {
                let above = hung.view.above(side)?;
                let new = if side.before_hem() { pulled(&above.line, shift) } else { pulled_at_start(&above.line, shift) };
                if above.same(&neck) {
                    return Err(NO_ROOM.into());
                }
                hems.push((above, new));
            }
            line
        }
        _ => side.line.clone(),
    };
    let (at_centre, at_side) = (Some((end(&new), Some(way))), Some((end(&new_side), None)));
    let hem = if hem_at { hem_between(&centre.hem.line, at_centre, at_side) } else { hem_between(&centre.hem.line, at_side, at_centre) };
    let place = crate::lay_on::run::at(&side.line, long(&side.line) - waist).ok_or(NO_ROOM)?;
    let wider = -frame.gap(place);
    out.say("Hem of the back before", long(&centre.hem.line), Unit::Cm);
    out.say("Hem of the back after", long(&hem), Unit::Cm);
    out.say("Seam at the side before", long(&side.line), Unit::Cm);
    out.say("Seam at the side after", long(&new_side), Unit::Cm);
    if let Some((_, leg)) = &next {
        out.say("Seam of the next piece", long(&leg.line), Unit::Cm);
    }
    if w.count("off") != 1 {
        out.say("Half the back wider at the waist by", wider, Unit::Cm);
    }
    hems.push((centre.hem.clone(), hem));
    let edits: Vec<(&Hem, Line)> = hems.iter().map(|(h, l)| (h, l.clone())).collect();
    let mut change = hung.change(&[(&centre, new.clone()), (side, new_side)], &edits);
    change.lines.push(Drawn { line: new, name: "Stoffbruch", look: Look::Fold });
    out.changes.push(change);
    out.changes.extend(changes);
    out.notes.push("Cut the back once on the fold: the centre is no seam any more");
    if wider > 1.0 && w.count("off") != 1 {
        out.notes.push("The back is no longer shaped at the waist in the centre: take that off along the whole seam, or make a dart");
    }
    Ok(out)
}

/// The neck, square to the new centre when it was nearly so.
fn squared(neck: &Line, at: Point, way: Vec2) -> Line {
    let mut neck = neck.clone();
    let square = Vec2::new(-way.y, way.x);
    for n in neck.nodes.iter_mut().filter(|n| n.p.distance(at) < 1e-6) {
        let p = n.p;
        for h in [&mut n.h_in, &mut n.h_out] {
            let v = *h - p;
            if v.hypot() > SAME && v.normalize().cross(square).abs() < 0.3 {
                *h = p + square * v.hypot() * v.dot(square).signum();
            }
        }
    }
    neck
}

/// The drawing with the new centre upright on the left.
struct Frame {
    to: Affine,
    /// The old centre there.
    old: Line,
}

impl Frame {
    fn of(top: Point, way: Vec2, out: Vec2, old: &Line) -> Self {
        let x = Vec2::new(way.y, -way.x);
        let x = if x.dot(out) > 0.0 { -x } else { x };
        let to = Affine::new([x.x, way.x, x.y, way.y, -x.dot(top.to_vec2()), -way.dot(top.to_vec2())]);
        Self { to, old: old.turned(to) }
    }

    /// How much narrower the piece is at the height of `p`, by its new centre.
    fn gap(&self, p: Point) -> f64 {
        let y = (self.to * p).y;
        if y <= 0.0 { 0.0 } else { level(&self.old, y).map_or_else(|| -end(&self.old).x, |q| -q.x) }
    }

    /// A seam with that width added at every height.
    fn moved(&self, seam: &Line) -> Line {
        let mut line = seam.clone();
        // A corner of the centre makes one here.
        for n in self.old.nodes.iter().skip(1) {
            let y = (self.to * start(&line)).y;
            let near = level(&line.turned(self.to), n.p.y).and_then(|p| line.nearest(self.to.inverse() * p));
            if let Some(n) = near.filter(|_| n.p.y > y) {
                line.insert(n.seg, n.t);
            }
        }
        let across = self.to.inverse() * Point::new(1.0, 0.0) - self.to.inverse() * Point::ZERO;
        let by = |p: Point| p + across * self.gap(p);
        for n in &mut line.nodes {
            let plain = [n.h_in == n.p, n.h_out == n.p];
            let p = by(n.p);
            (n.h_in, n.h_out) = (if plain[0] { p } else { by(n.h_in) }, if plain[1] { p } else { by(n.h_out) });
            n.p = p;
        }
        line
    }
}

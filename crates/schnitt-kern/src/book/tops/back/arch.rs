//! A peplum with a round seam from the waist down to the hem in front. What lies beside it goes to the back, so
//! that there is no side seam, and both pieces open at the hem.

use kurbo::{Affine, Point, Vec2};

use super::cloth::{from_base, no_room, way};
use super::peplum::evened;
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res, kept};
use crate::book::{Drawn, Outcome, Part, Unit, Work};
use crate::lay_on::run::{arrives, at, cut, end, far_along, leaves, long, part, start};
use crate::made::curve::solved;
use crate::measure::{length, place_on, seams};
use crate::shape::{Line, backwards};
use crate::skirts::{Half, Moves, Read, bow, read};
use crate::split::crossings;

const WHOLE: &str = "Use the part below the waist alone: a waist, a side seam, a hem and a straight centre";
/// How far from the place where a dart was closed the edge is rounded (cm).
const REACH: f64 = 4.0;
const TIGHT: &str = "The front is too narrow for these cuts";

/// The peplum whose hem was clicked for ask `i`.
fn clicked<'a>(w: &Work<'a>, i: usize) -> Res<(Base<'a>, Read)> {
    let (t, given) = w.taken(i).ok_or("Click the hem of the back peplum too")?;
    let base = Base::new(w, t.piece, &[])?;
    let hem = seam_of(t, given).ok_or(WHOLE)?;
    let on = place_on(&given.piece.outline, &hem, 0.5 * hem.length);
    let all = (0..seams(&base.piece.outline).len()).filter_map(|s| read(&base.piece, s).ok());
    let fits = |r: &Read| {
        let p = r.to.inverse() * on;
        let near = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
        let h = &r.half;
        // The waist lies on top, the side goes down from it, and nothing is left over.
        let down = |l: &Line| (end(l) - start(l)).normalize().y.abs();
        near(&h.hem) < 1e-3 && !r.beyond && down(&h.side) > 0.7 && down(&h.hem) < 0.6 && down(&h.level()) < 0.6
    };
    let read = all.into_iter().find(fits).ok_or(WHOLE)?;
    Ok((base, read))
}

/// The parts of a peplum from the centre to the side: the hem they had, and how they moved.
struct Parts {
    hem: Line,
    /// Where the hem was cut.
    at: Vec<f64>,
    by: Vec<Affine>,
    lines: Vec<Line>,
    /// The waist with the darts closed.
    waist: Line,
}

/// `b`, which goes on where `a` ends, joined to it with a curve instead of the corner. So that no length is lost
/// it moves on a little; returns both as one line and that way.
fn blended(a: &Line, b: &Line) -> Res<(Line, Affine)> {
    let one = |l: &Line| crate::lay_on::run::chain(&[l]);
    if long(a) < 0.1 {
        return Ok((one(b), Affine::IDENTITY));
    }
    let (u, v) = (arrives(a), leaves(b));
    if u.cross(v).abs() < 1e-6 && u.dot(v) > 0.0 {
        return Ok((crate::lay_on::run::chain(&[a, b]), Affine::IDENTITY));
    }
    let reach = REACH.min(0.45 * long(a)).min(0.45 * long(b));
    let (Some([head, _]), Some([_, tail])) = (cut(a, long(a) - reach), cut(b, reach)) else { return Err(no_room()) };
    let (p, q) = (arrives(&head), leaves(&tail));
    let over = |cm: f64| bow(end(&head), p, start(&tail) + q * cm, q);
    let cm = solved(-0.3 * reach, reach, |cm| long(&over(cm)) - 2.0 * reach).ok_or(TIGHT)?;
    let by = Affine::translate(q * cm);
    Ok((crate::lay_on::run::chain(&[&head, &over(cm), &tail.turned(by)]), by))
}

impl Parts {
    /// With the darts closed, and each cut below one opened by at least `least` at the hem.
    /// `waist` are the stretches of the waist that belong to it.
    fn closed(half: &Half, waist: &[Line], least: f64) -> Res<Self> {
        let first = waist.first().cloned().unwrap_or_default();
        let mut out = Self { hem: backwards(&half.hem), at: vec![], by: vec![Affine::IDENTITY], lines: vec![], waist: first };
        for (k, [a, b]) in half.legs.iter().enumerate() {
            let (tip, top, other) = (end(a), start(a), end(b));
            let below = out.below(tip, tip - top.midpoint(other))?;
            let (u, v) = (other - tip, top - tip);
            let shut = Affine::rotate_about(u.cross(v).atan2(u.dot(v)), tip);
            let foot = shut * below;
            let more = |angle: f64| Affine::rotate_about(-angle, top);
            let wide = |angle: f64| below.distance(more(angle) * foot);
            let extra = if wide(0.0) >= least { 0.0 } else { solved(0.0, 1.2, |x| wide(x) - least).ok_or(TIGHT)? };
            out.open(top, below, more(extra) * shut)?;
            if let Some(next) = waist.get(k + 1) {
                out.join(next)?;
            }
        }
        Ok(out)
    }

    /// The place on the hem that is met from `p` on in the direction `v`.
    fn below(&self, p: Point, v: Vec2) -> Res<Point> {
        let ray = Line::polyline([p, p + v.normalize() * 300.0]);
        crossings(&self.hem, &ray).into_iter().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).ok_or_else(|| TIGHT.into())
    }

    /// What lies beyond the cut from `top` to `below` moves by `m`, along with everything that moved before.
    fn open(&mut self, top: Point, below: Point, m: Affine) -> Res<()> {
        let far = far_along(&self.hem, below);
        if far < self.at.last().copied().unwrap_or(0.0) + 0.5 || far > long(&self.hem) - 0.3 {
            return Err(TIGHT.into());
        }
        self.at.push(far);
        self.by.push(self.last() * m);
        self.lines.push(Line::polyline([top, below]));
        Ok(())
    }

    /// A cut that opens from `top` on, straight down.
    fn cut(&mut self, top: Point, wide: f64) -> Res<()> {
        let below = self.below(top, Vec2::new(0.0, 1.0))?;
        let angle = 2.0 * (0.5 * wide / top.distance(below).max(0.1)).min(0.8).asin();
        self.open(top, below, Affine::rotate_about(-angle, top))
    }

    /// The waist goes on over `next`, which lies beyond the last cut.
    fn join(&mut self, next: &Line) -> Res<()> {
        let (line, by) = blended(&self.waist, &next.turned(self.last()))?;
        self.waist = line;
        self.shift(by);
        Ok(())
    }

    fn shift(&mut self, by: Affine) {
        if let Some(m) = self.by.last_mut() {
            *m = by * *m;
        }
    }

    fn last(&self) -> Affine {
        self.by.last().copied().unwrap_or_default()
    }

    fn new_hem(&self, beyond: Option<Point>) -> Res<Line> {
        let mut ends = vec![0.0];
        ends.extend(&self.at);
        ends.push(long(&self.hem));
        let one = |(w, by): (&[f64], &Affine)| Some((part(&self.hem, *w.first()?, *w.last()?)?, *by));
        let all: Vec<(Line, Affine)> = ends.windows(2).zip(&self.by).filter_map(one).collect();
        evened(&all, beyond)
    }

    fn moves(&self) -> Moves {
        Moves { lines: self.lines.clone(), by: self.by.clone() }
    }
}

/// How far a side seam leans out from its upper end, at most (radians from straight down).
fn lean(side: &Line) -> f64 {
    let a = start(side);
    let all = side.iter_segments().flat_map(|s| {
        use kurbo::ParamCurve;
        (0..=16).map(move |k| s.eval(f64::from(k) / 16.0))
    });
    all.filter(|p| p.distance(a) > 0.3).map(|p| (p.x - a.x).atan2(p.y - a.y)).fold(f64::NEG_INFINITY, f64::max)
}

/// The arc from `a` to `b` that rises by `rise` over the straight line, up and outwards.
fn arched(a: Point, b: Point, rise: f64) -> Line {
    let chord = b - a;
    let half = 2.0 * (2.0 * rise / chord.hypot()).atan();
    let turned = |angle: f64| {
        let (s, c) = angle.sin_cos();
        Vec2::new(chord.x * c - chord.y * s, chord.x * s + chord.y * c)
    };
    bow(a, turned(-half), b, turned(half))
}

fn thirds(line: &Line) -> Vec<Point> {
    [1.0, 2.0].iter().filter_map(|k| at(line, k / 3.0 * long(line))).collect()
}

/// A piece in the frame of `of` as a new part.
fn piece((base, of): &(Base<'_>, Read), name: &str, outline: &Line, parts: &Parts, notches: Vec<Point>) -> Part {
    let page = of.to.inverse();
    let ways: Vec<Affine> = parts.by.iter().map(|m| of.to * m.inverse() * page).collect();
    let lines: Vec<Drawn> = of.carried(outline, &parts.moves()).into_iter().map(|(l, _, _)| kept(l.turned(of.to))).collect();
    let mut made = from_base(base, name, outline.turned(of.to), lines, &ways, way(of.to, Vec2::new(0.0, 1.0)));
    made.notches.extend(notches.into_iter().map(|p| of.to * p));
    made
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    if let (Some((a, _)), Some((b, _))) = (w.taken(0), w.taken(1))
        && a.piece == b.piece
    {
        return Err("Front and back must be two pieces".into());
    }
    let (front, back) = (clicked(w, 0)?, clicked(w, 1)?);
    let old = &front.1.half;
    let least = w.get("openHem");

    // The front as far as the round seam.
    let last = old.waist.last().ok_or_else(no_room)?;
    let whole = long(last);
    let beside = match w.get("fromSide") {
        cm if cm > 0.0 => cm,
        _ if old.legs.is_empty() => 0.5 * whole,
        _ => whole,
    };
    if beside > whole + 1e-9 {
        return Err("The round seam must begin between the dart and the side seam".into());
    }
    let (kept_waist, away) = match cut(last, whole - beside) {
        Some([a, b]) if long(&a) > 0.05 => (Some(a), b),
        _ => (None, last.clone()),
    };
    let (from, low) = (start(&away), end(&old.side));
    let arch = arched(from, low, w.get("rise"));
    let [near, far] = cut(&arch, w.get("beside")).ok_or(TIGHT)?;
    if long(&far) < 2.0 || crossings(&arch, &old.side).iter().any(|p| p.distance(low) > 0.05) {
        return Err(TIGHT.into());
    }
    let waist: Vec<Line> = old.waist.iter().take(old.legs.len()).cloned().chain(kept_waist).collect();
    let mut parts = Parts::closed(old, &waist, least)?;
    if old.legs.is_empty() {
        parts.cut(from, least)?;
    }
    let turned = parts.last();
    parts.cut(start(&far), least)?;
    let (seam, by) = blended(&near.turned(turned), &far.turned(parts.last()))?;
    parts.shift(by);
    let hem = parts.new_hem(None)?;
    let made = Half { side: seam.clone(), hem: backwards(&hem), centre: old.centre.clone(), waist: vec![parts.waist.clone()], legs: vec![] };
    let mut out = Outcome::default();
    out.parts.push(Part { count: 2, ..piece(&front, "Schößchen vorn", &made.outline(), &parts, thirds(&seam)) });

    // The back, and what is left of the front laid on it at the waist.
    let half = &back.1.half;
    let behind = Parts::closed(half, &half.waist, 0.0)?;
    let side = half.side.turned(behind.last());
    let turn = -(lean(&old.side) + lean(&side));
    let lay = Affine::translate(start(&side).to_vec2()) * Affine::rotate(turn) * Affine::FLIP_X * Affine::translate(-start(&old.side).to_vec2());
    let (waist, by) = blended(&behind.waist, &backwards(&away).turned(lay))?;
    let lay = by * lay;
    let hem = behind.new_hem(Some(lay * low))?;
    let round = arch.turned(lay);
    let made_back = Half { side: round.clone(), hem: backwards(&hem), centre: half.centre.clone(), waist: vec![waist], legs: vec![] };
    let mut notches = thirds(&round);
    notches.push(start(&side));
    out.parts.push(Part { fold: true, ..piece(&back, "Schößchen hinten", &made_back.outline(), &behind, notches) });

    out.say("Round seam, front", length(&seam), Unit::Cm);
    out.say("Round seam, back", length(&round), Unit::Cm);
    out.say("Waist of both pieces", made.sewn() + made_back.sewn(), Unit::Cm);
    out.say("Waist of both pieces before", old.sewn() + half.sewn(), Unit::Cm);
    out.say("Hem of both pieces", length(&made.hem) + length(&made_back.hem), Unit::Cm);
    out.say("Hem of both pieces before", length(&old.hem) + length(&half.hem), Unit::Cm);
    out.say("Width between the side seams at the hem", (lay * low).distance(end(&side)), Unit::Cm);
    out.notes.push("The notch on the waist of the back lies at the side seam of the top");
    Ok(out)
}

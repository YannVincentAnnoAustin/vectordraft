//! The pieces a sleeve is drawn from, each as the parts of its edge between its marked points.
//!
//! Everything is drawn as if it were the front of the right side: neck on the left, armhole and sleeve
//! on the right, outlines from x to y. A piece that lies the other way is turned over for that, and what
//! was drawn is turned back in the end.

use kurbo::{Affine, Point, Vec2};

use super::kind::{Key, Measures};
use super::made::Note;
use super::run::{arrives, at, between, chain, curve, cut, end, leaves, long, part, pulled, pulled_at_start, right, solve, start, straight};
use super::{Anchor, SleeveError, Turn, lay};
use crate::cut::{Amount, Cut, Side, place};
use crate::measure::is_corner;
use crate::points::ON_LINE;
use crate::shape::{Line, Piece, SAME, backwards};
use crate::spread::{Opening, spread};

/// A turn sharper than this within shoulder or armhole is a dart (cosine).
const DART: f64 = 0.35;
/// How far above the notch the armhole is opened (cm).
const OPENS: f64 = 2.0;
/// By how much farther down the shoulder runs into the sleeve for what it stands out.
const HOLLOW: f64 = 12.0;
/// The shoulder stands out when it ends so far beyond the sleeve's seam (cm).
const STANDS_OUT: f64 = 0.3;
/// How far the edge goes on in the shoulder's direction before it turns down the arm, at least (cm).
const LEAST_TURN: f64 = 1.5;
/// Two directions within this are the same one (cosine of 35 degrees).
const ALONG: f64 = 0.82;

/// Front or back, with the points that are marked on its edge. Its shoulder and its armhole are whole:
/// a dart there was moved elsewhere before.
#[derive(Clone, Copy, Debug)]
pub struct Body<'a> {
    pub piece: &'a Piece,
    /// The shoulder's ends at the neck and at the armhole.
    pub neck: Point,
    pub shoulder: Point,
    /// The notch where the sleeve is set in.
    pub notch: Point,
    /// The side seam's upper and lower end.
    pub underarm: Point,
    pub hem: Point,
    /// The tip of the dart at which the armhole can be opened.
    pub dart: Option<Point>,
}

/// Half a sleeve, divided along the upper arm.
#[derive(Clone, Copy, Debug)]
pub struct SleeveHalf<'a> {
    pub piece: &'a Piece,
    /// The top of the cap, where the seam along the upper arm begins, and that seam's lower end.
    pub top: Point,
    pub hem: Point,
    /// The notch in the cap.
    pub notch: Point,
    /// The upper and the lower end of the seam under the arm.
    pub underarm: Point,
    pub hem_under: Point,
}

/// A sleeve in one piece. The points in pairs are those at the front and at the back.
#[derive(Clone, Copy, Debug)]
pub struct WholeSleeve<'a> {
    pub piece: &'a Piece,
    pub top: Point,
    pub notches: [Point; 2],
    pub underarms: [Point; 2],
    pub hems: [Point; 2],
    /// Where the line along the upper arm ends; without it, halfway along the hem.
    pub middle: Option<Point>,
}

#[derive(Clone, Copy, Debug)]
pub enum Sleeve<'a> {
    Whole(WholeSleeve<'a>),
    /// The front half and the back half.
    Halves([SleeveHalf<'a>; 2]),
}

/// The parts of a closed outline between `marks`, which lie on it in this order one way round or the
/// other, seen as said above, and the motion that shows them so.
pub(super) fn parts(outline: &Line, marks: &[Point]) -> Option<(Vec<Line>, Affine)> {
    let mut line = outline.clone();
    let finite = line.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite());
    if !line.closed || line.segments() < 2 || !finite || marks.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let mut on = vec![];
    for p in marks {
        let i = place(&mut line, *p, ON_LINE)?;
        on.push(line.nodes.get(i)?.p);
    }
    let read = |line: &Line| {
        let n = line.nodes.len();
        let at: Option<Vec<usize>> = on.iter().map(|p| line.nodes.iter().position(|k| k.p.distance(*p) < SAME)).collect();
        let at = at?;
        let first = *at.first()?;
        let steps: Vec<usize> = at.iter().map(|i| (i + n - first) % n).collect();
        let rises = steps.windows(2).all(|w| matches!(w, [a, b] if a < b));
        rises.then(|| at.iter().zip(at.iter().cycle().skip(1)).map(|(i, k)| between(line, *i, *k)).collect::<Vec<_>>())
    };
    let (runs, line) = match read(&line) {
        Some(runs) => (runs, line),
        None => {
            let back = backwards(&line);
            (read(&back)?, back)
        }
    };
    let by = if line.signed_area() < 0.0 { Affine::FLIP_X } else { Affine::IDENTITY };
    Some((runs.iter().map(|r| r.turned(by)).collect(), by))
}

/// The motion that shows a whole sleeve as [`parts`] does.
pub(super) fn shown(w: &WholeSleeve) -> Option<Affine> {
    let ([nf, nb], [uf, ub], [hf, hb]) = (w.notches, w.underarms, w.hems);
    Some(parts(&w.piece.outline, &[w.top, nb, ub, hb, hf, uf, nf])?.1)
}

/// Front or back.
#[derive(Clone, Debug)]
pub(super) struct Torso {
    /// From the neck to the end of the shoulder, on to the notch, to the underarm, down the side, and
    /// round by hem and centre to the neck again.
    pub shoulder: Line,
    pub upper: Line,
    pub low: Line,
    pub side: Line,
    pub rest: Line,
    /// Down along the centre, and square to it towards the sleeve.
    pub down: Vec2,
    pub out: Vec2,
    /// How long the neckline is, the last part of `rest`.
    pub neckline: f64,
    pub inner: Vec<Line>,
    /// Back to where the piece lies.
    pub back: Affine,
}

/// Where the neckline begins on the edge from the side round to the neck.
fn neck_of(rest: &Line) -> usize {
    let last = rest.nodes.len() - 1;
    (1..last).rev().find(|i| is_corner(rest, *i)).unwrap_or(last)
}

/// Down along the centre, the edge before the neckline; along the side when that isn't upright.
fn upright(side: &Line, rest: &Line) -> Vec2 {
    let along = (end(side) - start(side)).normalize();
    let neck = neck_of(rest);
    let before = (0..neck).rev().find(|i| *i == 0 || is_corner(rest, *i)).unwrap_or(0);
    let centre = rest.nodes.get(before).zip(rest.nodes.get(neck)).map(|(a, b)| (a.p - b.p).normalize());
    centre.filter(|c| c.dot(along) > ALONG).unwrap_or(along)
}

impl Torso {
    pub fn of(body: &Body, m: &Measures, notes: &mut Vec<Note>) -> Result<Self, SleeveError> {
        let loosen = m.get(Key::Loosen);
        let (body_piece, marks);
        match body.dart.filter(|_| loosen > 0.0) {
            Some(tip) => (body_piece, marks) = opened(body, tip, loosen)?,
            None => {
                if loosen > 0.0 {
                    notes.push(Note::NotOpened);
                }
                body_piece = body.piece.clone();
                marks = [body.neck, body.shoulder, body.notch, body.underarm, body.hem];
            }
        }
        let (runs, by) = parts(&body_piece.outline, &marks).ok_or(SleeveError::BodyMarks)?;
        let [shoulder, upper, low, side, rest] = <[Line; 5]>::try_from(runs).map_err(|_| SleeveError::BodyMarks)?;
        let sharp = |l: &Line| {
            (1..l.nodes.len().saturating_sub(1)).any(|i| {
                let (Some(a), Some(b)) = crate::measure::directions(l, i) else { return false };
                a.dot(b) < DART
            })
        };
        if [&shoulder, &upper, &low].into_iter().any(sharp) {
            return Err(SleeveError::DartInTheWay);
        }
        // An armhole that was opened turned the centre, but not the side.
        let marks = [body.neck, body.shoulder, body.notch, body.underarm, body.hem];
        let (before, _) = parts(&body.piece.outline, &marks).ok_or(SleeveError::BodyMarks)?;
        let down = before.get(3).zip(before.get(4)).map(|(side, rest)| upright(side, rest)).ok_or(SleeveError::BodyMarks)?;
        let neckline = long(&between(&rest, neck_of(&rest), rest.nodes.len() - 1));
        let mut torso = Self {
            neckline,
            shoulder,
            upper,
            low,
            side,
            rest,
            down,
            out: -right(down),
            inner: body_piece.inner.iter().map(|l| l.turned(by)).collect(),
            back: by.inverse(),
        };
        torso.raise(m.get(Key::Raise));
        Ok(torso)
    }

    pub fn neck(&self) -> Point {
        start(&self.shoulder)
    }

    pub fn tip(&self) -> Point {
        end(&self.shoulder)
    }

    pub fn notch(&self) -> Point {
        end(&self.upper)
    }

    pub fn underarm(&self) -> Point {
        start(&self.side)
    }

    /// The same with a straight centre from the neckline to the hem.
    pub fn straightened(mut self) -> Self {
        let neck = neck_of(&self.rest);
        let before = (1..neck).find(|i| is_corner(&self.rest, *i)).unwrap_or(0);
        if before + 1 < neck {
            let (head, tail) = (between(&self.rest, 0, before), between(&self.rest, neck, self.rest.nodes.len() - 1));
            self.rest = chain(&[&head, &straight(end(&head), start(&tail)), &tail]);
        }
        if let Some((a, b)) = self.rest.nodes.get(before).zip(self.rest.nodes.get(before + 1)).filter(|_| before > 0) {
            self.down = (a.p - b.p).normalize();
            self.out = -right(self.down);
        }
        self
    }

    /// The end of the shoulder goes up; shoulder and armhole go along.
    fn raise(&mut self, cm: f64) {
        if cm > 0.0 {
            let up = -right(self.tip() - self.neck()) * cm;
            self.shoulder = pulled(&self.shoulder, up);
            self.upper = pulled_at_start(&self.upper, up);
        }
    }

    /// The armhole goes down by `depth` along the side, which goes out there by `wide` and at the hem by
    /// `hem`; between the two it moves by its share.
    pub fn deepen(&self, depth: f64, wide: f64, hem: f64) -> Option<Self> {
        let mut new = self.clone();
        if depth <= 0.0 && wide == 0.0 && hem == 0.0 {
            return Some(new);
        }
        let [_, side] = cut(&self.side, depth)?;
        if long(&side) < 1.0 {
            return None;
        }
        let side = pulled_at_start(&side, self.out * (wide - hem));
        new.side = side.turned(Affine::translate(self.out * hem));
        if hem != 0.0 {
            // The hem moves by its share up to its first corner.
            let stop = (1..self.rest.nodes.len()).find(|i| is_corner(&self.rest, *i))?;
            let first = between(&self.rest, 0, stop);
            let last = between(&self.rest, stop, self.rest.nodes.len() - 1);
            new.rest = chain(&[&pulled_at_start(&first, self.out * hem), &last]);
        }
        new.low = curve(self.notch(), arrives(&self.upper), start(&new.side), self.out);
        Some(new)
    }
}

/// Front and back with their armholes deepened as `m` says. Their sides stay as different in length as
/// they were: for that, the back goes down a little more or less than the front.
pub(super) fn deepened([front, back]: [Torso; 2], m: &Measures) -> Result<[Torso; 2], SleeveError> {
    let (depth, wide, hem) = (m.get(Key::Deepen), m.get(Key::Deepen) * m.get(Key::Widen), m.get(Key::WidenHem));
    let more = long(&back.side) - long(&front.side);
    let new = front.deepen(depth, wide, hem).ok_or(SleeveError::NoRoom)?;
    if depth <= 0.0 {
        return Ok([new, back.deepen(0.0, 0.0, hem).ok_or(SleeveError::NoRoom)?]);
    }
    let wanted = long(&new.side) + more;
    let by = solve(|d| Some(long(&back.deepen(d, wide, hem)?.side) - wanted), depth, 0.2, [0.0, depth + 3.0]).ok_or(SleeveError::Unequal)?;
    Ok([new, back.deepen(by, wide, hem).ok_or(SleeveError::NoRoom)?])
}

/// The piece with its armhole opened by `cm` a little above the notch: what lies above turns around the
/// dart's tip, and the dart gets smaller. The marked points go along.
fn opened(body: &Body, tip: Point, cm: f64) -> Result<(Piece, [Point; 5]), SleeveError> {
    let marks = [body.neck, body.shoulder, body.notch, body.underarm, body.hem];
    let (runs, by) = parts(&body.piece.outline, &marks).ok_or(SleeveError::BodyMarks)?;
    let upper = runs.get(1).ok_or(SleeveError::BodyMarks)?;
    let from = by.inverse() * at(upper, (long(upper) - OPENS).max(0.5 * long(upper))).ok_or(SleeveError::BodyMarks)?;
    let cut = Cut::plan(body.piece, from, tip, ON_LINE).map_err(|_| SleeveError::SmallDart)?;
    // The shoulder turns, the side stays.
    let middle = body.shoulder.lerp(tip, 0.1);
    let side = if cut.contains(Side::A, middle) { Side::A } else { Side::B };
    let angle = cut.angle_for(Amount::Cm(cm), side).map_err(|_| SleeveError::SmallDart)?;
    if cut.dart(side).is_none_or(|d| d.angle + 1e-9 < angle) {
        return Err(SleeveError::SmallDart);
    }
    let turned = cut.turn(side, angle);
    let (s, t) = (cut.start(), cut.tip());
    let moved = turned.by * s;
    // The new dart goes: the armhole runs across it as one curve.
    let mut line = turned.outline.clone();
    let n = line.nodes.len();
    let is = |i: usize, p: Point| line.nodes.get(i % n).is_some_and(|k| k.p.distance(p) < 1e-6);
    let i = (0..n).find(|i| is(i + 1, t) && ((is(*i, s) && is(i + 2, moved)) || (is(*i, moved) && is(i + 2, s)))).ok_or(SleeveError::SmallDart)?;
    line.nodes.rotate_left(i);
    line.nodes.remove(1);
    let into = crate::measure::directions(&line, 0).0;
    let out = crate::measure::directions(&line, 1).1;
    if let ([a, b, ..], Some(into), Some(out)) = (line.nodes.as_mut_slice(), into, out) {
        let third = a.p.distance(b.p) / 3.0;
        (a.h_out, b.h_in) = (a.p + into * third, b.p - out * third);
        (a.smooth, b.smooth) = (true, true);
    }
    let marks = [turned.by * body.neck, turned.by * body.shoulder, body.notch, body.underarm, body.hem];
    let inner = turned.inner.into_iter().map(|i| i.line).collect();
    Ok((Piece { outline: line, inner }, marks))
}

/// Half a sleeve.
#[derive(Clone, Debug)]
pub(super) struct Arm {
    /// From the top of the cap down the upper arm, along the hem, up under the arm, along the cap to the
    /// notch, and on to its top.
    pub upper: Line,
    pub hem: Line,
    pub under: Line,
    pub low: Line,
    pub cap: Line,
    pub inner: Vec<Line>,
}

/// How far along a hem its middle is. A dart in it, with straight legs, counts as closed.
pub(super) fn half_of(hem: &Line) -> f64 {
    let turns = |i: &usize| matches!(crate::measure::directions(hem, *i), (Some(a), Some(b)) if a.dot(b) < -DART);
    let whole = long(hem);
    let Some(tip) = (1..hem.nodes.len().saturating_sub(1)).find(turns) else { return 0.5 * whole };
    let legs = [tip - 1, tip].map(|i| crate::measure::segment_length(hem, i));
    let first: f64 = (0..tip - 1).map(|i| crate::measure::segment_length(hem, i)).sum();
    let half = 0.5 * (whole - legs[0] - legs[1]);
    if half > first { half + legs[0] + legs[1] } else { half }
}

impl Arm {
    pub fn pair(sleeve: &Sleeve, m: &Measures) -> Result<[Self; 2], SleeveError> {
        let mut arms = match sleeve {
            Sleeve::Halves([a, b]) => [Self::half(a)?, Self::half(b)?],
            Sleeve::Whole(w) => Self::halves(w)?,
        };
        if m.get(Key::Spread) > 0.0 {
            for arm in &mut arms {
                *arm = arm.opened(m.get(Key::Spread))?;
            }
        }
        Ok(arms)
    }

    fn half(h: &SleeveHalf) -> Result<Self, SleeveError> {
        let marks = [h.top, h.hem, h.hem_under, h.underarm, h.notch];
        let (runs, by) = parts(&h.piece.outline, &marks).ok_or(SleeveError::SleeveMarks)?;
        let [upper, hem, under, low, cap] = <[Line; 5]>::try_from(runs).map_err(|_| SleeveError::SleeveMarks)?;
        Ok(Self { upper, hem, under, low, cap, inner: h.piece.inner.iter().map(|l| l.turned(by)).collect() })
    }

    fn halves(w: &WholeSleeve) -> Result<[Self; 2], SleeveError> {
        let [nf, nb] = w.notches;
        let [uf, ub] = w.underarms;
        let [hf, hb] = w.hems;
        // From the top by the back to the hem and up the front again.
        let (runs, by) = parts(&w.piece.outline, &[w.top, nb, ub, hb, hf, uf, nf]).ok_or(SleeveError::SleeveMarks)?;
        let [cap_b, low_b, under_b, hem, under_f, low_f, cap_f] = <[Line; 7]>::try_from(runs).map_err(|_| SleeveError::SleeveMarks)?;
        let half = match w.middle {
            Some(p) => super::run::far_along(&hem, by * p),
            None => half_of(&hem),
        };
        let [hem_b, hem_f] = cut(&hem, half).ok_or(SleeveError::SleeveMarks)?;
        let upper = straight(start(&cap_b), end(&hem_b));
        let mut lines = [vec![], vec![]];
        for line in &w.piece.inner {
            let line = line.turned(by);
            for part in crate::cut::divide_at(&line, &crate::split::meetings(&line, &upper)) {
                let middle = at(&part, 0.5 * long(&part)).unwrap_or(start(&part));
                let front = (end(&upper) - start(&upper)).cross(middle - start(&upper)) > 0.0;
                let [f, b] = &mut lines;
                if front { f.push(part) } else { b.push(part) }
            }
        }
        let [inner_f, inner_b] = lines;
        let front = Self { upper: upper.clone(), hem: hem_f, under: under_f, low: low_f, cap: cap_f, inner: inner_f };
        // The back half is turned over so that its seam along the upper arm comes first, too.
        let over = |l: &Line| backwards(l).turned(Affine::FLIP_X);
        let back = Self {
            upper: upper.turned(Affine::FLIP_X),
            hem: over(&hem_b),
            under: over(&under_b),
            low: over(&low_b),
            cap: over(&cap_b),
            inner: inner_b.iter().map(|l| l.turned(Affine::FLIP_X)).collect(),
        };
        Ok([front, back])
    }

    fn outline(&self) -> Line {
        super::run::close(&[&self.upper, &self.hem, &self.under, &self.low, &self.cap])
    }

    /// Opened by `cm` at the cap, from between notch and top down to the middle of the hem.
    fn opened(&self, cm: f64) -> Result<Self, SleeveError> {
        let piece = Piece { outline: self.outline(), inner: self.inner.clone() };
        let top = at(&self.cap, 0.6 * long(&self.cap)).ok_or(SleeveError::NoRoom)?;
        let low = at(&self.hem, 0.5 * long(&self.hem)).ok_or(SleeveError::NoRoom)?;
        let opening = Opening { start: top, end: low, at_start: cm, at_end: 0.0 };
        let made = spread(&piece, &[opening], Some(start(&self.low).lerp(low, 0.05)), true, ON_LINE).map_err(|_| SleeveError::NoRoom)?;
        let moved = made.parts.iter().map(|p| p.1).find(|m| (*m * start(&self.upper)).distance(start(&self.upper)) > SAME);
        let by = moved.unwrap_or(Affine::IDENTITY);
        let marks = [by * start(&self.upper), by * end(&self.upper), start(&self.under), end(&self.under), start(&self.cap)];
        let inner = made.inner.iter().map(|i| i.line.clone()).collect();
        let (runs, _) = parts(&made.outline, &marks).ok_or(SleeveError::NoRoom)?;
        let [upper, hem, under, low, cap] = <[Line; 5]>::try_from(runs).map_err(|_| SleeveError::NoRoom)?;
        Ok(Self { upper, hem, under, low, cap, inner })
    }

    pub fn turned(&self, by: Affine) -> Self {
        let t = |l: &Line| l.turned(by);
        Self {
            upper: t(&self.upper),
            hem: t(&self.hem),
            under: t(&self.under),
            low: t(&self.low),
            cap: t(&self.cap),
            inner: self.inner.iter().map(t).collect(),
        }
    }

    pub fn notch(&self) -> Point {
        start(&self.cap)
    }

    pub fn top(&self) -> Point {
        end(&self.cap)
    }

    pub fn underarm(&self) -> Point {
        end(&self.under)
    }

    /// The seam under the arm without its uppermost `depth`, and the direction out of the sleeve there.
    /// Less than 0 makes it longer.
    pub fn shortened(&self, depth: f64) -> Option<(Line, Vec2)> {
        let rest = if depth < 0.0 {
            pulled(&self.under, arrives(&self.under) * -depth)
        } else {
            let [rest, _] = cut(&self.under, long(&self.under) - depth)?;
            rest
        };
        let out = -right(arrives(&rest));
        (long(&rest) > 1.0).then_some((rest, out))
    }

    /// The sleeve lowered by `depth` under the arm and widened there until its cap is `low` long from
    /// there to the notch. That part of the cap is drawn `anew` or keeps its shape as far as it can.
    fn lowered(&self, depth: f64, low: f64, anew: bool) -> Option<Self> {
        let (rest, out) = self.shortened(depth)?;
        let made = |x: f64| {
            let to = end(&rest) + out * x;
            if anew { backwards(&curve(self.notch(), -leaves(&self.cap), to, out)) } else { pulled_at_start(&self.low, to - self.underarm()) }
        };
        let x = solve(|x| Some(long(&made(x)) - low), 0.0, 0.5, [-6.0, 14.0])?;
        Some(Self { under: pulled(&rest, out * x), low: made(x), ..self.clone() })
    }
}

/// The halves of the sleeve fitted to the armholes from the notch down, lowered as `m` says. Their seams
/// under the arm stay as different in length as they were.
pub(super) fn fitted(arms: &[Arm; 2], bodies: &[Torso; 2], m: &Measures) -> Result<[Arm; 2], SleeveError> {
    let [front, back] = arms;
    let [low_f, low_b] = bodies.each_ref().map(|b| long(&b.low));
    let depth = m.get(Key::Deepen) * m.get(Key::Share);
    let anew = depth > 0.0;
    let more = long(&back.under) - long(&front.under);
    let new = front.lowered(depth, low_f, anew).ok_or(SleeveError::OutOfReach)?;
    let wanted = long(&new.under) + more;
    let missing = |d: f64| Some(long(&back.lowered(d, low_b, anew)?.under) - wanted);
    let by = solve(missing, depth, 0.2, [-1.0, depth + 4.0]).ok_or(SleeveError::Unequal)?;
    Ok([new, back.lowered(by, low_b, anew).ok_or(SleeveError::OutOfReach)?])
}

/// Lay the sleeve with its point `from` on `to` and turn it until its cap runs through the place `gap`
/// beyond the end of the shoulder. A cap that is too short for that points there.
pub(super) fn swung(arm: &Arm, from: Point, to: Point, body: &Torso, gap: f64) -> Result<Arm, SleeveError> {
    let through = body.tip() + arrives(&body.shoulder) * gap;
    // First as the armhole runs, so that the smallest turn is the right one.
    let align = lay(&Anchor::new(from, to), &Turn::ToPoint { point: arm.top(), on: through })?;
    let arm = arm.turned(align.by);
    let turn = Turn::Through { line: arm.cap.clone(), place: through };
    match lay(&Anchor::new(to, to), &turn) {
        Ok(laid) => Ok(arm.turned(laid.by)),
        Err(_) => Ok(arm),
    }
}

/// The edge from the neck over the shoulder and down the upper arm of a sleeve that was laid on: beyond
/// the end of the shoulder it runs into the sleeve's seam `blend` below its top as a curve; farther down
/// when the shoulder stands out beyond that seam, so that the edge doesn't get a hollow. Also how long that
/// curve is, or 0 when it has no turn over the shoulder.
pub(super) fn outer(body: &Torso, arm: &Arm, blend: f64) -> Option<(Line, f64)> {
    let beyond = leaves(&arm.upper).cross(arm.top() - body.tip()).max(0.0);
    let blend = (blend + HOLLOW * beyond).min(0.6 * long(&arm.upper));
    let [_, rest] = cut(&arm.upper, blend)?;
    let along = arrives(&body.shoulder);
    let mut over = curve(body.tip(), along, start(&rest), leaves(&rest));
    // Where the shoulder ends near the sleeve's seam, the curve turns off it early and stays inside of it.
    let across = leaves(&rest);
    let room = across.cross(start(&rest) - body.tip()) / across.cross(along);
    if let Some(n) = over.nodes.first_mut() {
        let handle = n.h_out.distance(n.p);
        n.h_out = n.p + along * if room.is_finite() { (0.7 * room).max(LEAST_TURN).min(handle) } else { handle };
    }
    let turns = if beyond > STANDS_OUT { 0.0 } else { long(&over) };
    Some((chain(&[&body.shoulder, &over, &rest]), turns))
}

/// The part of `line` from `from` to its end.
pub(super) fn after(line: &Line, from: f64) -> Option<Line> {
    part(line, from, long(line))
}

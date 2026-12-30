//! The shape of the legs: their width at the knee and the hem, their length, the crotch, and where the
//! seams lie. Front and back are changed together, so that their seams stay as long beside each other
//! as they were.

use kurbo::{ParamCurve, Point, Vec2};

use super::run::{Run, pt, unit};
use super::turned::{as_long, on_circle};
use super::{Leg, TrouserError, even_hems, hem, lengths, set_hem};

const UP: Vec2 = Vec2::new(0.0, -1.0);

/// Front and back of one leg.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub front: Leg,
    pub back: Leg,
}

/// How a seam runs from the hem up.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// Its place across at the knee, and the height of the knee. None: straight up to the seat.
    knee: Option<(f64, f64)>,
    hem: (f64, f64),
    /// So far above the hem it runs square to it.
    square: f64,
    /// The bend at the knee is evened out.
    round: bool,
}

impl Way {
    /// From the hem up to the knee, and the direction it goes on in from there.
    fn lower(&self, next: Vec2, from: Option<usize>) -> (Run, Vec2) {
        let h = pt(self.hem.0, self.hem.1);
        let up = pt(h.x, h.y - self.square);
        let mut out = if self.square > 0.05 { Run::straight([h, up], from) } else { Run::default() };
        let Some((x, y)) = self.knee else { return (if out.from.is_empty() { Run::straight([h, h], None) } else { out }, UP) };
        let k = pt(x, y);
        let on = unit(k - up);
        let way = if self.round { unit(on + unit(next - k.to_vec2())) } else { on };
        let leg = if self.square > 0.05 || self.round {
            Run::bent(up, if self.square > 0.05 { UP } else { on }, k, way, from)
        } else {
            Run::straight([up, k], from)
        };
        out = out.then(leg);
        (out, way)
    }
}

/// The side seam of `leg` from the hem up to the seat line at `seat` drawn anew.
fn side_to(leg: &mut Leg, seat: f64, w: Way) -> Result<(), TrouserError> {
    let at = leg.side.at_height(seat).ok_or(TrouserError::NoRoom)?;
    let (below, above) = leg.side.split(&at);
    let (lower, way) = w.lower(at.p.to_vec2(), leg.side.first());
    let from = lower.end();
    let way = if w.knee.is_some() || w.square > 0.05 { way } else { unit(at.p - from) };
    let upper = Run::bent(from, way, at.p, above.out(), below.last());
    leg.side = joined(lower, upper).then(above);
    smooth_at(&mut leg.side, at.p);
    Ok(())
}

/// The inner seam of `leg` from the crotch down drawn anew.
fn inseam_to(leg: &mut Leg, w: Way) {
    let tip = leg.crotch();
    let (lower, way) = w.lower(tip.to_vec2(), leg.inseam.last());
    let k = lower.end();
    let way = if w.knee.is_some() || w.square > 0.05 { way } else { unit(tip - k) };
    // Slightly hollow: it goes on from the knee as it came and then turns to the crotch.
    let half = k + 0.5 * k.distance(tip) * way;
    let upper = Run::curve(k, k.lerp(half, 2.0 / 3.0), tip.lerp(half, 2.0 / 3.0), tip, leg.inseam.first());
    leg.inseam = joined(lower, upper).back();
}

/// `a` and then `b`; `a` may be only a point.
fn joined(a: Run, b: Run) -> Run {
    if a.length() < 1e-9 { b } else { a.then(b) }
}

fn smooth_at(run: &mut Run, p: kurbo::Point) {
    run.line.nodes.iter_mut().filter(|n| n.p.distance(p) < 1e-9 && n.h_in != n.p && n.h_out != n.p).for_each(|n| n.smooth = true);
}

impl Pair {
    fn both(&mut self) -> [&mut Leg; 2] {
        [&mut self.front, &mut self.back]
    }

    fn before(&self) -> [[f64; 2]; 2] {
        [lengths(&self.front), lengths(&self.back)]
    }

    fn done(mut self, before: [[f64; 2]; 2], curved: bool) -> Result<Self, TrouserError> {
        let (side, inseam) = (self.front.side.clone(), self.front.inseam.clone());
        set_hem(&mut self.front, side, inseam);
        even_hems(&self.front, &mut self.back, before)?;
        for leg in self.both() {
            if curved {
                hem::square(leg);
            }
            leg.fit_lines();
        }
        if self.both().iter().any(|l| crate::shape::crosses_itself(&l.outline())) { Err(TrouserError::NoRoom) } else { Ok(self) }
    }

    /// The width of the whole leg at the height that `at` says for front and back.
    pub fn wide(&self, at: impl Fn(&Leg) -> f64) -> f64 {
        self.front.wide(at(&self.front)) + self.back.wide(at(&self.back))
    }

    pub fn knee_width(&self) -> Option<f64> {
        Some(self.front.wide(self.front.knee()?) + self.back.wide(self.back.knee()?))
    }

    pub fn hem_width(&self) -> f64 {
        self.front.hem_width() + self.back.hem_width()
    }

    /// The leg made as wide as asked at the knee and at the hem. What the back is wider than the front
    /// stays, and so does the crease. Without a knee the seams run straight from the seat to the hem.
    pub fn with_widths(self, knee: Option<f64>, hem: f64, square: f64) -> Result<Self, TrouserError> {
        // Evening out the lengths of the seams changes the hem a little.
        let mut aim = hem;
        let mut made = self.clone().aimed(knee, aim, square)?;
        for _ in 0..12 {
            let off = hem - made.hem_width();
            if off.abs() < 1e-6 {
                break;
            }
            aim += off;
            made = self.clone().aimed(knee, aim, square)?;
        }
        Ok(made)
    }

    fn aimed(mut self, knee: Option<f64>, hem: f64, square: f64) -> Result<Self, TrouserError> {
        let before = self.before();
        let whole = self.knee_width().unwrap_or(0.0);
        let more_hem = 0.25 * (hem - self.hem_width());
        for leg in self.both() {
            let (seat, y) = (leg.seat(), leg.hem_height());
            let ends = [leg.hem.end().x - more_hem, leg.hem.start().x + more_hem];
            let at_knee = match (knee, leg.knee()) {
                (Some(knee), Some(y)) => {
                    let more = 0.25 * (knee - whole);
                    let [a, b] = leg.at(y).ok_or(TrouserError::NoRoom)?;
                    [Some((a.x - more, y)), Some((b.x + more, y))]
                }
                _ => [None, None],
            };
            let narrow = |a: f64, b: f64| b - a < 3.0;
            if narrow(ends[0], ends[1]) || matches!(at_knee, [Some(a), Some(b)] if narrow(a.0, b.0)) {
                return Err(TrouserError::NoRoom);
            }
            side_to(leg, seat, Way { knee: at_knee[0], hem: (ends[0], y), square, round: false })?;
            inseam_to(leg, Way { knee: at_knee[1], hem: (ends[1], y), square, round: false });
        }
        self.done(before, false)
    }

    /// Straight legs without a crease: the crotch gets `wider`, and the side falls straight from the seat;
    /// the inner seam mirrors it.
    pub fn straight(mut self, wider: f64) -> Result<Self, TrouserError> {
        let before = self.before();
        for leg in self.both() {
            let seat = leg.seat();
            crotch(leg, wider, 0.0)?;
            let crease = 0.5 * wider;
            let y = leg.hem_height();
            let x = leg.side.at_height(seat).ok_or(TrouserError::NoRoom)?.p.x;
            let knee = |x: f64| leg.knee().map(|k| (x, k));
            let (out, inn) = (knee(x), knee(2.0 * crease - x));
            side_to(leg, seat, Way { knee: out, hem: (x, y), square: 0.0, round: false })?;
            inseam_to(leg, Way { knee: inn, hem: (2.0 * crease - x, y), square: 0.0, round: false });
        }
        self.done(before, false)
    }

    /// Legs that are taken in at the knee and flare from there to the hem, by so much at each seam. The
    /// flare begins `above` the knee. With `even` the corners of the hem move on circles, and each seam stays as long.
    pub fn flared(mut self, taken: f64, out: f64, above: f64, even: bool) -> Result<Self, TrouserError> {
        let before = self.before();
        for leg in self.both() {
            let (seat, y) = (leg.seat(), leg.hem_height());
            let knee = leg.knee().ok_or(TrouserError::NoKnee)? - above;
            let [a, b] = leg.at(knee).ok_or(TrouserError::NoRoom)?;
            let ends = [leg.hem.end().x - out, leg.hem.start().x + out];
            if b.x - a.x - 2.0 * taken < 3.0 {
                return Err(TrouserError::NoRoom);
            }
            let way = |x: f64, hem: (f64, f64)| Way { knee: Some((x, knee)), hem, square: 0.0, round: true };
            let mut corners = ends.map(|x| (x, y));
            if even {
                let was = leg.clone();
                let side = |p: Point| {
                    let mut l = was.clone();
                    side_to(&mut l, seat, way(a.x + taken, (p.x, p.y))).ok().map(|()| l.side)
                };
                let inner = |p: Point| {
                    let mut l = was.clone();
                    inseam_to(&mut l, way(b.x - taken, (p.x, p.y)));
                    Some(l.inseam)
                };
                let (k, m) = (pt(a.x + taken, knee), pt(b.x - taken, knee));
                let one = as_long(k, on_circle(k, was.side.start(), -out), was.side.length(), side);
                let two = as_long(m, on_circle(m, was.inseam.end(), out), was.inseam.length(), inner);
                let (Some(one), Some(two)) = (one, two) else { return Err(TrouserError::NoRoom) };
                corners = [(one.x, one.y), (two.x, two.y)];
            }
            side_to(leg, seat, way(a.x + taken, corners[0]))?;
            inseam_to(leg, way(b.x - taken, corners[1]));
        }
        self.done(before, true)
    }

    /// The crotch made wider and deeper in front and behind. The crease follows by half of what it got
    /// wider, and the legs lie as wide around it as before.
    pub fn crotch(mut self, wider: [f64; 2], deeper: f64) -> Result<Self, TrouserError> {
        let before = self.before();
        for (leg, wider) in self.both().into_iter().zip(wider) {
            crotch(leg, wider, deeper)?;
            let by = 0.5 * wider;
            let (seat, y) = (leg.seat(), leg.hem_height());
            let ends = [leg.hem.end().x + by, leg.hem.start().x + by];
            let knee = leg.knee().and_then(|k| Some((k, [leg.side.at_height(k)?.p.x + by, leg.inseam.at_height(k)?.p.x + by])));
            let at = |i: usize| knee.map(|(k, x)| (x[i], k));
            if by.abs() > 1e-9 {
                side_to(leg, seat, Way { knee: at(0), hem: (ends[0], y), square: 0.0, round: false })?;
            }
            inseam_to(leg, Way { knee: at(1), hem: (ends[1], y), square: 0.0, round: false });
            shift_crease(leg, by);
        }
        self.done(before, false)
    }

    /// The hem moved by `up` (less than 0: down), and the leg brought to `width` there if asked.
    pub fn shortened(mut self, up: f64, width: Option<f64>, square: f64) -> Result<Self, TrouserError> {
        let before = self.before();
        let mut knees = vec![];
        for leg in self.both() {
            let knee = leg.knee();
            let y = leg.hem_height() - up;
            if y < leg.crotch().y + 2.0 {
                return Err(TrouserError::TooShort);
            }
            level(leg, y);
            knees.push(knee.filter(|k| *k < y - 8.0));
        }
        if let Some(width) = width {
            let more = 0.25 * (width - self.front.hem.length() - self.back.hem.length());
            for (leg, knee) in self.both().into_iter().zip(knees) {
                let (seat, y) = (leg.seat(), leg.hem_height());
                let ends = [leg.hem.end().x - more, leg.hem.start().x + more];
                if ends[1] - ends[0] < 3.0 {
                    return Err(TrouserError::NoRoom);
                }
                let at = knee.and_then(|k| Some((k, leg.at(k)?)));
                let square = square.min(0.4 * (y - leg.crotch().y));
                let way = |i: usize| Way { knee: at.map(|(k, p)| (p[i].x, k)), hem: (ends[i], y), square, round: true };
                side_to(leg, seat, way(0))?;
                inseam_to(leg, way(1));
            }
        }
        self.done(before, false)
    }

    /// The side seam moved to the front by `side`, the inner seam by `inner`: what the front loses there,
    /// the back gets.
    pub fn seams_moved(mut self, side: f64, inner: f64) -> Result<Self, TrouserError> {
        let before = self.before();
        for (leg, way) in self.both().into_iter().zip([1.0, -1.0]) {
            leg.side = leg.side.moved(Vec2::new(way * side, 0.0));
            if let (Some(n), p) = (leg.waist.line.nodes.first_mut(), leg.side.end()) {
                *n = crate::split::moved(*n, p);
            }
            if inner != 0.0 {
                let lower = leg.inseam.moved(Vec2::new(-way * inner, 0.0));
                crotch(leg, -way * inner, 0.0)?;
                leg.inseam = lower;
            }
            let (s, i) = (leg.side.clone(), leg.inseam.clone());
            set_hem(leg, s, i);
        }
        self.done(before, false)
    }
}

/// Lines near the crease that run along it move with it.
fn shift_crease(leg: &mut Leg, by: f64) {
    for i in &mut leg.inner {
        let upright = i.line.nodes.iter().all(|n| n.p.x.abs() < 0.6);
        if upright && !i.line.closed {
            i.line = i.line.turned(kurbo::Affine::translate((by, 0.0)));
        }
    }
}

/// Move the point of the crotch and draw the curve up to the seat line anew. The inner seam only follows
/// with its upper end.
pub(crate) fn crotch(leg: &mut Leg, wider: f64, deeper: f64) -> Result<(), TrouserError> {
    let (tip, seat) = (leg.crotch(), leg.seat());
    let at = leg.centre.at_height(seat).ok_or(TrouserError::NoRoom)?;
    let (above, below) = leg.centre.split(&at);
    let (o, v) = (at.p, tip - at.p);
    if v.x < 0.5 || v.x + wider < 0.5 || v.y + deeper < 1.0 {
        return Err(TrouserError::NoRoom);
    }
    let way = above.into_end();
    let mut below = below.bent_by(|p| Vec2::new((p.x - o.x) * wider / v.x, (p.y - o.y) * deeper / v.y));
    // It still leaves the straight part of the centre without a bend.
    if let Some(n) = below.line.nodes.first_mut()
        && n.h_out != n.p
    {
        n.h_out = n.p + n.p.distance(n.h_out) * way;
    }
    leg.centre = above.then(below);
    smooth_at(&mut leg.centre, o);
    if let Some(n) = leg.inseam.line.nodes.first_mut() {
        *n = crate::split::moved(*n, tip + Vec2::new(wider, deeper));
    }
    Ok(())
}

/// The leg with a level hem at the height `y`, cut there or carried on straight.
fn level(leg: &mut Leg, y: f64) {
    let ended = |r: &Run| match r.at_height(y) {
        Some(at) => r.split(&at).0,
        None => {
            let way = r.into_end();
            let end = r.end() + (if way.y > 0.2 { (y - r.end().y) / way.y * way } else { Vec2::new(0.0, y - r.end().y) });
            r.clone().then(Run::straight([r.end(), end], r.last()))
        }
    };
    let (side, inseam) = (ended(&leg.side.back()).back(), ended(&leg.inseam));
    leg.hem = Run::straight([inseam.end(), side.start()], leg.hem.first());
    (leg.side, leg.inseam) = (side, inseam);
    // What was drawn below the new hem goes with the cloth.
    let hem = kurbo::Line::new((-500.0, y), (500.0, y));
    let cut = |i: &super::Inner| {
        let at: Vec<_> = i.line.iter_segments().flat_map(|s| crate::meet::hits(&s, hem)).map(|h| hem.eval(h.on_line)).collect();
        let parts = crate::cut::divide_at(&i.line, &at);
        let divided = i.divided || parts.len() > 1;
        let above = |l: &crate::shape::Line| l.iter_segments().all(|s| s.eval(0.5).y < y + 1e-6);
        parts.into_iter().filter(above).map(move |line| super::Inner { line, from: i.from, divided }).collect::<Vec<_>>()
    };
    leg.inner = leg.inner.iter().flat_map(cut).collect();
}

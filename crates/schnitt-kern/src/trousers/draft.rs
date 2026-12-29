//! The block of trousers from measures: the front first, the back built over it. What sets a slim pair of
//! jeans apart from wide trousers are only the allowances in [`Rules`].

use kurbo::{ParamCurve, Point, Vec2};

use super::TrouserError;
use super::run::{Run, pt, solved, unit};
use crate::shape::Line;

/// The body's measures (cm). The rise is from the waist to the crotch, the side from the waist to the sole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub waist: f64,
    pub hip: f64,
    pub side: f64,
    pub rise: f64,
    /// The whole width of one leg at the hem.
    pub hem: f64,
    /// The hem is so far above the sole; for trousers that end above the knee, above the knee.
    pub shorter: f64,
}

/// The allowances of a shape (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub rise: f64,
    /// Front and back get so much more than a quarter of the hip.
    pub front: f64,
    pub back: f64,
    /// The front's crotch is a twentieth of the hip and so much.
    pub crotch: f64,
    /// The centre in front is slanted by so much, and its dart is so wide (0: none).
    pub slant: f64,
    pub front_dart: f64,
    /// More waist in front that is laid in pleats.
    pub pleats: f64,
    /// So much of a quarter of the waist goes from the back to the front.
    pub waist_shift: f64,
    /// Taken in at the knee, and off a quarter of the hem in front.
    pub knee: f64,
    pub hem: f64,
    /// The back is so much wider at each seam at the knee and at the hem.
    pub back_knee: f64,
    pub back_hem: f64,
    /// The crease behind is moved by so much, a quarter of the back is widened, and the seat line raised by.
    pub crease: f64,
    pub quarter: f64,
    pub tilt: f64,
    /// The back is so much longer from the knee to the centre than to the side.
    pub longer: f64,
    pub back_dart: (f64, f64),
    /// Taken in at the back's centre at the waist.
    pub back_top: f64,
    /// Room at the side and the inner seam at the crotch, for full thighs.
    pub thigh: f64,
    /// The seams end at the knee, where the front is taken in so much at the side.
    pub ends_at_knee: Option<f64>,
    /// So far above the hem the seams run straight down to it; 0 where they go on as they come from the knee.
    pub square: f64,
}

impl Rules {
    /// Moderately slim, with a dart in front.
    pub const STANDARD: Self = Self {
        rise: 0.0,
        front: -1.0,
        back: 1.0,
        crotch: 1.0,
        slant: 0.75,
        front_dart: 2.0,
        pleats: 0.0,
        waist_shift: 0.0,
        knee: 0.5,
        hem: 1.0,
        back_knee: 2.0,
        back_hem: 2.0,
        crease: 2.0,
        quarter: 0.0,
        tilt: 4.0,
        longer: -0.5,
        back_dart: (3.5, 14.0),
        back_top: 0.75,
        thigh: 0.0,
        ends_at_knee: None,
        square: 6.0,
    };
    /// For large sizes: more room in the crotch, smaller darts in front.
    pub const LARGE: Self =
        Self { rise: 0.5, back: 1.5, crotch: 1.5, slant: 0.25, front_dart: 1.5, knee: 1.0, quarter: -0.5, thigh: 0.5, ..Self::STANDARD };
    /// Tight: a slanted centre in place of the dart, and a longer seat.
    pub const JEANS: Self = Self {
        crotch: 0.25,
        slant: 1.75,
        front_dart: 0.0,
        waist_shift: 1.0,
        knee: 0.75,
        hem: 0.5,
        back: 0.25,
        back_knee: 1.5,
        back_hem: 1.0,
        quarter: 0.75,
        tilt: 2.0,
        longer: 2.5,
        back_dart: (1.25, 9.0),
        back_top: 0.25,
        ..Self::STANDARD
    };
    /// Room in front that is laid in pleats.
    pub const PLEATED: Self = Self { front: 1.5, crotch: 1.5, slant: 0.25, front_dart: 0.0, pleats: 5.0, ..Self::STANDARD };
    /// Wide straight legs with pleats.
    pub const WIDE: Self = Self { rise: 0.5, crotch: 2.0, crease: 1.0, tilt: 5.0, longer: -1.5, back_top: 0.5, ..Self::PLEATED };
    /// Short ones that end above the knee.
    pub const SHORT: Self = Self { ends_at_knee: Some(3.5), ..Self::STANDARD };
}

/// The outline of the front or the back.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub outline: Line,
    /// The point of the crotch.
    pub tip: Point,
    pub seat: Line,
    pub crotch: Line,
    pub knee: Option<Line>,
    pub crease: Line,
    /// The folds of the pleats at the waist.
    pub pleats: Vec<Line>,
}

/// Lines of a piece that follow each other from the side at the waist on.
struct Seams {
    waist: Run,
    centre: Run,
    inseam: Run,
    hem: Run,
    side: Run,
}

impl Seams {
    fn closed(self) -> Line {
        let mut line = self.waist.then(self.centre).then(self.inseam).then(self.hem).then(self.side).line;
        if let (Some(l), Some(f)) = (line.nodes.pop(), line.nodes.first_mut()) {
            f.h_in = l.h_in;
        }
        Line { closed: true, ..line }
    }
}

fn level(y: f64, a: &Run, b: &Run) -> Line {
    let at = |r: &Run| r.at_height(y).map(|p| p.p).unwrap_or(pt(0.0, y));
    Line::polyline([at(a), at(b)])
}

/// A waist from the side to the centre with a dart `wide` and `deep` in its middle between `from` and the far end
/// `to` (cm along it). The rest of it is as long as before less the dart.
fn darted(waist: Run, middle: f64, wide: f64, deep: f64, lean: f64) -> Run {
    if wide < 0.05 {
        return waist;
    }
    let (first, rest) = waist.split_along(middle - 0.5 * wide);
    let (gone, last) = rest.split_along(wide);
    let (a, b) = (gone.start(), gone.end());
    let across = unit(b - a);
    let tip = a.midpoint(b) + deep * Vec2::new(-across.y, across.x) + lean * across;
    let long = a.distance(tip);
    let b = tip + long * unit(b - tip);
    let last = last.fitted(b, last.end());
    first.then(Run::straight([a, tip, b], None)).then(last)
}

/// The front and the back.
pub fn block(m: &Body, r: &Rules) -> Result<[Drawn; 2], TrouserError> {
    let half = 0.5 * m.hip;
    let rise = m.rise + r.rise;
    let inner = m.side - rise;
    let knee = rise + 0.4 * inner;
    let low = if r.ends_at_knee.is_some() { knee - m.shorter } else { m.side - m.shorter };
    let seat = rise - (0.1 * half + 3.0);
    let top = 1.25;
    if seat < top + 6.0 || low < rise + 4.0 || m.hip < 40.0 {
        return Err(TrouserError::NoRoom);
    }

    // The front.
    let wide = 0.25 * m.hip + r.front;
    let crotch = 0.1 * half + r.crotch;
    let crease = 0.5 * (wide + crotch);
    let (z, tip_up) = (pt(0.0, seat), pt(wide + crotch, seat));
    let (out, inn, square) = match r.ends_at_knee {
        Some(by) => (pt(by, knee), pt(2.0 * crease - by, knee), 0.0),
        None => (pt(crease - 0.25 * m.hem + r.hem, m.side - m.shorter), pt(crease + 0.25 * m.hem - r.hem, m.side - m.shorter), r.square),
    };
    if inn.x - out.x < 4.0 {
        return Err(TrouserError::NoRoom);
    }
    let up = |p: Point| pt(p.x, p.y - square);
    let on = |a: Point, b: Point, y: f64| a.lerp(b, (y - a.y) / (b.y - a.y));
    let tip = on(tip_up, up(inn), rise) + Vec2::new(r.thigh, 0.0);
    let taken = if r.ends_at_knee.is_some() { 0.0 } else { r.knee };
    let (k_out, k_in) = (on(z, up(out), knee) + Vec2::new(taken, 0.0), on(tip_up, up(inn), knee) - Vec2::new(taken, 0.0));
    let front = Lower { hem: [out, inn], knee: [k_out, k_in], square, low };
    let inseam = front.inseam(tip);
    let c_top = pt(wide - r.slant, top);
    let c_seat = pt(wide + 0.5, seat);
    let bow = |from: Point, way: Vec2, to: Point, corner: Point| {
        Run::curve(from, from + 0.6 * (to.y - from.y) * unit(way), to + 0.55 * (corner - to), to, None)
    };
    let corner = pt(wide, rise - 0.5 * (tip.x - wide));
    let slope = c_seat - c_top;
    let centre = Run::straight([c_top, c_seat], None).then(bow(c_seat, slope, tip, corner));
    let quarter = 0.25 * m.waist + r.waist_shift;
    let ease = 0.25;
    let need = quarter + ease + r.front_dart + r.pleats;
    let waist = |x: f64| {
        let (a, b) = (pt(x, 0.0), c_top);
        Run::curve(a, a + (0.35 * (b.x - a.x), 0.3 * top), b - (0.35 * (b.x - a.x), -0.02 * (b.x - a.x)), b, None)
    };
    let x = solved(c_top.x - need - 2.0, c_top.x - 4.0, |x| waist(x).length() - need).ok_or(TrouserError::NoRoom)?;
    if x < -1.0 {
        return Err(TrouserError::WaistWide);
    }
    let waist = waist(x);
    let side = front.side(z, pt(x, 0.0), r.thigh, rise);
    // The dart lies halfway between the crease and the side.
    let dart_at = waist.split(&waist.line.nearest(pt(0.5 * (x + crease), 0.5 * top)).ok_or(TrouserError::NoRoom)?).0.length();
    let waist = darted(waist, dart_at, r.front_dart, 9.5, -0.5);
    let edge = |x: f64| {
        let up = kurbo::Line::new((x, -99.0), (x, 99.0));
        waist.line.iter_segments().flat_map(|s| crate::meet::hits(&s, up)).map(|h| up.eval(h.on_line)).next().unwrap_or(pt(x, top))
    };
    let pleats = pleats(crease, r.pleats).into_iter().map(|x| Line::polyline([edge(x), pt(x, top + 6.0)])).collect();
    let crease_line = Line::polyline([edge(crease), pt(crease, low)]);
    let side_long = side.length();
    let first = Drawn {
        tip,
        seat: level(seat, &side.back(), &centre),
        crotch: level(rise, &side.back(), &inseam),
        knee: r.ends_at_knee.is_none().then(|| level(knee, &side.back(), &inseam)),
        crease: crease_line,
        pleats,
        outline: Seams { hem: Run::straight([inseam.end(), side.start()], None), waist, centre, inseam: inseam.clone(), side: side.clone() }.closed(),
    };

    // The back over it.
    let back = 0.25 * m.hip + r.back;
    let p25 = crease + r.crease;
    let p26 = pt(p25 + 0.25 * back + r.quarter, seat);
    let at_side = side.back().at_height(rise).ok_or(TrouserError::NoRoom)?.p;
    let u = unit(p26 - pt(at_side.x, rise - r.tilt));
    let n = Vec2::new(u.y, -u.x);
    if n.y > -0.5 {
        return Err(TrouserError::NoRoom);
    }
    let p28 = p26 + (u.y * back / n.y) * n;
    let p29 = p28 - back * u;
    let p30 = pt(2.0 * p25 - p29.x, seat);
    let more = |p: Point, by: f64| pt(p.x + by, p.y);
    let lower =
        Lower { hem: [more(out, -r.back_hem), more(inn, r.back_hem)], knee: [more(k_out, -r.back_knee), more(k_in, r.back_knee)], square, low };
    // As long as the front's inner seam, but for what is stretched when it is sewn.
    let from = lower.knee[1];
    let way = p30 - from;
    let sewn = inseam.length() - 0.25;
    let share = solved(0.3, 1.2, |s| lower.inseam(from + s * way).length() - sewn).ok_or(TrouserError::NoRoom)?;
    let end = from + share * way;
    let inseam = lower.inseam(end);
    let k = lower.knee[0];
    let p35 = k + ((top - k.y) / (p29.y - k.y)) * (p29 - k);
    let middle = pt(crease, knee);
    let reach = middle.distance(p35) + r.longer;
    let p36 = solved(0.0, 60.0, |s| (p26 + s * n).distance(middle) - reach).map(|s| p26 + s * n).ok_or(TrouserError::NoRoom)?;
    let across = unit(p35 - p36);
    let c_top = p36 + r.back_top * across;
    let need = 0.25 * m.waist - r.waist_shift + ease + r.back_dart.0;
    let p38 = c_top + need * across;
    // The side ends where it is as long as the front's; the waist follows.
    let raised = |e: f64| p38 + e * Vec2::new(-across.y, across.x) * if across.x < 0.0 { 1.0 } else { -1.0 };
    let side = |e: f64| lower.side(p29, raised(e), 0.0, rise);
    let e = solved(-4.0, 6.0, |e| side(e).length() - side_long).ok_or(TrouserError::NoRoom)?;
    let side = side(e);
    let s_top = side.end();
    let out_of = unit(c_top - p28);
    let waist = |a: Point| {
        Run::bent(a, unit(c_top - a) + 0.05 * Vec2::new(-(c_top - a).y, (c_top - a).x) / need, c_top, Vec2::new(-out_of.y, out_of.x), None)
    };
    let long = waist(s_top).length();
    let waist = darted(waist(s_top), 0.5 * long, r.back_dart.0 + long - need, r.back_dart.1, 0.0);
    let c_bow = p26.lerp(p28, 0.5);
    let centre = Run::curve(c_top, c_top.lerp(c_bow, 0.3), c_bow - 3.0 * unit(-n), c_bow, None).then(Run::curve(
        c_bow,
        c_bow - 0.68 * (end.y - c_bow.y) * n,
        end - Vec2::new(0.62 * (end.x - c_bow.x), -0.25),
        end,
        None,
    ));
    let second = Drawn {
        tip: end,
        seat: Line::polyline([side.back().at_height(p29.y).map_or(p29, |p| p.p), centre.line.nearest(p28).map_or(p28, |p| p.p)]),
        crotch: level(rise.min(end.y - 0.01), &side.back(), &centre),
        knee: r.ends_at_knee.is_none().then(|| level(knee, &side.back(), &inseam)),
        crease: Line::polyline([pt(crease, seat), pt(crease, low)]),
        pleats: vec![],
        outline: Seams { hem: Run::straight([inseam.end(), side.start()], None), waist, centre, inseam, side }.closed(),
    };
    let sound = |d: &Drawn| !crate::shape::crosses_itself(&d.outline);
    if sound(&first) && sound(&second) { Ok([first, second]) } else { Err(TrouserError::NoRoom) }
}

/// The leg from the knee down.
struct Lower {
    /// At the side and at the inner leg.
    hem: [Point; 2],
    knee: [Point; 2],
    square: f64,
    /// It ends at this height, above the hem's points when it is short.
    low: f64,
}

impl Lower {
    /// It has no hem square to its seams, but goes on below the knee.
    fn slanted(&self, end: Point, knee: Point) -> bool {
        self.square < 0.05 && end.y > knee.y + 0.1
    }

    /// From the hem at `end` up to the knee, where it goes on in the direction `way`.
    fn up(&self, end: Point, knee: Point, way: Vec2) -> Run {
        let on = pt(end.x, end.y - self.square);
        if self.slanted(end, knee) {
            return Run::bent(end, knee - end, knee, way, None);
        }
        if self.square < 0.05 {
            return Run::default();
        }
        let first = Run::straight([end, on], None);
        first.then(Run::curve(on, on - (0.0, 0.2 * (on.y - knee.y)), knee.lerp(on, 0.4), knee, None))
    }

    /// Short ones are cut off at their hem.
    fn cut(&self, r: Run) -> Run {
        match r.at_height(self.low).filter(|_| self.square < 0.05) {
            Some(at) => r.split(&at).1,
            None => r,
        }
    }

    fn way(&self, end: Point, knee: Point, to: Point) -> Vec2 {
        if self.slanted(end, knee) {
            return unit(unit(knee - end) + unit(to - knee));
        }
        if self.square < 0.05 { unit(to - knee) } else { unit(knee - pt(end.x, end.y - self.square)) }
    }

    fn inseam(&self, tip: Point) -> Run {
        let ([_, hem], [_, k]) = (self.hem, self.knee);
        let way = self.way(hem, k, tip);
        let half = k + 0.5 * k.distance(tip) * way;
        let upper = Run::curve(k, k.lerp(half, 2.0 / 3.0), tip.lerp(half, 2.0 / 3.0), tip, None);
        self.cut(joined(self.up(hem, k, way), upper)).back()
    }

    /// The side over `z` on the seat line to `top`.
    fn side(&self, z: Point, top: Point, room: f64, rise: f64) -> Run {
        let ([hem, _], [k, _]) = (self.hem, self.knee);
        let way = self.way(hem, k, z);
        let lean = unit(unit(z - k) + Vec2::new(0.0, -1.0) + 0.4 * unit(top - z));
        let mut upper = Run::bent(k, way, z, lean, None);
        if room > 0.0
            && let Some(at) = upper.at_height(rise)
        {
            let to = at.p - Vec2::new(room, 0.0);
            let along = unit(z - k);
            upper = Run::bent(k, way, to, along, None).then(Run::bent(to, along, z, lean, None));
        }
        let hip = Run::curve(z, z + 0.42 * (z.y - top.y) * lean, top.lerp(z + 0.42 * (z.y - top.y) * lean, 0.45), top, None);
        let mut out = self.cut(joined(self.up(hem, k, way), upper).then(hip));
        for n in &mut out.line.nodes {
            n.smooth = n.p.distance(z) < 1e-9;
        }
        out
    }
}

fn joined(a: Run, b: Run) -> Run {
    if a.from.is_empty() { b } else { a.then(b) }
}

/// Two pleats at the waist: a deep one from the crease to the side, and beside it a small one.
fn pleats(crease: f64, all: f64) -> Vec<f64> {
    if all < 0.5 {
        return vec![];
    }
    let first = all.min(4.0).max(0.6 * all);
    let mut at = vec![0.0, first];
    if all - first > 0.4 {
        at.extend([first + 2.0, first + 2.0 + all - first]);
    }
    at.into_iter().map(|x| crease - x).collect()
}

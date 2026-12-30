//! What the collars of this folder share: the two halves with their necks, the fields that change these, and
//! lines that run through given places.

use kurbo::{Affine, Point, Vec2};

use crate::book::{Ask, Change, Drawn, Field, Given, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::collar::curve::{arc, line, long, parted};
use crate::collar::neck::{Body, Necks, half_length};
use crate::collar::{self, Changed, CollarError, Half, What};
use crate::measure::{Seam, seams};
use crate::shape::Line;

pub type Res<T> = Result<T, String>;

pub fn told(e: impl ToString) -> String {
    e.to_string()
}

pub fn no_room() -> String {
    NO_ROOM.into()
}

/// Front and back, as every collar asks for them.
pub fn necks_asked() -> Vec<Ask> {
    vec![Ask::one(Pick::Seam, "Neck of the front"), Ask::one(Pick::Seam, "Neck of the back")]
}

pub const fn wider(start: f64) -> Field {
    Field::cm("wider", "Widen the Neck by", start, 0.0, 20.0)
}

pub const fn lower_front(start: f64) -> Field {
    Field::cm("lowerFront", "Lower the Neck in Front by", start, 0.0, 20.0)
}

pub const fn lower_back(start: f64) -> Field {
    Field::cm("lowerBack", "Lower the Neck Behind by", start, 0.0, 20.0)
}

pub const fn past() -> Field {
    Field::cm("past", "Neck Past the Centre Front", 0.0, 0.0, 20.0)
}

pub const fn upper() -> Field {
    Field::tick("upper", "Upper Collar of Its Own", true)
}

pub const fn roll(start: f64) -> Field {
    Field::cm("roll", "Roll Allowance", start, 0.0, 2.0).with("upper", 1)
}

pub const fn facing_fields() -> [Field; 2] {
    [
        Field::cm("facingWidth", "Width of the Facing", 7.0, 0.5, 60.0).with("facing", 1),
        Field::cm("facingShoulder", "Facing on the Shoulder", 3.0, 0.0, 20.0).with("facing", 1),
    ]
}

/// A seam beside the neck that is this long is the centre and no shoulder (cm).
const NO_SHOULDER: f64 = 25.0;

/// Does the neck `s` of `given` run from the shoulder to the centre? The centre is the end farther down along the
/// grain. Without a grain it is beside a seam much too long for a shoulder, or else farther down the page.
pub fn from_shoulder(given: &Given, s: &Seam) -> bool {
    let all = seams(&given.piece.outline);
    let before = all.iter().find(|x| x.to == s.from).map_or(0.0, |x| x.length);
    let after = all.iter().find(|x| x.from == s.to).map_or(0.0, |x| x.length);
    match given.up {
        Some(up) if up.hypot() > 0.0 => (s.start - s.end).dot(up) > 0.0,
        _ if after > NO_SHOULDER.max(2.0 * before) => true,
        _ if before > NO_SHOULDER.max(2.0 * after) => false,
        _ => s.start.y < s.end.y,
    }
}

/// The front and the back with their necks as wide and deep as the values say.
pub struct Halves<'a> {
    w: &'a Work<'a>,
    front: (usize, Half<'a>),
    back: (usize, Half<'a>),
    pub body: Body,
    pub behind: Body,
}

impl<'a> Halves<'a> {
    pub fn of(w: &'a Work<'a>) -> Res<Self> {
        Self::past(w, 0.0)
    }

    /// The front's neck lies past its centre by `past`.
    fn past(w: &'a Work<'a>, past: f64) -> Res<Self> {
        let [front, back] = clicked(w)?;
        let half = |(i, given, s): &(usize, &'a Given, Seam), neck: usize, past: f64| -> Res<(usize, Half<'a>, Body)> {
            let half = Half { piece: &given.piece, neck };
            if (s.start.y - s.end.y).abs() < 0.3 && is_whole(given, s) {
                return Err(told(CollarError::WholePiece));
            }
            Ok((*i, half, Body::with_shoulder(half, past, from_shoulder(given, s)).map_err(told)?))
        };
        let numbers = [0, 1].map(|k| w.taken(k).map_or(0, |(t, _)| t.seam));
        let (i, f, mut body) = half(&front, numbers[0], past)?;
        let (k, b, mut behind) = half(&back, numbers[1], 0.0)?;
        body.deepen(w.get("wider"), w.get("lowerFront")).map_err(told)?;
        behind.deepen(w.get("wider"), w.get("lowerBack")).map_err(told)?;
        Ok(Self { w, front: (i, f), back: (k, b), body, behind })
    }

    /// How long half of the necks are.
    pub fn necks(&self) -> [f64; 2] {
        [long(&self.body.neck()), long(&self.behind.neck())]
    }

    /// What becomes of the front: `sewn` takes the collar.
    pub fn front(&self, sewn: &Line) -> Changed {
        self.body.changed(self.front.1, sewn)
    }

    pub fn front_number(&self) -> usize {
        self.front.0
    }

    /// The back where its neck was changed.
    pub fn back_change(&self) -> Option<Change> {
        let changed = || super::super::change(self.back.0, self.behind.changed(self.back.1, &self.behind.neck()));
        self.behind.is_changed().then(changed)
    }

    /// The front where only its neck was changed, with nothing drawn on it.
    pub fn front_change(&self) -> Option<Change> {
        self.body.is_changed().then(|| super::super::change(self.front.0, self.front(&self.body.neck())))
    }

    /// Both necks told, and the pieces that changed.
    pub fn told(&self) -> Outcome {
        let mut out = Outcome::default();
        say_necks(&mut out, self.necks());
        out
    }

    /// How long half of the back's neck is.
    pub fn necks_behind(&self) -> f64 {
        long(&self.behind.neck())
    }

    pub fn get(&self, key: &str) -> f64 {
        self.w.get(key)
    }
}

/// The pieces and necks clicked.
fn clicked<'a>(w: &'a Work<'a>) -> Res<[(usize, &'a Given, Seam); 2]> {
    let (Some((t, front, s)), Some((u, back, r))) = (w.seam(0), w.seam(1)) else { return Err(told(CollarError::NoOutline)) };
    if t.piece == u.piece {
        return Err("Front and back must be two pieces".into());
    }
    Ok([(t.piece, front, s), (u.piece, back, r)])
}

/// Is it a whole neck, with a shoulder at either end?
fn is_whole(given: &Given, s: &Seam) -> bool {
    let all = seams(&given.piece.outline);
    let beside = |of: Option<&Seam>| of.map_or(0.0, |x| x.length);
    let (a, b) = (beside(all.iter().find(|x| x.to == s.from)), beside(all.iter().find(|x| x.from == s.to)));
    (a - b).abs() < 0.3
}

pub fn say_necks(out: &mut Outcome, necks: [f64; 2]) {
    out.say("Half the neck, front", necks[0], Unit::Cm);
    out.say("Half the neck, back", necks[1], Unit::Cm);
}

/// The lengths of both necks for a collar that is drawn from them alone; a whole piece will do.
pub struct Lengths {
    pub necks: Necks,
    changes: Vec<Change>,
    /// Half the back's neck across, as it was before.
    pub across: f64,
}

impl Lengths {
    pub fn of(w: &Work<'_>) -> Res<Self> {
        let [front, back] = clicked(w)?;
        let changing = ["wider", "lowerFront", "lowerBack", "past"].iter().any(|k| w.get(k) > 0.0);
        let any_whole = [&front, &back].iter().any(|(_, g, s)| (s.start.y - s.end.y).abs() < 0.3 && is_whole(g, s));
        let of = |(_, g, s): &(usize, &Given, Seam)| {
            let v = s.end - s.start;
            let up = g.up.map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
            v.cross(up).abs()
        };
        if any_whole && !changing {
            let half = |k: usize, g: &Given| {
                let neck = w.taken(k).map_or(0, |(t, _)| t.seam);
                half_length(Half { piece: &g.piece, neck }).map_err(told)
            };
            let across = if is_whole(back.1, &back.2) { 0.5 * of(&back) } else { of(&back) };
            let necks = Necks { front: half(0, front.1)?, back: half(1, back.1)?, changed: [None, None] };
            return Ok(Self { necks, changes: vec![], across });
        }
        let halves = Halves::past(w, w.get("past"))?;
        let [a, b] = halves.necks();
        if a < 1.0 || b < 1.0 {
            return Err(told(CollarError::NoRoom));
        }
        let changes = [halves.front_change(), halves.back_change()].into_iter().flatten().collect();
        let across = halves.behind.shoulder_point().x - w.get("wider");
        Ok(Self { necks: Necks { front: a, back: b, changed: [None, None] }, changes, across })
    }

    pub fn both(&self) -> f64 {
        self.necks.front + self.necks.back
    }

    /// The necks told, the pieces that changed, and `parts` laid above the front.
    pub fn made(self, w: &Work<'_>, parts: Vec<Part>) -> Outcome {
        let mut out = Outcome { changes: self.changes, ..Outcome::default() };
        say_necks(&mut out, [self.necks.front, self.necks.back]);
        out.parts = above(w, parts);
        out
    }
}

/// `parts`, which were drawn at the origin, above the front.
pub fn above(w: &Work<'_>, parts: Vec<Part>) -> Vec<Part> {
    use kurbo::Shape;
    let around = |p: &Part| p.outline.to_path().bounding_box();
    let boxes = parts.iter().map(around).reduce(|a, b| a.union(b)).unwrap_or_default();
    let on = w.taken(0).map(|(_, g)| g.piece.outline.to_path().bounding_box()).unwrap_or_default();
    let to = Affine::translate((on.x0 - boxes.x0, on.y0 - boxes.y1 - 3.0));
    parts.into_iter().map(|p| p.turned(to)).collect()
}

pub fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

pub fn between(a: Point, b: Point) -> Line {
    Line::polyline([a, b])
}

/// A part of a collar in the shape of this window, named by what it is.
pub fn part(p: collar::Part) -> Part {
    super::super::part(p)
}

/// The layers of a collar that falls over, with what each is larger at its outer edges.
pub fn layers(w: &Work<'_>) -> Vec<(What, f64)> {
    if w.on("upper") { vec![(What::UnderCollar, 0.0), (What::UpperCollar, w.get("roll"))] } else { vec![(What::Collar, 0.0)] }
}

/// A smooth line through places, along the way given at each.
pub fn flow(through: &[(Point, Vec2)]) -> Line {
    line(through.windows(2).filter_map(|p| if let [(a, u), (b, v)] = p { Some(arc(*a, *u, *b, *v)) } else { None }))
}

/// `line` from `a` to `b` along it (cm).
pub fn stretch(line: &Line, a: f64, b: f64) -> Res<Line> {
    let whole = long(line);
    let part = if b < whole - 1e-6 { parted(line, b).ok_or_else(no_room)?.into_iter().next().ok_or_else(no_room)? } else { line.clone() };
    if a < 1e-6 { Ok(part) } else { parted(&part, a).map(|[_, rest]| rest).ok_or_else(no_room) }
}

/// How far along `line` the place nearest to `p` is.
pub fn far(line: &Line, p: Point) -> f64 {
    line.nearest(p).map_or(0.0, |on| (0..on.seg).map(|i| crate::measure::segment_length(line, i)).sum::<f64>() + line.into_segment(&on))
}

/// The way `line` runs at the place `cm` along it.
pub fn way_at(line: &Line, cm: f64) -> Res<Vec2> {
    let whole = long(line);
    let (a, b) = ((cm - 0.01).max(0.0), (cm + 0.01).min(whole));
    let at = |cm: f64| collar::curve::along(line, cm).ok_or_else(no_room);
    let v = at(b)? - at(a)?;
    if v.hypot() > 0.0 { Ok(v.normalize()) } else { Err(no_room()) }
}

/// Does nothing of `parts` and `changes` cross itself?
pub fn whole(out: Outcome) -> Res<Outcome> {
    let lines = out.changes.iter().filter_map(|c| c.outline.as_ref()).chain(out.parts.iter().map(|p| &p.outline));
    if lines.into_iter().any(crate::shape::crosses_itself) { Err(told(CollarError::NoRoom)) } else { Ok(out) }
}

/// How far from the front the seam of a stand is lowest, as a share of the neck.
pub const QUARTER: f64 = 0.25;

/// The seam of a collar on a level line: from the centre back, raised there by `back`, down to its lowest place
/// `share` of the neck from the front and up again to `front` at its end, which is `overlap` past the centre
/// front. It is as long as `neck` and that together.
pub fn dipped(neck: f64, overlap: f64, [back, front]: [f64; 2], share: f64) -> Res<Line> {
    let of = |w: f64| {
        let (a, low, end) = (Point::new(0.0, -back), Point::new(-(1.0 - share) * w, 0.0), Point::new(-w - overlap, -front));
        let (down, up) = (0.4 * low.x, low.x + 0.5 * (end.x - low.x));
        line([
            kurbo::CubicBez::new(a, a + Vec2::new(down, 0.0), low - Vec2::new(down, 0.0), low),
            crate::collar::curve::round(low, Point::new(up, 0.0), end),
        ])
    };
    let whole = neck + overlap;
    let w = crate::collar::curve::solve((0.3 * neck, neck + 0.1), |w| long(&of(w)) - whole).ok_or_else(|| told(CollarError::NoLength))?;
    Ok(of(w))
}

/// Up from a seam that runs to the front along `on`.
pub fn up_from(on: Vec2) -> Vec2 {
    -crate::collar::curve::left(on)
}

/// The line beside `of` from `from` to `to` along it (cm), as far to its left as `wide` says at each place.
pub fn swelling(of: &Line, [from, to]: [f64; 2], count: usize, wide: impl Fn(f64) -> f64) -> Res<Line> {
    let at = |cm: f64| {
        Ok::<Point, String>(crate::collar::curve::along(of, cm).ok_or_else(no_room)? + wide(cm) * crate::collar::curve::left(way_at(of, cm)?))
    };
    let step = 0.02;
    let mut through = vec![];
    for i in 0..=count {
        let cm = from + (to - from) * i as f64 / count as f64;
        let (a, b) = ((cm - step).max(from), (cm + step).min(to));
        through.push((at(cm)?, (at(b)? - at(a)?).normalize()));
    }
    Ok(flow(&through))
}

/// The seam and the outer edge of a collar, both from the front to the centre back, cut in `cuts` places (cm from
/// the centre back along the outer edge) and opened there by `open` each; the seam is `length` long then.
pub fn opened([seam, outer]: [&Line; 2], cuts: &[f64], open: f64, length: f64) -> Res<[Line; 2]> {
    let (whole, edge) = (long(seam), long(outer));
    if open <= 0.0 && (length - whole).abs() < 1e-9 {
        return Ok([seam.clone(), outer.clone()]);
    }
    let along = crate::collar::curve::along;
    let mut by = vec![Affine::IDENTITY];
    let mut places = vec![[0.0, 0.0]];
    for cut in cuts {
        let q = along(outer, edge - cut).filter(|_| *cut < edge - 1.0).ok_or_else(no_room)?;
        let s = far(seam, q);
        let (p, d) = (along(seam, s).ok_or_else(no_room)?, way_at(seam, s)?);
        if s < 1.0 || s > whole - 1.0 || places.last().is_some_and(|l| s <= l[0] + 0.5) {
            return Err("The cuts lie too near the ends of the collar".into());
        }
        let angle = (q - p).cross(d).signum() * open / q.distance(p).max(0.5);
        let before = by.last().copied().unwrap_or_default();
        by.push(before * Affine::rotate_about(angle, p));
        places.push([s, edge - cut]);
    }
    places.push([whole, edge]);
    let of = |shift: f64| -> Res<[Line; 2]> {
        let last = by.last().copied().unwrap_or_default();
        let on = crate::collar::curve::way(last, way_at(seam, whole)?);
        let make = |line: &Line, k: usize| -> Res<Line> {
            let mut through = vec![];
            for (i, (t, w)) in by.iter().zip(places.windows(2)).enumerate() {
                let [a, b] = w else { continue };
                let (from, to) = if k == 0 { (a[0], b[0]) } else { (a[1], b[1]) };
                let t = if i + 1 == by.len() { Affine::translate(shift * on) * *t } else { *t };
                for cm in if i + 1 == by.len() { vec![0.5 * (from + to), to] } else { vec![0.5 * (from + to)] } {
                    through.push((t * along(line, cm).ok_or_else(no_room)?, crate::collar::curve::way(t, way_at(line, cm)?)));
                }
            }
            let kept = far(line, through.first().ok_or_else(no_room)?.0);
            Ok(crate::collar::curve::joined(&[&stretch(line, 0.0, kept)?, &flow(&through)]))
        };
        Ok([make(seam, 0)?, make(outer, 1)?])
    };
    let off = |shift: f64| of(shift).map_or(f64::NAN, |l| long(&l[0]) - length);
    let shift = crate::collar::curve::solve((-4.0, 4.0), off).ok_or_else(|| told(CollarError::NoLength))?;
    of(shift)
}

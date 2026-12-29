//! A lapel with its collar as it is drawn by its measures: folded over on the front first, then turned over at
//! the fold. The collar goes on from the neck along the fold and is swung out behind. Everything is drawn on a
//! front that lies as [`Body`] lays it: its centre at x = 0, the piece to the right of it.

use kurbo::{Affine, Point, Vec2};

use super::super::more::common::{Halves, Res, no_room, told};
use super::super::more::folded::{TAKES, divided, facing, front_change};
use crate::book::darts::shared::{Base, on_cloth, stays};
use crate::book::{Change, Drawn, Outcome, Part, Unit, Work};
use crate::collar::curve::{along, arc, joined, last, left, line, long, ring, round, rounded, solve, straight, turned};
use crate::collar::laid::{easy, higher};
use crate::collar::neck::Body;
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::comes_from;
use crate::shape::{Line, backwards, bowed};

/// How far below the neck's end on the shoulder the collar's seam begins to swing off (cm).
const LEAVES: f64 = 1.5;
/// What has to stay of an edge (cm).
const LEAST: f64 = 0.5;
/// The seam between collar and lapel can't run nearer to the way of the fold than this.
const FLAT: f64 = 0.2;

/// The measures (cm).
#[derive(Clone, Copy, Debug, Default)]
pub struct Cut {
    pub overlap: f64,
    /// Where the fold begins below the neck, on the front edge.
    pub begin: f64,
    /// The fold runs past the neck's end by this much.
    pub stand: f64,
    pub fall: f64,
    /// What the collar is swung out by beyond its height, and what its seam is shorter than the neck.
    pub spring: f64,
    pub shorter: f64,
    /// Where the seam between collar and lapel crosses the fold, from the shoulder down.
    pub gorge: f64,
    /// So far below that the lapel is `width` wide, square to the fold.
    pub down: f64,
    pub width: f64,
    /// The lapel's corner is higher than that by this much; 0 for a lapel that falls.
    pub rise: f64,
    /// The lapel's upper edge beside the collar, the collar's front edge, and the degrees between them.
    pub notch: f64,
    pub front: f64,
    pub angle: f64,
    /// How far the lapel's edge bows out.
    pub bow: f64,
    /// How far around the corner between the neck and the collar's seam that is rounded.
    pub soft: f64,
    pub round: f64,
}

impl Cut {
    pub fn of(w: &Work<'_>) -> Self {
        let get = |key: &str| w.get(key);
        Self {
            overlap: get("overlap"),
            begin: get("begin"),
            stand: get("stand"),
            fall: get("fall"),
            spring: get("spring"),
            shorter: get("shorter"),
            gorge: get("gorge"),
            down: get("down"),
            width: get("width"),
            rise: get("rise"),
            notch: get("notch"),
            front: get("front"),
            angle: get("angle"),
            bow: get("bow"),
            soft: get("soft"),
            round: get("round"),
        }
    }
}

/// The places of the lapel folded over on the front.
#[derive(Clone, Debug)]
pub struct Plan {
    m: Cut,
    /// Where the fold begins, the way up along it, and to the right of it.
    pub z: Point,
    pub up: Vec2,
    pub right: Vec2,
    /// Where it crosses the shoulder's line.
    pub over: Point,
    /// The neck's end at the shoulder.
    a: Point,
    /// Where the seam of the collar crosses the fold.
    pub crosses: Point,
    /// Where collar and lapel part, the lapel's corner and the collar's.
    pub parts: Point,
    pub tip: Point,
    pub corner: Point,
    /// Where the neck ends below, on that seam.
    pub gorge: Point,
}

impl Plan {
    pub fn new(body: &Body, m: Cut) -> Res<Self> {
        let z = Point::new(-m.overlap, m.begin);
        if z.y > body.low_point().y - 1.0 {
            return Err("The front is too short to begin the fold so low".into());
        }
        let a = body.shoulder_point();
        let over = a - m.stand * body.along_shoulder().map_err(told)?;
        let up = (over - z).normalize();
        let right = -left(up);
        let crosses = over - m.gorge * up;
        let foot = crosses - m.down * up;
        if (foot - z).dot(up) < 1.0 {
            return Err("The lapel has no room here: begin it lower".into());
        }
        let tip = foot + m.width * right + m.rise * up;
        let parts = if m.rise > 0.0 { foot + (m.width - m.notch) * right } else { tip - m.notch * (tip - crosses).normalize() };
        let on = (parts - crosses).dot(right);
        if on < LEAST {
            return Err("The lapel is too narrow for this upper edge: make it wider or the edge shorter".into());
        }
        let v = (parts - crosses).normalize();
        let beside = (a - over).dot(right);
        if v.dot(right) < FLAT || beside < 0.1 || (tip - z).dot(up) < 1.0 {
            return Err(no_room());
        }
        let gorge = crosses + beside / v.dot(right) * v;
        // Turned over at the fold the seam goes on past it to there.
        let gorge = Affine::reflect(crosses, right) * gorge;
        if (a - gorge).dot(up) < 1.0 {
            return Err("The collar's seam lies too high: move it farther below the shoulder".into());
        }
        let corner = parts + m.front * turned((tip - parts).normalize(), -m.angle);
        Ok(Self { m, z, up, right, over, a, crosses, parts, tip, corner, gorge })
    }

    /// Turns the lapel over at the fold.
    pub fn open(&self) -> Affine {
        Affine::reflect(self.z, self.up)
    }

    /// Where the fold crosses the centre front.
    pub fn at_centre(&self) -> Point {
        self.z - self.z.x / self.up.x.max(0.01) * self.up
    }

    /// The lapel's outer edge from the fold to its corner, folded over; `more` makes it larger.
    pub fn edge(&self, more: f64) -> Line {
        let tip = self.tip + more * (self.tip - self.parts).normalize();
        let plain = straight(self.z, tip);
        let bow = self.z.midpoint(tip) - (self.m.bow + 0.5 * more) * left((tip - self.z).normalize());
        line([if self.m.bow + more > 0.0 { bowed(&plain, 0.5, bow) } else { plain }])
    }

    /// The seam of the front that both take: from the notch over the fold, and up the neck.
    fn shared(&self) -> Line {
        let from = self.open() * self.parts;
        let soft = self.m.soft.min(0.8 * self.gorge.distance(self.crosses)).min(0.7 * self.gorge.distance(self.a));
        if soft < 0.05 {
            return line([straight(from, self.gorge)]);
        }
        let before = self.gorge + soft * (from - self.gorge).normalize();
        let after = self.gorge + soft * (self.a - self.gorge).normalize();
        line([straight(from, before), round(before, self.gorge, after)])
    }

    /// The front's seam that takes the collar, from the notch to the shoulder.
    pub fn neck(&self) -> Line {
        let shared = self.shared();
        let on = last(&shared).unwrap_or(self.gorge);
        joined(&[&shared, &line([straight(on, self.a)])])
    }

    /// The outline of the front from the fold over the lapel to the shoulder, and how many of its segments
    /// belong to its edges.
    pub fn outline(&self, more: f64) -> Res<(Line, usize)> {
        let (edge, open) = (self.edge(more), self.open());
        let tip = last(&edge).ok_or_else(no_room)?;
        let edges = rounded(joined(&[&edge, &line([straight(tip, self.parts)])]), tip, self.m.round).map_err(told)?.turned(open);
        let whole = joined(&[&edges, &self.neck()]);
        Ok((divided(whole, open * self.parts), edges.segments()))
    }

    /// The collar for a back neck of which half is `behind` long.
    pub fn collar(&self, behind: f64) -> Res<Collar> {
        let (a, m) = (self.a, &self.m);
        let shared = self.shared();
        let from = last(&shared).unwrap_or(self.gorge);
        let u = (a - from).normalize();
        let beside = (a - self.over).dot(self.right);
        // The back's neck from the shoulder up to the fold, and swung off it to the right.
        let reach = behind - m.shorter;
        if reach < beside + 1.0 {
            return Err(told(CollarError::NoLength));
        }
        let on_fold = a - beside * self.right + (reach * reach - beside * beside).sqrt() * self.up;
        let end = on_fold + (m.fall + m.spring) * self.right;
        let leaves = a - LEAVES.min(0.7 * a.distance(from)) * u;
        let v = (end - leaves).normalize();
        let takes = from.distance(a) + reach;
        let of = |far: f64| line([arc(from, u, end + far * v, v)]);
        let far = solve((-0.6 * reach, reach), |far| long(&of(far)) - takes).ok_or_else(|| told(CollarError::NoLength))?;
        let seam = joined(&[&shared, &of(far)]);
        let end = end + far * v;
        let out = left(v);
        let fold = end + (m.stand + higher(m.stand)) * out;
        let roll = line([straight(self.crosses, self.over), arc(self.over, self.up, fold, v)]);
        Ok(Collar { sewn: backwards(&seam), behind: reach, v, out, fold, roll })
    }

    /// A layer of the collar, its outer edges larger by `more`.
    pub fn layer(&self, c: &Collar, what: What, more: f64) -> Res<collar::Part> {
        let open = self.open();
        let (parts, corner) = (open * self.parts, open * (self.corner + more * (self.corner - self.parts).normalize()));
        let top = c.fold + (self.m.fall + more) * c.out;
        if (top - corner).dot(c.v) < 1.0 {
            return Err(told(CollarError::NoRoom));
        }
        let outline = ring(&[&c.sewn, &line([straight(parts, corner), easy(corner, top, c.v)])]);
        let outline = rounded(outline, corner, self.m.round).map_err(told)?;
        let end = c.sewn.nodes.first().map_or(top, |n| n.p);
        let mut p = collar::Part::new(what, outline, c.sewn.clone()).centred(end, top);
        p.roll = Some(c.roll.clone());
        p.notches.push((Mark::Shoulder, along(&c.sewn, c.behind).ok_or_else(no_room)?));
        p.notches.push((Mark::Match, self.crosses));
        Ok(p)
    }

    /// `body` with the lapel on, larger by `more`.
    pub fn on(&self, body: &Body, more: f64) -> Res<Body> {
        let mut out = body.clone();
        let (whole, edges) = self.outline(more)?;
        out.rebuild(self.m.overlap, &whole, edges).map_err(told)?;
        Ok(out)
    }
}

/// The lines of a collar.
pub struct Collar {
    /// Its seam from the centre back to the notch, and how much of that is behind the shoulder.
    pub sewn: Line,
    behind: f64,
    /// The way that seam arrives at the centre back, and the way from there to the outer edge.
    v: Vec2,
    out: Vec2,
    fold: Point,
    pub roll: Line,
}

/// Both layers of a collar, or the one, where they lie on the piece; `named` follows their names.
pub fn collar_parts(plan: &Plan, c: &Collar, layers: &[(What, f64)], (frame, named): (Affine, &str)) -> Res<Vec<Part>> {
    let one = |(what, more): &(What, f64)| {
        let mut p = super::super::part(plan.layer(c, *what, *more)?.turned(frame));
        p.name += named;
        Ok(p)
    };
    layers.iter().map(one).collect()
}

/// What is told of a collar and the necks it is sewn to.
pub fn tell(out: &mut Outcome, plan: &Plan, c: &Collar, behind: f64) {
    out.say("Collar seam", long(&c.sewn), Unit::Cm);
    out.say(TAKES, long(&plan.neck()) + behind, Unit::Cm);
    if plan.m.shorter > 0.0 {
        out.notes.push("The collar's seam is shorter than the neck. Stretch it with the iron until it fits");
    }
}

/// The front with this lapel, and its facing when there is one.
pub fn front(h: &mut Halves<'_>, plan: &Plan, facings: Option<f64>) -> Res<(Change, Option<Part>)> {
    let low = h.body.low_point();
    let there = h.body.on_shoulder(h.get("facingShoulder")).map_err(told)?;
    let neck = plan.neck();
    let faced = match facings {
        Some(more) => {
            let larger = plan.on(&h.body, more)?;
            let mut p = facing(h, &larger, there, plan.z, &neck)?;
            p.roll = Some(line([straight(plan.z, plan.crosses)]));
            p.notches.push((Mark::Match, plan.crosses));
            Some(super::super::part(p.turned(h.body.frame)))
        }
        None => None,
    };
    h.body = plan.on(&h.body, 0.0)?;
    let centre = Line::polyline([plan.at_centre(), Point::new(0.0, low.y)]);
    let mut change = front_change(h, &neck, &line([straight(plan.z, plan.crosses)]), centre);
    change.notches.push(h.body.frame * plan.crosses);
    Ok((change, faced))
}

/// What of `lines` lies on the cloth within `outline`.
pub fn cloth(lines: &[Drawn], outline: &Line) -> Vec<Drawn> {
    lines.iter().flat_map(|d| on_cloth(&d.line, outline).into_iter().map(|line| Drawn { line, ..d.clone() })).collect()
}

/// A part `name` with the outline `outline` of the front that became `change`, with its lines and notches. What is
/// new on the changed front keeps the allowance it has there.
pub fn front_piece(w: &Work<'_>, change: &Change, outline: Line, name: &str) -> Res<Part> {
    let base = Base::new(w, change.piece, &[])?;
    let lines = base.lines_on(&outline);
    let mut p = base.part(name, outline, lines, &stays);
    let was = change.outline.as_ref().ok_or_else(no_room)?;
    let on = comes_from(&p.outline, was);
    if let Some((_, segments)) = &mut p.from {
        for (s, i) in segments.iter_mut().zip(on) {
            *s = s.or_else(|| i.and_then(|i| change.segments.get(i).copied().flatten()));
        }
    }
    Ok(p)
}

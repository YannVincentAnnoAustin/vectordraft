//! A front whose darts end at the bust, on the common drawing of [`Torso`]: its darts led to one point, and
//! the piece laid flat with its opening wherever a seam or a slash can be drawn beside it.

use kurbo::{Affine, Point, Vec2};

use crate::book::darts::shared::{Res, kept, said};
use crate::book::shape::torso::{Role, Torso, inner, trimmed};
use crate::book::{Change, Drawn, NO_ROOM, Part, Work};
use crate::bridge::{Bit, Join};
use crate::closed::{OpenDart, open_darts};
use crate::cut::leg;
use crate::flat::{Cone, Flat};
use crate::lay_on::run::{far_along, long, start};
use crate::shape::{Line, Node};
use crate::split::moved;

/// Darts that end this near to each other are both darts of the bust (cm).
const NEAR: f64 = 8.0;
/// Edges are evened out this far on either side of a closed dart (cm).
pub const REACH: f64 = 5.0;
/// Where the notch of an armhole is without one on the piece, as a part of its length from the underarm.
const NOTCH: f64 = 0.33;

const ORDER: [Role; 6] = [Role::Neck, Role::Shoulder, Role::Armhole, Role::Side, Role::Hem, Role::Centre];

/// Parts of a piece as they were, and how each of them moved.
pub type Moves = Vec<(Line, Affine)>;

pub struct Bust<'a> {
    pub t: Torso<'a>,
    pub tip: Point,
    cone: Cone,
    /// Where each part of the edge begins, with the darts closed.
    begins: Vec<f64>,
    /// A dart was led on to the point where the other one ends.
    pub led: bool,
}

/// The front with one opening.
pub struct Open<'b> {
    pub flat: Flat,
    /// Where it is open.
    pub at: f64,
    whole: f64,
    begins: &'b [f64],
}

/// `outline` with the darts all ending at `tip`, and with legs that are equally long.
fn gathered(outline: &Line, darts: &[OpenDart], tip: Point) -> Line {
    let mut line = outline.clone();
    for d in darts {
        let n = line.nodes.len();
        let at = |p: Point| line.nodes.iter().position(|k| k.p.distance(p) < 1e-7);
        let find = (0..n).find(|i| {
            line.nodes.get(*i).is_some_and(|k| k.p.distance(d.tip) < 1e-7)
                && leg(&line, *i, true).end.distance(d.ends[0]) < 1e-6
                && leg(&line, *i, false).end.distance(d.ends[1]) < 1e-6
        });
        let (Some(i), Some(a), Some(b)) = (find, at(d.ends[0]), at(d.ends[1])) else { continue };
        let straight = leg(&line, i, true).straight && leg(&line, i, false).straight;
        let long = d.ends.map(|e| e.distance(tip));
        let k = usize::from(long[1] < long[0]);
        let (short, node) = (d.ends[k], [a, b][k]);
        let to = short + (short - tip).normalize() * (long[1 - k] - long[k]);
        if let Some(n) = line.nodes.get_mut(node).filter(|_| (long[0] - long[1]).abs() > 1e-9) {
            *n = moved(*n, to);
        }
        if straight {
            // From leg to leg over the tip, without the points between.
            let steps = (b + n - a) % n;
            let gone: Vec<usize> = (1..steps).map(|s| (a + s) % n).filter(|s| *s != i).collect();
            for (k, corner) in [(a, 0), (i, 1), (b, 2)] {
                if let Some(n) = line.nodes.get_mut(k) {
                    *n = match corner {
                        0 => n.without_out(),
                        1 => Node::corner(tip),
                        _ => n.without_in(),
                    };
                }
            }
            let mut i = 0;
            line.nodes.retain(|_| {
                i += 1;
                !gone.contains(&(i - 1))
            });
        }
    }
    line
}

impl<'a> Bust<'a> {
    /// The front that was clicked first.
    pub fn of(w: &Work<'a>) -> Res<Self> {
        let (c, _) = w.taken(0).ok_or(NO_ROOM)?;
        Self::read(Torso::at_page(w, c)?)
    }

    pub fn read(t: Torso<'a>) -> Res<Self> {
        let all = open_darts(&t.line);
        let hem = t.darts(Role::Hem);
        let bust = |d: &&OpenDart| !hem.iter().any(|h| h.tip == d.tip && h.ends == d.ends);
        // The dart at the bust says where the point is, else the one at the waist.
        let main = all.iter().filter(bust).max_by(|a, b| a.angle.total_cmp(&b.angle)).or(all.first());
        let main = main.ok_or("This front has no open dart. A dart that is only drawn inside the piece has to be turned to an edge first")?;
        let tip = main.tip;
        let near: Vec<OpenDart> = all.iter().filter(|d| d.tip.distance(tip) < NEAR).copied().collect();
        if near.len() < all.len() {
            return Err("This front has darts that end far apart. Turn them to one point first".into());
        }
        let line = gathered(&t.line, &near, tip);
        let led = near.iter().any(|d| d.tip.distance(tip) > 0.05);
        let cone = Cone::of(&line, tip).map_err(said)?;
        let mut begins = vec![];
        for r in ORDER {
            let p = t.begin(r);
            begins.push(if r == Role::Neck { 0.0 } else { cone.place(p) });
        }
        if begins.windows(2).any(|w| matches!(w, [a, b] if a >= b)) {
            return Err("A dart begins at a corner of this front. Turn it to another place first".into());
        }
        Ok(Self { t, tip, cone, begins, led })
    }

    pub fn whole(&self) -> f64 {
        self.cone.whole()
    }

    /// Where a part of the edge begins and ends, with the darts closed.
    pub fn role(&self, r: Role) -> [f64; 2] {
        let i = ORDER.iter().position(|o| *o == r).unwrap_or(0);
        let at = |i: usize| self.begins.get(i).copied().unwrap_or(self.whole());
        [at(i), at(i + 1)]
    }

    pub fn long(&self, r: Role) -> f64 {
        let [a, b] = self.role(r);
        b - a
    }

    /// The darts by their places, with how wide they are (radians), of one part of the edge.
    pub fn darts(&self, r: Role) -> Vec<(f64, f64)> {
        let [a, b] = self.role(r);
        self.cone.darts().into_iter().filter(|(p, _)| (a - 1e-6..=b + 1e-6).contains(p)).collect()
    }

    /// The place of the dart in the hem, else straight below the bust point.
    pub fn hem_dart(&self) -> Res<f64> {
        if let Some(d) = self.darts(Role::Hem).first() {
            return Ok(d.0);
        }
        let hem = self.t.run(Role::Hem);
        let cm = crate::lay_on::run::hit(&hem, self.tip, Vec2::new(0.0, 1.0)).ok_or(NO_ROOM)?;
        Ok(self.role(Role::Hem)[0] + cm)
    }

    /// The place of the dart in the shoulder, else the middle of the shoulder.
    pub fn shoulder_dart(&self) -> f64 {
        let [a, b] = self.role(Role::Shoulder);
        self.darts(Role::Shoulder).first().map_or(0.5 * (a + b), |d| d.0)
    }

    /// The place of the notch on the armhole.
    pub fn notch(&self) -> f64 {
        notch_on(&self.t, self.role(Role::Armhole), &|p| self.cone.place(p))
    }

    /// The front open at one place only. The part of the edge at `hold` stays.
    pub fn open(&self, at: f64, hold: f64) -> Res<Open<'_>> {
        let flat = self.cone.open(at, hold).ok_or(NO_ROOM)?;
        Ok(Open { flat, at, whole: self.whole(), begins: &self.begins })
    }

    /// The change of the front to `new`, an outline on the common drawing.
    pub fn change(&self, new: &Line, moves: &Moves) -> Change {
        self.t.moved(new, moves)
    }

    /// The new part `name` with the outline `new`. `moves` are the parts of the front on it.
    pub fn part(&self, name: &str, new: &Line, moves: &Moves) -> Part {
        let line = self.t.page(new);
        let page = self.t.to.inverse();
        let moves: Moves = moves.iter().map(|(l, m)| (l.turned(page), page * *m * self.t.to)).collect();
        let ways: Vec<Affine> = moves.iter().map(|m| m.1.inverse()).collect();
        let back = |p: Point| ways.iter().map(|m| *m * p).collect::<Vec<_>>();
        // Only what lies on these parts comes along.
        let mut lines: Vec<Drawn> = vec![];
        for (l, m) in &moves {
            let own = self.t.base.inner(&self.t.base.piece.outline);
            let cut = own.into_iter().flat_map(|i| crate::book::darts::shared::on_cloth(&i.line, l)).map(|l| kept(l.turned(*m)));
            lines.extend(cut);
        }
        let mut part = self.t.base.part(name, line, lines, &back);
        part.grain = Some((crate::book::clicks::within(&part.outline), self.down()));
        part
    }

    /// Down along the centre, on the page.
    pub fn down(&self) -> Vec2 {
        let page = self.t.to.inverse();
        page * Point::new(0.0, 1.0) - page * Point::ZERO
    }

    /// A line or a place of the common drawing on the page.
    pub fn on_page(&self, line: &Line) -> Line {
        line.turned(self.t.to.inverse())
    }

    pub fn point_on_page(&self, p: Point) -> Point {
        self.t.to.inverse() * p
    }
}

/// The place of the notch on the armhole from `a` to `b`, or where it usually is.
pub fn notch_on(t: &Torso<'_>, [a, b]: [f64; 2], place: &dyn Fn(Point) -> f64) -> f64 {
    let hole = t.run(Role::Armhole);
    let known = t.base.given.notches.iter().map(|p| t.to * *p).filter(|p| hole.nearest(*p).is_some_and(|n| n.distance < 0.3));
    let share = known.map(|p| (b - place(p)) / (b - a)).filter(|s| (0.1..0.62).contains(s));
    let share = share.min_by(|a, b| (a - NOTCH).abs().total_cmp(&(b - NOTCH).abs())).unwrap_or(NOTCH);
    b - share * (b - a)
}

/// The lines of a piece where its `moves` took them, without what lies on no cloth of `new`.
pub fn carried(lines: Vec<crate::book::Inner>, moves: &Moves, new: &Line) -> Vec<Line> {
    trimmed(inner(lines, moves), new).into_iter().map(|i| i.line).collect()
}

impl Open<'_> {
    /// Where a part of the edge begins and ends.
    pub fn role(&self, r: Role) -> [f64; 2] {
        let i = ORDER.iter().position(|o| *o == r).unwrap_or(0);
        let at = |i: usize| self.begins.get(i).copied().unwrap_or(self.whole);
        [at(i), at(i + 1)]
    }

    pub fn point(&self, place: f64) -> Res<Point> {
        self.flat.at(place).ok_or_else(|| NO_ROOM.into())
    }

    /// The edge from one place on to another, not over the opening.
    pub fn arc(&self, from: f64, to: f64) -> Res<Line> {
        self.flat.arc(from, to).ok_or_else(|| NO_ROOM.into())
    }

    /// The two ends of the edge at the opening: that of the edge before it, and where it goes on behind it.
    pub fn mouth(&self) -> [Point; 2] {
        [crate::lay_on::run::end(&self.flat.edge), start(&self.flat.edge)]
    }

    /// The turn that lays the edge behind the opening onto that before it. Its inverse lays the first onto the second.
    pub fn close(&self) -> Affine {
        Affine::rotate_about(-self.flat.angle, self.flat.tip)
    }

    /// Does the edge have to stay as long as it is at this place? The hem may be evened out freely.
    fn join(&self, place: f64) -> Join {
        let place = place.rem_euclid(self.whole);
        let within = |r: Role| {
            let [a, b] = self.role(r);
            (a..=b).contains(&place)
        };
        if within(Role::Hem) { Join::Even } else { Join::Kept }
    }

    /// The edge from one place on to another moved by `by`, evened out where darts were closed. It goes on as `last` says.
    pub fn bits(&self, from: f64, to: f64, by: Affine, last: Join) -> Res<Vec<Bit>> {
        let (a, b) = (self.flat.along(from, false), self.flat.along(to, true));
        if b < a - 1e-6 {
            return Err(NO_ROOM.into());
        }
        let mut cuts = vec![a];
        cuts.extend(self.flat.joints.iter().copied().filter(|c| (a + 1e-6..b - 1e-6).contains(c)));
        cuts.push(b);
        let mut out = vec![];
        for w in cuts.windows(2) {
            let [x, y] = w else { continue };
            let line = crate::lay_on::run::part(&self.flat.edge, *x, *y).ok_or(NO_ROOM)?;
            let join = if (y - b).abs() < 1e-9 { last } else { self.join(self.at + y) };
            out.push(Bit::new(line.turned(by), join));
        }
        Ok(out)
    }

    /// How the edge goes on at a place where it turned about a point of it.
    pub fn join_at(&self, place: f64) -> Join {
        self.join(place)
    }

    /// How the edges at the opening go on when it is closed.
    pub fn closed(&self) -> Join {
        let corner = self.begins.iter().any(|b| (b - self.at).abs() < 1e-5);
        if corner { Join::On } else { self.join(self.at) }
    }

    /// The bits of the edge on the other side of the opening from `from` on: up to it, moved by `one`, and from
    /// it on to `to`, moved by `two`.
    pub fn around(&self, from: f64, to: f64, one: Affine, two: Affine) -> Res<Vec<Bit>> {
        let mut out = self.bits(from, self.at, one, self.closed())?;
        out.extend(self.bits(self.at, to, two, Join::On)?);
        Ok(out)
    }

    /// The place on the edge nearest to `p`.
    pub fn place(&self, p: Point) -> f64 {
        (self.at + far_along(&self.flat.edge, p)).rem_euclid(self.whole)
    }

    pub fn length(&self) -> f64 {
        long(&self.flat.edge)
    }
}

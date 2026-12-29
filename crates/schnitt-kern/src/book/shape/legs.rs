//! A piece seen from its hem: the seams that run down to it, and new ones in their place.

use kurbo::{Affine, Point, Vec2};

use super::torso::waist_of;
use crate::book::arms::walk::{CURVE, Edge, SIDE, Stretch};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res, replaced_segments};
use crate::book::{Change, NO_ROOM, Taken, Work};
use crate::lay_on::run::{arrives, at, between, chain, close, curve, cut, end, leaves, long, pulled, pulled_at_start, start, straight};
use crate::shape::{Line, backwards};

/// A hem that bows off a straight line by no more than this share of its length is drawn anew as one curve.
const FLAT: f64 = 0.09;
/// The seams of a piece don't run down to the hem when they lie flatter than this (the sine).
const STEEP: f64 = 0.5;

/// An outline as it hangs.
pub struct View {
    line: Line,
    down: Vec2,
}

/// A piece with its seams, as it hangs.
pub struct Hung<'a> {
    pub base: Base<'a>,
    pub view: View,
}

/// A seam from its upper end down to the hem.
#[derive(Clone, Debug)]
pub struct Leg {
    pub line: Line,
    /// Its points on the outline, in the outline's order.
    ends: [usize; 2],
    /// It runs against the outline.
    back: bool,
    /// Which way is out of the piece, along the hem.
    pub out: Vec2,
    pub hem: Hem,
}

/// The hem beside a seam, in the outline's order.
#[derive(Clone, Debug)]
pub struct Hem {
    pub line: Line,
    ends: [usize; 2],
}

impl<'a> Hung<'a> {
    pub fn of(w: &Work<'a>, piece: usize) -> Res<Self> {
        let base = Base::new(w, piece, &[])?;
        let down = -base.given.up.map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
        Ok(Self { view: View { line: base.piece.outline.clone(), down }, base })
    }

    /// The number of the seam that was clicked, in the outline with its drawn darts cut out.
    pub fn seam(&self, t: &Taken) -> Res<usize> {
        let line = &self.base.given.piece.outline;
        let p = seam_of(t, self.base.given).map_or(t.at, |s| crate::measure::place_on(line, &s, 0.5 * s.length));
        Edge::of(&self.view.line).at(p).ok_or_else(|| NO_ROOM.into())
    }

    /// The change with new legs and hems in place of the old ones.
    pub fn change(&self, new: &[(&Leg, Line)], hems: &[(&Hem, Line)]) -> Change {
        let outline = self.view.patched(new, hems);
        Change {
            piece: self.base.index,
            segments: replaced_segments(&outline, &self.base.given.piece.outline),
            inner: Some(self.base.inner(&outline)),
            outline: Some(outline),
            ..Change::default()
        }
    }
}

impl View {
    fn run(&self, e: &Edge<'_>, s: Stretch) -> Option<(Line, [usize; 2])> {
        let ends = [e.at.all.get(s.first)?.from, e.at.all.get(s.last)?.to];
        Some((between(&self.line, ends[0], ends[1]), ends))
    }

    /// The number of the first seam of a hem.
    pub fn first(&self, h: &Hem) -> Res<usize> {
        Edge::of(&self.line).at.all.iter().position(|s| s.from == h.ends[0]).ok_or_else(|| NO_ROOM.into())
    }

    fn leg_from(&self, e: &Edge<'_>, s: Stretch, after: bool) -> Option<Leg> {
        let (run, ends) = self.run(e, s)?;
        let line = if after { run } else { backwards(&run) };
        let (hem, at) = self.run(e, e.whole(s.beside(after), CURVE))?;
        // The hem goes off to the inside.
        let out = if after { -leaves(&hem) } else { arrives(&hem) };
        Some(Leg { line, ends, back: !after, out, hem: Hem { line: hem, ends: at } })
    }

    /// The seam `i` down to the hem.
    pub fn leg(&self, i: usize) -> Res<Leg> {
        let e = Edge::of(&self.line);
        let s = e.whole(i, SIDE);
        let (run, _) = self.run(&e, s).ok_or(NO_ROOM)?;
        let fall = (end(&run) - start(&run)).normalize().dot(self.down);
        if fall.is_nan() || fall.abs() <= STEEP {
            return Err("Click seams that run down to the hem, and check which way is up on the piece".into());
        }
        self.leg_from(&e, s, fall > 0.0).ok_or_else(|| NO_ROOM.into())
    }

    /// The two seams that run down to the hem `i`, in the outline's order.
    pub fn beside_hem(&self, i: usize) -> Res<[Leg; 2]> {
        let e = Edge::of(&self.line);
        let s = e.whole(i, CURVE);
        let leg = |after: bool| {
            let next = e.whole(s.beside(after), SIDE);
            self.leg_from(&e, next, !after).filter(|l| l.steep(self.down))
        };
        leg(false).zip(leg(true)).map(|(a, b)| [a, b]).ok_or_else(|| "Click the hem: a seam has to run up at both of its ends".into())
    }

    /// The edge above the upper end of a seam, in the outline's order.
    pub fn above(&self, l: &Leg) -> Res<Hem> {
        let e = Edge::of(&self.line);
        let at = l.ends[usize::from(l.back)];
        let i = e.at.all.iter().position(|s| if l.back { s.from == at } else { s.to == at }).ok_or(NO_ROOM)?;
        let (line, ends) = self.run(&e, e.whole(i, CURVE)).ok_or(NO_ROOM)?;
        Ok(Hem { line, ends })
    }

    /// The outline with new legs and hems in place of the old ones.
    fn patched(&self, new: &[(&Leg, Line)], hems: &[(&Hem, Line)]) -> Line {
        let legs = new.iter().map(|(l, line)| (l.ends, if l.back { backwards(line) } else { line.clone() }));
        let mut edits: Vec<([usize; 2], Line)> = legs.chain(hems.iter().map(|(h, l)| (h.ends, l.clone()))).collect();
        edits.sort_by_key(|e| e.0[0]);
        let mut runs: Vec<Line> = vec![];
        for (k, (ends, line)) in edits.iter().enumerate() {
            runs.push(line.clone());
            let next = edits.get((k + 1) % edits.len()).map_or(ends[0], |e| e.0[0]);
            if next != ends[1] {
                runs.push(between(&self.line, ends[1], next));
            }
        }
        close(&runs.iter().collect::<Vec<_>>())
    }
}

impl Hem {
    pub fn same(&self, other: &Self) -> bool {
        self.ends == other.ends
    }
}

impl Leg {
    fn steep(&self, down: Vec2) -> bool {
        (end(&self.line) - start(&self.line)).normalize().dot(down) > STEEP
    }

    /// Is this the same seam?
    pub fn same(&self, other: &Self) -> bool {
        self.ends == other.ends
    }

    /// How far above the hem, along the seam, the waist is: the place where the seam comes in most.
    pub fn waist(&self) -> Option<f64> {
        let down = Vec2::new(-self.out.y, self.out.x);
        let down = if down.dot(end(&self.line) - start(&self.line)) < 0.0 { -down } else { down };
        let to = Affine::new([self.out.x, down.x, self.out.y, down.y, 0.0, 0.0]);
        let line = self.line.turned(to);
        waist_of(&line).map(|p| long(&line) - crate::lay_on::run::far_along(&line, p))
    }

    /// The seam with its hem end `by` farther out, from the place `cm` above the hem on; as long as it was. Below
    /// that place it is `flat`, one straight line, or keeps its shape.
    pub fn leaned(&self, cm: f64, by: f64, flat: bool) -> Res<Line> {
        let whole = long(&self.line);
        if cm < 3.0 || cm > whole + 1e-6 {
            return Err("The seam has to begin to change on itself, at least 3 cm above the hem".into());
        }
        let [head, tail] = cut(&self.line, (whole - cm).max(0.0)).ok_or(NO_ROOM)?;
        let (z, old) = (start(&tail), end(&tail));
        let v = old + self.out * by - z;
        let made = if flat {
            straight(z, z + v.normalize() * cm)
        } else {
            let was = old - z;
            tail.turned(Affine::rotate_about(was.cross(v).atan2(was.dot(v)), z))
        };
        Ok(if long(&head) < 1e-6 { made } else { chain(&[&head, &made]) })
    }

    /// The seam led on by `by` in the direction it has at the hem, or cut off there.
    pub fn led(&self, by: f64) -> Res<Line> {
        led(&self.line, by)
    }

    /// Does the hem follow the seam in the outline's order?
    pub fn before_hem(&self) -> bool {
        !self.back
    }
}

/// A line longer at its end by `by`, or shorter.
pub fn led(line: &Line, by: f64) -> Res<Line> {
    let (p, whole) = (end(line), long(line));
    if by <= 0.0 {
        return Ok(cut(line, whole + by).filter(|_| whole + by > 1.0).ok_or("The seam is too short for that")?[0].clone());
    }
    let on = straight(p, p + arrives(line) * by);
    let flat = whole - start(line).distance(p) < 1e-6;
    Ok(if flat { straight(start(line), end(&on)) } else { chain(&[line, &on]) })
}

/// A hem between two seams, each new one given by its lower end; the hem is square to it there, or as it was
/// where the seam gives no direction. Order and direction are those of the outline.
pub fn hem_between(old: &Line, first: Option<(Point, Option<Vec2>)>, last: Option<(Point, Option<Vec2>)>) -> Line {
    let (p, q) = (start(old), end(old));
    let (a, b) = (first.map_or(p, |f| f.0), last.map_or(q, |l| l.0));
    let chord = (q - p).normalize();
    let bow = (1..12).filter_map(|k| at(old, long(old) * f64::from(k) / 12.0)).map(|m| chord.cross(m - p).abs()).fold(0.0, f64::max);
    if bow > FLAT * p.distance(q) {
        return pulled(&pulled_at_start(old, a - p), b - q);
    }
    let square = |v: Vec2| {
        let n = Vec2::new(-v.y, v.x).normalize();
        if n.dot(chord) < 0.0 { -n } else { n }
    };
    let out = first.and_then(|f| f.1).map_or_else(|| leaves(old), square);
    let into = last.and_then(|l| l.1).map_or_else(|| arrives(old), square);
    if bow < 0.05 && first.is_none_or(|f| f.1.is_some()) && last.is_none_or(|l| l.1.is_some()) {
        // Straight where it was, and an arc at each seam that changed.
        let room = p.distance(q) / if first.is_some() && last.is_some() { 2.0 } else { 1.0 };
        let arc = |at: Point, corner: Point, inward: Vec2, way: Vec2| {
            let turn = way.cross(inward);
            let far = (corner - at).cross(inward) / turn;
            let meet = at + way * far;
            let foot = meet + inward * far;
            ((0.005..1.0).contains(&turn.abs()) && far > 0.0 && (foot - corner).dot(inward) > 0.0 && (foot - corner).dot(inward) < room)
                .then_some(foot)
        };
        let head = first.map(|_| arc(a, p, chord, out));
        let tail = last.map(|_| arc(b, q, -chord, -into));
        if head != Some(None) && tail != Some(None) {
            let (f, g) = (head.flatten().unwrap_or(p), tail.flatten().unwrap_or(q));
            let ends = [head.map(|_| curve(a, out, f, chord)), Some(straight(f, g)), tail.map(|_| curve(g, chord, b, into))];
            return chain(&ends.iter().flatten().filter(|l| long(l) > 1e-6).collect::<Vec<_>>());
        }
    }
    let v = (b - a).normalize();
    if v.cross(out).abs() < 0.004 && v.cross(into).abs() < 0.004 { straight(a, b) } else { curve(a, out, b, into) }
}

/// `outline` with the seam that ends at `foot` on the hem straight out to `by` more there, from the place `waist`
/// on it or 20 cm above the hem on; and where it ends then. `down` is the way down.
pub fn wider(outline: &Line, down: Vec2, foot: Point, waist: Option<Point>, by: f64) -> Res<(Line, Point)> {
    let view = View { line: outline.clone(), down };
    let e = Edge::of(outline);
    let legs = e.at.all.iter().enumerate().filter(|(_, s)| s.start.distance(foot) < 1e-4 || s.end.distance(foot) < 1e-4);
    let leg = legs.filter_map(|(i, _)| view.leg(i).ok()).find(|l| end(&l.line).distance(foot) < 1e-4);
    let leg = leg.ok_or("The seam doesn't end at the hem: it can't get wider there")?;
    let cm = waist.map_or(20.0, |p| long(&leg.line) - crate::lay_on::run::far_along(&leg.line, p));
    let line = leg.leaned(cm.min(long(&leg.line)), by, true)?;
    let to = end(&line);
    let at = Some((to, Some(arrives(&line))));
    let hem = if leg.before_hem() { hem_between(&leg.hem.line, at, None) } else { hem_between(&leg.hem.line, None, at) };
    Ok((view.patched(&[(&leg, line)], &[(&leg.hem, hem)]), to))
}

//! Where the corners of the pieces around the body go by the table, and what leads the lines between them.

use kurbo::{Point, Vec2};

use super::super::GradeError;
use super::super::anatomy::{Anatomy, DartPoints, Hand, at, cross};
use super::Sheet;
use super::chain::{Link, Role};
use super::goals::Goals;
use super::ground::{Ground, LEVEL};
use super::shoulder::{APART, NOTCH, Shoulder};
use super::warp::{Smooth, Way, warped};
use crate::measure::{Seam, seam_line, segment_length};
use crate::shape::{Line, Place};

/// What a stretch of the outline is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stretch {
    Shoulder,
    Neck,
    Armhole,
    Yoke,
    Side(Hand),
    Hem,
    Leg,
}

/// A piece on its way.
struct Look<'a> {
    link: &'a Link,
    part: &'a Anatomy,
    line: &'a Line,
    front: bool,
    shoulder: &'a Shoulder,
    /// What each segment is.
    kinds: Vec<Stretch>,
}

impl Sheet<'_> {
    /// Move all pieces around the body, and the yokes. Returns which these are.
    pub fn body(&self, new: &mut [Line]) -> Result<Vec<usize>, GradeError> {
        let back = self.shoulder(false, None).ok_or(GradeError::NoShoulder)?;
        let front = self.shoulder(true, Some(back.end.y)).ok_or(GradeError::NoShoulder)?;
        // An edge below a missing yoke may have been taken for one.
        if !back.pairs(&front) {
            return Err(GradeError::NoShoulder);
        }
        let of = |i: usize| if self.chain.is_front(i) { &front } else { &back };
        let mut out = vec![];
        for link in &self.chain.links {
            if let (Some(l), Some(part)) = (new.get_mut(link.piece), self.plan.parts.get(link.piece)) {
                *l = self.piece(link, part, of(link.piece));
                out.push(link.piece);
            }
        }
        for y in &self.plan.yokes {
            if let Some(l) = new.get_mut(y.piece) {
                *l = self.yoke(y, of(y.on.0));
                out.push(y.piece);
            }
        }
        if out.is_empty() { Err(GradeError::NoBody) } else { Ok(out) }
    }

    fn piece(&self, link: &Link, part: &Anatomy, shoulder: &Shoulder) -> Line {
        let (line, front) = (self.line(link.piece), self.chain.is_front(link.piece));
        let look = Look { link, part, line, front, shoulder, kinds: self.kinds(link, part, shoulder) };
        let mut to = Goals::new(line.nodes.len());
        for (k, v) in shoulder.moves(link.piece, line) {
            to.offer(k, v);
        }
        self.yoke_seam(&look, &mut to);
        let tops = Hand::BOTH.map(|h| self.top(&look, h, &to));
        let ground = self.ground_of(link, part, tops);
        for (d, dart) in part.darts.iter().enumerate() {
            let pocket = Hand::BOTH.into_iter().find(|h| self.pocket(link, *h, part) == Some(d));
            match pocket {
                Some(hand) => self.pocket_cut(&look, dart, &ground, hand, &mut to),
                None => self.dart(&look, dart, &ground, &mut to),
            }
        }
        for (hand, top) in Hand::BOTH.into_iter().zip(tops) {
            if let Some((high, low)) = part.ends(hand) {
                let centre = matches!(link.role(hand), Role::Edge | Role::Centre);
                let above = at(line, high).y < self.chain.levels(link.piece).0 - LEVEL;
                to.offer(high, if centre || above { top } else { ground.side(hand, at(line, high).y) });
                to.offer(low, ground.side(hand, at(line, low).y));
            }
        }
        let n = line.nodes.len().max(1);
        let kind = |k: usize| look.kinds.get(k % n).copied();
        for k in 0..line.nodes.len() {
            let v = match (kind(k + n - 1), kind(k)) {
                (Some(Stretch::Side(h)), _) | (_, Some(Stretch::Side(h))) => ground.side(h, at(line, k).y),
                (Some(Stretch::Armhole), _) | (_, Some(Stretch::Armhole)) => self.hole(&look, k),
                (Some(Stretch::Neck), Some(Stretch::Neck)) => to.between(line, k),
                _ => ground.at(at(line, k)),
            };
            to.offer(k, v);
        }
        let (ahead, goal) = (link.forward(), to.placed(link.forward()));
        let placed = move |v: Vec2| Vec2::new(ahead * v.x, -v.y);
        let ground = &ground;
        let way = |s: &Seam| -> Way<'_> {
            let ends = (goal.get(s.from).copied().unwrap_or_default(), goal.get(s.to).copied().unwrap_or_default());
            match kind(s.from) {
                Some(Stretch::Neck) => axes(line, s, ends),
                Some(Stretch::Armhole) => self.along_armhole(&look, s, ends, &placed),
                Some(Stretch::Side(h)) => Box::new(move |p, _| placed(ground.side(h, p.y))),
                Some(Stretch::Hem) => Box::new(move |p, _| placed(ground.at(p))),
                _ => Box::new(|_, _| Vec2::ZERO),
            }
        };
        warped(line, &goal, &way)
    }

    /// What each segment of the piece is. A shoulder has the neck on one side and the armhole on the other.
    fn kinds(&self, link: &Link, part: &Anatomy, shoulder: &Shoulder) -> Vec<Stretch> {
        let mut out = vec![Stretch::Leg; self.line(link.piece).nodes.len()];
        let mut mark = |list: &[usize], kind: Stretch| {
            for s in part.segs(list) {
                out.iter_mut().skip(s).take(1).for_each(|k| *k = kind);
            }
        };
        Hand::BOTH.into_iter().for_each(|h| mark(part.side(h), Stretch::Side(h)));
        mark(&part.hem, Stretch::Hem);
        let own = shoulder.segs(link.piece);
        let yoke = self.plan.yokes.iter().find(|y| y.on.0 == link.piece).map(|y| y.edge);
        let is_shoulder = |e: &usize| part.edges.get(*e).is_some_and(|e| e.segs.iter().any(|s| own.contains(s)));
        let split = part.top.iter().position(|e| is_shoulder(e) || Some(*e) == yoke);
        let centre_left = link.inner(self.chain.is_front(link.piece)) == Hand::Left;
        for (k, e) in part.top.iter().enumerate() {
            let kind = match split {
                _ if is_shoulder(e) => Stretch::Shoulder,
                _ if Some(*e) == yoke => Stretch::Yoke,
                Some(s) if (k < s) == centre_left => Stretch::Neck,
                _ => Stretch::Armhole,
            };
            mark(&[*e], kind);
        }
        out
    }

    /// How point `k` moves by its height on the armhole.
    fn hole(&self, look: &Look<'_>, k: usize) -> Vec2 {
        self.armhole(look.front, look.shoulder, at(look.line, k).y - self.chain.levels(look.link.piece).0)
    }

    /// The seam of a piece below a yoke.
    fn yoke_seam(&self, look: &Look<'_>, to: &mut Goals) {
        let j = &self.jumps;
        let edge = self.plan.yokes.iter().find(|y| y.on.0 == look.link.piece).and_then(|y| look.part.edges.get(y.edge));
        let Some(e) = edge else { return };
        let (centre, hole) = if look.link.inner(look.front) == Hand::Left { (e.from, e.to) } else { (e.to, e.from) };
        let (ahead, out) = if look.front { (j.centre[0], -j.notch) } else { (0.0, j.back_notch[0]) };
        to.offer(centre, Vec2::new(ahead, j.yoke_up) * self.count);
        to.offer(hole, Vec2::new(out, j.yoke_up) * self.count);
    }

    /// How the upper end of a side moves.
    fn top(&self, look: &Look<'_>, hand: Hand, to: &Goals) -> Vec2 {
        let (j, Some((k, _))) = (&self.jumps, look.part.ends(hand)) else { return Vec2::ZERO };
        if let Some(v) = to.get(k) {
            return v;
        }
        let [ahead, up] = j.centre;
        match look.link.role(hand) {
            Role::Edge => Vec2::new(ahead, up) * self.count,
            Role::Centre => Vec2::new(0.0, self.times(j.back_neck[1])),
            Role::PanelFront => Vec2::ZERO,
            Role::PanelBack => Vec2::new(-self.times(j.panel), self.hole(look, k).y),
            _ => self.hole(look, k),
        }
    }

    /// A pocket that is cut in from the side: its lower edge stays, so that the dart closed there gets wider.
    fn pocket_cut(&self, look: &Look<'_>, dart: &DartPoints, ground: &Ground<'_>, hand: Hand, to: &mut Goals) {
        let y = |k: usize| at(look.line, k).y;
        let [a, b] = dart.mouth;
        let (high, low) = if y(a) < y(b) { (a, b) } else { (b, a) };
        to.put(high, Vec2::new(ground.side(hand, y(high)).x, self.times(self.jumps.pocket_up)));
        to.put(low, Vec2::new(ground.side(hand, y(low)).x, 0.0));
        to.put(dart.tip, Vec2::new(ground.dart.x, 0.0));
    }

    /// A dart keeps its width; its tip goes as the table says, or with the height it lies at.
    fn dart(&self, look: &Look<'_>, dart: &DartPoints, ground: &Ground<'_>, to: &mut Goals) {
        let (line, part) = (look.line, look.part);
        let (under, waist) = self.chain.levels(look.link.piece);
        let n = line.nodes.len().max(1);
        let [a, b] = dart.mouth;
        let middle = at(line, a).midpoint(at(line, b));
        let ends = |h: &Hand| part.side(*h).iter().filter_map(|e| part.edges.get(*e)).any(|e| e.from == b || e.to == a);
        let outer = look.link.inner(look.front).other();
        let mouth = match (to.get(a), to.get(b), Hand::BOTH.into_iter().find(ends)) {
            (Some(v), Some(w), _) => v.lerp(w, 0.5),
            (.., Some(hand)) => ground.side(hand, middle.y),
            _ if middle.y > waist => Vec2::new(ground.dart.x, ground.at(middle).y),
            _ => self.hole(look, a),
        };
        to.put(a, mouth);
        to.put(b, mouth);
        for k in dart.legs.iter().flatten().map(|s| (s + 1) % n) {
            let up = match () {
                () if k != dart.tip => ground.side(outer, at(line, k).y).y,
                () if middle.y > waist && at(line, k).y < waist => ground.dart.y,
                () if middle.y < under => 0.5 * mouth.y,
                () => ground.side(outer, at(line, k).y).y,
            };
            to.offer(k, Vec2::new(ground.dart.x, up));
        }
    }

    /// Along the armhole: across by how far along a point is, up by how high it lies.
    fn along_armhole<'b>(&self, look: &Look<'_>, s: &Seam, ends: (Vec2, Vec2), placed: &dyn Fn(Vec2) -> Vec2) -> Way<'b> {
        let line = look.line;
        let (a, b) = (at(line, s.from).y, at(line, s.to).y);
        let deep = -NOTCH * self.chain.depth;
        let level = self.chain.levels(look.link.piece).0 + deep;
        let inner = (level - a) * (level - b) < 0.0 && self.chain.panel != Some(look.link.piece);
        let along = crossing(line, s, level).filter(|_| inner);
        let notch = placed(self.armhole(look.front, look.shoulder, deep));
        let list = |a: (f64, f64), b: (f64, f64), m: Option<(f64, f64)>| [Some(a), Some(b), m].into_iter().flatten().collect::<Vec<_>>();
        let across = Smooth::new(&list((0.0, ends.0.x), (s.length, ends.1.x), along.map(|l| (l, notch.x))), APART);
        let down = Smooth::new(&list((a, ends.0.y), (b, ends.1.y), along.map(|_| (level, notch.y))), APART);
        Box::new(move |p, l| Vec2::new(across.value(l), down.value(p.y)))
    }
}

/// Across by how far across a point is, down by how far down: what is upright or level stays so.
pub(super) fn axes<'a>(line: &Line, s: &Seam, (from, to): (Vec2, Vec2)) -> Way<'a> {
    let (a, b) = (at(line, s.from), at(line, s.to));
    let v = b - a;
    let long = s.length.max(1e-9);
    let (level, upright) = (v.y.abs() < 0.1 * long, v.x.abs() < 0.1 * long);
    Box::new(move |p: Point, along| {
        let t = along / long;
        let x = if upright { t } else { ((p.x - a.x) / v.x).clamp(-0.5, 1.5) };
        let y = if level { t } else { ((p.y - a.y) / v.y).clamp(-0.5, 1.5) };
        Vec2::new(from.x + (to.x - from.x) * x, from.y + (to.y - from.y) * y)
    })
}

/// How far along the seam it first crosses the height `y`.
fn crossing(line: &Line, s: &Seam, y: f64) -> Option<f64> {
    let own = seam_line(line, s);
    let k = own.iter_segments().position(|c| (c.p0.y - y) * (c.p3.y - y) <= 0.0)?;
    let c = cross(&own, &[k], y).filter(|c| !c.end)?;
    let p = kurbo::ParamCurve::eval(&own.segment(k)?, c.t);
    let before: f64 = (0..k).map(|k| segment_length(&own, k)).sum();
    Some(before + own.into_segment(&Place { seg: k, t: c.t, p, distance: 0.0 }))
}

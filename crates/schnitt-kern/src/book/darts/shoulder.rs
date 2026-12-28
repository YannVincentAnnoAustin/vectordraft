//! The shoulder yoke: front and back are cut off below the shoulder and become one piece there.

use kurbo::{Affine, Point, Vec2};

use super::super::clicks::seam_of;
use super::super::{Drawn, Outcome, Part, Unit, Work};
use super::shared::{Base, Closing, REACH, Res, kept, length_on, on_cloth, said, stays};
use super::yoke::evened;
use crate::closed::{Join, OpenDart, Side, joined, open_darts};
use crate::measure::{Seam, length, seam_line, seams};
use crate::shape::{Line, Node, Piece, crosses_itself, inside};
use crate::split::{split, trimmed};

const DEPTH: &str = "The yoke is too deep or too low for this piece";

/// A shoulder with the piece it is on, its dart closed.
pub struct Shoulder<'a> {
    pub base: Base<'a>,
    pub closing: Option<Closing>,
    /// The closed piece.
    pub outline: Line,
    /// The shoulder on it, from the neck to the armhole, and the seam beyond the neck: the centre.
    pub line: Line,
    centre: Line,
    deep: Option<Deep>,
}

/// A dart that ends within the yoke, led on to `tip` on the yoke's seam.
struct Deep {
    dart: OpenDart,
    tip: Point,
    /// Turns the part at the armhole so that the longer dart is closed.
    by: Affine,
}

/// The seams beside `s`: the one that ends where it starts, and the one that starts where it ends.
fn beside(all: &[Seam], s: &Seam) -> Option<[Seam; 2]> {
    Some([*all.iter().find(|x| x.to == s.from)?, *all.iter().find(|x| x.from == s.to)?])
}

/// The seam of `base` that was clicked, once the darts in it are closed. Which end is at the neck tell the
/// edges beside it: the neck is shorter than the armhole.
pub fn shoulder<'a>(w: &Work<'a>, ask: usize) -> Res<Shoulder<'a>> {
    let (t, given) = w.taken(ask).ok_or(super::super::NO_ROOM)?;
    let s = seam_of(t, given).ok_or(super::super::NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let mut own: Vec<OpenDart> = vec![];
    let all = open_darts(&base.piece.outline);
    // A dart at an end of the seam lies in it, and so does one at the end of what lies beyond.
    let mut ends = vec![s.start, s.end];
    while let Some(d) = all.iter().find(|d| !own.contains(d) && d.ends.iter().any(|e| ends.iter().any(|p| p.distance(*e) < 0.05))) {
        own.push(*d);
        for x in seams(&base.piece.outline) {
            for (a, b) in [(x.start, x.end), (x.end, x.start)] {
                if d.ends.iter().any(|e| e.distance(a) < 0.05) && b.distance(d.tip) > 0.05 && x.length < 25.0 {
                    ends.push(b);
                }
            }
        }
        // Beyond the shoulder begins another edge.
        ends.truncate(6);
    }
    let closing = if own.is_empty() { None } else { Some(Closing::plan(&base.piece, &own, None)?) };
    let outline = closing.as_ref().map_or_else(|| base.piece.outline.clone(), |c| c.closed.piece.outline.clone());
    let there = |p: Point| closing.as_ref().map_or(p, |c| c.closed.to_closed(p));
    let middle = there(crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length));
    let mut outline = outline;
    // The closed dart leaves a point in the shoulder that is no corner.
    let on = outline.nearest(middle).ok_or(super::super::NO_ROOM)?;
    let (from, to) = straight_run(&outline, on.seg, &own.iter().map(|d| there(d.ends[0])).collect::<Vec<_>>());
    outline.start_at(from);
    let n = outline.nodes.len();
    let to = (to + n - from) % n;
    let run = |a: usize, b: usize| Line { nodes: outline.nodes.get(a..=b).unwrap_or(&[]).to_vec(), closed: false };
    let line = run(0, to);
    let (all, now) = (seams(&outline), Seam { from: 0, to, start: Point::ZERO, end: Point::ZERO, length: 0.0 });
    let [before, after] = beside(&all, &now).ok_or("This seam has no edges beside it")?;
    let (line, neck, back) = if before.length <= after.length { (line, before, true) } else { (crate::shape::backwards(&line), after, false) };
    let next = beside(&all, &neck).ok_or("This seam has no edges beside it")?;
    let centre = if back { crate::shape::backwards(&seam_line(&outline, &next[0])) } else { seam_line(&outline, &next[1]) };
    Ok(Shoulder { base, closing, outline, line, centre, deep: None })
}

/// The points between which the edge that segment `seg` is on runs, over the places `closed` where darts were.
fn straight_run(outline: &Line, seg: usize, closed: &[Point]) -> (usize, usize) {
    let n = outline.nodes.len();
    let ends =
        |i: usize| crate::measure::is_corner(outline, i) && outline.nodes.get(i).is_some_and(|k| closed.iter().all(|c| c.distance(k.p) > 0.06));
    let from = (0..n).map(|k| (seg + n - k) % n).find(|i| ends(*i)).unwrap_or(seg);
    let to = (1..=n).map(|k| (seg + k) % n).find(|i| ends(*i)).unwrap_or((seg + 1) % n);
    (from, to)
}

pub fn ends(line: &Line) -> Res<(Point, Point)> {
    line.nodes.first().zip(line.nodes.last()).map(|(a, b)| (a.p, b.p)).ok_or_else(|| super::super::NO_ROOM.into())
}

/// One of the pieces cut below the shoulder: the yoke as it lies closed, and the rest with its darts open.
struct Cut {
    yoke: Piece,
    rest: Line,
    seam: Line,
    /// How long the rest is there.
    low: f64,
}

impl Shoulder<'_> {
    /// Lead a dart that ends within the yoke on to the yoke's seam. That is the line through the two points
    /// that `level` gives for the end of the closed shoulder.
    fn deepen(&mut self, level: &dyn Fn(Point) -> [Point; 2]) -> Res<()> {
        let Some(c) = &self.closing else { return Ok(()) };
        let (neck, arm) = ends(&self.line)?;
        // Beyond the line, seen from the shoulder.
        let above = |[p, q]: [Point; 2], t: Point| (q - p).cross(t - p) * (q - p).cross(neck - p) > 0.0;
        let within: Vec<OpenDart> = c.darts().filter(|d| above(level(arm), c.closed.to_closed(d.tip))).copied().collect();
        let [d] = within.as_slice() else {
            return if within.is_empty() { Ok(()) } else { Err("More than one dart ends within the yoke".into()) };
        };
        if c.darts().count() > 1 {
            return Err("More than one dart begins at this shoulder: make them one first".into());
        }
        let open = c.closed.to_open(arm).ok_or(super::super::NO_ROOM)?;
        let axis = (d.tip - d.ends[0].midpoint(d.ends[1])).normalize();
        let [near, far] = if d.ends[0].distance(neck) < d.ends[1].distance(neck) { d.ends } else { [d.ends[1], d.ends[0]] };
        let turn = |t: Point| {
            let (v, w) = (far - t, near - t);
            Affine::rotate_about(v.cross(w).atan2(v.dot(w)), t)
        };
        let mut tip = d.tip;
        for _ in 0..60 {
            let [p, q] = level(turn(tip) * open);
            let v = q - p;
            tip = d.tip + axis * (v.cross(p - d.tip) / v.cross(axis));
        }
        if !tip.is_finite() || tip.distance(d.tip) > 15.0 {
            return Err(DEPTH.into());
        }
        let by = turn(tip);
        if let Some(n) = self.line.nodes.last_mut() {
            *n = Node::corner(by * open);
        }
        self.deep = Some(Deep { dart: *d, tip, by });
        Ok(())
    }

    /// Cut the open piece, whose dart ends on the seam, and close the dart on the yoke.
    fn cut_deep(&self, d: &Deep, line: &Line, lower: Option<&Line>) -> Res<Cut> {
        let outline = &self.base.piece.outline;
        let back = d.by.inverse();
        let open = |l: &Line| {
            let mut l = l.clone();
            let i = l.nodes.iter().position(|n| n.p.distance(d.tip) < 1e-6).ok_or(DEPTH)?;
            for (k, n) in l.nodes.iter_mut().enumerate().skip(i) {
                let turned = n.turned(back);
                *n = if k == i { Node { h_in: n.h_in, ..turned } } else { turned };
            }
            trimmed(outline, &l, REACH).ok_or_else(|| DEPTH.to_owned())
        };
        let halves = |l: &Line| {
            let [x, y] = split(&Piece { outline: outline.clone(), inner: vec![] }, &open(l)?, REACH).map_err(said)?.map(|h| h.piece.outline);
            let top = |h: &Line| h.nodes.iter().any(|n| n.p.distance(d.dart.tip) < 1e-6);
            Ok::<_, String>(if top(&x) { [x, y] } else { [y, x] })
        };
        let [mut top, mut rest] = halves(line)?;
        let mut low = length(&open(line)?);
        if let Some(l) = lower {
            rest = halves(l)?[1].clone();
            low = length(&open(l)?);
        }
        let find = |l: &Line, p: Point| l.nodes.iter().position(|n| n.p.distance(p) < 1e-6).ok_or(DEPTH);
        let first = find(&top, d.tip)?;
        top.start_at(first);
        let k = find(&top, d.dart.tip)?;
        let run = |a: usize, b: usize| top.nodes.get(a..b).unwrap_or(&[]).to_vec();
        let (mut a, mut b) = (run(1, k), run(k + 1, top.nodes.len()));
        let neck = ends(&self.line)?.0;
        let turned = if a.iter().any(|n| n.p.distance(neck) < 1e-6) { &mut b } else { &mut a };
        let area = |nodes: &[Node]| Line { nodes: std::iter::once(Node::corner(d.tip)).chain(nodes.iter().copied()).collect(), closed: true };
        let was = area(turned);
        turned.iter_mut().for_each(|n| *n = n.turned(d.by));
        let still = area(if a.iter().any(|n| n.p.distance(neck) < 1e-6) { &a } else { &b });
        let mut nodes = vec![Node::corner(d.tip)];
        nodes.extend(a);
        if let (Some(n), Some(m)) = (nodes.last_mut(), b.first()) {
            n.h_out = m.h_out;
            n.smooth = false;
        }
        nodes.extend(b.into_iter().skip(1));
        let own = &self.base.piece.inner;
        let inner = own.iter().flat_map(|l| on_cloth(l, &still)).chain(own.iter().flat_map(|l| on_cloth(l, &was)).map(|l| l.turned(d.by))).collect();
        let first = |l: &Line| l.nodes.iter().position(|n| n.p.distance(d.tip) < 1e-6).unwrap_or(0);
        // The seam on the closed yoke.
        let mut seam = open(line)?;
        let i = first(&seam);
        for n in seam.nodes.iter_mut().skip(i) {
            *n = n.turned(d.by);
        }
        Ok(Cut { yoke: Piece { outline: Line { nodes, closed: true }, inner }, rest, seam, low })
    }

    fn cut(&self, line: &Line, lower: Option<&Line>) -> Res<Cut> {
        if let Some(d) = &self.deep {
            return self.cut_deep(d, line, lower);
        }
        let apart = |l: &Line| {
            let l = trimmed(&self.outline, l, REACH).ok_or(DEPTH)?;
            let halves = split(&Piece { outline: self.outline.clone(), inner: vec![] }, &l, REACH).map_err(said)?;
            let (a, b) = ends(&self.line)?;
            let top = |h: &Line| [a, b].iter().all(|e| h.nodes.iter().any(|n| n.p.distance(*e) < 1e-6));
            let [x, y] = halves.map(|h| h.piece.outline);
            if top(&x) == top(&y) {
                Err("The yoke must run from the neck or the centre to the armhole".to_owned())
            } else {
                Ok((l, if top(&x) { [x, y] } else { [y, x] }))
            }
        };
        let (seam, [yoke, below]) = apart(line)?;
        let (below, low) = match lower {
            Some(l) => apart(l).map(|(l, h)| (h[1].clone(), length(&l)))?,
            None => (below, length(&seam)),
        };
        let inner = match &self.closing {
            Some(c) => c.closed.inner.iter().filter(|i| i.from.is_some()).flat_map(|i| on_cloth(&i.line, &yoke)).collect(),
            None => self.base.piece.inner.iter().flat_map(|l| on_cloth(l, &yoke)).collect(),
        };
        let rest = match &self.closing {
            Some(c) => c.open(&below)?.0,
            None => below,
        };
        Ok(Cut { yoke: Piece { outline: yoke, inner }, rest, seam, low })
    }
}

/// A long line through `p` and `q`, with a point at the tip of a dart that ends on it.
fn level(s: &Shoulder<'_>, [p, q]: [Point; 2]) -> Line {
    let mut nodes = vec![Node::corner(p), Node::corner(q)];
    if let Some(d) = &s.deep {
        nodes.insert(1, Node::corner(d.tip));
    }
    Line { nodes, closed: false }
}

/// The front cut parallel to its shoulder.
fn front_cut(s: &mut Shoulder<'_>, deep: f64) -> Res<Cut> {
    let (a, b) = ends(&s.line)?;
    let v = (b - a).normalize();
    let n = Vec2::new(-v.y, v.x);
    let sign = if inside(&s.outline.to_path(), a.midpoint(b) + n * 2.0) { 1.0 } else { -1.0 };
    let at = move |b: Point| {
        let v = (b - a).normalize();
        let down = Vec2::new(-v.y, v.x) * sign * deep;
        [a + down - v * 30.0, b + down + v * 30.0]
    };
    s.deepen(&at)?;
    let b = ends(&s.line)?.1;
    s.cut(&level(s, at(b)), None)
}

/// The back cut square to the centre, and the piece below it a little lower at the armhole.
fn back_cut(s: &mut Shoulder<'_>, deep: f64, drop: f64) -> Res<Cut> {
    let (top, low) = ends(&s.centre)?;
    let v = (low - top).normalize();
    let from = top + v * deep;
    let n = Vec2::new(-v.y, v.x);
    let way = if n.dot(ends(&s.line)?.1 - from) < 0.0 { -n } else { n };
    let two = [from - way * 2.0, from + way * 60.0];
    s.deepen(&|_| two)?;
    let line = level(s, two);
    if drop <= 0.0 {
        return s.cut(&line, None);
    }
    let one = s.cut(&line, None)?;
    let (a, b) = ends(&one.seam)?;
    let [inner, outer] = if a.distance(from) < b.distance(from) { [a, b] } else { [b, a] };
    let to = outer + v * drop;
    // Behind the tip of a dart that ends on the seam.
    let mid = s.deep.as_ref().map_or(inner, |d| d.tip);
    let mid = if mid.distance(inner) > 0.45 * outer.distance(inner) { mid } else { inner.lerp(outer, 0.45) };
    let far = to + (to - mid.lerp(outer, 0.45)).normalize() * 4.0;
    let mut nodes = vec![
        Node::corner(inner - way * 2.0),
        Node::new(mid, mid, mid.lerp(outer, 0.45)),
        Node::new(to, to - (far - to) * 0.7, to),
        Node::corner(far),
    ];
    if let Some(d) = s.deep.as_ref().filter(|d| d.tip != mid) {
        nodes.insert(1, Node::corner(d.tip));
    }
    s.cut(&line, Some(&Line { nodes, closed: false }))
}

/// Front and back yoke in one piece, laid together at the shoulder.
pub fn over_shoulder(w: &Work<'_>) -> Res<Outcome> {
    let (mut front, mut back) = (shoulder(w, 0)?, shoulder(w, 1)?);
    if front.base.index == back.base.index {
        return Err("Front and back must be two pieces".into());
    }
    let one = front_cut(&mut front, w.get("front"))?;
    let two = back_cut(&mut back, w.get("back"), w.get("drop"))?;
    let (mut made, by, longer) = lay_shoulders((&one.yoke, &front.line), (&two.yoke, &back.line))?;
    if w.on("round") {
        made.outline = evened(&made.outline, ends(&front.line)?.1, 1.0);
    }
    if crosses_itself(&made.outline) {
        return Err(super::super::NO_ROOM.into());
    }
    let mut out = Outcome::default();
    out.say("Shoulder of the front", length(&front.line), Unit::Cm);
    out.say("Shoulder of the back", length(&back.line), Unit::Cm);
    out.say("Yoke seam in front", length(&one.seam), Unit::Cm);
    out.say("Front below it", rest_long(&front, &one), Unit::Cm);
    out.say("Yoke seam behind", length(&two.seam), Unit::Cm);
    out.say("Back below it", two.low, Unit::Cm);
    let mut part = Part::new("Passe", made.outline);
    let (top, low) = ends(&back.centre)?;
    let v = low - top;
    part.grain = Some((super::super::clicks::within(&part.outline), (by * v.to_point() - by * Point::ZERO).normalize()));
    part.lines = made.inner.into_iter().map(kept).collect::<Vec<Drawn>>();
    (part.fold, part.count) = (true, 1);
    out.parts.push(part);
    for (s, cut, name) in [(&front, &one, "Vorderteil"), (&back, &two, "Rückenteil")] {
        out.parts.push(s.base.part(name, cut.rest.clone(), s.base.lines_on(&cut.rest), &stays));
    }
    if longer.abs() > 0.05 {
        out.notes.push("The shoulders are not equally long: the armhole of the yoke is evened out at the shoulder");
    }
    if front.deep.is_some() || back.deep.is_some() {
        out.notes.push("A shoulder dart that ends above the yoke's seam is led on to the seam and disappears there");
    }
    Ok(out)
}

/// How long the edge of the rest is along the yoke's seam.
fn rest_long(s: &Shoulder<'_>, cut: &Cut) -> f64 {
    if let Some(d) = &s.deep {
        return length_on(&cut.rest, &cut.seam, &|p| vec![p, d.by * p]);
    }
    let there = |p: Point| s.closing.as_ref().map_or_else(|| vec![p], |c| vec![c.closed.to_closed(p), p]);
    length_on(&cut.rest, &cut.seam, &there)
}

/// Two pieces laid together at their shoulders, with their neck ends on each other; how the second one moved,
/// and how much longer its shoulder is.
fn lay_shoulders(a: (&Piece, &Line), b: (&Piece, &Line)) -> Res<(Piece, Affine, f64)> {
    let ((p, q), (r, s)) = (ends(a.1)?, ends(b.1)?);
    let join = Join { a: Side { piece: 0, ends: [p, q] }, b: Side { piece: 1, ends: [r, s] }, slide: 0.0 };
    let laid = joined(&[a.0.clone(), b.0.clone()], &[join], 0.05).map_err(said)?;
    let second = laid.pieces.get(1).ok_or(super::super::NO_ROOM)?;
    Ok((laid.whole().map_err(said)?, second.by, second.longer))
}

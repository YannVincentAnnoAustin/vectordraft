//! What the functions on sleeves share: a sleeve read from any of its seams, and lines that are bent, drawn beside each
//! other and measured.

use kurbo::{Affine, Point, Vec2};

use super::super::found;
use super::super::set_in::{Arm, Runs};
use super::super::walk::{CURVE, Edge, bulge, origins};
use crate::book::{Change, Drawn, Inner, Look, NO_ROOM, Part, Taken, Work};
use crate::lay_on::run::{at, between, chain, close, cut, end, long, start, straight};
use crate::measure::seams;
use crate::shape::{Line, Node, backwards};

pub type Res<T> = Result<T, String>;

/// The sleeve in one piece, or the upper part of one with two seams, of which any seam was clicked for the ask `i`.
pub fn any(w: &Work<'_>, i: usize) -> Res<Arm> {
    const NONE: &str = "Click a sleeve: it needs a cap, a hem and a seam on either side";
    let (t, given) = w.taken(i).ok_or(NONE)?;
    let outline = &given.piece.outline;
    let e = Edge::of(outline);
    let mut best: Option<(f64, Arm)> = None;
    let mut why = None;
    for seam in 0..seams(outline).len() {
        let clicked = Taken { seam, ..t.clone() };
        let whole = found::sleeve(&[(clicked, given.clone())], None, None, w.on("swapped")).and_then(|s| Arm::of(&s));
        match whole.or_else(|e| Arm::over(t.piece, given, seam, w.on("swapped")).map_err(|_| e)) {
            Ok(arm) => {
                // The cap is rounder than any other seam.
                let cap = e.run(e.whole(seam, CURVE));
                let round = bulge(&cap, outline) / start(&cap).distance(end(&cap)).max(1e-6);
                if best.as_ref().is_none_or(|b| round > b.0 + 1e-9) {
                    best = Some((round, arm));
                }
            }
            Err(e) if seam == t.seam => why = Some(e),
            Err(_) => {}
        }
    }
    let half = why.filter(|w| w.contains("halves")).map(|_| "Use a sleeve in one piece, not the halves of one".to_owned());
    best.map(|b| b.1).ok_or_else(|| half.unwrap_or_else(|| NONE.into()))
}

/// From 0 to 1 without a corner at either end.
pub fn soft(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `line` with each of its places moved by what `by` tells for it, from how far along it is (cm).
pub fn bent(line: &Line, by: impl Fn(f64) -> Vec2) -> Line {
    const STEP: f64 = 1e-4;
    let mut far = 0.0;
    let whole = long(line);
    let n = line.nodes.len();
    let mut nodes: Vec<Node> = Vec::with_capacity(n);
    for (i, node) in line.nodes.iter().enumerate() {
        if i > 0 {
            far += crate::measure::segment_length(line, i - 1);
        }
        let p = node.p + by(far);
        // How fast the move grows before and after this place, which turns its handles.
        let growth = |a: f64, b: f64| if b - a > 0.5 * STEP { (by(b) - by(a)) / (b - a) } else { Vec2::ZERO };
        let (before, after) = (growth((far - STEP).max(0.0), far), growth(far, (far + STEP).min(whole)));
        let third = |to: Option<&Node>| to.map_or(Vec2::ZERO, |q| (q.p - node.p) / 3.0);
        let own = |h: Point, to: Option<&Node>| if h.distance(node.p) < 1e-9 { third(to) } else { h - node.p };
        let last = i.checked_sub(1).and_then(|k| line.nodes.get(k));
        let (a, b) = (own(node.h_in, last), own(node.h_out, line.nodes.get(i + 1)));
        let h_in = if last.is_some() { p + a - before * a.hypot() } else { p };
        let h_out = if i + 1 < n { p + b + after * b.hypot() } else { p };
        nodes.push(Node { p, h_in, h_out, ..*node });
    }
    Line { nodes, closed: false }
}

/// `line` with a node at each of these places (cm), so that what is done to it can begin and end there.
pub fn noded(line: &Line, places: &[f64]) -> Line {
    let whole = long(line);
    let mut all: Vec<f64> = places.iter().copied().filter(|p| *p > 0.05 && *p < whole - 0.05).collect();
    all.sort_by(f64::total_cmp);
    let mut parts = vec![];
    let (mut rest, mut done) = (line.clone(), 0.0);
    for p in all {
        if p - done < 0.05 {
            continue;
        }
        if let Some([a, b]) = cut(&rest, p - done) {
            parts.push(a);
            rest = b;
            done = p;
        }
    }
    parts.push(rest);
    chain(&parts.iter().collect::<Vec<_>>())
}

/// The part of an open line from `a` to `b` along it (cm); it runs the other way when `b` is the smaller one.
pub fn piece_of(line: &Line, a: f64, b: f64) -> Res<Line> {
    let [_, rest] = cut(line, a.min(b)).ok_or(NO_ROOM)?;
    let [part, _] = cut(&rest, (b - a).abs()).ok_or(NO_ROOM)?;
    Ok(if a > b { backwards(&part) } else { part })
}

pub fn on(line: &Line, cm: f64) -> Res<Point> {
    at(line, cm).ok_or_else(|| NO_ROOM.into())
}

/// Mirrored at the line through `a` and `b`.
pub fn mirror(a: Point, b: Point) -> Affine {
    let v = (b - a).normalize();
    let (c, s) = (v.x * v.x - v.y * v.y, 2.0 * v.x * v.y);
    Affine::translate(a.to_vec2()) * Affine::new([c, s, s, -c, 0.0, 0.0]) * Affine::translate(-a.to_vec2())
}

pub fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

/// A fold for sewing, and the arrow that tells which way it is laid.
pub const FOLD: &str = "Faltenbruch";
pub const INNER_FOLD: &str = "Innerer Faltenbruch";
pub const LAID: &str = "Anlegelinie";
const ARROW: &str = "Faltenpfeil";

/// An arrow from `a` to `b`.
pub fn arrow(a: Point, b: Point) -> Drawn {
    let v = b - a;
    let head = v.normalize() * (0.35 * v.hypot()).min(0.8);
    let side = Vec2::new(-head.y, head.x) * 0.5;
    drawn(Line::polyline([a, b, b - head + side, b, b - head - side]), ARROW, Look::Arrow)
}

/// For each segment of `outline` the segment of the old one: `kept` are the lines that carry something on, as (now, before);
/// what lies on none of them is new.
pub fn kept(outline: &Line, was: &Line, pairs: &[(&Line, &Line)]) -> Vec<Option<usize>> {
    let of = origins(outline, was, pairs);
    let lies = |i: usize| {
        let mid = outline.segment(i).map(|s| kurbo::ParamCurve::eval(&s, 0.5));
        mid.is_some_and(|p| pairs.iter().any(|(now, _)| now.nearest(p).is_some_and(|n| n.distance < 1e-3)))
    };
    of.into_iter().enumerate().map(|(i, s)| s.filter(|_| lies(i))).collect()
}

/// The inner lines that lie on the piece, where a line of the old piece ran over its edge.
pub fn trimmed(outline: &Line, inner: &[Inner]) -> Vec<Inner> {
    let area = outline.to_path();
    let one = |i: &Inner| {
        let parts = crate::cut::divide_at(&i.line, &crate::split::meetings(&i.line, outline));
        let divided = i.divided || parts.len() > 1;
        let on = |l: &Line| {
            at(l, 0.5 * long(l)).is_some_and(|p| crate::shape::inside(&area, p) || outline.nearest(p).is_some_and(|n| n.distance < 0.02))
        };
        parts.into_iter().filter(on).map(|line| Inner { line, from: i.from, divided }).collect::<Vec<_>>()
    };
    inner.iter().flat_map(one).collect()
}

/// The corner at node `i` of an open line made round, with `reach` of each side of it drawn anew.
pub fn eased_at(line: &Line, cm: f64, reach: f64) -> Line {
    let whole = long(line);
    let (a, b) = ((cm - reach).max(0.0), (cm + reach).min(whole));
    let made = (|| {
        let [first, rest] = cut(line, a)?;
        let [_, last] = cut(&rest, b - a)?;
        let arrives = if a > 0.0 { crate::lay_on::run::arrives(&first) } else { crate::lay_on::run::leaves(line) };
        let leaves = if b < whole { crate::lay_on::run::leaves(&last) } else { crate::lay_on::run::arrives(line) };
        Some(chain(&[&first, &crate::lay_on::run::curve(end(&first), arrives, start(&last), leaves), &last]))
    })();
    made.unwrap_or_else(|| line.clone())
}

/// A change of a piece that keeps everything that is not named here.
pub fn change(piece: usize, outline: Line, segments: Vec<Option<usize>>, inner: Vec<Inner>) -> Change {
    Change { piece, segments, inner: Some(inner), outline: Some(outline), ..Change::default() }
}

/// A new piece that hangs like the sleeve it is for.
pub fn hanging(mut part: Part, down: Vec2, count: usize) -> Part {
    part.count = count;
    part.grain = Some((crate::book::clicks::within(&part.outline), down));
    part
}

pub fn segment(a: Point, b: Point) -> Line {
    straight(a, b)
}

/// The nodes `i` to `k` of an open line.
pub fn nodes(line: &Line, i: usize, k: usize) -> Line {
    if i >= k {
        return Line { nodes: line.nodes.get(i).map(|n| Node::corner(n.p)).into_iter().collect(), closed: false };
    }
    between(&Line { closed: true, ..line.clone() }, i, k)
}

/// A seam, down from the underarm, with its hem end moved by `by` across, and up or down so far that it is `length` long.
pub fn seam_to(seam: &Line, by: Vec2, up: Vec2, length: f64) -> Res<Line> {
    let made = |drop: f64| crate::lay_on::run::pulled(seam, by - up * drop);
    let near = long(seam);
    let off = |d: f64| Some(long(&made(d)) - length);
    let start = length - near;
    let drop = crate::lay_on::run::solve(off, start, 0.25, [start - 0.4 * near, start + 0.4 * near]).ok_or(NO_ROOM)?;
    Ok(made(drop))
}

/// Both seams of the sleeve swing out by `out` at the hem (in when less than 0) and stay as long as they are; the hem goes
/// along with its ends.
pub fn swung(arm: &mut Arm, out: f64) -> Res<()> {
    let up = arm.up();
    let across = arm.to_back();
    let front = backwards(&arm.now.front);
    let f = seam_to(&front, -across * out, up, long(&front))?;
    let b = seam_to(&arm.now.back, across * out, up, long(&arm.now.back))?;
    let hem = &arm.now.hem;
    let (p, q) = (end(&b) - start(hem), end(&f) - end(hem));
    arm.now.hem = crate::lay_on::run::pulled_at_start(&crate::lay_on::run::pulled(hem, q), p);
    arm.now.back = b;
    arm.now.front = backwards(&f);
    Ok(())
}

/// The hem made `wide` by swinging both seams.
pub fn hem_to(arm: &mut Arm, wide: f64) -> Res<f64> {
    let was = arm.clone();
    let made = |out: f64| {
        let mut arm = was.clone();
        swung(&mut arm, out).ok()?;
        Some(arm)
    };
    let need = 0.5 * (wide - long(&was.now.hem));
    if need.abs() < 1e-9 {
        return Ok(0.0);
    }
    let off = |out: f64| made(out).map(|a| long(&a.now.hem) - wide);
    let out = crate::lay_on::run::solve(off, need, 0.25, [need - 8.0, need + 8.0]).ok_or(NO_ROOM)?;
    *arm = made(out).ok_or(NO_ROOM)?;
    Ok(out)
}

/// A dart in the hem with both legs equally long: from `a` to `b` (cm along it), `high` up into the sleeve.
pub fn dart(hem: &Line, a: f64, b: f64, high: f64, up: Vec2) -> Res<Line> {
    let (p, q) = (on(hem, a)?, on(hem, b)?);
    let v = q - p;
    let square = Vec2::new(-v.y, v.x).normalize();
    let tip = p.midpoint(q) + if square.dot(up) < 0.0 { -square } else { square } * high;
    Ok(Line::polyline([p, tip, q]))
}

/// The change that comes of a sleeve: whole, and with its inner lines only where there is cloth.
pub fn finished(arm: &mut Arm) -> Res<Change> {
    arm.sound()?;
    arm.inner = trimmed(&arm.now.outline(), &arm.inner);
    Ok(arm.change())
}

/// A straight line that bends by `off` in its middle.
pub fn bowed(a: Point, b: Point, off: Vec2) -> Line {
    let (p, q) = (a.lerp(b, 1.0 / 3.0) + off * (4.0 / 3.0), a.lerp(b, 2.0 / 3.0) + off * (4.0 / 3.0));
    Line { nodes: vec![Node::new(a, a, p), Node::new(b, q, b)], closed: false }
}

/// A sleeve in one piece; an elbow dart at its hem is left out.
pub fn whole(w: &Work<'_>, i: usize, out: &mut crate::book::Outcome) -> Res<Arm> {
    let mut arm = any(w, i)?;
    if arm.is_part() {
        return Err("Use a sleeve in one piece for this".into());
    }
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(super::DARTED);
    }
    Ok(arm)
}

/// The places at the seams `high` above the hem, along each: how far down the back seam, and how far up the front one.
pub fn at_seams(arm: &Arm, high: f64) -> Res<[f64; 2]> {
    let back = long(&arm.now.back) - high;
    if high < 0.2 || back < 1.0 || long(&arm.now.front) - high < 1.0 {
        return Err("The sleeve is too short for this".into());
    }
    Ok([back, high])
}

/// The sleeve parted across at these places of its seams: what is above, and what is below.
pub fn across(arm: &Arm, [b, f]: [f64; 2]) -> Res<[Line; 2]> {
    let Runs { cap, back, hem, front } = &arm.now;
    let (p, q) = (on(back, b)?, on(front, f)?);
    let above = close(&[cap, &piece_of(back, 0.0, b)?, &straight(p, q), &piece_of(front, f, long(front))?]);
    let below = close(&[&piece_of(back, b, long(back))?, hem, &piece_of(front, 0.0, f)?, &straight(q, p)]);
    Ok([above, below])
}

/// Every corner within an open line made round, with up to `reach` on either side of it.
pub fn eased_all(line: &Line, reach: f64) -> Line {
    let mut made = line.clone();
    let mut at = vec![];
    let mut far = 0.0;
    for i in 1..line.nodes.len().saturating_sub(1) {
        let long = crate::measure::segment_length(line, i - 1);
        far += long;
        if let (Some(a), Some(b)) = crate::measure::directions(line, i)
            && a.cross(b).abs() > 0.01
        {
            let next = crate::measure::segment_length(line, i);
            at.push((far, reach.min(0.45 * long).min(0.45 * next)));
        }
    }
    // From the end on, so that the places before stay where they are.
    for (cm, reach) in at.into_iter().rev() {
        made = eased_at(&made, cm, reach);
    }
    made
}

/// The cap after it was opened: smooth, and at its highest place higher by `raise`, less and less down to the notches.
pub fn lifted(arm: &mut Arm, raise: f64) -> Res<()> {
    arm.smooth_cap(arm.cap_length());
    let up = arm.up();
    let along = |arm: &Arm, p| super::super::walk::along(&arm.now.cap, p).ok_or(NO_ROOM);
    let (a, b) = (along(arm, arm.notches[0])?, along(arm, arm.notches[1])?);
    let base = start(&arm.now.cap);
    let places: Vec<f64> = (0..=60).map(|k| a + (b - a) * f64::from(k) / 60.0).collect();
    let height = |cm: f64| at(&arm.now.cap, cm).map_or(f64::NEG_INFINITY, |p| (p - base).dot(up));
    let top = places.iter().copied().max_by(|p, q| height(*p).total_cmp(&height(*q))).ok_or(NO_ROOM)?;
    let by = |cm: f64| up * (raise * if cm < top { soft((cm - a) / (top - a).max(0.1)) } else { soft((b - cm) / (b - top).max(0.1)) });
    let nodes: Vec<f64> = [0.0, 0.25, 0.5, 0.75].into_iter().flat_map(|t| [a + t * (top - a), b - t * (b - top)]).chain([top]).collect();
    let cap = bent(&noded(&arm.now.cap, &nodes), by);
    arm.top = on(&arm.now.cap, top)? + up * raise;
    arm.now.cap = cap;
    Ok(())
}

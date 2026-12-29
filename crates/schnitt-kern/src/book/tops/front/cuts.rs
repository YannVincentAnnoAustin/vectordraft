//! What the darts take up laid into a seam that runs beside the bust point, or into a slash that ends in the
//! piece. The side with the bust point gets the width, to be gathered or laid in pleats; the other one is
//! closed and stays as it is drawn.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Moves, Open, REACH};
use crate::book::NO_ROOM;
use crate::book::darts::shared::Res;
use crate::bridge::{Bit, Join, bridged, outline, wedge};
use crate::lay_on::run::{arrives, at, chain, curve, end, leaves, long, part, right, straight};
use crate::shape::{Line, Node, backwards};

const TOO_WIDE: &str = "The piece can't be opened that far there";

/// Still more width: the piece is cut from the line to a place on its edge, which it turns about.
#[derive(Clone, Copy, Debug)]
pub struct Extra {
    /// How far along the line it is cut (cm).
    pub cm: f64,
    /// The place on the edge.
    pub pivot: f64,
    pub open: f64,
}

/// A line over the open piece, from one place on its edge to another one, or into the piece.
pub struct Course<'a> {
    pub line: &'a Line,
    pub from: f64,
    pub to: f64,
}

/// How the width lies along the line.
pub struct Widths {
    /// Where the piece opens, and with what share of the darts; both along the line.
    pub at: Vec<(f64, f64)>,
    pub extra: Option<Extra>,
    /// The stretch that is gathered.
    pub notches: [f64; 2],
}

/// A piece with a wider edge.
pub struct Made {
    pub outline: Line,
    pub moves: Moves,
    /// The edge along the line, in its direction, from the first notch to the second one.
    pub wide: Line,
    /// How it moved from the line to the edge at the start of the line and at its end.
    pub ends: [Affine; 2],
}

/// The closed line through open ones that follow each other, and through single points.
pub fn region(lines: &[&Line]) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for l in lines {
        match (nodes.last_mut(), l.nodes.first()) {
            (Some(last), Some(first)) if last.p.distance(first.p) < 1e-6 => {
                last.h_out = if first.h_out == first.p { last.p } else { first.h_out };
                nodes.extend(l.nodes.iter().skip(1));
            }
            _ => nodes.extend(&l.nodes),
        }
    }
    let shut = nodes.first().zip(nodes.last()).is_some_and(|(a, b)| a.p.distance(b.p) < 1e-6) && nodes.len() > 2;
    if shut
        && let Some(last) = nodes.pop()
        && let Some(first) = nodes.first_mut()
    {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
    }
    Line { nodes, closed: true }
}

/// An even bow from `a` to `b` that begins in the direction `out`.
pub fn arc(a: Point, out: Vec2, b: Point) -> Line {
    let c = (b - a).normalize();
    curve(a, out, b, c * (2.0 * out.dot(c)) - out)
}

pub fn dot(p: Point) -> Line {
    Line { nodes: vec![Node::corner(p)], closed: false }
}

/// The part of the piece on that side of the line where it is closed: `arc` of the edge and the line.
pub fn plain(o: &Open<'_>, c: &Course<'_>, by: Affine) -> Res<(Line, Moves)> {
    let forward = o.flat.along(c.to, true) <= o.flat.along(c.from, false) + 1e-6;
    // Either from the line's end on to its start, or from its start on to its end.
    let (from, to, line) = if forward { (c.to, c.from, c.line.clone()) } else { (c.from, c.to, backwards(c.line)) };
    let arc = o.arc(from, to)?;
    let mut bits = o.bits(from, to, by, Join::On)?;
    bits.push(Bit::new(line.turned(by), Join::On));
    Ok((outline(&bits, REACH), o.flat.refined(&region(&[&arc, &line]), by)))
}

/// The part of the piece on the side of the line where it is open: the opening closes, and the width goes into
/// the line. The part of the edge before the opening stays, or with `second` the one behind it.
pub fn wide(o: &Open<'_>, c: &Course<'_>, w: &Widths, second: bool) -> Res<Made> {
    // The edge runs from the line's start over the opening to its end, or from the end to the start.
    let along = o.flat.along(c.from, false) > o.flat.along(c.to, true);
    let (one, two) = if second { (o.close().inverse(), Affine::IDENTITY) } else { (Affine::IDENTITY, o.close()) };
    let (a, b) = if along { (c.from, c.to) } else { (c.to, c.from) };
    let mouth = o.at;
    let (first, last) = (o.arc(a, mouth)?, o.arc(mouth, b)?);
    let whole = long(c.line);
    let angle = o.flat.angle;
    // What part of the opening lies between the start of the line and this place: the start hangs on the edge
    // before the opening when the edge runs along with the line.
    let share = |cm: f64| w.at.iter().filter(|s| s.0 < cm).map(|s| s.1).sum::<f64>();
    let (at_start, sign) = if along { (one, -1.0) } else { (two, 1.0) };
    let turned = |cm: f64| at_start * Affine::rotate_about(sign * angle * share(cm), o.flat.tip);
    let mut spots: Vec<f64> = w.at.iter().map(|s| s.0).collect();
    let mut ends = [turned(-1.0), turned(whole + 1.0)];
    let mut more = None;
    if let Some(e) = w.extra.filter(|e| e.open.abs() > 1e-9) {
        spots.push(e.cm);
        let p = o.point(e.pivot)?;
        // The part with the line's end goes along with the pivot when that lies behind the opening as well.
        let with_end =
            (o.flat.along(e.pivot, false) < o.flat.along(mouth, true) - 1e-6 && o.flat.along(a, false) <= o.flat.along(e.pivot, false)) != along;
        let on = at(c.line, e.cm).ok_or(NO_ROOM)?;
        let way = leaves(&part(c.line, e.cm, whole).ok_or(NO_ROOM)?);
        let by = wedge(on, p, if with_end { way } else { -way }, e.open).ok_or(TOO_WIDE)?;
        ends[usize::from(with_end)] *= by;
        more = Some((e, with_end, by, straight(p, on)));
    }
    let motion = |cm: f64| {
        let extra = more.as_ref().filter(|(e, with_end, ..)| (cm > e.cm) == *with_end).map_or(Affine::IDENTITY, |m| m.2);
        turned(cm) * extra
    };
    spots.sort_by(f64::total_cmp);
    let [n1, n2] = w.notches;
    if n1 >= n2 - 0.2 || n1 < -1e-6 || n2 > whole + 1e-6 || spots.iter().any(|s| !(n1 - 1e-6..=n2 + 1e-6).contains(s)) {
        return Err("The gathers have no room on this line. Move the notches farther apart".into());
    }
    // Where the piece opens right at a notch the edge begins there in any direction.
    let point = |cm: f64, by: Affine| at(c.line, cm).map(|p| dot(by * p));
    let mut cuts = vec![n1];
    cuts.extend(&spots);
    cuts.push(n2);
    let mut parts = vec![];
    for x in cuts.windows(2) {
        let [x, y] = x else { continue };
        let mid = 0.5 * (x + y);
        let line = if y - x > 1e-6 {
            part(c.line, *x, *y).map(|l| l.turned(motion(mid)))
        } else {
            point(mid, if mid > 0.5 * (n1 + n2) { ends[1] } else { ends[0] })
        };
        parts.push(line.ok_or(NO_ROOM)?);
    }
    let gathers = bridged(&parts, w_reach(&parts));
    let head = part(c.line, 0.0, n1).unwrap_or_default().turned(ends[0]);
    let tail = part(c.line, n2, whole).unwrap_or_default().turned(ends[1]);
    let edge = chain(&[&head, &gathers, &tail].into_iter().filter(|l| long(l) > 1e-6).collect::<Vec<_>>());

    // The edge of the piece, with a pivot in it where the extra width turns.
    let mut bits = vec![];
    let hung = [if along { 0 } else { 1 }, if along { 1 } else { 0 }].map(|k| ends.get(k).copied().unwrap_or(Affine::IDENTITY));
    let pivot = more.as_ref().map(|(e, with_end, ..)| (e.pivot, *with_end == along));
    match pivot {
        Some((p, true)) => {
            bits.extend(o.bits(a, mouth, one, o.closed())?);
            bits.extend(o.bits(mouth, p, two, Join::Kept)?);
            bits.extend(o.bits(p, b, hung[1], Join::On)?);
        }
        Some((p, false)) => {
            bits.extend(o.bits(a, p, hung[0], Join::Kept)?);
            bits.extend(o.bits(p, mouth, one, o.closed())?);
            bits.extend(o.bits(mouth, b, two, Join::On)?);
        }
        None => bits.extend(o.around(a, b, one, two)?),
    }
    bits.push(Bit::new(if along { backwards(&edge) } else { edge }, Join::On));

    // The parts that moved: along the line from spot to spot, to the bust point and to the opening.
    let tip = dot(o.flat.tip);
    let (low, high) = w.at.iter().fold((whole, 0.0_f64), |(a, b), s| (a.min(s.0), b.max(s.0)));
    let near = |x: f64, y: f64| part(c.line, x.clamp(0.0, whole), y.clamp(0.0, whole)).ok_or(NO_ROOM);
    let (lead, rest) = (near(0.0, low)?, near(high, whole)?);
    let (with_first, with_last) = if along { (backwards(&lead), backwards(&rest)) } else { (rest.clone(), lead.clone()) };
    let mut moves = vec![];
    for x in w.at.windows(2) {
        let [(x, _), (y, _)] = x else { continue };
        moves.extend(o.flat.refined(&region(&[&near(*x, *y)?, &tip]), turned(0.5 * (x + y))));
    }
    for (arc, line, by, own) in [(&first, &with_first, one, true), (&last, &with_last, two, false)] {
        let r = if own { region(&[line, arc, &tip]) } else { region(&[arc, line, &tip]) };
        let cut = more.as_ref().filter(|m| (m.1 == along) != own);
        let Some((_, _, turn, ray)) = cut else {
            moves.extend(o.flat.refined(&r, by));
            continue;
        };
        let piece = crate::shape::Piece { outline: r, inner: vec![] };
        let Ok(halves) = crate::split::split(&piece, ray, 0.01) else {
            moves.extend(o.flat.refined(&piece.outline, by));
            continue;
        };
        for h in halves {
            // The half with the bust point stays with the opening.
            let l = h.piece.outline;
            let stays = l.nodes.iter().any(|n| n.p.distance(o.flat.tip) < 1e-6);
            moves.extend(o.flat.refined(&l, if stays { by } else { by * *turn }));
        }
    }
    Ok(Made { outline: outline(&bits, REACH), moves, wide: gathers, ends })
}

/// How far from its gaps an edge that is gathered may be led anew: over all of short parts.
fn w_reach(parts: &[Line]) -> f64 {
    parts.iter().map(long).fold(7.0, f64::max).min(9.0)
}

/// A slash.
pub struct Slashed {
    pub outline: Line,
    pub moves: Moves,
    /// The edge that stays as it is drawn, from the edge of the piece to the end of the slash, and the wider one.
    pub plain: Line,
    pub wide: Line,
}

/// Cut the piece along a line that ends in it and lay the darts into that: the part between the line and the
/// opening closes the opening. With `right_stays` the piece to the right of the line, seen along it, stays.
pub fn slash(o: &Open<'_>, line: &Line, from: f64, extra: Option<Extra>, right_stays: bool) -> Res<Slashed> {
    let whole = long(line);
    let tip = o.flat.tip;
    let ahead = arrives(line);
    // The gathers go into the edge on the side of the bust point.
    let on_right = right(ahead).dot(tip - end(line)) > 0.0;
    let mut one = if right_stays { Affine::IDENTITY } else { o.close() };
    let mut two = one * o.close().inverse();
    if !right_stays {
        two = Affine::IDENTITY;
    }
    // `one` is the right side with the edge from the opening on to the line, `two` the left one.
    let (after, before) = (o.arc(o.at, from)?, o.arc(from, o.at)?);
    let mut bits = vec![];
    let mut cut_off = None;
    let mut head = Affine::IDENTITY;
    if let Some(e) = extra.filter(|e| e.open.abs() > 1e-9) {
        let p = o.point(e.pivot)?;
        let on = at(line, e.cm).ok_or(NO_ROOM)?;
        let way = leaves(&part(line, e.cm, whole).ok_or(NO_ROOM)?);
        // What lies beyond the cut turns away, and all that hangs on it.
        let by = wedge(on, p, way, e.open).ok_or(TOO_WIDE)?;
        head = if on_right { one } else { two };
        (one, two) = if on_right { (one * by, one * by * o.close().inverse()) } else { (two * by * o.close(), two * by) };
        cut_off = Some((e, straight(on, p)));
    }
    let tips = [one, two].map(|m| m * end(line));
    // Both edges of the slash up to its end; the wider one goes on over what the darts took up.
    let edge = |m: Affine, wider: bool| -> Res<Line> {
        if !wider {
            return Ok(line.turned(m));
        }
        let mut parts = vec![];
        match &cut_off {
            Some((e, _)) => {
                parts.push(part(line, 0.0, e.cm).ok_or(NO_ROOM)?.turned(head));
                parts.push(part(line, e.cm, whole).ok_or(NO_ROOM)?.turned(m));
            }
            None => parts.push(line.turned(m)),
        }
        parts.push(dot(if on_right { tips[1] } else { tips[0] }));
        Ok(bridged(&parts, 7.0))
    };
    let (low, high) = (edge(one, on_right)?, edge(two, !on_right)?);
    // Around the piece: from the opening on to the line, in along it, out again, and on to the opening.
    match (&cut_off, on_right) {
        (Some((e, _)), true) => {
            bits.extend(o.bits(o.at, e.pivot, one, o.join_at(e.pivot))?);
            bits.extend(o.bits(e.pivot, from, head, Join::On)?);
        }
        _ => bits.extend(o.bits(o.at, from, one, Join::On)?),
    }
    bits.push(Bit::new(low.clone(), Join::On));
    bits.push(Bit::new(backwards(&high), Join::On));
    match (&cut_off, on_right) {
        (Some((e, _)), false) => {
            bits.extend(o.bits(from, e.pivot, head, o.join_at(e.pivot))?);
            bits.extend(o.bits(e.pivot, o.at, two, o.closed())?);
        }
        _ => bits.extend(o.bits(from, o.at, two, o.closed())?),
    }
    let t = dot(tip);
    let mut moves = vec![];
    for (r, by, own) in [(region(&[&after, line, &t]), one, on_right), (region(&[&before, &t, &backwards(line)]), two, !on_right)] {
        let piece = crate::shape::Piece { outline: r, inner: vec![] };
        let halves = cut_off.as_ref().filter(|_| own).and_then(|(_, ray)| crate::split::split(&piece, ray, 0.01).ok());
        let Some(halves) = halves else {
            moves.extend(o.flat.refined(&piece.outline, by));
            continue;
        };
        for h in halves {
            let l = h.piece.outline;
            let stays = !l.nodes.iter().any(|n| n.p.distance(tip) < 1e-6);
            moves.extend(o.flat.refined(&l, if stays { head } else { by }));
        }
    }
    let (plain, wide) = if on_right { (high, low) } else { (low, high) };
    Ok(Slashed { outline: outline(&bits, REACH), moves, plain, wide })
}

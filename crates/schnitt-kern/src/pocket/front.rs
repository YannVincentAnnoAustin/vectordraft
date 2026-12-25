//! An opening at the front, from the waist to the side seam: the corner behind it comes off the piece
//! and lies on the large bag.

use kurbo::{CubicBez, ParamCurve, Point, Vec2};

use super::inseam::seam_at;
use super::{Field, Kind, Made, ON, Part, PocketError, Rest, Settings, Tick, What, darts, joined};
use crate::allowance::edge::beside;
use crate::cut::divide_at;
use crate::facing::{Facing, FacingError, facing, fold_out, part_with, run_through};
use crate::measure::{directions, length, seam_line, seams};
use crate::meet::inside;
use crate::over::{Seams, leg_distance};
use crate::shape::{Line, Node, Piece, backwards, crosses_itself};
use crate::split::{SplitError, crossings, split};

mod bags;
mod corner;
use bags::bags;
pub use corner::Corner;
use corner::edge;

/// The grain counts as the way down unless the waist runs along it (the cosine).
const LEVEL: f64 = 0.5;
/// How far an edge is run on to meet the edges beside it (cm).
const BEYOND: f64 = 200.0;

pub(super) fn front(piece: &Piece, c: &Corner, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let a = c.on_waist(set.get(Field::Waist)).ok_or(PocketError::SeamTooShort)?;
    let b = c.on_side(set.get(Field::Side)).ok_or(PocketError::SeamTooShort)?;
    let line = c.with(&[a, b]).ok_or(PocketError::NoOutline)?;
    let into = c.into(&line, a).ok_or(PocketError::NoOutline)?;
    let down = if into.dot(down) > LEVEL { down } else { into };
    let opening = opening(c, &line, set, [a, b], down)?;
    let whole = Piece { outline: line.clone(), inner: vec![] };
    if darts::in_way(&c.outline, &opening) {
        return Err(PocketError::ThroughDart);
    }
    split(&whole, &opening, ON).map_err(|e| match e {
        SplitError::NoOutline => PocketError::NoOutline,
        _ => PocketError::Leaves,
    })?;
    let bags = bags(c, set, &opening, down)?;
    if darts::on_bag(&c.others, &bags.large) {
        return Err(PocketError::DartInBag);
    }
    // A place on the edge of the piece that is no part of the corner.
    let kept = bags.free.nodes.first().map(|n| n.p).ok_or(PocketError::Bag)?;
    let corner = joined(&[edge(&line, a, b).ok_or(PocketError::NoOutline)?, backwards(&opening)]);

    let mut made = Made { opening: Some(opening.clone()), ..Made::default() };
    let rest = part_with(piece, &opening, kept)?;
    let mut rest = Rest { piece: rest.piece, from: rest.from, segments: rest.segments, corner: corner.clone() };
    // For the facing, darts that are drawn as lines are open, too, so that it closes them.
    let bare = part_with(&whole, &opening, kept)?.piece;
    if set.has(Tick::Facing) {
        let strip = if set.kind == Kind::Square {
            let strip = band(&bare.outline, &opening, &corner, set.get(Field::FacingWidth), opening_middle(&opening))?;
            if darts::in_way(&bare.outline, &strip) || !Seams::of(&strip).darts.is_empty() {
                return Err(PocketError::Facing(FacingError::DartStays));
            }
            strip
        } else {
            let seam = seam_at(&bare.outline, &opening).ok_or(PocketError::Leaves)?;
            facing(&bare, seam, set.get(Field::FacingWidth))?.piece.outline
        };
        made.parts.push(Part::new(What::Facing, strip, down));
    }
    if set.has(Tick::TurnIn) {
        turn_in(&mut rest, &bare, &opening, set.get(Field::TurnInWidth))?;
        made.drawn.push((What::Fold, vec![opening.clone()]));
    }
    made.drawn.push((What::SmallBag, vec![bags.free.clone()]));

    let stays = c.on_side(set.get(Field::Side) + 0.5 * set.get(Field::Below)).ok_or(PocketError::SeamTooShort)?;
    let closed = |outline: Line, lines: Vec<(What, Line)>| darts::close(outline, lines, stays).ok_or(PocketError::DartInBag);
    let coin = set.has(Tick::Coin).then(|| coin(c, set, down)).transpose()?;
    if set.has(Tick::SmallBag) {
        let (outline, _) = closed(bags.small, vec![])?;
        made.parts.push(Part::new(What::SmallBag, outline, down));
    }
    let mut lines = vec![(What::Opening, opening.clone())];
    lines.extend(coin.iter().map(|r| (What::Coin, r.clone())));
    let (large, on_large) = closed(bags.large.clone(), lines.clone())?;
    if set.has(Tick::Cloth) {
        // A dart in the corner bends the opening once it is closed: the cloth is cut before, then closed.
        let bent = on_large.iter().filter(|(what, _)| *what == What::Opening).count() != 1
            || on_large.first().is_none_or(|(_, l)| (length(l) - length(&opening)).abs() > ON);
        let base = if bent { &bags.large } else { &large };
        let strip = band(base, &opening, &corner, set.get(Field::ClothWidth), c.point())?;
        let on: Vec<(What, Line)> = lines.iter().flat_map(|(what, l)| clipped(l, &strip).into_iter().map(|l| (*what, l))).collect();
        let (outline, lines) = closed(strip, on)?;
        made.parts.push(Part { lines, ..Part::new(What::Cloth, outline, down) });
    }
    if set.has(Tick::LargeBag) {
        let at = made.parts.iter().position(|p| p.what == What::Cloth).unwrap_or(made.parts.len());
        made.parts.insert(at, Part { lines: on_large, ..Part::new(What::LargeBag, large, down) });
    }
    made.parts.extend(coin.map(|r| Part::new(What::Coin, r, down)));
    made.rest = Some(rest);
    Ok(made)
}

/// The opening from `a` at the waist to `b` at the side seam.
fn opening(c: &Corner, line: &Line, set: &Settings, [a, b]: [Point; 2], down: Vec2) -> Result<Line, PocketError> {
    Ok(match set.kind {
        Kind::Round | Kind::Jeans => {
            // It leaves the waist downwards and comes to the side seam square.
            let into = c.into(line, b).ok_or(PocketError::NoOutline)?;
            let share = set.get(Field::Curve) / 100.0;
            let cross = down.cross(into);
            let (u, v) = ((b - a).cross(into) / cross, (b - a).cross(down) / cross);
            let far = a.distance(b);
            let fits = |v: f64| v.is_finite() && v > 0.05 * far && v < 2.0 * far;
            let (u, v) = if fits(u) && fits(v) { (u, v) } else { (0.7 * far, 0.7 * far) };
            Line { nodes: vec![Node::new(a, a, a + share * u * down), Node::new(b, b + share * v * into, b)], closed: false }
        }
        Kind::Square => Line::polyline([a, a + set.get(Field::Drop) * down, b]),
        _ => Line::polyline([a, b]),
    })
}

fn opening_middle(opening: &Line) -> Point {
    opening.segment(0).map(|s| s.eval(0.5)).unwrap_or_default()
}

/// The front gets a strip along the opening that is turned in there: what lies behind the opening, mirrored.
fn turn_in(rest: &mut Rest, bare: &Piece, opening: &Line, width: f64) -> Result<(), PocketError> {
    let seams = Seams::of(&bare.outline);
    if seams.darts.iter().any(|d| leg_distance(&seams, d, opening) < width) {
        return Err(PocketError::TurnIn);
    }
    let own = Piece { outline: rest.piece.outline.clone(), inner: vec![] };
    let seam = seam_at(&own.outline, opening).ok_or(PocketError::TurnIn)?;
    let strip = facing(&own, seam, width).map_err(|_| PocketError::TurnIn)?;
    // The opening closes the outline then, and what names its segments follows.
    let s = *self::seams(&own.outline).get(seam).ok_or(PocketError::TurnIn)?;
    let n = own.outline.nodes.len();
    let first = s.to % n;
    rest.piece.outline.start_at(first);
    rest.segments.rotate_left(first);
    let strip = Facing { segments: strip.segments.iter().map(|i| i.map(|i| (i + n - first) % n)).collect(), ..strip };
    fold_out(&mut rest.piece.outline, &mut rest.segments, &strip, [s.start, s.end]).ok_or(PocketError::TurnIn)?;
    if crosses_itself(&rest.piece.outline) { Err(PocketError::TurnIn) } else { Ok(()) }
}

/// The part of `outline` with the place `p` of its edge, as far as `width` beyond `line` on the side of it
/// that lies off `corner`.
fn band(outline: &Line, line: &Line, corner: &Line, width: f64, p: Point) -> Result<Line, PocketError> {
    let too_wide = PocketError::Facing(FacingError::TooWide);
    let region = corner.to_path();
    let other = moved(line, 0.05, false).and_then(|l| l.segment(0)).is_none_or(|c| inside(&region, c.eval(0.5)));
    let mut edge = moved(line, width, other).ok_or(too_wide)?;
    let places: Vec<Point> = edge.iter_segments().map(|c| c.eval(0.5)).collect();
    for _ in 0..2 {
        let end = edge.nodes.len().saturating_sub(1);
        let on = directions(&edge, end).0.ok_or(too_wide)?;
        let from = edge.nodes.last().map(|n| n.p).unwrap_or_default();
        edge.nodes.push(Node::corner(from + BEYOND * on));
        edge = backwards(&edge);
    }
    let through = places.into_iter().find_map(|q| run_through(outline, &edge, q)).ok_or(too_wide)?;
    let whole = Piece { outline: outline.clone(), inner: vec![] };
    Ok(part_with(&whole, &through, p)?.piece.outline)
}

/// `line` moved by `width` to one side of it, or to the `other` one. At a corner both edges run on until
/// they meet.
fn moved(line: &Line, width: f64, other: bool) -> Option<Line> {
    let back = |curves: Vec<CubicBez>| curves.into_iter().rev().map(|c| CubicBez::new(c.p3, c.p2, c.p1, c.p0)).collect::<Vec<_>>();
    let mut out: Option<Line> = None;
    for s in seams(line) {
        let curves: Vec<CubicBez> = seam_line(line, &s).iter_segments().collect();
        let curves = if other { back(beside(&back(curves), width)?) } else { beside(&curves, width)? };
        let first = curves.first()?;
        let mut nodes = vec![Node::new(first.p0, first.p0, first.p1)];
        for (k, c) in curves.iter().enumerate() {
            nodes.push(Node::new(c.p3, c.p2, curves.get(k + 1).map_or(c.p3, |n| n.p1)));
        }
        let next = Line { nodes, closed: false };
        let Some(before) = &mut out else {
            out = Some(next);
            continue;
        };
        let end = before.nodes.len() - 1;
        let (u, v) = (directions(before, end).0?, directions(&next, 0).1?);
        let (a, b) = (before.nodes.last()?.p, next.nodes.first()?.p);
        let q = a + (b - a).cross(v) / u.cross(v) * u;
        if !q.is_finite() || next.segments() != 1 || before.segment(end - 1).is_none_or(|c| c.p2 != c.p3) {
            return None;
        }
        *before.nodes.last_mut()? = Node::corner(q);
        before.nodes.extend(next.nodes.into_iter().skip(1));
    }
    out
}

/// The parts of `line` on the piece with `outline`.
fn clipped(line: &Line, outline: &Line) -> Vec<Line> {
    let region = outline.to_path();
    let on = |l: &Line| l.segments() > 0 && l.iter_segments().all(|c| inside(&region, c.eval(0.5)));
    divide_at(line, &crossings(line, outline)).into_iter().filter(on).collect()
}

/// The coin pocket behind the opening: level, so far below the waist and off the side seam.
fn coin(c: &Corner, set: &Settings, down: Vec2) -> Result<Line, PocketError> {
    let short = PocketError::SeamTooShort;
    let from = c.on_waist(set.get(Field::CoinSide)).ok_or(short)? + set.get(Field::CoinDown) * down;
    let level = Vec2::new(-down.y, down.x);
    let beside = c.on_waist(set.get(Field::CoinSide) + 1.0).ok_or(short)? - c.on_waist(set.get(Field::CoinSide)).ok_or(short)?;
    let on = set.get(Field::CoinWidth) * if level.dot(beside) < 0.0 { -level } else { level };
    let high = set.get(Field::CoinHeight) * down;
    Ok(Line::polygon([from, from + on, from + on + high, from + high]))
}

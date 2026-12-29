//! What the functions of this folder share: pieces cut from a half front or back on the common drawing,
//! facings along an edge, and lines cut off where the cloth ends.

use kurbo::{Affine, Point, Vec2};

use crate::book::darts::shared::{Base, Res};
use crate::book::shape::torso::Torso;
use crate::book::{Drawn, Field, Look, NO_ROOM, Part};
use crate::collar::curve::{parallel, ring};
use crate::lay_on::run::{arrives, chain, cut, end, far_along, leaves, long, start, straight};
use crate::shape::{Line, backwards};
use crate::split::crossings;

pub const FACING: &str = "Beleg";
pub const OTHER_PIECE: &str = "Click the waist on the side seam of the same piece";

pub fn no_room() -> String {
    NO_ROOM.into()
}

pub const fn facing(start: f64) -> Field {
    Field::cm("facing", "Width of the Facing, 0 for None", start, 0.0, 12.0)
}

pub fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

pub fn turned(lines: Vec<Drawn>, by: Affine) -> Vec<Drawn> {
    lines.into_iter().map(|d| Drawn { line: d.line.turned(by), ..d }).collect()
}

/// A way on the page, 1 long, from one in the frame that `to` leads from.
pub fn way(to: Affine, v: Vec2) -> Vec2 {
    (to * v.to_point() - to * Point::ZERO).normalize()
}

/// `line` led on straight by `cm` at both of its ends.
pub fn longer(line: &Line, cm: f64) -> Line {
    let (a, b) = (start(line), end(line));
    chain(&[&straight(a - leaves(line) * cm, a), line, &straight(b, b + arrives(line) * cm)])
}

/// The part of `line` between the two places where it leaves `outline` on either side of its middle.
pub fn clipped(outline: &Line, line: &Line) -> Option<Line> {
    let middle = 0.5 * long(line);
    let at: Vec<f64> = crossings(line, outline).into_iter().map(|p| far_along(line, p)).collect();
    let a = at.iter().copied().filter(|cm| *cm < middle).max_by(f64::total_cmp)?;
    let b = at.iter().copied().filter(|cm| *cm > middle).min_by(f64::total_cmp)?;
    crate::lay_on::run::part(line, a, b)
}

/// A strip `wide` along `edge`, on its left as it runs, seen on the page. `top` is the outline from the start of
/// the edge on, and `low` the one from its end on; without it the strip is cut off square there. Returns the
/// strip and its inner edge.
pub fn strip(edge: &Line, wide: f64, top: &Line, low: Option<&Line>) -> Res<(Line, Line)> {
    const TIGHT: &str = "The facing is too wide for this edge";
    let inner = parallel(&longer(edge, 2.0 * wide + 1.0), wide).ok_or(TIGHT)?;
    let near = |line: &Line, to: Point| crossings(&inner, line).into_iter().min_by(|a, b| a.distance(to).total_cmp(&b.distance(to)));
    let head = near(top, start(edge)).ok_or(TIGHT)?;
    let foot = match low {
        Some(low) => near(low, end(edge)).ok_or(TIGHT)?,
        None => {
            let v = arrives(edge);
            end(edge) + Vec2::new(v.y, -v.x) * wide
        }
    };
    let (a, b) = (far_along(&inner, head), far_along(&inner, foot));
    let inner = crate::lay_on::run::part(&inner, a, b).filter(|_| b > a + 0.5).ok_or(TIGHT)?;
    let to = |line: &Line, p: Point| cut(line, far_along(line, p)).map(|[a, _]| a).ok_or(TIGHT);
    let head = to(top, head)?;
    let foot = match low {
        Some(low) => to(low, foot)?,
        None => straight(end(edge), foot),
    };
    Ok((ring(&[&head, &inner, &backwards(&foot), &backwards(edge)]), inner))
}

/// A new part from an outline on the common drawing. `back` are the ways its places can have come there from
/// their old ones.
pub fn part(t: &Torso<'_>, name: &str, line: &Line, lines: Vec<Drawn>, moves: &[Affine]) -> Part {
    let page = t.to.inverse();
    let ways: Vec<Affine> = moves.iter().map(|m| page * m.inverse() * t.to).collect();
    from_base(&t.base, name, t.page(line), turned(lines, page), &ways, way(page, Vec2::new(0.0, 1.0)))
}

/// The same from an outline on the page; `back` leads from there to the old places.
pub fn from_base(base: &Base<'_>, name: &str, line: Line, lines: Vec<Drawn>, back: &[Affine], grain: Vec2) -> Part {
    let mut part = base.part(name, line, lines, &|p| back.iter().map(|m| *m * p).collect());
    if let Some((_, v)) = &mut part.grain {
        *v = grain;
    }
    part.count = 1;
    part
}

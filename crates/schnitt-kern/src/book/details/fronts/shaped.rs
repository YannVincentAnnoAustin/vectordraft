//! The front edge that leaves the centre front: rounded into the hem or slanted back over it.

use kurbo::{Point, Vec2};

use super::{CHAPTER, Front, HEM_SHORT, changed};
use crate::book::details::draw::{MOVE, Res, hole, other};
use crate::book::details::edge::{Bit, bit, walk, way};
use crate::book::{Ask, Field, Kind, Outcome, Pick, Unit, Work};
use crate::made::curve::{bent, chain, part};
use crate::measure::{directions, length};
use crate::shape::{Line, Node, SAME};

pub fn kind() -> Kind {
    Kind {
        key: "frontEdge",
        label: "Round or Slanted Front Edge",
        chapter: CHAPTER,
        about: "The front edge swings back into the hem, right to the side seam if you like, or runs slanted over the centre front.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front")],
        fields: vec![
            Field::choice("shape", "Shape", &[("round", "Round Corner"), ("side", "Round to the Side Seam"), ("slant", "Slanted")]),
            Field::cm("begin", "Lowest Button above the Hem", 30.0, 1.0, 120.0),
            Field::cm("over", "Edge before the Centre at the Button", 1.3, 0.0, 15.0),
            Field::cm("step", "Edge Begins below the Neck by", 0.0, 0.0, 40.0),
            Field::cm("runs", "Round Corner Ends on the Hem after", 8.5, 0.5, 60.0).with("shape", 0),
            Field::cm("top", "Edge before the Centre at the Neck", 9.5, 0.0, 30.0).with("shape", 2),
            Field::cm("back", "Edge behind the Centre at the Hem", 6.0, -15.0, 40.0).with("shape", 2),
            Field::cm("drop", "Hem Longer in Front by", 3.5, -20.0, 30.0).with("shape", 2),
            Field::cm("cornerEdge", "Corner Rounded on the Edge", 10.0, 0.0, 40.0).with("shape", 2),
            Field::cm("cornerHem", "Corner Rounded on the Hem", 6.0, 0.0, 40.0).with("shape", 2),
            Field::number("full", "How Far the Curve Reaches into the Corner", Unit::Percent, 62.0, 20.0, 95.0),
            Field::cm("hole", "Length of a Buttonhole", 2.0, 0.0, 6.0),
            other(),
        ],
    }
}

/// A curve from `p`, where it leaves along `v`, to `q`, where it arrives along `u`: both handles reach the
/// share `full` of the way to where the two directions meet.
pub fn rounded((p, v): (Point, Vec2), (q, u): (Point, Vec2), full: f64) -> Option<Line> {
    let sine = v.cross(u);
    let (from, to) = ((q - p).cross(u) / sine, (q - p).cross(v) / -sine);
    (sine.abs() > 0.05 && from > 0.05 && to > 0.05).then(|| bent(p, v * (from * full), q, u * (to * full)))
}

const TURNS: &str = "The curve has no room here. Change where it begins or ends";

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut f = Front::clicked(w, (t, given))?;
    let (begin, step, over) = (w.get("begin"), w.get("step"), w.get("over"));
    let shape = w.count("shape");
    let [neck, own, low] = f.e.sides();
    if begin > f.e.length - 1.0 {
        return Err("The button lies above the neck".into());
    }
    if step > f.e.length - begin - 0.5 {
        return Err("The edge begins below the button".into());
    }
    let button = f.e.length - begin;
    let (at, along) = f.e.at(button);
    let full = 0.01 * w.get("full");
    // The corner at the neck, or the step below it.
    let (first, square) = { (f.e.at(step).0, f.e.out(f.e.at(step).1)) };
    let above = if step > SAME { vec![bit(f.e.stretch(0.0, step)?, own)] } else { vec![] };
    let (edge, hem) = if shape == 2 { slanted(w, &f, (first, square), (at, along), full)? } else { round(w, &f, (step, button), full)? };
    let mut bits = above;
    bits.push(bit(Line::polyline([first, edge.nodes.first().ok_or(MOVE)?.p]), if step > SAME { None } else { neck }));
    let (long, new_hem) = (length(&edge), length(&hem.0));
    bits.push(bit(edge, own));
    bits.push(if shape == 2 && w.get("drop").abs() > SAME { bit(hem.0, low) } else { hem });
    f.e.replace(way(bits))?;
    let mut change = changed(w, t, &f.e)?;
    change.lines = f.centre(change.outline.as_ref().ok_or(MOVE)?);
    if w.get("hole") > SAME {
        change.lines.push(hole(at, f.e.out(along), w.get("hole")));
    }
    let mut out = Outcome::default();
    out.say("Front edge, before", f.e.length, Unit::Cm);
    out.say("Front edge, after", long, Unit::Cm);
    out.say("Hem, before", length(&f.hem.0), Unit::Cm);
    if new_hem > SAME {
        out.say("Hem that is left", new_hem, Unit::Cm);
    }
    out.changes.push(change);
    out.notes.push("Make the facing after this, so that it gets the same edge");
    Ok(out)
}

/// Beside the centre front down to the button, and in one curve into the hem.
fn round(w: &Work<'_>, f: &Front, (step, button): (f64, f64), full: f64) -> Res<(Line, Bit)> {
    let over = w.get("over");
    let edge = f.e.beside(&f.e.stretch(step, button)?, over)?;
    let from = walk(&edge, length(&edge));
    if w.count("shape") == 1 {
        f.whole_hem()?;
        // Square to the side seam.
        let side = f.e.index(f.far).and_then(|i| directions(&f.e.line, i).1).ok_or(MOVE)?;
        let u = Vec2::new(-side.y, side.x);
        let u = if u.dot(f.out) > 0.0 { -u } else { u };
        let curve = rounded(from, (f.far, u), full).ok_or(TURNS)?;
        return Ok((chain(&[edge, curve]), (Line::default(), vec![])));
    }
    // The hem as far as the new edge would reach down.
    let whole = if over > SAME { chain(&[Line::polyline([f.e.b + f.out * over, f.e.b]), f.hem.0.clone()]) } else { f.hem.0.clone() };
    let (runs, long) = (w.get("runs"), length(&whole));
    if runs > long - 0.5 {
        return Err(HEM_SHORT.into());
    }
    let curve = rounded(from, walk(&whole, runs), full).ok_or(TURNS)?;
    let end = walk(&whole, runs).0;
    let rest = if runs < over - SAME {
        way(vec![bit(Line::polyline([end, f.e.b]), f.hem.1.first().copied().flatten()), f.hem.clone()])
    } else {
        let mut e = f.e.clone();
        e.point(end)?;
        e.run(end, f.far)?
    };
    Ok((chain(&[edge, curve]), rest))
}

/// Through three places: at the neck, beside the button, and at the hem behind the centre front.
fn slanted(w: &Work<'_>, f: &Front, (first, square): (Point, Vec2), (at, along): (Point, Vec2), full: f64) -> Res<(Line, Bit)> {
    f.whole_hem()?;
    let (over, back, drop) = (w.get("over"), w.get("back"), w.get("drop"));
    let (upper, mid) = (first + square * w.get("top"), at + f.e.out(along) * over);
    let start = f.e.b + f.down * drop;
    let hem = if drop.abs() > SAME { Line::polyline([start, f.far]) } else { f.hem.0.clone() };
    let ahead = walk(&hem, 0.0).1;
    let (on, long) = (w.get("cornerHem"), length(&hem));
    if back + on > long - 0.5 {
        return Err(HEM_SHORT.into());
    }
    // The hem from the slanted edge on.
    let hem = if back < 0.0 { chain(&[Line::polyline([start + ahead * back, start]), hem]) } else { part(&hem, back, long) };
    let corner = walk(&hem, 0.0).0;
    let (v, below) = ((corner - mid).normalize(), corner.distance(mid));
    let up = w.get("cornerEdge");
    if v.dot(f.down) < 0.3 || up > below - 0.2 {
        return Err("The rounded corner reaches up to the button. Make it smaller".into());
    }
    // Up from the button it goes on as below and then bends to the neck.
    let reach = mid - v * (0.4 * mid.distance(upper));
    if (mid - upper).dot(f.down) < 0.5 {
        return Err("The button lies above the neck".into());
    }
    let above = Line {
        nodes: vec![Node::new(upper, upper, upper.lerp(reach, 0.6)), Node { smooth: true, ..Node::new(mid, reach, mid) }],
        closed: false,
    };
    let rounds = up > SAME && on > SAME;
    let (turn, rest) = if rounds { (mid + v * (below - up), part(&hem, on, length(&hem))) } else { (corner, hem) };
    let mut edge = chain(&[above, Line::polyline([mid, turn])]);
    if rounds {
        edge = chain(&[edge, rounded((turn, v), walk(&rest, 0.0), full).ok_or(TURNS)?]);
    }
    let n = rest.segments();
    Ok((edge, (rest, vec![f.hem.1.first().copied().flatten(); n])))
}

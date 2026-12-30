//! The front of an overall with a deep V down to the waist and straps in one with it: the dart at the waist is
//! closed above and below, and what it leaves is taken up at the bust and at the side.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use super::half::{Edges, Half, Moves};
use crate::book::darts::shared::{Res, said};
use crate::book::shape::torso::{level, waist_of};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::closed::OpenDart;
use crate::flat::{Cone, Flat};
use crate::lay_on::run::{at, chain, close, curve, end, far_along, long, part, start, straight};
use crate::shape::{Line, Node};
use crate::split::crossings;

pub const KEY: &str = "vFront";

const NECK: &str = "Click the neck of the overall's front";
/// Where the bust dart opens meanwhile, as a part of the armhole from the underarm.
const OPEN: f64 = 0.42;
/// How far down the slash from the bust to the armhole the new armhole crosses it, as a part of it.
const ACROSS: f64 = 0.65;
/// The new centre runs into the old one this far below the waist (cm), or at this part of the way to the crotch.
const OUT: f64 = 19.0;
const OUT_PART: f64 = 0.66;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Overall with a V-Front",
        chapter: CHAPTER,
        about: "The front of an overall gets a deep V and straps in one with it; the darts at the bust and at the waist are closed.",
        asks: vec![Ask::one(Pick::Seam, "Neck of the overall's front")],
        fields: vec![
            Field::cm("vDeep", "Depth of the V at the Centre", 29.0, 10.0, 45.0),
            Field::cm("strapFrom", "Strap Begins beside the Neck by", 7.5, 0.0, 14.0),
            Field::cm("strapWide", "Width of the Strap", 5.0, 1.5, 12.0),
            Field::cm("centreIn", "Centre Taken In at the Waist by", 1.0, 0.0, 2.5),
            Field::cm("sideLow", "Armhole Ends below the Waist by", 1.0, -15.0, 8.0),
            Field::cm("dartUp", "Waist Dart Shorter by", 4.0, 0.0, 8.0),
        ],
    }
}

/// The motion that lays `from` on `to`: the same way, and their middles on each other.
fn laid([a, b]: [Point; 2], [c, d]: [Point; 2]) -> Affine {
    let (v, w) = (b - a, d - c);
    let turn = v.cross(w).atan2(v.dot(w));
    Affine::translate(c.midpoint(d) - a.midpoint(b)) * Affine::rotate_about(turn, a.midpoint(b))
}

/// The turn around `tip` that lays the leg to `from` on that to `to`.
fn shut(tip: Point, from: Point, to: Point) -> Affine {
    let (v, w) = (from - tip, to - tip);
    Affine::rotate_about(v.cross(w).atan2(v.dot(w)), tip)
}

/// The dart of the bust: the widest one above the waist.
pub fn bust(h: &Half<'_>, waist: f64) -> Res<OpenDart> {
    let above = h.darts().into_iter().filter(|d| d.tip.y < waist);
    above
        .max_by(|a, b| a.angle.total_cmp(&b.angle))
        .ok_or_else(|| "This front has no dart at the bust: draw it from the edge to the bust first".into())
}

/// Where the waist is at the centre and at the side.
pub fn waist(h: &Half<'_>, dart: Option<f64>) -> Res<[Point; 2]> {
    let side = h.run(Edges::Side);
    let low = "This overall has no waist at the side: take in the side seam at the waist first";
    let near = waist_of(&side);
    let y = dart.or(near.map(|p| p.y)).ok_or(low)?;
    let there = near.filter(|p| (p.y - y).abs() < 4.0).or_else(|| level(&side, y)).ok_or(low)?;
    Ok([level(&h.run(Edges::Centre), y).ok_or(low)?, there])
}

/// The place where two lines cross, the one that is first on `a`.
fn crossing(a: &Line, b: &Line) -> Option<Point> {
    crossings(a, b).into_iter().min_by(|p, q| far_along(a, *p).total_cmp(&far_along(a, *q)))
}

/// One edge of the piece as it lies with the bust dart moved.
fn edge(h: &Half<'_>, cone: &Cone, flat: &Flat, e: Edges) -> Res<Line> {
    let run = h.run(e);
    let (a, b) = (cone.place(start(&run)), if e == Edges::Centre { cone.whole() } else { cone.place(end(&run)) });
    flat.arc(a, b).ok_or_else(|| NO_ROOM.into())
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (h, dart) = Half::of(w, 0, Edges::Neck, NECK)?.without_waist(w)?;
    let [c, _] = waist(&h, dart.map(|d| d.at[0].midpoint(d.at[1]).y))?;
    let bust = bust(&h, c.y)?;
    let t = bust.tip;
    if h.darts().iter().any(|d| d.tip.distance(t) > 0.02) {
        return Err("This front has other open darts: close them or turn them to the bust first".into());
    }
    let cone = Cone::of(&h.line, t).map_err(said)?;
    let hole = h.run(Edges::Armhole);
    let (top, under) = (cone.place(start(&hole)), cone.place(end(&hole)));
    let open = under - OPEN * (under - top);
    let flat = cone.open(open, 0.0).ok_or(NO_ROOM)?;

    // The V, the strap and the waist on the piece as it lies now.
    let shoulder = edge(&h, &cone, &flat, Edges::Shoulder)?;
    let (from, wide) = (w.get("strapFrom"), w.get("strapWide"));
    if from + wide > long(&shoulder) + 1e-6 {
        return Err("The shoulder is too short for this strap".into());
    }
    let strap = part(&shoulder, from, from + wide).ok_or(NO_ROOM)?;
    let centre_in = w.get("centreIn");
    let mid = c + Vec2::new(centre_in, 0.0);
    let v = start(&h.line).lerp(mid, w.get("vDeep") / (c.y - start(&h.line).y));
    if v.y > c.y - 0.5 || v.y < t.y + 1.0 {
        return Err("The V has to end between the bust and the waist".into());
    }
    let neckline = straight(v, start(&strap));
    let across = Line::polyline([Point::new(-60.0, t.y), t]);
    let s = crossing(&across, &neckline).filter(|p| p.x < t.x - 0.5).ok_or("The strap begins too far out: the V would run over the bust")?;
    let (upper, lower) = (flat.at(open).ok_or(NO_ROOM)?, end(&flat.edge));
    let (up, down) = if upper.y < lower.y { (upper, lower) } else { (lower, upper) };
    let (m_up, m_down) = (t.lerp(up, ACROSS), t.lerp(down, ACROSS));

    // The waist: its dart narrower by what the centre goes in, and shorter below.
    let side = edge(&h, &cone, &flat, Edges::Side)?;
    let [_, there] = waist_on(&side, c)?;
    let (wl, wr, tip) = match dart {
        Some(d) => {
            let [a, b] = d.at;
            if b.x - a.x < centre_in + 0.05 {
                return Err("The dart at the waist is too narrow to take in the centre by this".into());
            }
            let half = Vec2::new(0.5 * centre_in, 0.0);
            let axis = (d.low - a.midpoint(b)).normalize();
            let short = d.low - axis * w.get("dartUp");
            if short.y < c.y + 1.5 {
                return Err("The dart at the waist gets too short".into());
            }
            (a + half, b - half, short)
        }
        None => {
            let p = Point::new(t.x, c.y);
            (p, p, Point::new(t.x, c.y + 5.0))
        }
    };
    let low = Line::polyline([tip, Point::new(tip.x + 60.0, tip.y)]);
    let q = crossing(&low, &side).ok_or(NO_ROOM)?;
    let (waist_at, q_at) = (far_along(&side, there), far_along(&side, q));

    // Above the waist: the dart closed at the bust, then the strap laid on again.
    let above = shut(t, wr, wl);
    let on = laid([s, m_up], [s, above * m_down]);
    let overlap = (on * t - t).dot(Vec2::new(0.0, 1.0));
    // Below: the dart closed at its new tip opens at the side; the whole top goes along.
    let below = shut(tip, wr, wl);
    let there_up = above * there;
    let top_on = laid([mid, there_up], [mid, below * there]);
    let ends_at = waist_at + w.get("sideLow");
    if ends_at < 1.0 || ends_at > q_at - 1.0 {
        return Err("The armhole has to end above the tip of the closed waist dart".into());
    }
    let g = at(&side, ends_at).ok_or(NO_ROOM)?;
    // On the side of the top or on that of the trousers.
    let (g_new, first_side) = if ends_at >= waist_at {
        (below * g, part(&side, ends_at, q_at).ok_or(NO_ROOM)?.turned(below))
    } else {
        let upper = part(&side, ends_at, waist_at).ok_or(NO_ROOM)?.turned(top_on * above);
        let lower = part(&side, waist_at, q_at).ok_or(NO_ROOM)?.turned(below);
        (top_on * above * g, chain(&[&upper, &crate::lay_on::run::pulled_at_start(&lower, end(&upper) - start(&lower))]))
    };

    // The new outline.
    let strap = strap.turned(top_on * on);
    let v_new = top_on * v;
    let shoulder_way = (end(&strap) - start(&strap)).normalize();
    let out = Vec2::new(-shoulder_way.y, shoulder_way.x);
    let hole = armhole(end(&strap), out, g_new, &first_side);
    let centre = h.run(Edges::Centre);
    let rise = c.y - start(&centre).y;
    let meets = level(&centre, c.y + OUT.min(OUT_PART * rise.abs())).ok_or(NO_ROOM)?;
    let up_to = part(&centre, 0.0, far_along(&centre, meets)).ok_or(NO_ROOM)?;
    let way = ((mid - meets).normalize() + (v_new - mid).normalize()).normalize();
    let hip = curve(meets, crate::lay_on::run::arrives(&up_to), mid, way);
    let deep = curve(mid, way, v_new, (v_new - mid).normalize());
    let rest = chain(&[&part(&side, q_at, long(&side)).ok_or(NO_ROOM)?, &h.run(Edges::Hem), &h.run(Edges::Inseam), &up_to, &hip, &deep]);
    let neck = straight(v_new, start(&strap));
    let cross = Line::polyline([end(&first_side), tip, start(&rest)]);
    let dart_open = end(&first_side).distance(start(&rest)) > 0.02;
    let lines: Vec<&Line> =
        if dart_open { vec![&neck, &strap, &hole, &first_side, &cross, &rest] } else { vec![&neck, &strap, &hole, &first_side, &rest] };
    let new = close(&lines);

    // Which cloth went where.
    let area = |l: Line, by: Affine| flat.refined(&l, by);
    let border = |a: Point, b: Point| straight(a, b);
    let all = edge(&h, &cone, &flat, Edges::Centre)?;
    let below_waist = part(&all, 0.0, far_along(&all, c)).ok_or(NO_ROOM)?;
    let legs = close(&[
        &border(c, wl),
        &border(wl, tip),
        &border(tip, q),
        &part(&side, q_at, long(&side)).ok_or(NO_ROOM)?,
        &h.run(Edges::Hem),
        &h.run(Edges::Inseam),
        &below_waist,
    ]);
    let flap = close(&[&border(wr, there), &part(&side, waist_at, q_at).ok_or(NO_ROOM)?, &border(q, tip), &border(tip, wr)]);
    let whole_side = flat.arc(open, cone.whole()).ok_or(NO_ROOM)?;
    let far_side = part(&whole_side, 0.0, far_along(&whole_side, there)).ok_or(NO_ROOM)?;
    let outer = close(&[&border(t, start(&far_side)), &far_side, &border(there, wr), &border(wr, t)]);
    let near_c =
        Line { nodes: vec![Node::corner(s), Node::corner(t), Node::corner(wl), Node::corner(c), Node::corner(start(&h.line))], closed: true };
    let mut moves: Moves = area(legs, Affine::IDENTITY);
    moves.extend(area(flap, below));
    moves.extend(area(outer, top_on * above));
    moves.extend(area(near_c, top_on));
    let head = flat.arc(0.0, open).ok_or(NO_ROOM)?;
    let head = close(&[&head, &border(end(&head), t), &border(t, s), &border(s, start(&head))]);
    moves.extend(area(head, top_on * on));

    let mut out = Outcome::default();
    out.changes.push(h.change(&new, &moves)?);
    out.say("Side seam, before", h.bare(Edges::Side), Unit::Cm);
    out.say("Side seam from the armhole down", long(&first_side) + long(&part(&side, q_at, long(&side)).ok_or(NO_ROOM)?), Unit::Cm);
    out.say("Edge of the V", long(&neck), Unit::Cm);
    out.say("Armhole of the front", long(&hole), Unit::Cm);
    out.say("Width of the strap", long(&strap), Unit::Cm);
    out.say("Laid over at the bust", overlap, Unit::Cm);
    out.notes.push("Take off the back at the side seam at the same height, and give it straps of the same width");
    if dart_open {
        out.notes.push("The small dart at the side vanishes in a pocket or a side panel that begins there, or sew it");
    }
    if dart.is_none() {
        out.notes.push("No dart is drawn at the waist, so only the one at the bust was closed");
    }
    Ok(out)
}

/// The waist on a side seam near the height of `c`.
fn waist_on(side: &Line, c: Point) -> Res<[Point; 2]> {
    let near = waist_of(side).filter(|p| (p.y - c.y).abs() < 4.0).or_else(|| level(side, c.y));
    near.map(|p| [c, p]).ok_or_else(|| NO_ROOM.into())
}

/// The armhole from the end of the strap to the side: square to the shoulder at the top, hollow below it.
fn armhole(a: Point, out: Vec2, b: Point, side: &Line) -> Line {
    let far = 0.42 * a.distance(b);
    let down = crate::lay_on::run::leaves(side);
    let into = Affine::rotate(-35_f64.to_radians()) * down.to_point();
    let node = |p: Point, i: Point, o: Point| Node::new(p, i, o);
    Line { nodes: vec![node(a, a, a + out * far), node(b, b - into.to_vec2() * far, b)], closed: false }
}

//! Yokes: the upper part of the back and the front cut off, also laid together at the shoulder.

use kurbo::{Affine, Point, Vec2};

use super::draw::{FOLD, MOVE, Res, cut, drawn, kind, other, other_piece};
use super::edge::{Edge, End, around, reversed};
use crate::book::{Ask, Field, Given, Kind, Look, Outcome, Part, Pick, Taken, Unit, Work};
use crate::closed::open_darts;
use crate::facing::comes_from;
use crate::made::curve::bent;
use crate::measure::{length, seam_line, seams};
use crate::shape::{Line, Piece, SAME, backwards};
use crate::split::{Half, crossings, moved, split};

/// The most that two shoulders may differ and still be laid together (cm).
const EVEN: f64 = 1.0;

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        ("yoke", "Shoulder Yoke"),
        "Yokes",
        "The upper part of the back and of the front becomes a yoke. The pieces themselves stay.",
        vec![Ask::one(Pick::Seam, "Shoulder of the back"), Ask::maybe(Pick::Seam, "Shoulder of the front")],
        vec![
            Field::cm("depth", "Depth at the Centre of the Back", 11.0, 0.0, 40.0),
            Field::cm("rise", "Higher at the Armhole by", 0.0, 0.0, 10.0),
            Field::cm("dart", "Taken off the Lower Back at the Armhole", 0.6, 0.0, 3.0),
            Field::number("over", "That Runs Out from the Armhole over", Unit::Percent, 100.0, 30.0, 100.0),
            Field::cm("neck", "In Front, down the Neck", 4.0, 0.5, 20.0),
            Field::cm("arm", "In Front, down the Armhole", 6.0, 0.5, 25.0),
            Field::tick("joined", "Yoke in One, without a Shoulder Seam", true),
            Field::tick("pleat", "Pleat in the Centre of the Back", false),
            Field::choice("fold", "The Pleat", &[("box", "Box Pleat, on Top"), ("inverted", "Inverted Pleat, Underneath")]).with("pleat", 1),
            Field::cm("deep", "Depth of the Pleat", 3.2, 0.5, 12.0).with("pleat", 1),
            other(),
        ],
    )]
}

/// The seams beside the shoulder of a piece, seen from the neck: the shoulder runs from the neck to the armhole.
struct Top {
    e: Edge,
    /// From the shoulder down.
    neck: Line,
    armhole: Line,
    /// The centre from the neck down.
    centre: Line,
}

fn top(w: &Work<'_>, at: (&Taken, &Given)) -> Res<Top> {
    let e = Edge::clicked(at, End::Upper, w.on("other"))?;
    let all = seams(&e.line);
    let n = all.len();
    let own = all.iter().position(|s| s.start.distance(e.a) < 1e-6 && s.end.distance(e.b) < 1e-6).ok_or(MOVE)?;
    let ends = open_darts(&e.line).into_iter().flat_map(|d| d.ends).collect::<Vec<_>>();
    if ends.iter().any(|p| p.distance(e.a) < 0.05 || p.distance(e.b) < 0.05) {
        return Err("A dart lies in the shoulder. Move it to another place first".into());
    }
    if n < 5 {
        return Err("This piece has no neck and no armhole beside the shoulder".into());
    }
    let of = |i: usize| all.get(i % n).map(|s| seam_line(&e.line, s)).ok_or(MOVE);
    Ok(Top { neck: backwards(&of(own + n - 1)?), armhole: of(own + 1)?, centre: backwards(&of(own + n - 2)?), e })
}

/// The two parts of a piece, the one with the shoulder first.
fn halves(piece: &Piece, line: &Line, shoulder: Point) -> Res<[Half; 2]> {
    let [a, b] = split(piece, line, 0.05).map_err(|e| e.to_string())?;
    let on = |h: &Half| h.piece.outline.nearest(shoulder).is_some_and(|n| n.distance < 0.01);
    if on(&a) { Ok([a, b]) } else { Ok([b, a]) }
}

/// A new part from one of them, with the lines that lay on it.
fn made(name: &'static str, half: &Half, (piece, old): (usize, &Line)) -> Part {
    let mut p = Part::new(name, half.piece.outline.clone());
    p.from = Some((piece, comes_from(&half.piece.outline, old)));
    p.lines = half.piece.inner.iter().map(|l| drawn(l.clone(), "Hilfslinie", Look::Plain)).collect();
    p
}

pub fn yoke(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let back = top(w, (t, given))?;
    let old = &given.piece.outline;
    let shoulder = back.e.at(0.5 * back.e.length).0;
    let (p, down) = super::edge::walk(&back.centre, w.get("depth"));
    let mut upper = Part::new("Passe hinten", old.clone());
    upper.from = Some((t.piece, (0..old.segments()).map(Some).collect()));
    upper.lines = given.piece.inner.iter().map(|l| drawn(l.clone(), "Hilfslinie", Look::Plain)).collect();
    if w.get("depth") > SAME {
        if w.get("depth") > length(&back.centre) - 1.0 {
            return Err("The yoke is deeper than the back is long".into());
        }
        let side = Vec2::new(-down.y, down.x);
        let inward = if side.dot(shoulder - p) > 0.0 { side } else { -side };
        let ray = Line::polyline([p, p + inward * 1e3]);
        let hit = crossings(&ray, &back.armhole).into_iter().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
        let hit = hit.and_then(|q| back.armhole.nearest(q)).ok_or("The yoke must end at the armhole. Make it less deep")?;
        let level = (0..hit.seg).map(|i| crate::measure::segment_length(&back.armhole, i)).sum::<f64>() + back.armhole.into_segment(&hit);
        let (high, low) = (level - w.get("rise"), level - w.get("rise") + w.get("dart"));
        if high < 0.5 || low > length(&back.armhole) - 0.5 {
            return Err("The yoke must end at the armhole. Make it less deep".into());
        }
        // Square to the centre, and from there to the armhole.
        let edge = |cm: f64| {
            let q = super::edge::walk(&back.armhole, cm).0;
            if (q - p).dot(down).abs() < 1e-6 {
                return Line::polyline([p, q]);
            }
            let third = (q - p).dot(inward) / 3.0;
            bent(p, inward * third, q, (q - p - inward * (1.5 * third)) * (2.0 / 3.0))
        };
        let [yoke, _] = halves(&given.piece, &edge(high), shoulder)?;
        // What is taken off can run out into the seam of the yoke before the centre.
        let over = 0.01 * w.get("over");
        let below = if over < 1.0 - 1e-9 && w.get("dart") > SAME {
            let (upper, q) = (edge(high), super::edge::walk(&back.armhole, low).0);
            let [stays, rest] =
                crate::lay_on::run::cut(&upper, (1.0 - over) * length(&upper)).ok_or("The yoke must end at the armhole. Make it less deep")?;
            let (m, way) = (crate::lay_on::run::start(&rest), crate::lay_on::run::leaves(&rest));
            let third = way * (m.distance(q) / 3.0);
            let turn = bent(m, third, q, (q - m - third * 1.5) * (2.0 / 3.0));
            crate::lay_on::run::chain(&[&stays, &turn])
        } else {
            edge(low)
        };
        let [_, lower] = halves(&given.piece, &below, shoulder)?;
        upper = made("Passe hinten", &yoke, (t.piece, old));
        let long = length(&below);
        let mut below = made("Rückenteil unten", &lower, (t.piece, old));
        if w.on("pleat") {
            pleat(w, &mut below, (p, back.centre.nodes.last().ok_or(MOVE)?.p))?;
        }
        below.fold = true;
        out.say("Seam on the back yoke", length(&edge(high)), Unit::Cm);
        out.say("Seam on the lower back, pleat laid", long, Unit::Cm);
        out.parts.push(cut(below, 1, down));
    }
    upper.fold = true;
    let front = w.taken(1).map(|(s, given)| {
        other_piece(t, s)?;
        let front = top(w, (s, given))?;
        let (neck, arm) = (w.get("neck"), w.get("arm"));
        if neck > length(&front.neck) - 0.5 || arm > length(&front.armhole) - 0.5 {
            return Err::<_, String>("The front yoke is deeper than the neck or the armhole".into());
        }
        let (a, b) = (super::edge::walk(&front.neck, neck).0, super::edge::walk(&front.armhole, arm).0);
        let [yoke, lower] = halves(&given.piece, &Line::polyline([a, b]), front.e.at(0.5 * front.e.length).0)?;
        let way = super::edge::walk(&front.centre, 0.1).1;
        out.parts.push(cut(made("Vorderteil unten", &lower, (s.piece, &given.piece.outline)), 2, way));
        out.say("Seam on the front yoke and on the lower front", a.distance(b), Unit::Cm);
        Ok((front, cut(made("Passe vorn", &yoke, (s.piece, &given.piece.outline)), 2, way)))
    });
    let mut upper = cut(upper, 1, down);
    if let Some((front, yoke)) = front.transpose()? {
        out.say("Shoulder of the back", back.e.length, Unit::Cm);
        out.say("Shoulder of the front", front.e.length, Unit::Cm);
        if w.on("joined") {
            upper = joined((&back.e, upper), (&front.e, yoke))?;
        } else {
            out.parts.push(yoke);
        }
    }
    if out.parts.is_empty() {
        return Err("There is no yoke. Give the back a depth or click the front too".into());
    }
    if w.get("depth") > SAME || w.taken(1).is_some() && w.on("joined") {
        if w.get("depth") <= SAME {
            upper.name = "Rückenteil".into();
        }
        out.parts.push(upper);
    }
    out.notes.push("The first pieces stay as they are. Take the new ones for the garment");
    Ok(out)
}

/// The centre of the lower back, from `a` to `b`, goes on for a pleat.
fn pleat(w: &Work<'_>, part: &mut Part, (a, b): (Point, Point)) -> Res<()> {
    let all = seams(&part.outline);
    let near = |p: Point, q: Point| p.distance(q) < 1e-4;
    let (s, forth) = all
        .iter()
        .find_map(|s| if near(s.start, a) && near(s.end, b) { Some((s, true)) } else { (near(s.start, b) && near(s.end, a)).then_some((s, false)) })
        .ok_or("The centre of the back must be straight for a pleat")?;
    let mut e = Edge::of(&part.outline, s, forth)?;
    let made = e.layers(&[w.get("deep"); 2])?;
    let change = e.change(0);
    if let (Some(outline), Some((_, from))) = (change.outline, part.from.as_mut()) {
        *from = change.segments.iter().map(|i| i.and_then(|i| from.get(i).copied().flatten())).collect();
        part.outline = outline;
    }
    // The fold to be seen: at the centre for an inverted pleat, the other one for a box pleat.
    let seen = if w.count("fold") == 0 { 1 } else { 0 };
    for (k, l) in made.folds.into_iter().enumerate() {
        part.lines.push(drawn(l, if k == seen { FOLD } else { "Faltenlinie" }, if k == seen { Look::Fold } else { Look::Plain }));
    }
    Ok(())
}

/// The front yoke laid to the back one at the shoulder, their necks on each other.
fn joined((b, back): (&Edge, Part), (f, front): (&Edge, Part)) -> Res<Part> {
    if (b.length - f.length).abs() > EVEN {
        return Err("The two shoulders are too unlike to be laid together. Leave the shoulder seam in".into());
    }
    b.straight()?;
    f.straight()?;
    let edge = |e: &Edge, p: &Part| {
        let s = seams(&p.outline).into_iter().find_map(|s| {
            let near = |p: Point, q: Point| p.distance(q) < 1e-4;
            if near(s.start, e.a) && near(s.end, e.b) { Some((s, true)) } else { (near(s.start, e.b) && near(s.end, e.a)).then_some((s, false)) }
        });
        s.ok_or_else(|| MOVE.to_string()).and_then(|(s, forth)| Edge::of(&p.outline, &s, forth))
    };
    let (mut one, two) = (edge(b, &back)?, edge(f, &front)?);
    if let Some((_, from)) = &back.from {
        one.from = one.from.iter().map(|i| i.and_then(|i| from.get(i).copied().flatten())).collect();
    }
    let (u, v) = (f.chord(), b.chord());
    let turn = Affine::translate(b.a.to_vec2()) * Affine::rotate(u.cross(v).atan2(u.dot(v))) * Affine::translate(-f.a.to_vec2());
    // On the other side of the shoulder than the back.
    let there = turn * (f.a - f.out(u)) - b.a;
    let turn = if there.dot(b.out(v)) < 0.0 { Affine::reflect(b.a, v) * turn } else { turn };
    let (mut rest, from) = one.run(one.b, one.a)?;
    let mut other = two.run(two.b, two.a)?.0.turned(turn);
    let middle = b.b.midpoint(turn * f.b);
    for l in [&mut rest, &mut other] {
        if let Some(n) = l.nodes.first_mut() {
            *n = moved(*n, middle);
        }
    }
    let count = other.segments();
    let (outline, from) = around(vec![(rest, from), reversed((other, vec![None; count]))]);
    let mut p = Part { name: "Passe".into(), outline, ..back };
    p.from = p.from.map(|(piece, _)| (piece, from));
    p.lines.extend(front.lines.into_iter().map(|d| drawn(d.line.turned(turn), d.name, d.look)));
    p.lines.push(drawn(Line::polyline([b.a, middle]), "Schulterlinie", Look::Plain));
    p.notches.push(middle);
    Ok(p)
}

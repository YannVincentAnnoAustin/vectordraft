//! Pleats that open at the hem: a box pleat along the crease, or a fan of folds at the side seam.

use kurbo::{Affine, Point, Vec2};

use super::{
    Ask, Drawn, FOLDS, FRONT, Field, Kind, Leg, Look, NARROW, Outcome, Pick, Res, Run, Work, change, cm, drawn, fold, kind, leg, line, on_leg, said,
};
use crate::book::Change;
use crate::shape::{Line, Node};
use crate::trousers::opened::evened;
use crate::trousers::run::unit;
use crate::trousers::strip::fold_edge;

pub(super) fn kinds() -> Vec<Kind> {
    vec![kind(
        FOLDS,
        "hemPleats",
        "Pleats at the Hem",
        "The leg opens towards the hem: with a box pleat along the crease below the knee, or with a fan of folds at the side seam.",
        vec![FRONT, Ask::maybe(Pick::Seam, "Inner leg seam of the back")],
        vec![
            Field::choice("pleat", "Pleats", &[("box", "Box Pleat Along the Crease"), ("fan", "Fan at the Side Seam")]),
            Field::cm("opening", "Cloth in the Pleat at the Hem", 6.0, 1.0, 16.0).with("pleat", 0),
            Field::cm("open", "Open Above the Hem", 8.0, 0.0, 30.0).with("pleat", 0),
            Field::cm("tall", "Height of the Fan", 35.0, 8.0, 60.0).with("pleat", 1),
            Field::cm("wide", "Width on Each Piece", 10.0, 2.0, 30.0).with("pleat", 1),
            Field::count("folds", "Folds on Each Piece", 3.0, 1.0, 8.0).with("pleat", 1),
            Field::count("shift", "Folds the Seam Moves to the Back", 0.0, 0.0, 2.0).with("pleat", 1),
        ],
    )]
}

pub(super) fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut legs = vec![leg(w, 0).map_err(said)?];
    if w.taken(1).is_some() {
        let back = leg(w, 1).map_err(said)?;
        if legs.iter().any(|l| l.0 == back.0) {
            return Err(crate::trousers::TrouserError::OnePiece.to_string());
        }
        legs.push(back);
    }
    let mut out = Outcome::default();
    if w.count("pleat") == 0 {
        for (i, (piece, before)) in legs.iter().enumerate() {
            let (c, wide) = boxed(w, *piece, before)?;
            out.changes.push(c);
            let front = i == 0;
            cm(&mut out, if front { "Hem before, front" } else { "Hem before, back" }, before.hem.length());
            cm(&mut out, if front { "Hem with the pleat laid, front" } else { "Hem with the pleat laid, back" }, wide);
        }
        out.notes.push("The knee line sinks a little at the crease: press it into shape");
        return Ok(out);
    }
    let folds = w.count("folds").max(1);
    let shift = w.count("shift");
    if shift > 0 && (legs.len() < 2 || shift >= folds) {
        return Err("The seam can't move to the back by this many folds".into());
    }
    for (i, (piece, before)) in legs.iter().enumerate() {
        let count = if i == 0 { folds + shift } else { folds - shift };
        let (c, seam, hem) = fan(w, *piece, before, count, w.get("wide") / folds as f64)?;
        out.changes.push(c);
        let front = i == 0;
        cm(&mut out, if front { "Seam below the top of the fan, front" } else { "Seam below the top of the fan, back" }, seam);
        cm(&mut out, if front { "Hem with the fan open, front" } else { "Hem with the fan open, back" }, hem);
    }
    out.notes.push("Fold the fan along the lines and hold its top with cross stitches by hand");
    Ok(out)
}

fn boxed(w: &Work<'_>, piece: usize, before: &Leg) -> Res<(Change, f64)> {
    let mut leg = before.clone();
    let knee = leg.knee().ok_or_else(|| crate::trousers::TrouserError::NoKnee.to_string())?;
    let (s, i) = (leg.side.at_height(knee).ok_or(NARROW)?, leg.inseam.at_height(knee).ok_or(NARROW)?);
    let crease = kurbo::Line::new((0.0, knee), (0.0, 500.0));
    let k = leg.hem.line.iter_segments().find_map(|s| crate::meet::hits(&s, crease).into_iter().next().map(|h| crease.p0.lerp(crease.p1, h.on_line)));
    let place = leg.hem.line.nearest(k.ok_or(NARROW)?).ok_or(NARROW)?;
    let (inner, outer) = leg.hem.split(&place);
    let low = place.p.y - knee;
    let half = 0.5 * w.get("opening");
    if half > 0.3 * low {
        return Err(NARROW.into());
    }
    // Both halves of the leg turn about the ends of the knee line.
    let about = |at: Point, by: f64| {
        let arm = place.p - at;
        let angle = (by / arm.hypot()).asin();
        // Turned until the hem at the crease is `by` farther out.
        let level = |a: f64| (Affine::rotate_about(a, at) * place.p).x - by;
        crate::trousers::run::solved(0.0, -2.5 * angle, level).map(|a| Affine::rotate_about(a, at))
    };
    let (left, right) = (about(s.p, -half).ok_or(NARROW)?, about(i.p, half).ok_or(NARROW)?);
    let top = Point::new(0.0, knee);
    let apex = (left * top).midpoint(right * top);
    let (outer, inner) = (outer.turned(left), inner.turned(right));
    let (a, b) = (outer.start(), inner.end());
    let angle = (a - apex).cross(b - apex).atan2((a - apex).dot(b - apex));
    let one = fold_edge(&outer, apex, angle).ok_or(NARROW)?;
    let two = fold_edge(&inner.back(), apex, -angle).ok_or(NARROW)?;
    let [one, two] = [one, two].map(|[r, _]| r);
    let m = one.end().midpoint(two.end());
    let hidden = |r: &Run| Run { line: crate::lay_on::run::pulled(&r.line, m - r.end()), from: r.from.clone() };
    let laid = outer.length() + inner.length();
    let (side_low, side_up) = leg.side.split(&s);
    let (in_up, in_low) = leg.inseam.split(&i);
    let corner = |p: Point| Node::corner(p);
    let area = |r: &Run, more: [Point; 2]| {
        let mut nodes = r.line.nodes.clone();
        nodes.extend(more.map(corner));
        Line { nodes, closed: true }.without_doubles()
    };
    let parts = [(area(&side_low, [top, place.p]), left), (area(&in_low, [place.p, top]), right)];
    leg.carry(&parts);
    let long = [leg.side.length(), leg.inseam.length()];
    leg.side = side_low.turned(left).then(side_up);
    leg.inseam = in_up.then(in_low.turned(right));
    evened(&mut leg.side, s.p);
    evened(&mut leg.inseam, i.p);
    // Evening out changes the seams by a hair; the hem corners make that good.
    let side = leg.side.back().with_length(long[0]).ok_or(NARROW)?.back();
    let inseam = leg.inseam.with_length(long[1]).ok_or(NARROW)?;
    leg.hem = inner.then(hidden(&two)).then(hidden(&one).back()).then(outer);
    crate::trousers::set_hem(&mut leg, side, inseam);
    let up = |p: Point| p + w.get("open").min(0.9 * p.distance(apex)) * unit(apex - p);
    let mut lines = vec![fold(apex, a), fold(apex, b), drawn(line([apex, m]), "Faltenmitte", Look::Help)];
    if w.get("open") > 0.05 {
        lines.push(drawn(line([up(a), up(b)]), "Falte zugesteppt bis hier", Look::Help));
    }
    let y = |p: Point| p.lerp(apex, 0.05);
    lines.push(drawn(line([y(a), y(m)]), "Faltenrichtung", Look::Arrow));
    lines.push(drawn(line([y(b), y(m)]), "Faltenrichtung", Look::Arrow));
    let mut c = change(w, piece, before, leg);
    c.lines = on_leg(before, lines);
    c.notches = [a, m, b].map(|p| before.home() * p).to_vec();
    Ok((c, laid))
}

/// A fan of `count` folds, each `wide`, at the side below the top of the fan.
fn fan(w: &Work<'_>, piece: usize, before: &Leg, count: usize, wide: f64) -> Res<(Change, f64, f64)> {
    let mut leg = before.clone();
    let tall = w.get("tall");
    if leg.side.length() - tall < 25.0 {
        return Err("The fan must begin below the hip".into());
    }
    let (low, up) = leg.side.split_along(tall);
    let (o, p) = (low.end(), low.start());
    let far = p - o;
    let each = wide / tall;
    if each * count as f64 > 2.2 {
        return Err(NARROW.into());
    }
    // From the hem corner round the top of the fan. The new seam gets as long as the old one, which may be curved.
    let whole = count as f64;
    let at = |k: f64| {
        let long = far.hypot() + (tall - far.hypot()) * k / whole;
        o + long * (Affine::rotate(k * each) * unit(far).to_point()).to_vec2()
    };
    let mut lines: Vec<Drawn> = vec![];
    let mut arc = Run::default();
    let mut notches = vec![before.home() * o];
    for k in 0..count {
        let (a, b) = (at(k as f64), at(k as f64 + 1.0));
        let across = |p: Point| Vec2::new(o.y - p.y, p.x - o.x);
        let reach = 4.0 / 3.0 * (0.25 * each).tan();
        arc = arc.then(Run::curve(a, a + reach * across(a), b - reach * across(b), b, None));
        lines.push(fold(o, a));
        if k > 0 {
            notches.push(before.home() * a);
        }
    }
    let end = arc.end();
    notches.push(before.home() * p);
    leg.hem = leg.hem.then(arc);
    leg.side = Run::straight([end, o], low.first()).then(up);
    if crate::shape::crosses_itself(&leg.outline()) {
        return Err(NARROW.into());
    }
    let hem = leg.hem.length();
    let mut c = change(w, piece, before, leg);
    c.lines = on_leg(before, lines);
    c.notches = notches;
    Ok((c, end.distance(o), hem))
}

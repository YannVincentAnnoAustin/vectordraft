//! Darts that change places: made several, spread over several places, turned into a drawn line, and a wedge
//! taken off an edge that would gape.

use kurbo::{Affine, Point};

use super::super::{Change, Inner, Outcome, Unit, Work};
use super::draw::lines;
use super::shared::{Base, ONE_TIP, REACH, Res, dart_near, origins, said, stays};
use super::turning::{Turning, bare, leg_lengths};
use super::yoke::evened;
use crate::closed::{OpenDart, Several, open_darts, several as made_several, unlike};
use crate::shape::{Line, Node, crosses_itself};
use crate::split::moved;
use crate::spread::{Opening, spread};

/// The end of a drawn line that is nearer to the dart's tip than this means the tip (cm).
const AT_TIP: f64 = 1.5;

/// One dart as several, or a shorter one.
pub fn several(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let dart = dart_near(&base.piece, t.at)?;
    if w.count("make") == 2 {
        return super::reshape::aside::moved(w, &base, &dart);
    }
    let outer = if w.count("make") == 0 { w.get("outer") } else { 0.0 };
    if outer > 0.0 && (w.count("count") != 2 || outer > dart.mouth() - 0.2) {
        return Err("Only one of two darts can get a width of its own, and it has to be narrower than the old dart".into());
    }
    let how = if w.count("make") == 1 {
        Several { count: 1, tips: 5.0, mouths: 0.0, short: w.get("shorter") }
    } else {
        let count = w.count("count");
        // Only two darts can start at the same point.
        let mouths = if count > 2 || w.get("mouths") > 0.0 || outer > 0.0 { w.get("mouths").max(0.5) } else { 0.0 };
        Several { count, tips: w.get("tips"), mouths, short: w.get("short") }
    };
    let made = if outer > 0.0 {
        // Which of the two lies farther from the centre: along the outline the first end of the dart comes first.
        let last = super::reshape::aside::far_end(w, &base.piece.outline, &dart)? == 1;
        unlike(&base.piece, &dart, &how, Some((outer, last)))
    } else {
        made_several(&base.piece, &dart, &how)
    };
    let made = made.map_err(said)?;
    let new = made.piece.outline;
    if crosses_itself(&new) {
        return Err(super::super::NO_ROOM.into());
    }
    let mut out = Outcome::default();
    out.say("Width of the old dart", dart.mouth(), Unit::Cm);
    if outer > 0.0 {
        let mut darts = made.darts.clone();
        darts.sort_by(|a, b| (a.mouth() - outer).abs().total_cmp(&(b.mouth() - outer).abs()));
        let told = [("Width of the dart at the side", "Length of the dart at the side"), ("Width of the other dart", "Length of the other dart")];
        for (d, (wide, long)) in darts.iter().zip(told) {
            out.say(wide, d.mouth(), Unit::Cm);
            out.say(long, leg_lengths(&new, d)[0], Unit::Cm);
        }
    } else {
        out.say("Width of each new dart", made.darts.first().map_or(0.0, OpenDart::mouth), Unit::Cm);
        out.say("Length of each new dart", made.darts.first().map_or(0.0, |d| leg_lengths(&new, d)[0]), Unit::Cm);
    }
    told_edge(&mut out, &base.piece.outline, &new, &[]);
    out.changes.push(Change {
        piece: base.index,
        segments: origins(&new, &base.given.piece.outline, &stays),
        inner: Some(base.inner(&new)),
        outline: Some(new),
        ..Change::default()
    });
    Ok(out)
}

fn told_edge(out: &mut Outcome, old: &Line, new: &Line, known: &[OpenDart]) {
    out.say("Edge without the darts before", bare(old, &[]), Unit::Cm);
    out.say("Edge without the darts after", bare(new, known), Unit::Cm);
}

/// One dart opened at several places instead.
pub fn places(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let dart = dart_near(&base.piece, t.at)?;
    let outline = &base.piece.outline;
    let mut at: Vec<(f64, Point)> = vec![];
    // Where each one is on the outline from the dart on.
    let along = |p: Point| outline.nearest(p).map(|n| (n.seg as f64 + n.t, n.p));
    let first = along(dart.ends[1]).map_or(0.0, |a| a.0 - 1e-9);
    for t in w.all(1) {
        if t.piece != base.index {
            return Err("The new places must be on the same piece".into());
        }
        let (k, p) = along(t.at).ok_or(super::super::NO_ROOM)?;
        let k = if k < first { k + outline.nodes.len() as f64 } else { k };
        if dart.ends.iter().any(|e| e.distance(p) < 0.3) {
            return Err("Click new places away from the old dart".into());
        }
        if at.iter().all(|(_, q)| q.distance(p) > 0.3) {
            at.push((k, p));
        }
    }
    // Up to the next dart at the same tip the farthest place comes first, beyond it the nearest to that dart:
    // then the old dart always lies beside the next place.
    let turn = |k: f64| if k < first { k + outline.nodes.len() as f64 } else { k };
    let others = open_darts(outline).into_iter().filter(|d| d.tip.distance(dart.tip) < ONE_TIP && *d != dart);
    let next = others.filter_map(|d| along(d.ends[0])).map(|a| turn(a.0)).fold(f64::INFINITY, f64::min);
    let rank = |k: f64| if next.is_finite() && k < next { -k } else { k };
    at.sort_by(|a, b| rank(a.0).total_cmp(&rank(b.0)));
    let mut now = Turning::new(&base);
    let mut old = Some(dart);
    let mut left = 1.0;
    let each = (1.0 - 0.01 * w.get("keep")) / at.len() as f64;
    let mut new = vec![];
    for (_, p) in &at {
        let d = old.ok_or(super::super::NO_ROOM)?;
        let line = Line::polyline([now.go(*p), dart.tip]);
        let share = if left - each < 1e-9 { 1.0 } else { each / left };
        old = now.open(&d, &line, share)?.1;
        left -= each;
        new.push(p);
    }
    // Every one is found again on the finished piece: the later turns moved it.
    let all = open_darts(&now.piece.outline);
    let short = w.get("short");
    let is_new = |d: &&OpenDart| {
        d.tip.distance(dart.tip) < 1e-3
            && at.iter().any(|(_, p)| now.back(d.ends[0]).iter().chain(&now.back(d.ends[1])).any(|q| q.distance(*p) < 1e-4))
    };
    let made: Vec<(OpenDart, f64)> = all.iter().filter(is_new).map(|d| (*d, short)).collect();
    let mut out = Outcome::default();
    let (change, made) = now.change(&base, dart.tip, &made)?;
    out.say("Angle of the old dart before", dart.angle.to_degrees(), Unit::Degrees);
    out.say("Angle that stays there", old.map_or(0.0, |d| d.angle.to_degrees()), Unit::Degrees);
    out.say("Angle of each new dart", dart.angle.to_degrees() * each, Unit::Degrees);
    finish(out, &base, change, &made)
}

fn finish(mut out: Outcome, base: &Base<'_>, change: Change, made: &[OpenDart]) -> Res<Outcome> {
    if let Some(new) = &change.outline {
        if crosses_itself(new) {
            return Err(super::super::NO_ROOM.into());
        }
        told_edge(&mut out, &base.piece.outline, new, made);
    }
    out.changes.push(change);
    Ok(out)
}

/// `line` from its outer end to `tip`: bent to it when it ends or runs near, led on straight otherwise.
fn to_tip(line: &Line, tip: Point) -> Line {
    let mut line = line.clone();
    let far = |n: Option<&Node>| n.map_or(f64::INFINITY, |n| n.p.distance(tip));
    if far(line.nodes.first()) < far(line.nodes.last()) {
        line = crate::shape::backwards(&line);
    }
    if far(line.nodes.last()) >= AT_TIP {
        let near = line.nearest(tip).filter(|n| n.distance < AT_TIP);
        if let Some(i) = near.and_then(|n| line.insert(n.seg, n.t)) {
            line.nodes.truncate(i + 1);
        } else {
            line.nodes.push(Node::corner(tip));
        }
    }
    if let Some(n) = line.nodes.last_mut() {
        *n = moved(*n, tip);
        n.h_out = tip;
    }
    line
}

/// One dart turned into a drawn line, straight or curved.
pub fn into_line(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let drawn = lines(w, 1);
    let base = Base::new(w, t.piece, &drawn)?;
    let dart = dart_near(&base.piece, t.at)?;
    let line = to_tip(drawn.first().ok_or(super::super::NO_ROOM)?, dart.tip);
    let line = super::shared::from_edge(&base.piece.outline, &line).ok_or("The line must begin at the edge of this piece")?;
    let mut now = Turning::new(&base);
    let (new, left) = now.open(&dart, &line, 0.01 * w.get("share"))?;
    let (change, made) = now.change(&base, dart.tip, &[(new, w.get("short"))])?;
    let mut out = Outcome::default();
    out.say("Width of the old dart", dart.mouth(), Unit::Cm);
    out.say("Width that stays there", left.map_or(0.0, |d| d.mouth()), Unit::Cm);
    out.say("Width of the new dart", new.mouth(), Unit::Cm);
    if let Some(o) = &change.outline {
        let long = made.first().map_or([0.0; 2], |d| leg_lengths(o, d));
        out.say("One leg of the new dart", long[0], Unit::Cm);
        out.say("Other leg of the new dart", long[1], Unit::Cm);
    }
    finish(out, &base, change, &made)
}

/// A wedge taken off an edge, to a dart's tip or another place.
pub fn wedge(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let outline = &base.piece.outline;
    let end = match w.taken(1) {
        Some((e, _)) if e.piece != base.index => return Err("Click two places on the same piece".into()),
        Some((e, _)) => e.at,
        None => {
            let tips = open_darts(outline).into_iter().map(|d| d.tip);
            tips.min_by(|a, b| a.distance(t.at).total_cmp(&b.distance(t.at))).ok_or("This piece has no open dart: click where the wedge ends")?
        }
    };
    // Near a dart the wedge ends at its tip.
    let end = open_darts(outline).into_iter().map(|d| d.tip).find(|p| p.distance(end) < AT_TIP).unwrap_or(end);
    let by = w.get("amount");
    let old = Turning::new(&base);
    let from: Vec<Inner> = base.inner(outline);
    let hold = super::shared::centre(outline).map(|(p, _)| p);
    let opening = Opening { start: t.at, end, at_start: -by, at_end: 0.0 };
    let made = spread(&old.piece, &[opening], hold, false, REACH).map_err(said)?;
    let ways: Vec<Affine> = made.parts.iter().map(|(_, m)| m.inverse()).collect();
    let mut new = made.outline;
    let corner = outline.nodes.iter().any(|n| n.p.distance(t.at) < 0.1);
    let at = made.parts.iter().map(|(_, m)| *m * t.at).fold(Point::ZERO, |s, p| s + 0.5 * p.to_vec2());
    if w.on("round") && !corner {
        new = evened(&new, at, 1.0);
    }
    if crosses_itself(&new) {
        return Err(super::super::NO_ROOM.into());
    }
    let mut out = Outcome::default();
    out.say("Edge without the darts before", bare(outline, &[]), Unit::Cm);
    out.say("Edge without the darts after", bare(&new, &[]), Unit::Cm);
    if let Some(d) = open_darts(outline).iter().find(|d| d.tip.distance(end) < 1e-6) {
        let now =
            open_darts(&new).into_iter().filter(|x| x.tip.distance(end) < 1e-6 || made.parts.iter().any(|(_, m)| x.tip.distance(*m * end) < 1e-6));
        out.say("Width of the dart before", d.mouth(), Unit::Cm);
        out.say(
            "Width of the dart now",
            now.map(|x| x.mouth()).min_by(|a, b| (a - d.mouth()).abs().total_cmp(&(b - d.mouth()).abs())).unwrap_or(0.0),
            Unit::Cm,
        );
        out.notes.push("The dart takes up the wedge and is wider now");
    }
    let old_edge = &base.given.piece.outline;
    // An evened stretch lies on neither of the old edges: it takes the place of the nearest one.
    let mut segments = origins(&new, old_edge, &|p| ways.iter().map(|m| *m * p).collect());
    for (i, s) in segments.iter_mut().enumerate().filter(|(_, s)| s.is_none()) {
        let middle = new.segment(i).map_or(Point::ZERO, |c| kurbo::ParamCurve::eval(&c, 0.5));
        *s = old_edge.nearest(middle).filter(|n| n.distance < 1.5 * by).map(|n| n.seg);
    }
    out.changes.push(Change {
        piece: base.index,
        segments,
        inner: Some(
            made.inner
                .into_iter()
                .filter_map(|l| from.get(l.from).map(|i| Inner { line: l.line, from: i.from, divided: i.divided || l.divided }))
                .collect(),
        ),
        moved: made.parts.iter().filter(|(_, m)| *m != Affine::IDENTITY).map(|(l, m)| (l.turned(*m), *m)).collect(),
        outline: Some(new),
        ..Change::default()
    });
    Ok(out)
}

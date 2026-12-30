//! A sleeve with a tab that reaches over the shoulder to the neck, with a fold beside it in front and behind.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{FOLD, LAID, Res, any, arrow, drawn, eased_at, kept, mirror, on, piece_of, trimmed};
use crate::book::arms::found::{self, BodyAt};
use crate::book::arms::set_in::{Arm, Runs};
use crate::book::arms::walk::along;
use crate::book::arms::{BACK, CAP, FRONT, swapped};
use crate::book::{Ask, Change, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, curve, end, far_along, hit, long, solve, start, straight};
use crate::shape::{Line, backwards};

pub const KEY: &str = "shoulderTab";
const TAB: &str = "Schulterriegel";
/// Where the shoulder begins to bend into the upper arm, before its end, and where that is done below the top (cm).
const BEND: (f64, f64) = (1.0, 5.0);
/// Both halves of the tab part from each other over this length (cm).
const SOON: f64 = 1.0;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve with a Tab on the Shoulder",
        chapter: CHAPTER,
        about: "The sleeve goes on as a tab that lies on the shoulder and ends beside the neck; a fold opens on either side of it.",
        asks: vec![Ask::one(Pick::Seam, FRONT), Ask::one(Pick::Seam, BACK), Ask::one(Pick::Seam, CAP)],
        fields: vec![
            Field::cm("tabHalf", "Width of the Tab on Each Side of the Shoulder", 3.0, 1.0, 6.0),
            Field::cm("tabLong", "Length of the Tab", 8.5, 2.0, 16.0),
            Field::cm("fromNeck", "Tab Ends before the Neck by", 0.5, 0.0, 8.0),
            Field::cm("gapFront", "Sleeve Lies off the Front Shoulder by", 0.5, 0.0, 3.0),
            Field::cm("gapBack", "Sleeve Lies off the Back Shoulder by", 0.7, 0.0, 3.0),
            swapped(),
        ],
    }
}

/// What both halves are drawn with.
struct Tab {
    wide: f64,
    long: f64,
    top: Point,
    middle: Point,
}

/// Half the sleeve on its side of the shoulder, where the sleeve lies.
struct Half {
    /// The new edge from the underarm up to where the tab leaves the upper arm.
    edge: Line,
    /// From there to the neck: the shoulder seam of the tab.
    shoulder: Line,
    /// How far up the upper arm that is.
    high: f64,
    /// How it turns so that both halves meet along the upper arm.
    turn: f64,
    /// How wide the fold is open.
    open: f64,
    lines: Vec<Drawn>,
    /// The tab as it lies on the piece.
    on_body: Line,
    fold: [Point; 2],
}

fn sine(v: Vec2, towards: Vec2) -> Vec2 {
    let square = Vec2::new(-v.y, v.x);
    if square.dot(towards) < 0.0 { -square } else { square }
}

/// The body laid against this half of the sleeve: from the piece to where the sleeve lies.
fn against(b: &BodyAt, notch: Point, t: &Tab, gap: f64) -> Res<Affine> {
    let high = notch.distance(t.top);
    let sin = gap / high;
    if high < 2.0 || sin.abs() > 0.5 {
        return Err(NO_ROOM.into());
    }
    let cos = (1.0 - sin * sin).sqrt();
    let v = (b.shoulder - b.notch).normalize();
    // Out of the body, where the sleeve lies.
    let out = -sine(v, b.centre[0].midpoint(b.centre[1]) - b.notch);
    let (x, y) = (v * cos + out * sin, out * cos - v * sin);
    let up = (t.top - notch).normalize();
    let into = sine(up, t.middle - notch);
    let frame = |o: Point, x: Vec2, y: Vec2| Affine::new([x.x, x.y, y.x, y.y, o.x, o.y]);
    Ok(frame(notch, up, into) * frame(b.notch, x, y).inverse())
}

/// `cap` runs from the underarm to the top.
fn half(t: &Tab, b: &BodyAt, cap: &Line, notch: Point, gap: f64, from_neck: f64) -> Res<Half> {
    const SHORT: &str = "The tab is too long for this shoulder: make it shorter";
    let by = against(b, notch, t, gap)?;
    let (neck, shoulder) = (by * b.neck, by * b.shoulder);
    let u = (shoulder - neck).normalize();
    let inside = sine(u, notch - shoulder);
    let begins = neck + u * from_neck;
    let corner = begins + inside * t.wide;
    let ends = corner + u * t.long;
    if from_neck + t.long > neck.distance(shoulder) - 0.5 {
        return Err(SHORT.into());
    }
    let arm = t.middle - t.top;
    let way = arm.normalize();
    // The shoulder runs on into the upper arm.
    let (bend, low) = (shoulder - u * BEND.0, t.top + way * BEND.1.min(0.4 * arm.hypot()));
    let outer = chain(&[&straight(t.middle, low), &backwards(&curve(bend, u, low, way)), &straight(bend, begins)]);
    let cut = hit(&outer, ends, u).ok_or(SHORT)?;
    let pivot = on(&outer, cut)?;
    let tip = piece_of(&outer, cut, long(&outer))?;
    // The seam leaves the tab in its own direction and goes on as the cap.
    let whole = long(cap);
    let mark = along(cap, notch).ok_or(NO_ROOM)?;
    let meets = whole - 0.45 * (whole - mark);
    let join = on(cap, meets)?;
    let low_cap = piece_of(cap, 0.0, meets)?;
    let round = curve(ends, u, join, -crate::lay_on::run::arrives(&low_cap));
    let seam = chain(&[&round, &backwards(&low_cap)]);
    // The tab turns until its corner beside the neck lies on the upper arm.
    let to = pivot - t.middle;
    let from = begins - pivot;
    let turn = Affine::rotate_about(from.cross(to).atan2(from.dot(to)), pivot);
    let ends_now = turn * ends;
    let open = ends.distance(ends_now);
    if (ends_now - ends).dot(sine(ends - pivot, begins - ends)) <= 0.05 {
        return Err("The shoulder is too steep for a fold beside the tab".into());
    }
    // Laid, the edge of the fold runs with the seam it lies on.
    let layer = seam.turned(mirror(pivot, ends));
    let bisector = ends.midpoint(ends_now) - pivot;
    let side = |p: Point| bisector.cross(p - pivot);
    let sense = side(ends);
    let deep = solve(|cm| at(&layer, cm).map(|p| side(p) / sense), 0.3 * open, 0.2, [0.0, 0.6 * long(&layer)])
        .ok_or("The fold beside the tab opens too far")?;
    let first = piece_of(&layer, 0.0, deep)?;
    let second = backwards(&first.turned(mirror(pivot, end(&first))));
    let tip = tip.turned(turn);
    // Where the tab leaves the upper arm: as far out as it goes, seen from the hem.
    let axis = pivot - t.middle;
    let out = sine(axis, start(cap) - pivot) * -1.0;
    let reach = |cm: f64| at(&tip, cm).map_or(0.0, |p| (p - t.middle).dot(out) / (p - t.middle).hypot());
    let far = long(&tip);
    let near = (0..=60).map(|k| far * f64::from(k) / 60.0).max_by(|a, b| reach(*a).total_cmp(&reach(*b))).unwrap_or(0.0);
    let (mut lo, mut hi) = ((near - far / 60.0).max(0.0), (near + far / 60.0).min(far));
    for _ in 0..60 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if reach(a) < reach(b) { lo = a } else { hi = b }
    }
    let leaves_at = 0.5 * (lo + hi);
    let q = on(&tip, leaves_at)?;
    let v = q - t.middle;
    let end_tab = turn * corner;
    let edge = chain(&[&low_cap, &backwards(&round), &first, &second, &straight(ends_now, end_tab), &straight(end_tab, turn * begins)]);
    let lines = vec![
        drawn(straight(ends, pivot), FOLD, Look::Fold),
        drawn(straight(ends_now, pivot), LAID, Look::Help),
        arrow(ends.lerp(pivot, 0.35), ends_now.lerp(pivot, 0.35)),
        drawn(Line::polyline([ends_now, turn * (ends - inside * t.wide)]), "Riegelende", Look::Help),
    ];
    let back = by.inverse();
    let on_body = Line::polyline([begins, corner, ends, ends - inside * t.wide]).turned(back);
    let shoulder = piece_of(&tip, leaves_at, far)?;
    Ok(Half { edge, shoulder, high: v.hypot(), turn: v.cross(-arm).atan2(v.dot(-arm)), open, lines, on_body, fold: [ends, ends_now] })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 2)?;
    if arm.is_part() {
        return Err("Use a sleeve in one piece for this".into());
    }
    let mut out = Outcome::default();
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(crate::book::arms::fitting::DARTED);
    }
    let [Some((ft, fg)), Some((bt, bg))] = [w.taken(0), w.taken(1)] else { return Err(NO_ROOM.into()) };
    if ft.piece == bt.piece || [ft.piece, bt.piece].contains(&arm.number()) {
        return Err("Front, back and sleeve must be three pieces".into());
    }
    let bodies = [found::body(ft, fg, 0, None, 0)?, found::body(bt, bg, 1, None, 0)?];
    if bodies.iter().any(|b| !b.shifts.is_empty()) {
        return Err("A dart lies in the armhole, the shoulder or the neck: move it to the waist or to the side first".into());
    }
    let Runs { cap, back, hem, front } = arm.now.clone();
    let (whole, wide) = (long(&cap), long(&hem));
    let top = along(&cap, arm.top).ok_or(NO_ROOM)?;
    let middle = far_along(&hem, arm.middle);
    let t = Tab { wide: w.get("tabHalf"), long: w.get("tabLong"), top: arm.top, middle: on(&hem, middle)? };
    let caps = [piece_of(&cap, 0.0, top)?, piece_of(&cap, whole, top)?];
    let [fb, bb] = &bodies;
    let f = half(&t, fb, &caps[0], arm.notches[0], w.get("gapFront"), w.get("fromNeck"))?;
    let axis = (t.top - t.middle).normalize();
    let round = |a: f64| Affine::rotate_about(a, t.middle);
    // The shoulder seam of the tab, from where both halves have left the upper arm.
    let seam = |h: &Half, high: f64| -> Res<Line> {
        let line = h.shoulder.turned(round(h.turn));
        let far = |cm: f64| at(&line, cm).map(|p| (p - t.middle).hypot() - high);
        let rest = high - h.high;
        let cm = if rest < 1e-6 { 0.0 } else { solve(far, rest, 0.2, [0.0, 0.8 * long(&line)]).ok_or(NO_ROOM)? } + SOON;
        Ok(chain(&[&straight(t.middle + axis * high, on(&line, cm)?), &piece_of(&line, cm, long(&line))?]))
    };
    let seams = |b: &Half| -> Res<[Line; 2]> {
        let high = f.high.max(b.high);
        Ok([seam(&f, high)?, seam(b, high)?])
    };
    let behind = |from: f64| half(&t, bb, &caps[1], arm.notches[1], w.get("gapBack"), from);
    let off = |from: f64| behind(from).and_then(|b| seams(&b)).ok().map(|[f, b]| long(&b) - long(&f));
    let from = halved(off, w.get("fromNeck")).ok_or("Front and back shoulder are too different for this tab")?;
    let b = behind(from)?;
    let [seam_f, seam_b] = seams(&b)?;
    let turns = [f.turn, b.turn].map(round);
    let ends = [chain(&[&f.edge.turned(turns[0]), &backwards(&seam_f)]), chain(&[&b.edge.turned(turns[1]), &backwards(&seam_b)])];
    let hems = [piece_of(&hem, 0.0, middle)?, piece_of(&hem, middle, wide)?];
    let upper = straight(t.top, t.middle);
    let regions = vec![
        (close(&[&caps[0], &upper, &hems[1], &front]), turns[0]),
        (close(&[&backwards(&caps[1]), &back, &hems[0], &backwards(&upper)]), turns[1]),
    ];
    let new_hem = chain(&[&hems[0].turned(turns[1]), &hems[1].turned(turns[0])]);
    let new_hem = eased_at(&new_hem, middle, (0.4 * middle.min(wide - middle)).min(5.0));
    let old = arm.now.clone();
    let now = Runs { cap: chain(&[&ends[0], &backwards(&ends[1])]), back: back.turned(turns[1]), hem: new_hem, front: front.turned(turns[0]) };
    let was = arm.piece().outline;
    arm.parted(regions, now);
    arm.sound()?;
    out.say("Shoulder seam of the tab, front", long(&seam_f), Unit::Cm);
    out.say("Shoulder seam of the tab, back", long(&seam_b), Unit::Cm);
    out.say("Fold beside the tab, front", f.open, Unit::Cm);
    out.say("Fold beside the tab, back", b.open, Unit::Cm);
    out.say("Tab ends before the neck at the back by", from, Unit::Cm);
    out.say("Hem before", wide, Unit::Cm);
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = arm.change();
    let outline = change.outline.take().unwrap_or_default();
    // Only what the sleeve had before knows its allowance.
    let lows = [&caps[0], &caps[1]].map(|c| piece_of(c, 0.0, 0.5 * long(c)));
    let [Ok(lf), Ok(lb)] = lows else { return Err(NO_ROOM.into()) };
    let (nf, nb) = (lf.turned(turns[0]), lb.turned(turns[1]));
    let runs = [(&nf, &lf), (&nb, &lb), (&arm.now.back, &old.back), (&arm.now.hem, &old.hem), (&arm.now.front, &old.front)];
    change.segments = kept(&outline, w.taken(2).map_or(&was, |(_, g)| &g.piece.outline), &runs);
    change.inner = Some(trimmed(&outline, &arm.inner));
    change.outline = Some(outline);
    for (h, by) in [(&f, turns[0]), (&b, turns[1])] {
        change.lines.extend(h.lines.iter().map(|d| Drawn { line: d.line.turned(by), ..d.clone() }));
        change.notches.extend(h.fold.map(|p| by * p));
    }
    out.changes.push(change);
    for (body, h) in [(ft.piece, &f), (bt.piece, &b)] {
        out.changes.push(Change { piece: body, lines: vec![drawn(h.on_body.clone(), TAB, Look::Help)], ..Change::default() });
    }
    let mut facing = Part::new("Besatz Schulterriegel", Line::polygon([(0.0, 0.0), (2.0 * t.wide, 0.0), (2.0 * t.wide, t.long), (0.0, t.long)]));
    facing.notches = vec![Point::new(t.wide, 0.0), Point::new(t.wide, t.long)];
    facing.count = 2;
    out.parts.push(facing.upright());
    out.notes.push("Front and back keep their whole shoulder: the tab lies on it and is caught down by hand");
    out.notes.push("Lay the folds under the tab and sew them closed for a few centimetres");
    Ok(out)
}

/// Where `off` changes its sign nearest to `near`, to within what is seen on paper.
fn halved(off: impl Fn(f64) -> Option<f64>, near: f64) -> Option<f64> {
    let steps = (0..60).flat_map(|k| [near + 0.1 * f64::from(k), near - 0.1 * f64::from(k)]);
    for a in steps {
        let mut ends = [a, a + 0.1];
        let (Some(p), Some(q)) = (off(ends[0]), off(ends[1])) else { continue };
        if p * q > 0.0 {
            continue;
        }
        for _ in 0..40 {
            let half = 0.5 * (ends[0] + ends[1]);
            let v = off(half)?;
            if v.abs() < 1e-7 {
                return Some(half);
            }
            ends[usize::from(v * p <= 0.0)] = half;
        }
        let at = 0.5 * (ends[0] + ends[1]);
        return off(at).filter(|v| v.abs() < 1e-4).map(|_| at);
    }
    None
}

//! Skirts that become several pieces: panels, yokes, facings, wrap fronts, the kilt, vent and lining.

use kurbo::{Affine, Point, Vec2};

use super::draw::{Made, Piece, above_hem, both, change, drawn, fold_lines, pleat_lines, say, single, told, turned, uneven};
use crate::book::{Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::measure::length;
use crate::pleats::Laid;
use crate::shape::Line;
use crate::skirts::{self, Edge, Half, KiltMeasures, Moves, Read, Role, Top, Vent};

/// The names of front and back.
struct Names {
    whole: &'static str,
    panel: &'static str,
    yoke: &'static str,
    facing: &'static str,
}

const NAMES: [Names; 2] = [
    Names { whole: "Vorderrock", panel: "Vorderbahn", yoke: "Passe vorne", facing: "Beleg vorne" },
    Names { whole: "Rückenrock", panel: "Hinterbahn", yoke: "Passe hinten", facing: "Beleg hinten" },
];

/// The place `up` above the lower end of an edge that runs down.
fn from_hem(edge: &Line, up: f64) -> Point {
    crate::made::curve::along(edge, length(edge) - up)
}

/// The edge at the centre of a panel, from its upper end down.
fn left_of(panel: &Half) -> Line {
    crate::shape::backwards(&panel.centre)
}

/// The direction of the middle of a panel, from `up` above the hem down. That is square to the hip.
fn middle(panel: &Half, up: f64) -> Vec2 {
    let at = |up: f64| from_hem(&panel.side, up).midpoint(from_hem(&left_of(panel), up));
    (at(0.0) - at(up)).normalize()
}

/// Which edges of panel `k` of `n` are none that the piece had.
fn new_edges(k: usize, n: usize) -> &'static [Role] {
    match (k == 0, k + 1 == n) {
        (true, true) => &[],
        (true, false) => &[Role::Side],
        (false, true) => &[Role::Centre],
        (false, false) => &[Role::Side, Role::Centre],
    }
}

/// The lengths of the seams between panels must agree in pairs; the first of each is said.
fn seams(out: &mut Outcome, panels: &[Half], names: [&'static str; 2]) {
    for (w, name) in panels.windows(2).zip(names) {
        if let [a, _] = w {
            out.say(name, length(&a.side), Unit::Cm);
        }
    }
}

const FRONT_SEAMS: [&str; 2] = ["First seam in front", "Second seam in front"];
const BACK_SEAMS: [&str; 2] = ["First seam at the back", "Second seam at the back"];

pub(super) fn gores(w: &Work<'_>) -> Made {
    let count = [6, 4, 8, 10, 12].get(w.count("gores")).copied().unwrap_or(6);
    let (shares, centre) = skirts::seams_at(count, 0.01 * w.get("middle"));
    let form = w.count("form");
    let mut out = Outcome::default();
    let mut ends: [Option<Half>; 2] = [None, None];
    let mut hems = [0.0; 2];
    let mut sewn = [0.0; 2];
    let mut godets = 0;
    for (((read, names), end), i) in both(w)?.iter().zip(&NAMES).zip(&mut ends).zip(0..) {
        let Some(read) = read else { continue };
        let half = &read.1.half;
        let up = above_hem(half, w);
        let (from, wide) = match form {
            0 => (up, w.get("flare")),
            1 => (up - w.get("begin"), w.get("godet")),
            _ => (w.get("high"), 0.0),
        };
        if form == 2 && from > up {
            out.notes.push("The godets reach above the hip");
        }
        let plain = skirts::gores(half, &shares, up).map_err(told)?;
        let n = plain.len();
        let mut panels = vec![];
        for (k, p) in plain.iter().enumerate() {
            let mut p = p.with_side_out(from, wide).map_err(told)?;
            if centre || k > 0 {
                p = p.with_centre_out(from, wide).map_err(told)?;
            }
            panels.push(p);
        }
        for (k, (p, narrow)) in panels.iter().zip(&plain).enumerate() {
            // A centre without a seam lies on the fold.
            let fold = k == 0 && !centre;
            let mut piece = Piece {
                new: new_edges(k, n),
                count: if fold { 1 } else { 2 },
                fold,
                grain: middle(narrow, up),
                ..Piece::new(format!("{} {}", names.panel, k + 1), read)
            };
            if n == 1 {
                piece.name = names.whole.into();
            }
            // Where the seams of two panels are put together.
            for edge in [Some(&p.side), (!fold).then_some(&left_of(p))].into_iter().flatten() {
                piece.notches.push(from_hem(edge, up));
                if form > 0 {
                    piece.notches.push(from_hem(edge, from));
                }
            }
            out.parts.push(piece.part(p));
        }
        if let Some(l) = hems.get_mut(i) {
            *l = panels.iter().map(|p| length(&p.hem)).sum();
        }
        if let Some(l) = sewn.get_mut(i) {
            *l = panels.iter().map(Half::sewn).sum();
        }
        seams(&mut out, &panels, if i == 0 { FRONT_SEAMS } else { BACK_SEAMS });
        // A seam between two panels is there twice, one at the centre once.
        godets += 2 * (n - 1) + usize::from(centre);
        *end = panels.pop();
    }
    let whole = ends.iter().all(Option::is_some);
    out.say(if whole { "Waist, all round" } else { "Waist of this piece, both halves" }, 2.0 * sewn.iter().sum::<f64>(), Unit::Cm);
    let mut hem = 2.0 * hems.iter().sum::<f64>();
    if form == 2 {
        let g = skirts::godet(w.get("high"), w.get("half")).map_err(told)?;
        godets += if whole { 2 } else { 0 };
        hem += 2.0 * w.get("half") * godets as f64;
        let mut part = Part::new("Godet", g.outline).upright();
        (part.count, part.notches) = (godets, vec![g.tip]);
        out.parts.push(part);
        out.say("Edge of a godet", length(&g.edges[0]), Unit::Cm);
        out.say("Godets", godets as f64, Unit::Count);
    }
    out.say(if whole { "Hem, all round" } else { "Hem of this piece, both halves" }, hem, Unit::Cm);
    for (label, h) in ["Side seam, front", "Side seam, back"].into_iter().zip(&ends) {
        if let Some(h) = h {
            out.say(label, length(&h.side), Unit::Cm);
        }
    }
    uneven(&mut out, ends[0].as_ref(), ends[1].as_ref());
    Ok(out)
}

pub(super) fn corselet(w: &Work<'_>) -> Made {
    let mut out = Outcome::default();
    let mut ends: [Option<Half>; 2] = [None, None];
    let mut edges = vec![];
    for (((read, names), end), i) in both(w)?.iter().zip(&NAMES).zip(&mut ends).zip(0..) {
        let Some(read) = read else { continue };
        let half = &read.1.half;
        let up = above_hem(half, w);
        let deep = length(&half.centre) - w.get("yoke");
        let point = if i == 0 { w.get("point") } else { 0.0 };
        let mut tall = vec![];
        let plain = skirts::gores(half, &[0.5], up).map_err(told)?;
        for (k, p) in plain.iter().enumerate() {
            let last = k + 1 == plain.len();
            let mut p = p.with_side_out(up, w.get(if last { "side" } else { "flare" })).map_err(told)?;
            if k > 0 {
                p = p.with_centre_out(up, w.get("flare")).map_err(told)?;
            }
            // Above the waist the seams let go a little again.
            let wider = [if k > 0 { 0.25 } else { 0.0 }, 0.25];
            tall.push(skirts::panel_raised(&p, w.get("high"), wider, if k == 0 { point } else { 0.0 }).map_err(told)?);
        }
        let mut lower = vec![];
        for (k, p) in tall.iter().enumerate() {
            let last = k + 1 == tall.len();
            // At the side the yoke's edge is a little higher, so that there is no corner once it is sewn.
            let [yoke, skirt] = skirts::cut_across(p, [deep, if last { deep + 0.5 } else { deep }]).map_err(told)?;
            edges.push((length(&yoke.hem), length(&skirt.waist[0])));
            let (fold, new) = (k == 0, new_edges(k, tall.len()));
            let count = if fold { 1 } else { 2 };
            let sides: &[Role] = match new {
                [Role::Side] => &[Role::Side, Role::Hem],
                _ => &[Role::Centre, Role::Hem],
            };
            out.parts.push(Piece { new: sides, count, fold, kept: false, ..Piece::new(format!("{} {}", names.yoke, k + 1), read) }.part(&yoke));
            let sides: &[Role] = match new {
                [Role::Side] => &[Role::Side, Role::Waist],
                _ => &[Role::Centre, Role::Waist],
            };
            out.parts.push(Piece { new: sides, count, fold, ..Piece::new(format!("{} {}", names.panel, k + 1), read) }.part(&skirt));
            lower.push(skirt);
        }
        seams(&mut out, &tall, if i == 0 { FRONT_SEAMS } else { BACK_SEAMS });
        *end = tall.pop();
    }
    let (above, below) = edges.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    out.say("Lower edge of the yoke, both halves", 2.0 * above, Unit::Cm);
    out.say("Upper edge of the skirt, both halves", 2.0 * below, Unit::Cm);
    for (label, h) in ["Side seam, front", "Side seam, back"].into_iter().zip(&ends) {
        if let Some(h) = h {
            out.say(label, length(&h.side), Unit::Cm);
        }
    }
    uneven(&mut out, ends[0].as_ref(), ends[1].as_ref());
    out.notes.push("The upper edge needs a facing");
    Ok(out)
}

pub(super) fn yoke(w: &Work<'_>) -> Made {
    let mut out = Outcome::default();
    let mut ends: [Option<Half>; 2] = [None, None];
    let below = w.count("below");
    for (((read, names), end), key) in both(w)?.iter().zip(&NAMES).zip(&mut ends).zip(["front", "back"]) {
        let Some(read) = read else { continue };
        let half = &read.1.half;
        // The hip, for the side seam to swing out from.
        let up = length(&half.side) - w.get("side") - 14.0;
        let (yoke, rest) = skirts::parted(half, w.get(key), w.get("side")).map_err(told)?;
        let left = rest.taken();
        let skirt = match below {
            0 => rest,
            1 => skirts::smoothed_away(&rest).map_err(told)?,
            2 => skirts::gathered(&rest, 2, up, w.get("gather"), 0.0).map_err(told)?.half,
            _ => skirts::flared(&rest, 2, up, &skirts::Opening::Cm(w.get("bell")), true).map_err(told)?.half,
        };
        let front = key == "front";
        let count = if front { 1 } else { 2 };
        out.parts.push(Piece { new: &[Role::Hem], count: 2, fold: front, kept: false, ..Piece::new(names.yoke, read) }.part(&yoke));
        out.parts.push(Piece { new: &[Role::Waist], count, fold: front, kept: below < 2, ..Piece::new(names.whole, read) }.part(&skirt));
        let label = if front {
            ["Lower edge of the yoke, front", "Upper edge of the skirt, front", "Left of the darts, front", "Side seam of the yoke, front"]
        } else {
            ["Lower edge of the yoke, back", "Upper edge of the skirt, back", "Left of the darts, back", "Side seam of the yoke, back"]
        };
        for (label, v) in label.into_iter().zip([length(&yoke.hem), skirt.sewn(), if below == 0 { left } else { skirt.taken() }, length(&yoke.side)])
        {
            out.say(label, v, Unit::Cm);
        }
        *end = Some(skirt);
    }
    say(&mut out, ends[0].as_ref(), ends[1].as_ref(), |h| length(&h.side) - 14.0);
    out.says.retain(|s| !s.label.starts_with("Waist") && !s.label.starts_with("Hip"));
    if below == 2 {
        out.notes.push("Gather the skirt to the length of the yoke");
    }
    Ok(out)
}

/// The facing along the waist of `half`, its darts closed.
fn facing(out: &mut Outcome, read: &(usize, Read), half: &Half, name: &'static str, deep: f64, fold: bool) -> Result<(), String> {
    let (strip, _) = skirts::parted(half, deep, deep).map_err(told)?;
    out.parts.push(Piece { new: &[Role::Hem], count: if fold { 1 } else { 2 }, fold, kept: false, ..Piece::new(name, read) }.part(&strip));
    out.say(if fold { "Waist of the skirt, front" } else { "Waist of the skirt, back" }, half.sewn(), Unit::Cm);
    out.say(if fold { "Upper edge of the facing, front" } else { "Upper edge of the facing, back" }, strip.sewn(), Unit::Cm);
    Ok(())
}

pub(super) fn high_waist(w: &Work<'_>) -> Made {
    let mut out = Outcome::default();
    let mut ends: [Option<Half>; 2] = [None, None];
    let high = w.get("high");
    for (((read, names), end), front) in both(w)?.iter().zip(&NAMES).zip(&mut ends).zip([true, false]) {
        let Some(read) = read else { continue };
        let half = &read.1.half;
        let top = match w.count("top") {
            1 if front => Top::Curved(w.get("more")),
            2 if front => Top::Pointed(w.get("point")),
            _ => Top::Straight,
        };
        let new = skirts::raised(half, high, w.get("less"), w.get("out"), top).map_err(told)?;
        let mut made = change(read.0, &read.1, &new, &Moves::default());
        // The old waist, where the skirt still sits.
        let waist = half.waist.iter().map(|l| drawn(l.clone(), "Taillenlinie", Look::Help)).collect();
        made.lines = turned(waist, read.1.to);
        out.changes.push(made);
        // As deep below the waist everywhere, also where the edge is higher.
        let at_centre = length(&new.centre) - length(&half.centre) + w.get("facing");
        let at_side = length(&new.side) - length(&half.side) + w.get("facing");
        let (strip, _) = skirts::parted(&new, at_centre, at_side).map_err(told)?;
        let count = if front { 1 } else { 2 };
        out.parts.push(Piece { new: &[Role::Hem], count, fold: front, kept: false, ..Piece::new(names.facing, read) }.part(&strip));
        out.say(if front { "Upper edge of the skirt, front" } else { "Upper edge of the skirt, back" }, new.sewn(), Unit::Cm);
        out.say(if front { "Upper edge of the facing, front" } else { "Upper edge of the facing, back" }, strip.sewn(), Unit::Cm);
        out.say(if front { "Waist, front" } else { "Waist, back" }, half.sewn(), Unit::Cm);
        *end = Some(new);
    }
    for (label, h) in ["Side seam, front", "Side seam, back"].into_iter().zip(&ends) {
        if let Some(h) = h {
            out.say(label, length(&h.side), Unit::Cm);
        }
    }
    uneven(&mut out, ends[0].as_ref(), ends[1].as_ref());
    Ok(out)
}

pub(super) fn faced(w: &Work<'_>) -> Made {
    let mut out = Outcome::default();
    let mut ends: [Option<Half>; 2] = [None, None];
    let lower = w.get("lower");
    for (((read, names), end), front) in both(w)?.iter().zip(&NAMES).zip(&mut ends).zip([true, false]) {
        let Some(read) = read else { continue };
        let mut half = read.1.half.clone();
        if lower > 0.4 {
            (_, half) = skirts::parted(&half, lower, lower).map_err(told)?;
            out.changes.push(change(read.0, &read.1, &half, &Moves::default()));
        }
        facing(&mut out, read, &half, names.facing, w.get("width"), front)?;
        *end = Some(half);
    }
    for (label, h) in ["Side seam, front", "Side seam, back"].into_iter().zip(&ends) {
        if let Some(h) = h {
            out.say(label, length(&h.side), Unit::Cm);
        }
    }
    uneven(&mut out, ends[0].as_ref(), ends[1].as_ref());
    Ok(out)
}

const RIGHT: &str = "Vorderrock rechts";
const LEFT: &str = "Vorderrock links";

/// The centre front, drawn on a wrap part.
fn centre_line(of: &Half) -> crate::book::Drawn {
    drawn(Line::polyline(of.centre.nodes.iter().map(|n| n.p).rev()), "Vordere Mitte", Look::Plain)
}

/// The same piece for the other side of the body.
fn mirrored(part: Part) -> Part {
    part.turned(Affine::FLIP_X)
}

pub(super) fn wrap(w: &Work<'_>) -> Made {
    let read = single(w)?;
    let half = &read.1.half;
    let mut out = Outcome::default();
    let make = |name: &str, h: &Half| {
        let mut p = Piece::new(name, &read);
        p.lines.push(centre_line(half));
        p.part(h)
    };
    let over;
    if w.kind.key == "wrap" {
        let past = w.get("over");
        // Both parts go on past the centre.
        over = 2.0 * past;
        let round = w.on("round").then(|| [w.get("up"), w.get("along")]);
        let [top, under] = [round, None].map(|round| skirts::wrapped(half, Edge::Down { over: past, round }).map_err(told));
        let (top, under) = (top?, under?);
        out.parts = vec![make(RIGHT, &top), mirrored(make(LEFT, &under))];
        out.say("Waist of the part on top", top.sewn(), Unit::Cm);
        out.say("Waist of the part below", under.sewn(), Unit::Cm);
        out.say("Front edge of the part on top", length(&top.centre), Unit::Cm);
        out.say("Side seam on both", length(&top.side), Unit::Cm);
        if round.is_some() {
            out.notes.push("The rounded edge needs a facing of the same shape");
        }
    } else {
        let edge = Edge::Across { from_side: w.get("fromSide"), past: w.get("past"), up: w.get("up") };
        let top = skirts::wrapped(half, edge).map_err(told)?;
        over = top.sewn() - half.sewn();
        out.parts = vec![make("Wickelteil", &top)];
        out.say("Waist of the wrap part", top.sewn(), Unit::Cm);
        out.say("Side seam on both", length(&top.side), Unit::Cm);
        out.notes.push("The front below stays as it is, whole; the wrap part is sewn in at waist and side seam");
    }
    out.say("Waist of the skirt's front, whole", 2.0 * half.sewn(), Unit::Cm);
    out.say("Overlap at the waist", over, Unit::Cm);
    Ok(out)
}

pub(super) fn drape(w: &Work<'_>) -> Made {
    let read = single(w)?;
    let half = &read.1.half;
    let (plain, made) = skirts::draped(half, w.get("fromSide"), w.get("up"), w.count("count"), w.get("deep")).map_err(told)?;
    let mut top = Part::new(RIGHT, made.outline.clone()).upright();
    top.lines = pleat_lines(&made.pleats);
    top.notches = made.pleats.iter().flat_map(|l: &Laid| l.notches.clone()).collect();
    let segments = read.1.segments(&plain, &[]);
    top.from = Some((read.0, made.from.iter().map(|i| segments.get(*i).copied().flatten()).collect()));
    let mut under = Piece::new(LEFT, &read);
    under.lines.push(centre_line(half));
    let mut out = Outcome { parts: vec![top.turned(read.1.to), mirrored(under.part(&plain))], ..Outcome::default() };
    out.say("Waist of the part on top, folds laid", plain.sewn(), Unit::Cm);
    out.say("Waist of the part below", plain.sewn(), Unit::Cm);
    out.say("Front edge", length(&plain.centre), Unit::Cm);
    out.say("Side seam on both", length(&plain.side), Unit::Cm);
    out.notes.push("The front edges need a facing or a narrow hem");
    Ok(out)
}

pub(super) fn kilt(w: &Work<'_>) -> Made {
    let made = skirts::kilt(&KiltMeasures {
        waist: w.get("waist"),
        hip: w.get("hip"),
        deep: w.get("hipDepth"),
        long: w.get("long"),
        hip_ease: w.get("hipEase"),
        waist_ease: w.get("waistEase"),
        plain: w.get("plain"),
        count: w.count("count"),
        cloth: w.get("cloth"),
        panels: w.count("panels"),
        fringe: w.get("fringe"),
        dart: w.get("dart"),
    })
    .map_err(told)?;
    let mut out = Outcome::default();
    let count = made.panels.len();
    for (k, p) in made.panels.iter().enumerate() {
        let name = if count > 1 { format!("Kilt {}", k + 1) } else { "Kilt".into() };
        let mut part = Part::new(name, p.outline.clone()).upright();
        part.lines = fold_lines(&p.marks, &p.arrows);
        part.notches.clone_from(&p.notches);
        let ends = [(0, &made.centres[0]), (count - 1, &made.centres[1])];
        part.lines.extend(ends.into_iter().filter(|(i, _)| *i == k).map(|(_, l)| drawn(l.clone(), "Vordere Mitte", Look::Plain)));
        if let Some(l) = made.fringe.as_ref().filter(|_| k + 1 == count) {
            part.lines.push(drawn(l.clone(), "Fransenkante", Look::Help));
        }
        out.parts.push(part);
    }
    let [waist, hip] = made.worn;
    out.say("Waist, all round", waist, Unit::Cm);
    out.say("Hip, all round", hip, Unit::Cm);
    let laid: f64 = made.panels.iter().map(|p| p.laid[1]).sum::<f64>();
    out.say("Pleats and both plain parts at the hip", laid, Unit::Cm);
    out.say("One plain part over the other", w.get("plain"), Unit::Cm);
    out.say("Width of a pleat at the hip", made.visible, Unit::Cm);
    out.say("Cloth in each pleat", made.depth, Unit::Cm);
    out.say("Each pleat narrower at the waist by", made.taken, Unit::Cm);
    out.notes.push("The pleats hang free from the hip; sew them down as far as you like");
    Ok(out)
}

pub(super) fn vent(w: &Work<'_>) -> Made {
    let read = single(w)?;
    let half = &read.1.half;
    let (new, fold) = skirts::vented(half, Vent { high: w.get("high"), wide: w.get("wide"), slope: w.get("slope") }).map_err(told)?;
    let mut out = Outcome::default();
    let mut made = change(read.0, &read.1, &new, &Moves::default());
    let top = half.top();
    let low = half.centre.nodes.first().map_or(top, |n| n.p);
    let to = read.1.to;
    let end = low - Vec2::new(0.0, w.get("high"));
    let stitched = Line::polyline([end - Vec2::new(0.0, w.get("slope")), end - Vec2::new(w.get("wide"), 0.0)]);
    // A little below the edge, where the vent is sewn across.
    let stitched = stitched.turned(Affine::translate((0.0, 1.0)));
    made.lines = turned(vec![drawn(fold, "Schlitzbruch", Look::Fold), drawn(stitched, "Stepplinie", Look::Help)], to);
    let zip = top + Vec2::new(0.0, w.get("zip"));
    if zip.y < end.y - w.get("slope") - 1.0 {
        made.notches.push(to * zip);
    } else {
        out.notes.push("The zip reaches down to the vent");
    }
    out.changes.push(made);
    out.say("Centre back, sewn", end.y - w.get("slope") - zip.y, Unit::Cm);
    out.say("Vent, from its upper edge to the hem", w.get("high") + w.get("slope"), Unit::Cm);
    out.say("Side seam, back", length(&half.side), Unit::Cm);
    out.notes.push("Both backs are cut like this: one vent is turned in, the other one lies below it");
    Ok(out)
}

pub(super) fn lining(w: &Work<'_>) -> Made {
    let [back, front] = both(w)?;
    let back = back.ok_or(NO_ROOM)?;
    let half = &back.1.half;
    let vent = w.on("vent").then(|| Vent { high: w.get("high"), wide: w.get("wide"), slope: w.get("slope") });
    let l = skirts::Lining { shorter: w.get("shorter"), ease: w.get("ease"), up: w.get("raise"), vent };
    let mut out = Outcome::default();
    // The seam at the centre begins below the zip.
    let begin = half.top() + Vec2::new(-l.ease, w.get("zip") + 2.0);
    let mut one = |name: &str, under: bool, count: usize| -> Result<Half, String> {
        let made = skirts::back_lining(half, &l, under).map_err(told)?;
        let mut piece = Piece { count, ..Piece::new(name, &back) };
        piece.notches.push(begin);
        out.parts.push(if under { piece.part(&made) } else { mirrored(piece.part(&made)) });
        Ok(made)
    };
    let behind = if vent.is_some() {
        let right = one("Futter Rückenrock rechts", true, 1)?;
        one("Futter Rückenrock links", false, 1)?;
        out.notes.push("Right and left are different: cut each once, the right side of the cloth up");
        right
    } else {
        one("Futter Rückenrock", true, 2)?
    };
    out.say("Side seam of the skirt, back", length(&half.side), Unit::Cm);
    out.say("Side seam of the lining, back", length(&behind.side), Unit::Cm);
    if let Some(front) = &front {
        let short = skirts::hemmed(&front.1.half, -l.shorter, -l.shorter, skirts::Hem::Curved).map_err(told)?;
        out.parts.push(Piece { fold: true, ..Piece::new("Futter Vorderrock", front) }.part(&short));
        out.say("Side seam of the lining, front", length(&short.side), Unit::Cm);
        uneven(&mut out, Some(&short), Some(&behind));
    }
    Ok(out)
}

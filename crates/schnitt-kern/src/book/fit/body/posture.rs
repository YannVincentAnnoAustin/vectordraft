//! Jacket, waistcoat and shirt for somebody who stands very upright, stoops, or has a hollow back with a belly.

use kurbo::{Affine, Point, Vec2};

use super::super::common::{CAPS, FRONT_HOLE, PANEL, apart, below_yoke, down, holes, side, tell_holes, tell_pair, to_length, with_shoulder};
use super::super::form::{
    BACK_SEAM, CURVED, FRONT, FRONT_SEAM, Form, HEM, HOLE, LOWER, Moves, NECK, Open, SHOULDER, SIDEWAY, across, all_across, eased_to, halves, level,
    shifted, tilt,
};
use super::super::hem::{hem_moved, open_in};
use super::POSTURE;
use crate::book::arms::fitting::read::{bent, noded, soft};
use crate::book::darts::shared::{Res, middle};
use crate::book::shape::legs::hem_between;
use crate::book::shape::torso::level as height;
use crate::book::{Field, Kind, NO_ROOM, Outcome, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{at, chain, cut, end, far_along, leaves, long, start};
use crate::shape::Line;

pub const KEY: &str = "posture";

const POSTURES: &[(&str, &str)] = &[("upright", "Upright, Chest Forward"), ("stooped", "Stooped"), ("hollow", "Hollow Back with a Belly")];
const GARMENTS: &[(&str, &str)] = &[("jacket", "Jacket"), ("waistcoat", "Waistcoat"), ("shirt", "Shirt or Blouse")];

/// The upper cut of a jacket front, above the underarm (cm), and the lower one below it where no dart ends.
const UPPER: f64 = 6.0;
const LOWER_CUT: f64 = 4.0;
/// How far in front of the waist dart the dart under the lapel points (cm), and how long it is sewn.
const BEFORE_DART: f64 = 2.0;
const LAPEL_DART: f64 = 10.0;
/// The front stays as it is from here on along the shoulder (cm).
const BESIDE_NECK: f64 = 2.0;
/// What opens at the armhole of a waistcoat, as a part of what opens at the edge: in front and behind.
const AT_HOLE: [f64; 2] = [0.3, 0.65];
/// A lapel begins this part of the way from the underarm down to the waist.
const LAPEL: f64 = 0.4;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Posture: Upright, Stooped, Hollow Back",
        chapter: POSTURE,
        about: "Front and back get longer or shorter for the way somebody stands, and the side panel follows so that the seams still fit.",
        asks: vec![
            FRONT_HOLE,
            crate::book::Ask::one(crate::book::Pick::Seam, "Armhole of the back, of a shirt with a yoke that of the yoke"),
            PANEL,
            CAPS,
        ],
        fields: vec![
            Field::choice("garment", "Garment", GARMENTS),
            Field::choice("stands", "Posture", POSTURES),
            Field::cm("frontUp", "Front Longer by", 1.5, 0.0, 5.0).starting("garment", &[1.5, 1.0, 1.0]).with("stands", 0),
            Field::cm("backUp", "Back Shorter by", 1.2, 0.0, 5.0).starting("garment", &[1.2, 2.0, 1.0]).with("stands", 0),
            Field::cm("frontDown", "Front Shorter by", 1.5, 0.0, 5.0).starting("garment", &[1.5, 1.0, 1.0]).with("stands", 1),
            Field::cm("backDown", "Back Longer by", 1.5, 0.0, 5.0).starting("garment", &[1.5, 2.0, 1.0]).with("stands", 1),
            Field::cm("forward", "Seams Move Forward at the Hem by", 1.0, 0.0, 4.0).with("stands", 2),
            Field::cm("belly", "Open at the Waist in Front, for a Big Belly", 0.0, 0.0, 3.0).with("stands", 2),
            Field::cm("panel", "Upper Side Panel Moves by", 1.0, 0.0, 3.0).with("garment", 0),
            Field::tick("lapelDart", "Upright: Dart under the Lapel, so that the Front Edge Stays Straight", true).with("garment", 0),
        ],
    }
}

const FRONT_DART: &str = "A dart is open in the upper part of the front: first move it into the side seam, right below the armhole, with “Spread a Dart over Several Places”. Move it back afterwards";
const BACK_DART: &str =
    "An open dart of the back lies in the way: first move it into the side seam with “Spread a Dart over Several Places”. Move it back afterwards";

/// The three pieces while they change.
struct Coat<'a> {
    front: Form<'a>,
    back: Form<'a>,
    panel: Option<Form<'a>>,
}

impl Coat<'_> {
    fn holes(&self) -> f64 {
        let mut all = vec![&self.front, &self.back];
        all.extend(&self.panel);
        holes(&all)
    }

    /// The chest line of the back: below its armhole where a side panel reaches higher behind than in front.
    fn chest(&self) -> Option<f64> {
        let p = self.panel.as_ref()?;
        let drop = p.begin(CURVED).y - p.finish(CURVED).y;
        (drop > 0.8).then(|| self.back.finish(HOLE).y + drop)
    }

    /// Half the width of the whole armhole: this far beyond the innermost place of the armhole front and back turn.
    fn half(&self) -> f64 {
        let own = |f: &Form<'_>| f.finish(HOLE).x - inmost(&f.run(HOLE));
        let panel = self.panel.as_ref().map_or(0.0, |p| p.finish(CURVED).x - p.begin(CURVED).x);
        0.5 * (own(&self.front) + own(&self.back) + panel)
    }
}

fn inmost(hole: &Line) -> f64 {
    let whole = long(hole);
    (0..=40).filter_map(|k| at(hole, whole * f64::from(k) / 40.0)).map(|p| p.x).fold(f64::INFINITY, f64::min)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (garment, stands) = (w.count("garment"), w.count("stands"));
    let front = Form::body(w, 0)?;
    let back = Form::body(w, 1)?;
    let panel = (!w.all(2).is_empty()).then(|| Form::half(w, 2, true)).transpose()?;
    let mut c = Coat { front, back, panel };
    let mut all = vec![&c.front, &c.back];
    all.extend(&c.panel);
    apart(&all)?;
    if stands < 2 || garment < 2 {
        with_shoulder(&c.back)?;
    }
    if stands < 2 && garment < 2 {
        // The front is cut above the underarm and its shoulder drawn anew; the back keeps a dart that lies above the cut.
        if c.front.open_above() {
            return Err(FRONT_DART.into());
        }
        let chest = c.chest();
        let middle = 0.5 * (c.back.begin(NECK).y + chest.filter(|_| garment == 0).unwrap_or(c.back.finish(HOLE).y));
        if c.back.open_across(middle) || chest.is_some_and(|y| c.back.open_across(y)) {
            return Err(BACK_DART.into());
        }
    }
    let before = c.holes();
    let edges = |c: &Coat<'_>| [c.front.long(FRONT), c.back.long(FRONT)];
    let sides = |c: &Coat<'_>| [c.front.long(SIDEWAY), c.back.long(SIDEWAY)];
    let (old, was) = (edges(&c), sides(&c));
    let mut out = Outcome::default();
    match (stands, garment) {
        (2, _) => hollow(w, &mut c, garment)?,
        (s, g) => {
            let sign = if s == 0 { 1.0 } else { -1.0 };
            let (f, b) = if s == 0 { (w.get("frontUp"), w.get("backUp")) } else { (w.get("frontDown"), w.get("backDown")) };
            match g {
                0 => {
                    let open = s == 0 && w.on("lapelDart") && f > 0.05;
                    if let Some(wide) = jacket_front(&mut c, sign * f, open)? {
                        out.say("Dart under the lapel", wide, Unit::Cm);
                    }
                    jacket_back(&mut c, -sign * b)?;
                }
                1 => {
                    waistcoat_front(&mut c.front, sign * f)?;
                    back_across(&mut c.back, -sign * b, AT_HOLE[1])?;
                }
                _ => {
                    raised(&mut c.front, sign * f)?;
                    raised(&mut c.back, -sign * b)?;
                }
            }
            let now = sides(&c);
            let by = if g == 0 { -sign * w.get("panel") } else { 0.0 };
            if let Some(p) = &mut c.panel {
                panel_follows(p, by, [now[0] - was[0], now[1] - was[1]])?;
            }
        }
    }
    told(w, &mut out, &c, old, before);
    if garment == 1 {
        // No sleeve is sewn into a waistcoat.
        out.notes.clear();
    }
    notes(&mut out, &c, garment, stands);
    out.changes = [Some(&c.front), Some(&c.back), c.panel.as_ref()].into_iter().flatten().map(Form::change).collect();
    Ok(out)
}

fn told(w: &Work<'_>, out: &mut Outcome, c: &Coat<'_>, old: [f64; 2], before: f64) {
    out.say("Front edge before", old[0], Unit::Cm);
    out.say("Front edge after", c.front.long(FRONT), Unit::Cm);
    // A yoke has no side seam, the back below it neither shoulder nor neck.
    let (yoke, below) = (c.back.long(SIDEWAY) < 8.0, below_yoke(&c.back));
    if !below {
        out.say("Centre back before", old[1], Unit::Cm);
        out.say("Centre back after", c.back.long(FRONT), Unit::Cm);
    }
    match &c.panel {
        Some(p) => {
            tell_pair(out, ["Seam of the front to the side panel", "Seam of the side panel to the front"], [side(&c.front), p.long(FRONT_SEAM)]);
            tell_pair(out, ["Seam of the back to the side panel", "Seam of the side panel to the back"], [side(&c.back), p.long(BACK_SEAM)]);
        }
        None if yoke => out.say("Side seam, front", side(&c.front), Unit::Cm),
        None => tell_pair(out, ["Side seam, front", "Side seam, back"], [side(&c.front), side(&c.back)]),
    }
    out.say("Shoulder of the front", c.front.bare(SHOULDER), Unit::Cm);
    if !below {
        out.say("Shoulder of the back", c.back.bare(SHOULDER), Unit::Cm);
    }
    // The armhole goes on in the piece that wasn't clicked, so that a cap can't be compared.
    tell_holes(w, (!yoke && !below).then_some(3), out, before, c.holes());
}

fn notes(out: &mut Outcome, c: &Coat<'_>, garment: usize, stands: usize) {
    if garment == 0 && c.panel.is_none() {
        out.notes.push("Click the side panel too if the jacket has one");
    }
    match (garment, stands) {
        (0, 0) => out.notes.push("Then turn the sleeve backward, with Turn the Sleeve for the Posture"),
        (0, 1) => out.notes.push("Then turn the sleeve forward, with Turn the Sleeve for the Posture"),
        (0, _) => out.notes.push("Draw the lapel and its roll line anew from where the lapel begins"),
        (2, 0 | 1) => out.notes.push("Do this before you draw collar and sleeves, or fit them to the new lengths"),
        _ => {}
    }
}

/// The front longer or shorter by `by` at its edge. Returns how wide the dart under the lapel is.
fn jacket_front(c: &mut Coat<'_>, by: f64, dart: bool) -> Res<Option<f64>> {
    let half = c.half();
    let parted = c.panel.is_some();
    let f = &mut c.front;
    let line = f.line();
    let under = f.finish(HOLE);
    let pivot = |y: f64| Point::new(inmost(&f.run(HOLE)) + half.max(3.0), y);
    if by < 0.0 {
        // One turn at the chest, and the corner at the neck straight down.
        let y = under.y - 0.05 * (under.y - f.begin(HOLE).y);
        let ([upper, lower], [a, _]) = across(&line, y)?;
        let turn = tilt(a, 0.5 * by, pivot(y), 0.0);
        let [corner, rest] = corner(f, &upper, 0.5 * (f.begin(NECK).y + y))?;
        let drop = turn * Affine::translate(down(-0.5 * by));
        return slid(f, vec![(corner, drop), (rest, turn), (lower, Affine::IDENTITY)]).map(|()| None);
    }
    let tip = f.dart(under.y - 2.0, under.y + 12.0);
    let high = under.y - UPPER;
    // With a side panel the lower cut may run into the side seam, which the panel follows.
    let low = if parted { tip.map_or(under.y + LOWER_CUT, |t| t.y) } else { high };
    let ([upper, lower], [a, b]) = across(&line, low)?;
    let part = if parted { 0.5 * by } else { by };
    let first = tilt(a, part, pivot(low), 0.0);
    let from = level(&line, high)?[0];
    let second = if parted { first * tilt(from, part, pivot(high), 0.0) } else { first };
    let top = |region: &Line| -> Res<Moves> {
        if !parted {
            return Ok(vec![(region.clone(), first)]);
        }
        let ([over, band], _) = across(region, high)?;
        Ok(vec![(over, second), (band, first)])
    };
    if !dart {
        let mut moves = top(&upper)?;
        moves.push((lower, Affine::IDENTITY));
        f.slice(moves, &[])?;
        return Ok(None);
    }
    let neck = f.run(NECK);
    if long(&neck) < 5.0 {
        return Err("The neck is too short for a dart under the lapel: turn that off".into());
    }
    let mouth = at(&neck, 0.5 * long(&neck)).ok_or(NO_ROOM)?;
    let foot = Point::new(tip.map_or(a.x + 0.45 * (b.x - a.x), |t| t.x - BEFORE_DART).clamp(a.x + 2.0, b.x - 2.0), low);
    let [edge, rest] = halves(&upper, mouth, foot, |p| p.x)?;
    let way = foot - mouth;
    let leg = LAPEL_DART.min(0.8 * way.hypot());
    let mut moves = top(&rest)?;
    moves.extend([(edge, Affine::translate(down(-by))), (lower, Affine::IDENTITY)]);
    f.slice(moves, &[Open { at: mouth, tip: mouth + way.normalize() * leg, leg }])?;
    let wide = (second * mouth).distance(mouth + down(-by));
    Ok(Some(wide))
}

/// Of the region above the chest the corner at the neck, above `y` and up to a little beside the neck on the shoulder; and the rest.
fn corner(f: &Form<'_>, upper: &Line, y: f64) -> Res<[Line; 2]> {
    let x = f.begin(SHOULDER).x + BESIDE_NECK;
    if x > f.finish(SHOULDER).x - 1.0 {
        return Err("The shoulder is too short for that".into());
    }
    let left = level(upper, y)?[0];
    // Along the edge of the corner: from the shoulder down, then level to the front edge.
    let edge = Line::polyline([Point::new(x, f.begin(SHOULDER).y - 30.0), Point::new(x, y), Point::new(left.x - 30.0, y)]);
    let mut parts = crate::flat::divided(upper.clone(), &edge);
    parts.sort_by(|a, b| crate::book::darts::shared::middle(a).x.total_cmp(&crate::book::darts::shared::middle(b).x));
    <[Line; 2]>::try_from(parts).map_err(|_| "The piece can't be cut across there. Check that you clicked the right piece".into())
}

/// The front cut so that the corner at its neck goes down: the shoulder is drawn anew, as long as it was.
fn slid(f: &mut Form<'_>, moves: Moves) -> Res<()> {
    let shoulder = f.run(SHOULDER);
    let tip = start(&shoulder);
    let home = |p: Point| moves.iter().find(|(l, _)| l.nearest(p).is_some_and(|n| n.distance < 1e-6)).map_or(p, |m| m.1 * p);
    let outer = end(&shoulder);
    let (a, b) = (home(tip), moves.get(1).map_or(outer, |m| m.1 * outer));
    f.slice(moves, &[])?;
    let made = shifted(&shifted(&shoulder, a - tip, false), b - outer, true);
    f.set(SHOULDER, stretched(&made, long(&shoulder)));
    Ok(())
}

fn jacket_back(c: &mut Coat<'_>, by: f64) -> Res<()> {
    let Some(chest) = c.chest() else { return back_across(&mut c.back, by, AT_HOLE[0]) };
    let half = c.half();
    let b = &mut c.back;
    let pivot = |y: f64| Point::new(inmost(&b.run(HOLE)) + half.max(3.0), y);
    let middle = 0.5 * (b.begin(NECK).y + chest);
    let line = b.line();
    let ([upper, lower], [p, _]) = across(&line, chest)?;
    let ([over, band], [q, _]) = across(&upper, middle)?;
    let first = tilt(p, 0.5 * by, pivot(chest), 0.0);
    let second = first * tilt(q, 0.5 * by, pivot(middle), 0.0);
    b.slice(vec![(over, second), (band, first), (lower, Affine::IDENTITY)], &[])
}

/// The back cut across halfway between neck and underarm: `by` longer at the centre, this part of it at the armhole.
fn back_across(b: &mut Form<'_>, by: f64, part: f64) -> Res<()> {
    let ([upper, lower], [p, q]) = across(&b.line(), 0.5 * (b.begin(NECK).y + b.finish(HOLE).y))?;
    b.slice(vec![(upper, tilt(p, by, q, part * by)), (lower, Affine::IDENTITY)], &[])
}

fn waistcoat_front(f: &mut Form<'_>, by: f64) -> Res<()> {
    let under = f.finish(HOLE).y;
    let y = under - 0.12 * (under - f.begin(HOLE).y);
    let ([upper, lower], [a, b]) = across(&f.line(), y)?;
    if by >= 0.0 {
        return f.slice(vec![(upper, tilt(a, by, b, AT_HOLE[0] * by)), (lower, Affine::IDENTITY)], &[]);
    }
    let x = f.begin(SHOULDER).x + BESIDE_NECK;
    if x > f.finish(SHOULDER).x - 1.0 {
        return Err("The shoulder is too short for that".into());
    }
    let [corner, rest] = halves(&upper, Point::new(x, f.begin(SHOULDER).y - 30.0), Point::new(x, y), |p| p.x)?;
    slid(f, vec![(corner, Affine::translate(down(-by))), (rest, Affine::IDENTITY), (lower, Affine::IDENTITY)])
}

/// Neck and shoulder straight up by `by`, the armhole and the centre led there.
fn raised(f: &mut Form<'_>, by: f64) -> Res<()> {
    let up = down(-by);
    let (neck, shoulder, hole) = (f.run(NECK), f.run(SHOULDER), f.run(HOLE));
    let (top, under) = (start(&hole).y, end(&hole).y);
    // A quarter of its height above the underarm the armhole is as it was. That of a yoke is so short that all of it gives way.
    let still = far_along(&hole, height(&hole, under - 0.25 * (under - top)).ok_or(NO_ROOM)?);
    let still = if long(&hole) < 14.0 { long(&hole) } else { still };
    let [upper, lower] = cut(&hole, still).ok_or(NO_ROOM)?;
    if long(&upper) < by.abs() + 1.0 {
        return Err(NO_ROOM.into());
    }
    let move_up = Affine::translate(up);
    f.put(HOLE, chain(&[&shifted(&upper, up, false), &lower]));
    f.put(SHOULDER, shoulder.turned(move_up));
    f.put(NECK, neck.turned(move_up));
    let edge = f.run(FRONT);
    let short = edge.segments() == 1 || long(&edge) < 12.0;
    let edge = if short { shifted(&edge, up, true) } else { eased_end(&edge, up)? };
    f.put(FRONT, edge);
    f.along(&shoulder, move_up);
    f.along(&neck, move_up);
    Ok(())
}

/// The line with only its last stretch led to the new end.
fn eased_end(line: &Line, by: Vec2) -> Res<Line> {
    let [a, b] = cut(line, long(line) - 8.0).ok_or(NO_ROOM)?;
    Ok(chain(&[&a, &shifted(&b, by, true)]))
}

/// The side panel with its upper part `by` to the back, and its seams longer by as much as those they are sewn to.
fn panel_follows(p: &mut Form<'_>, by: f64, more: [f64; 2]) -> Res<()> {
    let waist = p.waist(BACK_SEAM, p.begin(CURVED).y);
    let (front, back) = (p.run(FRONT_SEAM), p.run(BACK_SEAM));
    // From a little below the waist on up, full from halfway up on.
    let moved = |run: &Line, rises: bool| -> Res<Line> {
        let whole = long(run);
        let at_waist = far_along(run, height(run, waist).ok_or("The side panel is too short for that")?);
        let up = |cm: f64| if rises { cm - at_waist } else { at_waist - cm };
        let marks: Vec<f64> = [-6.0, 0.0, 6.0, 12.0].iter().map(|d| if rises { at_waist + d } else { at_waist - d }).collect();
        let way = |cm: f64| Vec2::new(by * soft((up(cm) + 6.0) / 18.0), 0.0);
        let made = if by.abs() < 1e-9 { run.clone() } else { bent(&noded(run, &marks), way) };
        to_length(&made, whole + if rises { more[0] } else { more[1] })
    };
    let (front, back) = (moved(&front, true)?, moved(&back, false)?);
    let was = p.run(CURVED);
    let (a, b) = (end(&front) - start(&was), start(&back) - end(&was));
    p.put(CURVED, shifted(&shifted(&was, a, false), b, true));
    p.put(FRONT_SEAM, front);
    p.put(BACK_SEAM, back);
    p.along(&was, Affine::translate((a + b) * 0.5));
    Ok(())
}

/// A seam whose lower end moves by `by` across, turned about its place at the height `y`, or about its upper end.
fn swung(run: &Line, y: Option<f64>, by: f64) -> Res<Line> {
    let falls = end(run).y > start(run).y;
    let line = if falls { run.clone() } else { crate::shape::backwards(run) };
    let [head, tail] = match y {
        Some(y) => cut(&line, far_along(&line, height(&line, y).ok_or(NO_ROOM)?)).ok_or(NO_ROOM)?,
        None => cut(&line, 0.0).ok_or(NO_ROOM)?,
    };
    let (p, q) = (start(&tail), end(&tail));
    let far = p.distance(q);
    if far < 5.0 || by.abs() > 0.3 * far {
        return Err("The seam is too short for that".into());
    }
    let tail = tail.turned(Affine::rotate_about(-2.0 * (0.5 * by / far).asin(), p));
    let made = if head.nodes.len() < 2 { tail } else { chain(&[&head, &tail]) };
    Ok(if falls { made } else { crate::shape::backwards(&made) })
}

fn hollow(w: &Work<'_>, c: &mut Coat<'_>, garment: usize) -> Res<()> {
    let (by, belly) = (w.get("forward"), w.get("belly"));
    let chest = c.chest();
    let half = c.back.begin(NECK).y;
    let f = &mut c.front;
    let under = f.finish(HOLE).y;
    let waist = f.waist(SIDEWAY, under);
    let was = f.long(SIDEWAY);
    let mut darts = open_in(&f.line(), &f.run(HEM));
    if belly > 0.01 {
        let (parts, [a, b]) = all_across(&f.line(), waist)?;
        let up = tilt(a, belly, b, 0.0);
        let moves = parts.into_iter().map(|l| if middle(&l).y < waist { (l, up) } else { (l, Affine::IDENTITY) }).collect();
        f.slice(moves, &[])?;
        darts.iter_mut().flatten().filter(|p| p.y < waist).for_each(|p| *p = up * *p);
    }
    // Opened at the waist the side seam got a little longer or shorter: what it is sewn to follows.
    let more = f.long(SIDEWAY) - was;
    let side = swung(&f.run(SIDEWAY), None, -by)?;
    let edge = f.run(FRONT);
    let edge = match garment {
        // The edge moves as it is; from where the lapel begins it is led to the neck.
        0 => eased_to(&edge, under + LAPEL * (waist - under), Vec2::new(-by, 0.0), false)?,
        1 => {
            let (p, q) = (f.begin(SHOULDER), start(&edge));
            let turn = Affine::rotate_about(2.0 * (0.5 * by / p.distance(q).max(5.0)).clamp(-0.4, 0.4).asin(), p);
            f.put(NECK, f.run(NECK).turned(turn));
            edge.turned(turn)
        }
        _ => swung(&edge, None, -by)?,
    };
    let hem = f.run(HEM);
    let moved = hem_moved(&hem, &darts, end(&side) - start(&hem), start(&edge) - end(&hem))?;
    f.put(HEM, moved);
    f.put(SIDEWAY, side);
    f.put(FRONT, edge);

    let b = &mut c.back;
    let line = chest.unwrap_or(b.finish(HOLE).y);
    let side = b.run(SIDEWAY);
    let side = if c.panel.is_none() && more.abs() > 1e-9 { to_length(&side, long(&side) + more)? } else { side };
    b.put(HOLE, shifted(&b.run(HOLE), start(&side) - b.finish(HOLE), true));
    let side = swung(&side, chest, by)?;
    let edge = b.run(FRONT);
    // Below a yoke the centre is one with what stands for the neck.
    let centre = if long(&edge) < 5.0 { b.run(NECK) } else { edge.clone() };
    let centre = swung(&centre, Some(0.5 * (half.min(end(&centre).y) + line)), by)?;
    let hem = b.run(HEM);
    // A round tail or a hem with darts keeps its form.
    let bowed = garment == 2 || long(&hem) > start(&hem).distance(end(&hem)) + 0.1;
    let square = Some((start(&centre), Some(-leaves(&centre))));
    b.put(
        HEM,
        if bowed {
            hem_moved(&hem, &open_in(&b.line(), &hem), end(&side) - start(&hem), start(&centre) - end(&hem))?
        } else {
            hem_between(&hem, Some((end(&side), None)), square)
        },
    );
    b.put(SIDEWAY, side);
    if long(&edge) < 5.0 {
        b.put(FRONT, edge.turned(Affine::translate(start(&centre) - start(&edge))));
        b.put(NECK, centre);
    } else {
        b.put(FRONT, centre);
    }

    if let Some(p) = &mut c.panel {
        let y = p.begin(CURVED).y;
        let front = p.run(FRONT_SEAM);
        let front = swung(&to_length(&front, long(&front) + more)?, None, -by)?;
        let back = swung(&p.run(BACK_SEAM), chest.map(|_| y), -by)?;
        let hem = p.run(LOWER);
        let moved = hem_moved(&hem, &open_in(&p.line(), &hem), end(&back) - start(&hem), start(&front) - end(&hem))?;
        p.put(LOWER, moved);
        p.put(CURVED, shifted(&p.run(CURVED), end(&front) - p.begin(CURVED), false));
        p.put(FRONT_SEAM, front);
        p.put(BACK_SEAM, back);
    }
    Ok(())
}

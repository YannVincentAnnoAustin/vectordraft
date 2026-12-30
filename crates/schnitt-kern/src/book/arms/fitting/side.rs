//! A deeper armhole in a jacket with a side panel, and the sleeve in two parts that goes into it.

use kurbo::{Point, Vec2};

use super::super::set_in::Arm;
use super::super::walk::{CURVE, Edge, SIDE, from_end, origins, way};
use super::super::{FRONT, found};
use super::read::{Res, bent, finished, noded, on, piece_of, seam_to, soft};
use crate::book::{Ask, Change, Field, Inner, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, cut, end, hit, long, pulled, pulled_at_start, solve, start};
use crate::shape::{Line, backwards, crosses_itself};
use crate::spread::Opening;

pub const KEY: &str = "deepenSide";
const PANEL: &str = "Armhole of the side panel";
const UPPER: &str = "Cap of the upper sleeve";
const UNDER: &str = "Curve of the under sleeve";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Deeper Armhole with a Side Panel",
        chapter: super::super::reshape::CHAPTER,
        about: "The armhole gets deeper and the side panel wider, and a sleeve in two parts is opened in a wedge to fit it.",
        asks: vec![Ask::one(Pick::Seam, FRONT), Ask::one(Pick::Seam, PANEL), Ask::maybe(Pick::Seam, UPPER), Ask::maybe(Pick::Seam, UNDER)],
        fields: vec![
            Field::cm("deeper", "Deepen the Armhole by", 1.5, 0.0, 6.0),
            Field::cm("wider", "Widen in Front and Behind, Each by", 0.6, 0.0, 4.0),
            Field::cm("slim", "Take off at the Hem of the Front Seam, on Each Part", 0.0, 0.0, 4.0),
            Field::number("sleeveDeep", "Lower the Under Sleeve, Part of That", Unit::Percent, 50.0, 0.0, 100.0),
            Field::number("move", "Move the Front Sleeve Seam, Part of the Wedge", Unit::Percent, 50.0, 0.0, 100.0),
            Field::tick("panelTurned", "Front and Back of the Side Panel Swapped", false),
        ],
    }
}

/// The front as its edge from the armhole on.
struct Body {
    number: usize,
    was: Line,
    inner: Vec<Inner>,
    /// From the seam to the shoulder, and on to the hem; along the hem; and the seam from the armhole down.
    hole: Line,
    rest: Line,
    hem: Line,
    side: Line,
    /// The four as they were.
    old: [Line; 4],
    /// How far the notch is from the seam.
    low: f64,
    /// A dart with uneven legs, as for a pocket, ends the seam above the hem.
    pocket: bool,
}

fn front(w: &Work<'_>) -> Res<Body> {
    let (t, given) = w.taken(0).ok_or(NO_ROOM)?;
    let b = found::body(t, given, 0, None, 0)?;
    let line = &given.piece.outline;
    let e = Edge::of(line);
    let armhole = e.whole(t.seam, CURVE);
    if !e.darts(armhole).is_empty() {
        return Err("A dart lies in the armhole of the front: move it to the shoulder or to the side first".into());
    }
    let underarm = b.back(b.underarm);
    let after = start(&e.run(e.whole(armhole.beside(true), SIDE))).distance(underarm) < 0.01;
    let side = e.whole(armhole.beside(after), SIDE);
    let hem = e.whole(side.beside(after), CURVE);
    let pocket = e.at.is_leg(hem.first);
    let hole = from_end(e.run(armhole), underarm);
    let side = from_end(e.run(side), underarm);
    let hem = from_end(e.run(hem), end(&side));
    // What is left runs from the shoulder round to the other end of the hem.
    let node = |p: Point| line.nodes.iter().enumerate().min_by(|a, b| a.1.p.distance(p).total_cmp(&b.1.p.distance(p))).map(|(i, _)| i);
    let (i, k) = (node(end(&hole)).ok_or(NO_ROOM)?, node(end(&hem)).ok_or(NO_ROOM)?);
    let rest = if after { backwards(&crate::lay_on::run::between(line, k, i)) } else { crate::lay_on::run::between(line, i, k) };
    let inner = given.piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.clone(), from, divided: false }).collect();
    let old = [&hole, &rest, &hem, &side].map(Clone::clone);
    Ok(Body { number: t.piece, was: line.clone(), inner, hole, rest, hem, side, old, low: b.low, pocket })
}

/// The place `d` cm down the seam from its top, as a way from there.
fn down(seam: &Line, d: f64) -> Res<Vec2> {
    Ok(on(seam, d)? - start(seam))
}

/// The end of the seam moved in at the hem by `by`, and both as long as they were.
fn slimmer(seam: &Line, hem: &Line, into: Vec2, by: f64, up: Vec2) -> Res<[Line; 2]> {
    let seam = if by > 0.0 { seam_to(seam, into * by, up, long(seam))? } else { seam.clone() };
    let hem = pulled_at_start(hem, end(&seam) - start(hem));
    Ok([seam, hem])
}

/// Which way the piece lies from its seam.
fn into(seam: &Line, towards: Point) -> Vec2 {
    let v = way(seam);
    let square = Vec2::new(-v.y, v.x);
    if square.dot(towards - start(seam)) < 0.0 { -square } else { square }
}

/// The lowest place of a hollow curve, as a part of its length.
fn lowest(arm: &Arm) -> f64 {
    let (up, cap) = (arm.up(), &arm.now.cap);
    let height = |cm: f64| at(cap, cm).map_or(f64::INFINITY, |p| p.to_vec2().dot(up));
    let whole = long(cap);
    (10..=170).map(|k| whole * f64::from(k) / 200.0).min_by(|a, b| height(*a).total_cmp(&height(*b))).unwrap_or(0.4 * whole)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut front = front(w)?;
    let (t, given) = w.taken(1).ok_or(NO_ROOM)?;
    let turned = w.on("panelTurned");
    let mut panel = Arm::panel(t.piece, given, t.seam, turned).ok_or("Click the armhole of the side panel: its short hollow edge at the top")?;
    if t.piece == front.number {
        return Err("Front and side panel must be two pieces".into());
    }
    let (deep, wide) = (w.get("deeper"), w.get("wider"));
    let before = long(&front.hole) + panel.cap_length();
    let mut out = Outcome::default();
    // The strip goes in below the lowest place of the armhole.
    let low = lowest(&panel);
    open(&mut panel, low, [2.0 * wide, 2.0 * wide])?;
    let cap = panel.now.cap.clone();
    let (first, whole) = (front.low + low, long(&cap));
    // Deepest over the strip; it runs out at the front notch and at the back of the panel.
    let depth = |u: f64| {
        let back = (whole - u) / (whole - low - 2.0 * wide).max(0.1);
        deep * if u < low { soft((u + front.low) / first) } else { soft(back) }
    };
    let at_seam = depth(0.0);
    let (side, seam) = (front.side.clone(), backwards(&panel.now.front));
    let (df, dp) = (down(&side, at_seam)?, down(&seam, at_seam)?);
    let lean = |d: Vec2| if at_seam > 1e-9 { d / at_seam } else { Vec2::ZERO };
    let up = panel.up();
    let hole = noded(&front.hole, &[0.5 * front.low, front.low]);
    let low_front = front.low;
    front.hole = bent(&hole, |u| lean(df) * (deep * soft((low_front - u) / first)));
    let cap = noded(&cap, &[0.5 * low, low, low + 2.0 * wide, 0.5 * (low + 2.0 * wide + whole)]);
    let turning = |u: f64| lean(dp).lerp(-up, soft(u / low.max(0.1)));
    panel.now.cap = bent(&cap, |u| turning(u) * depth(u));
    let shorter = |l: &Line| cut(l, at_seam).map(|[_, l]| l).ok_or(NO_ROOM);
    let slim = w.get("slim");
    if front.pocket && slim > 0.0 {
        return Err("A pocket is cut into this seam of the front: leave out what is taken off at the hem".into());
    }
    let body_up = -way(&side);
    let in_front = into(&side, end(&front.hem));
    [front.side, front.hem] = slimmer(&shorter(&side)?, &front.hem, in_front, slim, body_up)?;
    let hem = backwards(&panel.now.hem);
    let [seam, hem] = slimmer(&shorter(&seam)?, &hem, into(&seam, start(&panel.now.back)), slim, up)?;
    (panel.now.front, panel.now.hem) = (backwards(&seam), backwards(&hem));
    let after = long(&front.hole) + panel.cap_length();
    out.say("Armhole, front and side panel, before", before, Unit::Cm);
    out.say("Armhole, front and side panel", after, Unit::Cm);
    out.say(if front.pocket { "Seam of the front down to the pocket" } else { "Seam of the front to the side panel" }, long(&front.side), Unit::Cm);
    out.say("The same seam on the side panel", long(&seam), Unit::Cm);
    out.changes.push(front.change()?);
    out.changes.push(finished(&mut panel)?);
    match (w.taken(2), w.taken(3)) {
        (None, None) => out.notes.push("Click both parts of the sleeve too: they have to grow with the armhole"),
        (Some((t, g)), Some((u, h))) => {
            if t.piece == u.piece {
                return Err("The upper and the under sleeve must be two pieces".into());
            }
            let parts = [Arm::over(t.piece, g, t.seam, false)?, Arm::under(u.piece, h, u.seam)?];
            sleeve(w, parts, after - before, 2.0 * wide, &mut out)?;
        }
        _ => return Err("Click both parts of the sleeve, or neither".into()),
    }
    out.notes.push("Check the notches of the armhole and of the sleeve afterwards");
    Ok(out)
}

/// Open the piece from the place `low` of its curve straight down to the hem.
fn open(arm: &mut Arm, low: f64, [top, hem]: [f64; 2]) -> Res<()> {
    if top.max(hem) < 1e-9 {
        return Ok(());
    }
    let from = on(&arm.now.cap, low)?;
    let to = hit(&arm.now.hem, from, -arm.up()).and_then(|cm| at(&arm.now.hem, cm));
    // Where a seam comes in below the armhole, straight down leaves the piece: the cut then leans to the middle of the hem.
    let area = arm.now.outline().to_path();
    let whole = long(&arm.now.hem);
    let ways = to.into_iter().chain([0.75, 0.5, 0.25].into_iter().filter_map(|part| at(&arm.now.hem, part * whole)));
    let clear = |to: &Point| (1..40).all(|k| crate::shape::inside(&area, from.lerp(*to, f64::from(k) / 40.0)));
    let near = |p: &Point| (*p - from).normalize().dot(arm.up());
    let to = ways.filter(clear).min_by(|p, q| near(p).total_cmp(&near(q))).ok_or(NO_ROOM)?;
    arm.open(&[Opening { start: from, end: to, at_start: top, at_end: hem }])
}

/// The under sleeve opened until its curve has grown as much as the armhole, and the front seam moved.
fn sleeve(w: &Work<'_>, [mut upper, under]: [Arm; 2], grown: f64, strip: f64, out: &mut Outcome) -> Res<()> {
    let caps = |a: &Arm, b: &Arm| a.cap_length() + b.cap_length();
    let before = caps(&upper, &under);
    let lower = 0.01 * w.get("sleeveDeep") * w.get("deeper");
    let low = lowest(&under);
    let made = |wedge: f64| -> Res<Arm> {
        let mut arm = under.clone();
        open(&mut arm, low, [wedge, 0.0])?;
        let (cap, up) = (arm.now.cap.clone(), arm.up());
        let whole = long(&cap);
        let depth =
            |u: f64| lower * if u < low + 0.5 * wedge { soft(u / (low + 0.5 * wedge)) } else { soft((whole - u) / (whole - low - 0.5 * wedge)) };
        let cap = noded(&cap, &[0.5 * low, low, low + wedge, 0.5 * (low + wedge + whole)]);
        arm.now.cap = bent(&cap, |u| -up * depth(u));
        Ok(arm)
    };
    let off = |wedge: f64| made(wedge).ok().map(|a| a.cap_length() - under.cap_length() - grown);
    let wedge = if grown < 1e-6 {
        0.0
    } else {
        solve(off, strip.max(0.2), 0.1, [0.0, 12.0]).ok_or("The under sleeve is lowered too much for this armhole: lower it less")?
    };
    let mut under = made(wedge)?;
    // The front seam goes towards the underside, and is as before at the hem.
    let over = 0.01 * w.get("move") * wedge;
    let (short, long_one) = (backwards(&under.now.front), backwards(&upper.now.front));
    let apart = long(&long_one) - long(&short);
    if over > 1e-6 {
        let bit = piece_of(&under.now.cap, 0.0, over)?;
        let frame = |seam: &Line, side: Vec2| {
            let (p, v) = (start(seam), way(seam));
            kurbo::Affine::new([v.x, v.y, side.x, side.y, p.x, p.y])
        };
        let (inside, outside) = (into(&short, end(&under.now.cap)), -into(&long_one, end(&upper.now.cap)));
        let bit = bit.turned(frame(&long_one, outside) * frame(&short, inside).inverse());
        let moved = |seam: &Line, to: Point| pulled_at_start(seam, to - start(seam));
        let short = moved(&short, on(&under.now.cap, over)?);
        under.now.cap = piece_of(&under.now.cap, over, under.cap_length())?;
        let new = moved(&long_one, end(&bit));
        // The ease of this seam stays as it is.
        let new = seam_to(&new, Vec2::ZERO, upper.up(), long(&short) + apart)?;
        upper.now.cap = chain(&[&backwards(&bit), &upper.now.cap]);
        upper.now.hem = pulled(&upper.now.hem, end(&new) - end(&upper.now.hem));
        (under.now.front, upper.now.front) = (backwards(&short), backwards(&new));
    }
    out.say("Cap of both sleeve parts before", before, Unit::Cm);
    out.say("Cap of both sleeve parts", caps(&upper, &under), Unit::Cm);
    out.say("Wedge in the under sleeve", wedge, Unit::Cm);
    out.say("Front sleeve seam moved by", over, Unit::Cm);
    out.say("Front sleeve seam, upper sleeve", long(&upper.now.front), Unit::Cm);
    out.say("Front sleeve seam, under sleeve", long(&under.now.front), Unit::Cm);
    for mut arm in [upper, under] {
        out.changes.push(finished(&mut arm)?);
    }
    Ok(())
}

impl Body {
    fn change(&self) -> Res<Change> {
        let outline = close(&[&self.hole, &self.rest, &backwards(&self.hem), &backwards(&self.side)]).without_doubles();
        if crosses_itself(&outline) {
            return Err(NO_ROOM.into());
        }
        let now = [&self.hole, &self.rest, &self.hem, &self.side];
        let pairs: Vec<(&Line, &Line)> = now.into_iter().zip(&self.old).collect();
        let segments = origins(&outline, &self.was, &pairs);
        Ok(super::read::change(self.number, outline, segments, self.inner.clone()))
    }
}

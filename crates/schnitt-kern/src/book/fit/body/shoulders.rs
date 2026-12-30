//! Shoulders that are higher or slope more than those of the pattern: the armhole goes up or down as a whole.

use kurbo::{Affine, Point, Vec2};

use super::super::common::{CAPS, FRONT_HOLE, PANEL, apart, below_yoke, down, holes, side, tell_holes, tell_pair, to_length};
use super::super::form::{BACK_SEAM, CURVED, FRONT, FRONT_SEAM, Form, HEM, HOLE, NECK, SHOULDER, SIDEWAY, shifted};
use super::BACK;
use crate::book::darts::shared::Res;
use crate::book::shape::torso::level as height;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{chain, cut, end, far_along, long, start};
use crate::shape::Line;

pub const KEY: &str = "shoulderHeight";

const HEIGHTS: &[(&str, &str)] = &[("high", "High, Straight Shoulders"), ("sloping", "Sloping Shoulders")];

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "High, Sloping or Uneven Shoulders",
        chapter: BACK,
        about: "The armhole goes up or down as a whole with the outer end of the shoulder, so that the sleeve still fits.",
        asks: vec![
            FRONT_HOLE,
            Ask::one(Pick::Seam, "Armhole of the back, below the yoke if there is one"),
            PANEL,
            Ask::maybe(Pick::Seam, "Armhole of the yoke"),
            CAPS,
        ],
        fields: vec![Field::choice("shoulders", "Shoulders", HEIGHTS), Field::cm("higher", "Higher or Lower by", 1.0, 0.1, 3.0)],
    }
}

/// How the outer end of the shoulder moves when it goes down by `cm` and the shoulder stays as long as it is.
fn tip_moves(f: &Form<'_>, cm: f64) -> Res<Vec2> {
    let (p, q) = (f.begin(SHOULDER), f.finish(SHOULDER));
    let far = p.distance(q);
    let low = q.y + cm - p.y;
    if low.abs() > 0.8 * far || low < -1.0 {
        return Err("The shoulder can't get so much higher or lower".into());
    }
    Ok(Point::new(p.x + (far * far - low * low).sqrt(), q.y + cm) - q)
}

/// The shoulder with its outer end moved by `by`, as long as before.
fn shoulder(f: &mut Form<'_>, by: Vec2) -> Vec2 {
    let old = f.run(SHOULDER);
    let new = stretched(&shifted(&old, by, true), long(&old));
    let by = end(&new) - end(&old);
    f.put(SHOULDER, new);
    by
}

/// A seam that runs down from the armhole, its upper end moved by `by` and led there from the waist on, `long` as asked.
fn from_waist(run: &Line, waist: f64, by: Vec2, want: Option<f64>) -> Res<Line> {
    let falls = end(run).y > start(run).y;
    let line = if falls { run.clone() } else { crate::shape::backwards(run) };
    let made = match height(&line, waist).filter(|_| end(&line).y > waist + 1.0) {
        Some(p) => {
            let [upper, lower] = cut(&line, far_along(&line, p)).ok_or(NO_ROOM)?;
            chain(&[&shifted(&upper, by, false), &lower])
        }
        None => shifted(&line, by, false),
    };
    let made = want.map_or(Ok(made.clone()), |cm| to_length(&made, cm))?;
    Ok(if falls { made } else { crate::shape::backwards(&made) })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (mut front, mut back) = (Form::body(w, 0)?, Form::body(w, 1)?);
    let mut panel = (!w.all(2).is_empty()).then(|| Form::half(w, 2, true)).transpose()?;
    let mut yoke = (!w.all(3).is_empty()).then(|| Form::body(w, 3)).transpose()?;
    let mut all = vec![&front, &back];
    all.extend(&panel);
    all.extend(&yoke);
    apart(&all)?;
    let before = holes(&all);
    let below = below_yoke(&back);
    if below != yoke.is_some() {
        return Err(if below {
            "This back has no shoulder: click the armhole of the yoke too"
        } else {
            "This back has a shoulder: leave out the yoke"
        }
        .into());
    }
    if back.long(SIDEWAY) < 8.0 || yoke.as_ref().is_some_and(|y| below_yoke(y) || y.long(SIDEWAY) + y.long(HOLE) > 20.0) {
        return Err("Click the armhole of the back first and then that of the yoke".into());
    }
    front.plain_shoulder()?;
    yoke.as_ref().unwrap_or(&back).plain_shoulder()?;
    let cm = if w.count("shoulders") == 0 { -w.get("higher") } else { w.get("higher") };
    let by = down(cm);
    let was = [side(&front), side(&back)];
    let old = [front.long(SIDEWAY), back.long(SIDEWAY)];

    let tip = tip_moves(&front, cm)?;
    let tip = shoulder(&mut front, tip);
    front.put(HOLE, shifted(&shifted(&front.run(HOLE), tip, false), by, true));
    let waist = front.waist(SIDEWAY, front.finish(HOLE).y);
    let seam = from_waist(&front.run(SIDEWAY), waist, by, None)?;
    let more = long(&seam) - old[0];
    front.put(SIDEWAY, seam);

    let top = match &mut yoke {
        Some(y) => {
            let tip = tip_moves(y, cm)?;
            let tip = shoulder(y, tip);
            // Higher shoulders come off the lower edge of the yoke and are added to the back; lower ones come off the shoulder alone.
            let edge = if cm < 0.0 { by } else { Vec2::ZERO };
            if y.long(FRONT) < edge.y.abs() + 2.0 || y.long(HOLE) < cm.abs() + 1.0 {
                return Err(NO_ROOM.into());
            }
            y.put(HOLE, shifted(&shifted(&y.run(HOLE), tip, false), edge, true));
            for i in [SIDEWAY, HEM] {
                y.put(i, y.run(i).turned(Affine::translate(edge)));
            }
            y.put(FRONT, shifted(&y.run(FRONT), edge, false));
            let edge_run = back.run(SHOULDER);
            back.put(SHOULDER, edge_run.turned(Affine::translate(edge)));
            let neck = back.run(NECK);
            back.put(NECK, shifted(&neck, edge, true));
            edge
        }
        None => {
            let tip = tip_moves(&back, cm)?;
            shoulder(&mut back, tip)
        }
    };
    back.put(HOLE, shifted(&shifted(&back.run(HOLE), top, false), by, true));

    let waist = back.waist(SIDEWAY, back.finish(HOLE).y);
    if let Some(p) = &mut panel {
        let seam = from_waist(&back.run(SIDEWAY), waist, by, None)?;
        let grown = long(&seam) - old[1];
        back.put(SIDEWAY, seam);
        let curve = p.run(CURVED);
        let waist = p.waist(BACK_SEAM, start(&curve).y);
        let first = from_waist(&p.run(FRONT_SEAM), waist, by, Some(p.long(FRONT_SEAM) + more))?;
        let second = from_waist(&p.run(BACK_SEAM), waist, by, Some(p.long(BACK_SEAM) + grown))?;
        p.along(&curve, Affine::translate(by));
        p.put(CURVED, shifted(&shifted(&curve, end(&first) - start(&curve), false), start(&second) - end(&curve), true));
        p.put(FRONT_SEAM, first);
        p.put(BACK_SEAM, second);
    } else {
        let seam = from_waist(&back.run(SIDEWAY), waist, by, Some(old[1] + more))?;
        back.put(HOLE, shifted(&back.run(HOLE), start(&seam) - back.finish(HOLE), true));
        back.put(SIDEWAY, seam);
    }

    let mut out = Outcome::default();
    let mut all = vec![&front, &back];
    all.extend(&panel);
    all.extend(&yoke);
    tell_pair(&mut out, ["Shoulder of the front", "Shoulder of the back"], [front.long(SHOULDER), yoke.as_ref().unwrap_or(&back).long(SHOULDER)]);
    out.say("Side seam before", was[0], Unit::Cm);
    match &panel {
        Some(p) => {
            tell_pair(&mut out, ["Seam of the front to the side panel", "Seam of the side panel to the front"], [side(&front), p.long(FRONT_SEAM)]);
            tell_pair(&mut out, ["Seam of the back to the side panel", "Seam of the side panel to the back"], [side(&back), p.long(BACK_SEAM)]);
        }
        None => tell_pair(&mut out, ["Side seam, front", "Side seam, back"], [side(&front), side(&back)]),
    }
    if let Some(y) = &yoke {
        tell_pair(&mut out, ["Lower edge of the yoke", "Top edge of the back"], [y.long(SIDEWAY) + y.long(HEM), back.long(SHOULDER)]);
    }
    tell_holes(w, Some(4), &mut out, before, holes(&all));
    out.notes.push("If only one shoulder is so, change copies of the pieces for this side");
    out.changes = all.into_iter().map(Form::change).collect();
    Ok(out)
}

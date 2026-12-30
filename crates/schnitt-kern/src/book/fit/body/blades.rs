//! A back with more length for strong shoulder blades, a strong neck, or a round back.

use kurbo::{Affine, Point, Vec2};

use super::super::common::{BACK_HOLE, tell_holes, with_shoulder};
use super::super::form::{FRONT, Form, HOLE, NECK, Open, SHOULDER, across, halves, level, shifted, tilt};
use super::BACK;
use crate::book::darts::shared::Res;
use crate::book::shape::torso::level as height;
use crate::book::{Field, Kind, NO_ROOM, Outcome, Unit, Work};
use crate::lay_on::run::{chain, cut, end, far_along, long, start, straight};
use crate::measure::is_corner;
use crate::shape::Line;

pub const KEY: &str = "roundBack";

const DART: &str = "A dart is open in the shoulder or armhole of the back: first move it into the neck, with “Spread a Dart over Several Places”. Move it back afterwards";

const FORMS: &[(&str, &str)] = &[("blades", "Strong Shoulder Blades"), ("neck", "Strong Neck"), ("round", "Round Back")];
const RESTS: &[(&str, &str)] = &[("off", "Taken Off at the Armhole and the Centre"), ("dart", "Dart"), ("eased", "Eased In")];

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Round Back, Strong Neck, Strong Shoulder Blades",
        chapter: BACK,
        about: "The back gets longer at its centre by cuts across that open, and wider at the shoulder by a cut beside the neck.",
        asks: vec![BACK_HOLE],
        fields: vec![
            Field::choice("bodyForm", "Body Form", FORMS),
            Field::cm("open", "Open at the Centre Back, Each Cut by", 0.4, 0.0, 3.0).starting("bodyForm", &[0.4, 0.8, 0.7]),
            Field::cm("wedge", "Open at the Cut beside the Neck by", 1.0, 0.0, 3.0).with("bodyForm", 0),
            Field::cm("over", "Overlap at the Armhole by", 0.4, 0.0, 1.5).starting("bodyForm", &[0.0, 0.4, 0.3]).with("bodyForm", Field::NOT_FIRST),
            Field::cm("beside", "Cut beside the Neck, away from It by", 3.5, 1.0, 10.0).starting("bodyForm", &[3.5, 4.0, 4.0]),
            Field::cm("below", "Cut across below the Neck by", 4.5, 2.0, 12.0).with("bodyForm", 1),
            Field::choice("rest", "What Opens at the Shoulder", RESTS).with("bodyForm", 0),
            Field::cm("offHole", "Take Off at the Armhole", 0.6, 0.0, 2.0).with("rest", 0),
            Field::cm("offCentre", "Take Off at the Centre Back and the Neck", 0.5, 0.0, 2.0).with("rest", 0),
            Field::cm("dartLength", "Length of the Dart", 9.0, 4.0, 14.0).with("rest", 1),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut b = Form::body(w, 0)?;
    with_shoulder(&b)?;
    if b.open_beside_neck() {
        return Err(DART.into());
    }
    let form = w.count("bodyForm");
    let rest = if form == 0 { w.count("rest") } else { 2 };
    let (open, wedge, over) = (w.get("open"), if form == 0 { w.get("wedge") } else { w.get("open") }, if form == 0 { 0.0 } else { w.get("over") });
    let (neck, under) = (b.begin(NECK).y, b.finish(HOLE).y);
    let deep = under - neck;
    if deep < 8.0 {
        return Err("The back is too short for that".into());
    }
    let y = match form {
        0 => neck + 0.5 * deep,
        1 => neck + w.get("below"),
        _ => neck + deep / 3.0,
    };
    let (point, tip) = (b.begin(SHOULDER), b.finish(SHOULDER));
    let x = point.x + w.get("beside");
    if x > tip.x - 1.0 {
        return Err("The shoulder is too short for that".into());
    }
    if y > under - 1.0 || y < tip.y + 1.0 {
        return Err("The cut across has to lie between the shoulder and the lower end of the armhole".into());
    }
    let was = [b.long(FRONT), b.long(SHOULDER), b.long(HOLE), b.bare(NECK)];
    let flat = b.runs.get(SHOULDER).is_some_and(|s| long(s) - start(s).distance(end(s)) < 0.02);

    let (mut below, mut carried) = (vec![], Affine::IDENTITY);
    let ([mut upper, lower], _) = across(&b.line(), if form == 2 { neck + 2.0 * deep / 3.0 } else { y })?;
    below.push((lower, Affine::IDENTITY));
    if form == 2 {
        let ends = level(&upper, neck + 2.0 * deep / 3.0 - 1e-6)?;
        carried = tilt(ends[0], open, ends[1], 0.0);
        let ([top, band], _) = across(&upper, y)?;
        below.push((band, carried));
        upper = top;
    }
    let ends = level(&upper, y - 1e-6)?;
    let foot = Point::new(x, y);
    let [inner, outer] = halves(&upper, Point::new(x, point.y - 30.0), foot, |p| p.x)?;
    let inside = carried * if form == 0 { tilt(ends[0], open, foot, wedge) } else { Affine::translate((0.0, -open)) };
    let outside = carried * tilt(foot, wedge, ends[1], -over);
    let mouth = crate::split::crossings(&b.run(SHOULDER), &straight(Point::new(x, point.y - 30.0), foot)).into_iter().next().ok_or(NO_ROOM)?;
    let opened = (inside * mouth).distance(outside * mouth);
    let turning = outside * ends[1];
    let mut moves = vec![(inner, inside), (outer, outside)];
    moves.append(&mut below);
    let leg = w.get("dartLength").min(0.9 * mouth.distance(foot));
    let dart = rest == 1 && opened > 0.05;
    let darts = [Open { at: mouth, tip: mouth + (foot - mouth).normalize() * leg, leg }];
    b.slice(moves, if dart { &darts } else { &[] })?;

    if rest == 0 {
        taken_off(&mut b, turning, w.get("offHole"), w.get("offCentre"))?;
    }
    if flat && !dart {
        b.put(SHOULDER, straight(b.begin(SHOULDER), b.finish(SHOULDER)));
    }
    let shoulder = b.long(SHOULDER) - if dart { 2.0 * leg } else { 0.0 };

    let mut out = Outcome::default();
    out.say("Centre back before", was[0], Unit::Cm);
    out.say("Centre back after", b.long(FRONT), Unit::Cm);
    out.say("Opened at the shoulder", opened, Unit::Cm);
    out.say("Shoulder of the back before", was[1], Unit::Cm);
    out.say("Shoulder of the back", shoulder, Unit::Cm);
    if shoulder > was[1] + 0.02 {
        out.say("To ease in at the shoulder, more than before", shoulder - was[1], Unit::Cm);
    }
    out.say("Neck of the back before", was[3], Unit::Cm);
    out.say("Neck of the back", b.bare(NECK), Unit::Cm);
    tell_holes(w, None, &mut out, was[2], b.long(HOLE));
    if (b.bare(NECK) - was[3]).abs() > 0.05 {
        out.notes.push("The neck of the back is as long as you see here now: fit the collar to it");
    }
    out.changes = vec![b.change()];
    Ok(out)
}

/// The armhole from the shoulder down to `turning` and the centre with the neck moved in, the neck as a whole.
fn taken_off(b: &mut Form<'_>, turning: Point, hole: f64, centre: f64) -> Res<()> {
    let run = b.run(HOLE);
    let [upper, lower] = cut(&run, far_along(&run, turning)).ok_or(NO_ROOM)?;
    let narrow = chain(&[&shifted(&upper, Vec2::new(-hole, 0.0), false), &lower]);
    let edge = b.run(FRONT);
    let p = height(&edge, b.finish(HOLE).y).ok_or(NO_ROOM)?;
    let bend =
        (0..edge.nodes.len()).rev().filter(|i| *i > 0 && is_corner(&edge, *i)).filter_map(|i| edge.nodes.get(i)).map(|n| far_along(&edge, n.p));
    let from = bend.filter(|cm| *cm < long(&edge) - 0.1).fold(far_along(&edge, p), f64::max);
    let [still, moved] = cut(&edge, from).ok_or(NO_ROOM)?;
    let by = Vec2::new(centre, 0.0);
    let led: Line = chain(&[&still, &shifted(&moved, by, true)]);
    let neck = b.run(NECK);
    b.along(&neck, Affine::translate(by));
    b.put(FRONT, led);
    b.put(NECK, neck.turned(Affine::translate(by)));
    b.put(HOLE, narrow);
    b.put(SHOULDER, straight(b.finish(NECK), b.begin(HOLE)));
    Ok(())
}

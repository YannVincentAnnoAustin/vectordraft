//! A neck made wider and deeper.

use kurbo::{Affine, Point, Vec2};

use super::super::torso::{Role, Torso, bare};
use super::{NECK, kind};
use crate::book::darts::shared::replaced_segments;
use crate::book::darts::shared::{Closing, Res};
use crate::book::{Ask, Change, Field, Kind, Outcome, Pick, Unit, Work};
use crate::closed::OpenDart;
use crate::lay_on::run::{arrives, cut, end, leaves, long, start, straight};
use crate::shape::{Line, SAME};

const SHAPE: &[(&str, &str)] = &[("round", "Round like the Old One"), ("pointed", "Pointed (V-Neck)")];

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        ("neck", "Neck Wider and Deeper"),
        NECK,
        "The neck gets wider at the shoulder and deeper at the centre, the same width in front and behind; with less than 0 it gets smaller.",
        vec![Ask::one(Pick::Seam, "Neck of the front"), Ask::maybe(Pick::Seam, "Neck of the back")],
        vec![
            Field::cm("wide", "Wider at the Shoulder", 1.0, -5.0, 12.0),
            Field::cm("front", "Deeper in Front", 1.0, -6.0, 40.0),
            Field::cm("back", "Deeper at the Centre Back", 0.5, -3.0, 40.0),
            Field::choice("shape", "In Front", SHAPE),
        ],
    )]
}

pub fn neck(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut total = [0.0; 2];
    for (i, (deep, says)) in [
        ("front", ["Neck of the front before", "Neck of the front after", "Shoulder of the front after"]),
        ("back", ["Neck of the back before", "Neck of the back after", "Shoulder of the back after"]),
    ]
    .into_iter()
    .enumerate()
    {
        if w.all(i).is_empty() {
            continue;
        }
        if i == 1 && w.all(0).first().map(|t| t.piece) == w.all(1).first().map(|t| t.piece) {
            return Err("Click the necks of two pieces, or only one".into());
        }
        let made = one(w, i, w.get("wide"), w.get(deep), i == 0 && w.count("shape") == 1)?;
        out.say(says[0], made.neck[0], Unit::Cm);
        out.say(says[1], made.neck[1], Unit::Cm);
        out.say(says[2], made.shoulder, Unit::Cm);
        total = [total[0] + made.neck[0], total[1] + made.neck[1]];
        out.changes.push(made.change);
    }
    if out.changes.len() < 2 && w.get("wide").abs() > SAME {
        out.notes.push("Make the other neck as much wider at the shoulder, or the shoulders don't fit any more");
    }
    if out.changes.len() == 2 {
        out.say("Whole neck around after", 2.0 * total[1], Unit::Cm);
    }
    out.notes.push("Without an opening the head has to go through the whole neck");
    Ok(out)
}

struct Made {
    change: Change,
    neck: [f64; 2],
    shoulder: f64,
}

/// The darts that lie in the neck, or on the shoulder where the new neck begins.
fn in_way(t: &Torso<'_>, wide: f64) -> Vec<OpenDart> {
    let shoulder = t.run(Role::Shoulder);
    let near = |d: &OpenDart| d.ends.iter().any(|e| crate::lay_on::run::far_along(&shoulder, *e) < wide + 0.3);
    t.darts(Role::Neck).into_iter().chain(t.darts(Role::Shoulder).into_iter().filter(near)).collect()
}

fn one(w: &Work<'_>, i: usize, wide: f64, deep: f64, pointed: bool) -> Res<Made> {
    let t = Torso::of(w, i, Some(Role::Neck))?;
    let found = in_way(&t, wide);
    if found.is_empty() {
        let (line, shoulder, neck) = redrawn(&t, wide, deep, pointed)?;
        return Ok(Made { change: t.change(&line), neck: [t.bare(Role::Neck), neck], shoulder });
    }
    // With the darts closed the neck is drawn as it is worn.
    let page = t.to.inverse();
    let darts: Vec<OpenDart> = found.iter().map(|d| OpenDart { tip: page * d.tip, ends: d.ends.map(|e| page * e), ..*d }).collect();
    let all = crate::closed::open_darts(&t.base.piece.outline);
    let own: Vec<OpenDart> = all.into_iter().filter(|d| darts.iter().any(|o| o.tip.distance(d.tip) < 1e-6)).collect();
    let closing = Closing::plan(&t.base.piece, &own, None)?;
    let mut base = t.base;
    let open = std::mem::replace(&mut base.piece, closing.closed.piece.clone());
    let place = closing.closed.to_closed(page * start(&t.line));
    let shut = Torso::read(base, None)?;
    if (shut.to * place).distance(start(&shut.line)) > 1.0 {
        return Err("The darts at this neck can't be closed. Turn them to another place first".into());
    }
    let before = shut.bare(Role::Neck);
    let (line, shoulder, neck) = redrawn(&shut, wide, deep, pointed)?;
    let (outline, gone) = closing.open(&shut.outline(&line))?;
    if gone > 0 {
        return Err("The new neck would cut off a dart: turn it to another place first".into());
    }
    let mut base = shut.base;
    base.piece = open;
    let change = Change {
        piece: base.index,
        segments: replaced_segments(&outline, &base.given.piece.outline),
        inner: Some(base.inner(&outline)),
        outline: Some(outline),
        ..Change::default()
    };
    Ok(Made { change, neck: [before, neck], shoulder })
}

/// The outline with its new neck, on the common drawing; and how long shoulder and neck are.
fn redrawn(t: &Torso<'_>, wide: f64, deep: f64, pointed: bool) -> Res<(Line, f64, f64)> {
    let (old, shoulder, centre) = (t.run(Role::Neck), t.run(Role::Shoulder), t.run(Role::Centre));
    let room = "The neck has no room for that";
    let (new_shoulder, b) = if wide >= 0.0 {
        if wide > long(&shoulder) - 1.0 {
            return Err(room.into());
        }
        let [_, rest] = cut(&shoulder, wide).ok_or(room)?;
        let p = start(&rest);
        (rest, p)
    } else {
        let p = start(&shoulder) + leaves(&shoulder) * wide;
        (led_on(&straight(p, start(&shoulder)), &shoulder), p)
    };
    let (new_centre, a) = if deep >= 0.0 {
        if deep > long(&centre) - 5.0 {
            return Err(room.into());
        }
        let [rest, _] = cut(&centre, long(&centre) - deep).ok_or(room)?;
        let p = end(&rest);
        (rest, p)
    } else {
        let p = end(&centre) - arrives(&centre) * deep;
        (led_on(&centre, &straight(end(&centre), p)), p)
    };
    let (p, q) = (start(&old), end(&old));
    let neck = if pointed {
        straight(a, b)
    } else {
        // Along the centre and square to it, so that it stays square there.
        let down = -arrives(&centre);
        let out = Vec2::new(down.y, -down.x);
        let size = |v: Vec2| (v.dot(out), v.dot(down));
        let ((x, y), (u, v)) = (size(q - p), size(b - a));
        if x < 0.5 || u < 0.5 || y > -0.2 || v > -0.2 {
            return Err(room.into());
        }
        let turn = Affine::new([out.x, down.x, out.y, down.y, 0.0, 0.0]);
        let made = old.turned(
            Affine::translate(a.to_vec2()) * turn.inverse() * Affine::scale_non_uniform(u / x, v / y) * turn * Affine::translate(-p.to_vec2()),
        );
        square(made, end(&new_centre), out)
    };
    let line = t.with(&[(Role::Neck, neck.clone()), (Role::Shoulder, new_shoulder.clone()), (Role::Centre, new_centre)]);
    Ok((line.clone(), bare(&line, &new_shoulder), bare(&line, &neck)))
}

/// Two lines that follow each other, straight on as one.
fn led_on(a: &Line, b: &Line) -> Line {
    let (p, q) = (start(a), end(b));
    let flat = [a, b].iter().all(|l| l.nodes.iter().all(|n| ((q - p).normalize().cross(n.p - p)).abs() < 1e-6 && n.h_in == n.p && n.h_out == n.p));
    if flat { straight(p, q) } else { crate::lay_on::run::chain(&[a, b]) }
}

/// A curved neck leaves the centre squarely, as the old one did or nearly did.
fn square(mut neck: Line, at: Point, out: Vec2) -> Line {
    if let Some(n) = neck.nodes.first_mut().filter(|n| n.h_out != n.p && n.p.distance(at) < 1e-6) {
        let long = n.h_out.distance(n.p);
        let v = (n.h_out - n.p) / long;
        if v.dot(out) > 0.97 {
            n.h_out = n.p + out * long;
        }
    }
    neck
}

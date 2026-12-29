//! A back without its shoulder dart.

use kurbo::{Affine, Vec2};

use crate::book::darts::shared::{Res, dart_near};
use crate::book::shape::star::{mouth, shoulder};
use crate::book::shape::torso::{Role, Torso, level};
use crate::book::{NO_ROOM, Outcome, Unit, Work};
use crate::lay_on::run::{arrives, chain, cut, end, far_along, leaves, long, pulled_at_start, solve, start};
use crate::shape::{Line, Node};

pub fn without(w: &Work<'_>) -> Res<Outcome> {
    let (c, _) = w.taken(0).ok_or(NO_ROOM)?;
    let t = Torso::at_page(w, c)?;
    let tip = t.to * dart_near(&t.base.piece, c.at)?.tip;
    let all = t.darts(Role::Shoulder);
    let dart = all.iter().find(|d| d.tip.distance(tip) < 1e-3).ok_or("The dart has to begin at the shoulder of the back. Turn it there first")?;
    if all.len() > 1 {
        return Err("This shoulder has more than one dart: make one of them first".into());
    }
    let wide = dart.mouth();
    let by = w.get("centre").min(wide);
    let ease = w.get("ease").min(wide - by);
    let (old, bare) = (t.run(Role::Shoulder), t.bare(Role::Shoulder));

    // The neck moves out as it is; the centre runs back to where it was.
    let out = Vec2::new(by, 0.0);
    let neck = t.run(Role::Neck).turned(Affine::translate(out));
    let centre = t.run(Role::Centre);
    let ends = level(&centre, t.begin(Role::Side).y).ok_or(NO_ROOM)?;
    let [low, up] = cut(&centre, far_along(&centre, ends)).ok_or(NO_ROOM)?;
    let centre = if by > 1e-6 {
        let (a, b, high) = (start(&up), end(&up) + out, long(&up));
        // Upright at the neck, so that it is square there.
        let nodes = vec![Node::new(a, a, a + arrives(&low) * (0.4 * high)), Node::new(b, b + Vec2::new(0.0, 0.33 * high), b)];
        chain(&[&low, &Line { nodes, closed: false }])
    } else {
        centre
    };

    // One line over the shoulder, as long as the old one and what is eased in.
    let [first, last] = mouth(&t, dart);
    let first = cut(&old, far_along(&old, first)).ok_or(NO_ROOM)?[0].clone();
    let last = cut(&old, far_along(&old, last)).ok_or(NO_ROOM)?[1].clone();
    let a = start(&first) + out;
    let (dir, into) = (leaves(&first), arrives(&last));
    let made = |s: f64| shoulder(a, dir, end(&last) + into * s, into);
    let s = solve(|s| Some(long(&made(s)) - bare - ease), 0.0, 0.1, [-long(&last), 3.0])
        .ok_or("The dart is too big for that: open it or turn a part of it first")?;
    let top = made(s);
    let hole = t.run(Role::Armhole);
    let hole = pulled_at_start(&hole, end(&top) - start(&hole));
    let line = t.with(&[(Role::Neck, neck.clone()), (Role::Shoulder, top.clone()), (Role::Armhole, hole.clone()), (Role::Centre, centre)]);

    let mut o = Outcome::default();
    o.say("Shoulder dart", wide, Unit::Cm);
    o.say("Neck before", t.bare(Role::Neck), Unit::Cm);
    o.say("Neck after", long(&neck), Unit::Cm);
    o.say("Shoulder before, without the dart", bare, Unit::Cm);
    o.say("Shoulder after", long(&top), Unit::Cm);
    if let Some((c, given, seam)) = w.seam(1) {
        if c.piece == t.base.index {
            return Err("Click the shoulder of the front for that, not of the same piece".into());
        }
        let front = given_shoulder(w, c).unwrap_or(crate::measure::length(&crate::measure::seam_line(&given.piece.outline, &seam)));
        o.say("Shoulder of the front", front, Unit::Cm);
        o.say("Eased in at the back", long(&top) - front, Unit::Cm);
    }
    o.say("Taken off at the armhole", (wide - by - ease).max(0.0), Unit::Cm);
    o.changes.push(t.change(&line));
    o.notes.push("This only sits well with shoulder pads: raise both shoulders at the armhole, the back by twice as much as the front");
    if ease > 1.0 {
        o.notes.push("More than 1 cm can hardly be eased in: make the shoulder of the front longer too");
    }
    if wide - by - ease > 1.0 {
        o.notes.push("A lot is taken off at the armhole: check how wide the back is there");
    }
    Ok(o)
}

/// The whole shoulder of a front without its dart.
fn given_shoulder(w: &Work<'_>, c: &crate::book::Taken) -> Option<f64> {
    Torso::at_page(w, c).ok().map(|t| t.bare(Role::Shoulder))
}

//! A front whose bust dart goes to the armhole, the shoulder and the hem, with the back that belongs to it.

use kurbo::{Affine, Point};

use crate::book::darts::shared::Res;
use crate::book::shape::body::length::{blade_cuts, front_cuts};
use crate::book::shape::star::{How, Rest, Star, notch, up_armhole};
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Change, Inner, Outcome, Unit, Work};
use crate::lay_on::run::{long, solve};
use crate::split::darts;

/// As far as the armhole of the back opens for each cm over the shoulder blades.
const HALF: f64 = 0.5;
/// A dart of the back that only opens now is this long (cm).
const LONG: f64 = 9.0;

pub fn without(w: &Work<'_>) -> Res<Outcome> {
    let (front, cuts) = front_cuts(w, 0)?;
    let gone = w.count("dart") == 0;
    let share = 0.01 * w.get("side");
    let stay = if gone { w.get("stay") } else { 0.0 };
    let how = |hem: f64| How {
        upper: Affine::IDENTITY,
        over: 0.0,
        arm: w.get("arm"),
        hem,
        about: cuts.tip,
        side: share * hem,
        below: None,
        rest: if gone { Rest::Wider } else { Rest::Dart(f64::INFINITY, 0.0) },
    };
    let first = Star::of(&front, &cuts, &how(0.0))?;
    let hem = if !gone {
        w.get("hem")
    } else if first.left <= stay {
        0.0
    } else {
        // The hem opens until no more than that is left at the shoulder.
        let off = |hem: f64| Star::left(&front, &cuts, &how(hem)).map(|left| left - stay);
        solve(off, 0.0, 0.5, [0.0, 25.0]).ok_or("The bust dart is too big to go away: let it get smaller, or turn it into a seam")?
    };
    let s = Star::of(&front, &cuts, &how(hem))?;
    let mut out = Outcome::default();
    let old_hem = long(&front.run(Role::Hem));
    out.say("Open at the hem", hem, Unit::Cm);
    out.say(if gone { "Left in the shoulder of the front" } else { "Left of the shoulder dart" }, s.left, Unit::Cm);
    out.say("Shoulder of the front after", s.shoulder, Unit::Cm);
    out.say("Side of the front before", long(&front.run(Role::Side)), Unit::Cm);
    out.say("Side of the front after", s.side, Unit::Cm);
    out.say("Armhole of the front before", long(&front.run(Role::Armhole)), Unit::Cm);
    out.say("Armhole of the front after", s.armhole, Unit::Cm);
    out.say("Hem of the front wider by", s.hem - old_hem, Unit::Cm);
    let mut change = front.moved(&s.line, &s.parts);
    if hem > 0.01 {
        keep_diamond(&front, cuts.tip, &mut change);
    }
    out.changes.push(change);
    if let Some((t, _)) = w.taken(1) {
        if t.piece == front.base.index {
            return Err("The back has to be another piece".into());
        }
        let back = Torso::at_page(w, t)?;
        let cuts = blade_cuts(&back)?;
        let width = if gone { s.left } else { 0.0 };
        let by = w.get("blade");
        let made = Star::of(
            &back,
            &cuts,
            &How {
                upper: Affine::translate((0.0, -by)),
                over: 0.0,
                arm: HALF * by,
                hem: hem * (1.0 - share),
                about: up_armhole(&back, notch(&back))?,
                side: 0.0,
                below: None,
                rest: Rest::Dart(LONG, width),
            },
        )?;
        out.say("Shoulder of the back before, without its dart", back.bare(Role::Shoulder), Unit::Cm);
        out.say("Shoulder of the back after, without its dart", made.shoulder, Unit::Cm);
        out.say("Side of the back before", long(&back.run(Role::Side)), Unit::Cm);
        out.say("Side of the back after", made.side, Unit::Cm);
        out.say("Hem of the back wider by", made.hem - long(&back.run(Role::Hem)), Unit::Cm);
        out.changes.push(back.moved(&made.line, &made.parts));
    } else {
        out.notes.push("Click the back too, so that its shoulder and its hem get as wide");
    }
    if hem > 4.0 {
        out.notes.push("The hem opens more than 4 cm: that only suits a flared jacket, else let a small dart stay");
    }
    if w.get("arm") > 2.0 {
        out.notes.push("More than 2 cm at the armhole only suits a sleeve that is cut on");
    }
    out.notes.push("The armhole is longer now: fit the sleeve to it, and use shoulder pads");
    Ok(out)
}

/// A dart drawn below the bust keeps its size and its place though the piece opens there.
fn keep_diamond(t: &Torso<'_>, tip: Point, change: &mut Change) {
    let given = &t.base.given.piece;
    let tip = t.to.inverse() * tip;
    let near = |p: Point| p.distance(tip) < 8.0;
    let found: Vec<_> = darts(given).into_iter().filter(|d| d.other.is_some_and(|o| near(o) || near(d.tip))).collect();
    let Some(inner) = change.inner.as_mut() else { return };
    for (from, line) in given.inner.iter().enumerate() {
        let on = |p: Point| found.iter().any(|d| d.legs.iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < 0.02)));
        if line.iter_segments().all(|s| on(kurbo::ParamCurve::eval(&s, 0.5))) {
            inner.retain(|i| i.from != from);
            inner.push(Inner { line: line.clone(), from, divided: false });
        }
    }
}

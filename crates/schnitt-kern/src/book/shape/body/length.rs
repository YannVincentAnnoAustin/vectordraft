//! Longer and shorter above the shoulder blade and the bust, and the slanted centre front.

use kurbo::{Affine, Point};

use super::super::star::{Cuts, How, Rest, Star, mouth, notch, slope, up_armhole};
use super::super::torso::{Role, Torso, level};
use super::{CENTRE, LENGTH, kind};
use crate::book::darts::shared::{Res, dart_near};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, end, far_along, long, start};

const REST: &[(&str, &str)] =
    &[("dart", "Stays a Dart"), ("wider", "No Dart, the Shoulder Gets Wider"), ("armhole", "No Dart, Taken Off at the Armhole")];
const DART: &[(&str, &str)] = &[("own", "The One It Has, or Just What Opens"), ("pinch", "Made by Shortening the Armhole")];

/// The book opens the front armhole this far above the notch (cm).
const ABOVE: f64 = 1.0;
/// What is left of a dart and can still go into the shoulder (cm).
const SMALL: f64 = 1.2;

fn rest() -> Field {
    Field::choice("rest", "What Is Left of the Shoulder Dart", REST)
}

pub fn kinds() -> Vec<Kind> {
    let bust = || vec![Ask::one(Pick::Edge, "Bust dart at the shoulder")];
    vec![
        kind(
            ("backLonger", "Longer Back over the Shoulder Blades"),
            LENGTH,
            "The back is cut across at the shoulder blades and opened: as far as you say from the centre to the dart, less at the armhole.",
            vec![Ask::one(Pick::Piece, "Back")],
            vec![
                Field::cm("by", "Open at the Centre Back", 1.5, 0.0, 6.0),
                Field::number("share", "Of That at the Armhole", Unit::Percent, 50.0, 0.0, 100.0),
                Field::cm("over", "Overlap at the Tip, for a Smaller Dart", 0.0, 0.0, 1.0),
                Field::choice("dart", "Shoulder Dart", DART),
                Field::cm("pinch", "Shorten the Armhole First by", 1.5, 0.0, 3.0).with("dart", 1),
                Field::cm("from", "Dart from the Neck", 4.0, 1.0, 12.0).with("dart", 1),
                rest(),
                Field::cm("length", "Length of the Dart", 9.0, 3.0, 20.0).with("rest", 0),
            ],
        ),
        kind(
            ("frontShorter", "Shorter Front over the Bust"),
            LENGTH,
            "For loose jackets: the front overlaps above the bust and opens at the armhole, which makes the bust dart smaller.",
            bust(),
            vec![
                Field::cm("by", "Shorter at the Centre Front", 0.5, 0.0, 3.0),
                Field::cm("arm", "Open at the Armhole", 1.5, 0.0, 5.0),
                Field::cm("hem", "Open at the Hem", 0.0, 0.0, 10.0),
                rest(),
            ],
        ),
        kind(
            ("centreSlant", "Slanted Centre Front"),
            CENTRE,
            "For lapels and V-necks: the upper centre front tilts to the shoulder and the armhole opens, which makes the bust dart smaller.",
            bust(),
            vec![
                Field::cm("tilt", "Top of the Centre Front Moves in by", 1.5, 0.0, 6.0),
                Field::cm("arm", "Open at the Armhole", 1.5, 0.0, 5.0),
                rest(),
            ],
        ),
    ]
}

/// Where a back is cut over the shoulder blades: through its shoulder dart, or 4 cm beside the neck.
pub(in crate::book) fn blade_cuts(t: &Torso<'_>) -> Res<Cuts> {
    let (hole, shoulder) = (t.run(Role::Armhole), t.run(Role::Shoulder));
    let (tip, top) = match t.darts(Role::Shoulder).into_iter().next() {
        Some(d) => (d.tip, mouth(t, &d)),
        None => {
            let p = at(&shoulder, 4.0).filter(|_| long(&shoulder) > 5.0).ok_or("The shoulder is too short for that")?;
            (Point::new(p.x, 0.5 * (start(&hole).y + end(&hole).y)), [p; 2])
        }
    };
    let cm = far_along(&hole, level(&hole, tip.y).ok_or("The dart ends below the armhole: make it shorter first")?);
    let p = at(&hole, cm).filter(|_| cm > 1.0 && cm < long(&hole) - 1.0).ok_or("The armhole is too short for that")?;
    Ok(Cuts { tip, mouth: top, arm: [p; 2] })
}

fn chosen(w: &Work<'_>, leg: f64) -> Rest {
    match w.count("rest") {
        0 => Rest::Dart(leg, 0.0),
        1 => Rest::Wider,
        _ => Rest::Armhole,
    }
}

/// The front whose shoulder dart was clicked for ask `i`, and where it is cut.
pub(in crate::book) fn front_cuts<'a>(w: &Work<'a>, i: usize) -> Res<(Torso<'a>, Cuts)> {
    let (t, _) = w.taken(i).ok_or(NO_ROOM)?;
    let t = Torso::at_page(w, t)?;
    let place = w.taken(i).map_or(Point::ZERO, |c| c.0.at);
    let clicked = dart_near(&t.base.piece, place)?;
    let tip = t.to * clicked.tip;
    let dart = t.darts(Role::Shoulder).into_iter().find(|d| d.tip.distance(tip) < 1e-3);
    let dart = dart.ok_or("The bust dart has to begin at the shoulder. Turn it there first")?;
    let hole = up_armhole(&t, notch(&t) + ABOVE)?;
    let mouth = mouth(&t, &dart);
    Ok((t, Cuts { tip: dart.tip, mouth, arm: [hole; 2] }))
}

fn told(out: &mut Outcome, t: &Torso<'_>, s: &Star) {
    out.say("Centre before", long(&t.run(Role::Centre)), Unit::Cm);
    out.say("Centre after", s.centre, Unit::Cm);
    out.say("Armhole before", long(&t.run(Role::Armhole)), Unit::Cm);
    out.say("Armhole after", s.armhole, Unit::Cm);
    out.say("Shoulder without the dart before", t.bare(Role::Shoulder), Unit::Cm);
    out.say("Shoulder without the dart after", s.shoulder, Unit::Cm);
}

fn fit(out: &mut Outcome, t: &Torso<'_>, s: &Star) {
    let by = s.armhole - long(&t.run(Role::Armhole));
    if by.abs() > 0.05 {
        out.notes.push(if by > 0.0 { "The armhole is longer now: fit the sleeve to it" } else { "The armhole is shorter now: fit the sleeve to it" });
    }
}

pub fn back(w: &Work<'_>) -> Res<Outcome> {
    let t = Torso::of(w, 0, None)?;
    let hole = t.run(Role::Armhole);
    let by = w.get("by");
    let shoulder = t.run(Role::Shoulder);
    let pinched = t.darts(Role::Armhole).into_iter().next();
    let own = t.darts(Role::Shoulder).into_iter().next();
    let make = w.count("dart") == 1;
    if make && own.is_some() {
        return Err("This back has a shoulder dart already: choose the one it has".into());
    }
    let begin = |cm: f64| at(&shoulder, cm).filter(|_| cm < long(&shoulder) - 1.0).ok_or("The shoulder is too short for that");
    let across = |p: Point| {
        let q = level(&hole, p.y).ok_or("The dart ends below the armhole: make it shorter first")?;
        Ok::<_, String>(far_along(&hole, q))
    };
    let half = Point::new(0.0, 0.5 * (start(&hole).y + end(&hole).y));
    let cuts = if let Some(d) = pinched {
        // The dart in the armhole goes to the shoulder.
        let [a, b] = if far_along(&hole, d.ends[0]) < far_along(&hole, d.ends[1]) { d.ends } else { [d.ends[1], d.ends[0]] };
        let top = own.map_or_else(|| begin(w.get("from")).map(|p| [p; 2]), |d| Ok(mouth(&t, &d)))?;
        Cuts { tip: d.tip, mouth: top, arm: [a, b] }
    } else {
        let (tip, top) = match own {
            Some(d) => (d.tip, mouth(&t, &d)),
            None => {
                let p = begin(if make { w.get("from") } else { 4.0 })?;
                (Point::new(p.x, half.y), [p; 2])
            }
        };
        let cm = across(tip)?;
        let pinch = if make { 0.5 * w.get("pinch") } else { 0.0 };
        let on = |cm: f64| at(&hole, cm).filter(|_| cm > 1.0 && cm < long(&hole) - 1.0).ok_or("The armhole is too short for that");
        Cuts { tip, mouth: top, arm: [on(cm - pinch)?, on(cm + pinch)?] }
    };
    let how = How {
        upper: Affine::translate((0.0, -by)),
        over: w.get("over"),
        arm: 0.01 * w.get("share") * by,
        hem: 0.0,
        about: cuts.tip,
        side: 0.0,
        below: None,
        rest: chosen(w, w.get("length")),
    };
    // A dart that only opens now may be as long as wanted.
    let s = Star::of(&t, &cuts, &how)?;
    let mut out = Outcome::default();
    told(&mut out, &t, &s);
    out.say("Shoulder dart before it was closed or shortened", s.left, Unit::Cm);
    out.changes.push(t.moved(&s.line, &s.parts));
    fit(&mut out, &t, &s);
    if w.count("rest") == 1 && s.left > SMALL {
        out.notes.push("A lot of the dart went into the shoulder: overlap more at the tip, or let it stay a dart");
    }
    out.notes.push("Compare the shoulder with that of the front: the back one may be a little longer and is eased in");
    Ok(out)
}

pub fn front(w: &Work<'_>) -> Res<Outcome> {
    let (t, cuts) = front_cuts(w, 0)?;
    let how = How {
        upper: Affine::translate((0.0, w.get("by"))),
        over: 0.0,
        arm: w.get("arm"),
        hem: w.get("hem"),
        about: cuts.tip,
        side: 0.0,
        below: None,
        rest: chosen(w, f64::INFINITY),
    };
    front_made(w, &t, &cuts, &how)
}

pub fn slant(w: &Work<'_>) -> Res<Outcome> {
    let (t, cuts) = front_cuts(w, 0)?;
    let centre = t.run(Role::Centre);
    let pivot = level(&centre, cuts.tip.y).ok_or(NO_ROOM)?;
    // The top is where the centre would be beside the end of the neck at the shoulder.
    let high = pivot.y - t.begin(Role::Shoulder).y;
    let how = How {
        upper: Affine::rotate_about(slope(w.get("tilt"), high)?, pivot),
        over: 0.0,
        arm: w.get("arm"),
        hem: 0.0,
        about: cuts.tip,
        side: 0.0,
        below: None,
        rest: chosen(w, f64::INFINITY),
    };
    front_made(w, &t, &cuts, &how)
}

fn front_made(w: &Work<'_>, t: &Torso<'_>, cuts: &Cuts, how: &How) -> Res<Outcome> {
    let s = Star::of(t, cuts, how)?;
    let mut out = Outcome::default();
    told(&mut out, t, &s);
    out.say("Shoulder dart before", cuts.mouth[0].distance(cuts.mouth[1]), Unit::Cm);
    out.say("Left of the shoulder dart", s.left, Unit::Cm);
    out.changes.push(t.moved(&s.line, &s.parts));
    if how.arm > 2.0 {
        out.notes.push("More than 2 cm at the armhole only suits a sleeve that is cut on");
    }
    fit(&mut out, t, &s);
    match w.count("rest") {
        1 if s.left > SMALL => out.notes.push("A lot of the dart went into the shoulder: open more, or let it stay a dart"),
        1 => out.notes.push("The shoulder is wider now: make the shoulder of the back as wide"),
        _ => {}
    }
    if how.upper != Affine::IDENTITY && how.upper.as_coeffs()[1].abs() < 1e-12 {
        out.notes.push("Then open the back over the shoulder blades less, or not at all");
    }
    Ok(out)
}

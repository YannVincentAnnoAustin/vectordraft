//! Trousers for figures that are not as the block.

use super::super::{Ask, Field, Kind, Outcome, Unit, Work};
use super::{BACK, FRONT, Made, both, change, kind, leg, pair, percent};
use crate::trousers::fit::{Cut, Longer, flattened, longer, opened, sunk};
use crate::trousers::seat::laid_over;
use crate::trousers::{Leg, TrouserError, legs};

const CHAPTER: &str = "Fitting the Figure";

pub(super) fn kinds() -> Vec<Kind> {
    let of = |key, label, about, asks: &[Ask], fields| kind(CHAPTER, key, label, about, asks.to_vec(), fields);
    vec![
        of(
            "fullSeat",
            "Full Seat",
            "The back is cut across over the tip of its dart and opened at the centre; the waist stays as wide.",
            &[BACK],
            vec![
                Field::choice("cut", "Cut Across", &[("tip", "Over the Point of the Dart"), ("below", "Along the Waist, Below the Dart")]),
                Field::cm("by", "Open at the Centre Back by", 1.0, 0.2, 4.0),
                percent("share", "More Width Taken Off at the Side", 50.0).with("cut", 0),
                Field::cm("atDart", "Open at the Dart by", 0.6, 0.0, 3.0).with("cut", 1),
                Field::cm("down", "Cut Below the Waist by", 13.5, 6.0, 20.0).with("cut", 1),
            ],
        ),
        of(
            "flatSeat",
            "Flat Seat, Smaller Dart",
            "The back is cut across over the tip of its dart and laid over itself at the centre; the dart gets smaller.",
            &[BACK],
            vec![
                Field::choice("cut", "Cut Across", &[("tip", "Over the Point of the Dart"), ("crotch", "At the Crotch, up to the Dart")]),
                Field::cm("by", "Overlap at the Centre Back by", 1.0, 0.2, 3.0).with("cut", 0),
                Field::cm("over", "Overlap at the Crease by", 1.0, 0.2, 2.0).with("cut", 1),
            ],
        ),
        of(
            "flatSeatDart",
            "Flat Seat, Dart Closed",
            "The dart behind is closed, and the length it held under the seat goes; the centre back gets a little shorter.",
            &[BACK],
            vec![percent("share", "Close the Dart by", 100.0), Field::cm("shorter", "Centre Back Shorter by", 0.75, 0.0, 2.0)],
        ),
        of(
            "belly",
            "Belly",
            "The front is cut across over the tip of its dart and opened at the centre, and widened down to the knee if needed.",
            &[FRONT],
            vec![
                Field::cm("by", "Open at the Centre Front by", 1.0, 0.0, 5.0),
                Field::cm("wider", "Widen at the Seat by", 0.0, 0.0, 3.0),
                percent("share", "More Width Taken Off at the Side", 100.0),
            ],
        ),
        of(
            "maternity",
            "Maternity Trousers",
            "The front is opened down the crease to the crotch and across, so that it has room for the belly at the waist.",
            &[FRONT, BACK],
            vec![Field::cm("by", "Open at the Waist by", 6.0, 1.0, 14.0), Field::cm("deeper", "Crotch Deeper by", 1.0, 0.0, 3.0)],
        ),
        of(
            "hollowBack",
            "Hollow Back",
            "The waist is lowered at the centre back, running out to the side; the dart stays as wide.",
            &[BACK],
            vec![Field::cm("by", "Lower the Centre Back by", 1.0, 0.1, 3.0)],
        ),
        of(
            "bowedLegs",
            "Bowed Legs, Knock-Knees and Full Thighs",
            "Front and back are cut across; the side gets longer there and the inner seam shorter, for knock-knees the other way round.",
            &[FRONT, BACK],
            vec![
                Field::choice("form", "Figure", &[("thigh", "Full Thighs at the Side"), ("bow", "Bowed Legs"), ("knock", "Knock-Knees")]),
                Field::cm("by", "Longer and Shorter by", 0.5, 0.1, 2.5),
                Field::cm("down", "Cut Below the Crotch by", 9.0, 2.0, 25.0).with("form", 0),
            ],
        ),
        of(
            "rise",
            "Longer or Shorter Rise",
            "Front and back get longer or shorter between the waist and the crotch.",
            &[FRONT, BACK],
            vec![Field::cm("by", "Longer by", 1.0, -5.0, 6.0)],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    let by = w.get("by");
    let share = w.get("share") / 100.0;
    let made = match w.kind.key {
        "fullSeat" => {
            let how = Longer { by, wider: 0.0, at_side: share, cut: Cut::Tips };
            if w.count("cut") == 1 {
                let cut = Cut::Below { down: w.get("down"), at_dart: w.get("atDart") };
                let long = leg(w, 0).map_or(0.0, |(_, l)| l.darts().iter().map(|d| d.tip.distance(d.a.midpoint(d.b))).fold(0.0, f64::max));
                one(w, |l| longer(l, Longer { cut, ..how })).map(|mut out| {
                    if long > w.get("down") {
                        out.notes.push("The dart is longer: the cut goes through its point");
                    }
                    out
                })
            } else {
                even(one(w, |l| longer(l, how)))
            }
        }
        "flatSeat" if w.count("cut") == 1 => one(w, |l| laid_over(l, w.get("over"))),
        "flatSeat" => even(one(w, |l| longer(l, Longer { by: -by, wider: 0.0, at_side: 0.5, cut: Cut::Tips }))),
        "flatSeatDart" => one(w, |l| flattened(l, share, w.get("shorter"))),
        "belly" => even(one(w, |l| longer(l, Longer { by, wider: w.get("wider"), at_side: share, cut: Cut::Tips }))).map(|mut out| {
            if w.get("wider") > 0.0 {
                out.notes.push("Take as much off the back at the side if the hip is not to get wider");
            }
            out
        }),
        "maternity" => maternity(w),
        "hollowBack" => one(w, |l| sunk(l, by)),
        "bowedLegs" => bowed(w),
        "rise" => {
            let made = pair(w).and_then(|(pieces, before)| Ok((pieces, before.clone().rise(by)?, before)));
            made.map(|(pieces, now, before)| {
                let centres = [&before.front, &before.back, &now.front, &now.back].map(|l| l.centre.length());
                let mut out = both(w, pieces, &before, now);
                out.say("Centre seam before", centres[0] + centres[1], Unit::Cm);
                out.say("Centre seam, front and back", centres[2] + centres[3], Unit::Cm);
                out
            })
        }
        _ => return None,
    };
    Some(made)
}

fn even(made: Result<Outcome, TrouserError>) -> Result<Outcome, TrouserError> {
    made.map(|mut out| {
        out.notes.push("Even out side and centre where the piece was cut across");
        out
    })
}

/// A change of one piece alone, whose seams stay as long as they were.
fn one(w: &Work<'_>, f: impl Fn(&mut Leg) -> Result<(), TrouserError>) -> Result<Outcome, TrouserError> {
    let (piece, before) = leg(w, 0)?;
    let mut now = before.clone();
    f(&mut now)?;
    let mut out = Outcome::default();
    let dart = |l: &Leg| l.darts().iter().map(crate::trousers::waist::Dart::wide).sum::<f64>();
    out.say("Side seam before", before.side.length(), Unit::Cm);
    out.say("Side seam", now.side.length(), Unit::Cm);
    out.say("Waist before", before.waist_width(), Unit::Cm);
    out.say("Waist", now.waist_width(), Unit::Cm);
    out.say("Centre seam before", before.centre.length(), Unit::Cm);
    out.say("Centre seam", now.centre.length(), Unit::Cm);
    if dart(&before) > 0.0 {
        out.say("Darts before", dart(&before), Unit::Cm);
        out.say("Darts", dart(&now) + 0.0, Unit::Cm);
    }
    out.changes = vec![change(w, piece, &before, now)];
    Ok(out)
}

fn maternity(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let mut now = before.clone();
    let deeper = w.get("deeper");
    if deeper > 0.0 {
        now = now.crotch([0.0, 0.0], deeper)?;
    }
    opened(&mut now.front, w.get("by"))?;
    let waists = [before.front.waist_width(), now.front.waist_width()];
    let mut out = both(w, pieces, &before, now);
    out.say("Waist before, front", waists[0], Unit::Cm);
    out.say("Upper edge, front", waists[1], Unit::Cm);
    out.notes.push("Gather the opened width with elastic or let in a stretching piece");
    Ok(out)
}

fn bowed(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let form = w.count("form");
    let by = if form == 2 { -w.get("by") } else { w.get("by") };
    let down = w.get("down");
    let height = move |l: &Leg| if form == 0 { l.crotch().y + down } else { l.knee().unwrap_or(0.5 * (l.crotch().y + l.hem_height())) };
    let now: legs::Pair = before.clone().bowed(by, height)?;
    let old = [before.front.side.length(), before.front.inseam.length()];
    let mut out = both(w, pieces, &before, now);
    out.say("Side seam before", old[0], Unit::Cm);
    out.say("Inner seam before", old[1], Unit::Cm);
    Ok(out)
}

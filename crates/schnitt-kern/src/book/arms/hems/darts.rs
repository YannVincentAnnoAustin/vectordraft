//! A long sleeve that hangs full over a narrow wrist: darts at the hem, a slit, and more length below the elbow.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::HEM;
use crate::book::arms::fitting::read::{Res, across, at_seams, bent, dart, drawn, finished, hanging, on, piece_of, seam_to, soft, whole};
use crate::book::arms::set_in::{Arm, Runs};
use crate::book::arms::swapped;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{chain, close, curve, end, hit, long, start, straight};
use crate::shape::{Line, backwards, crosses_itself};

pub const KEY: &str = "hemDarts";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Full Sleeve with Darts at the Hem",
        chapter: CHAPTER,
        about: "Three darts and both seams make the hem narrow; more length below the elbow lets the sleeve fall over it.",
        asks: vec![Ask::one(Pick::Seam, HEM)],
        fields: vec![
            Field::cm("wrist", "Around the Wrist", 18.0, 10.0, 50.0),
            Field::cm("meet", "More for the Closing", 1.0, 0.0, 5.0),
            Field::cm("dartHigh", "Length of the Darts", 10.0, 3.0, 20.0),
            Field::cm("slit", "Length of the Slit", 16.0, 4.0, 30.0),
            Field::number("slitAt", "Slit from the Back Seam, Part of the Hem", Unit::Percent, 33.0, 15.0, 50.0),
            Field::count("loops", "Number of Loops", 2.0, 0.0, 10.0),
            Field::cm("each", "From Loop to Loop", 3.5, 1.0, 10.0),
            Field::cm("longer", "Longer, to Fall over the Hem", 5.0, 0.0, 15.0),
            Field::cm("openAt", "Lengthen This Far above the Hem", 23.0, 11.0, 45.0),
            Field::cm("wideFacing", "Facing beside the Slit", 2.0, 1.0, 5.0),
            swapped(),
        ],
    }
}

/// Longer from `high` above the hem on, and both seams come in to the hem by `take`.
fn longer(arm: &mut Arm, high: f64, by: f64, take: f64) -> Res<()> {
    let at = at_seams(arm, high)?;
    let [above, below] = across(arm, at)?;
    let (up, side) = (arm.up(), arm.to_back());
    let down = Affine::translate(-up * by);
    let Runs { cap, back, hem, front } = arm.now.clone();
    let seam = |line: &Line, cm: f64, into: Vec2| -> Res<Line> {
        let whole = long(line);
        let long_line = chain(&[&piece_of(line, 0.0, cm)?, &straight(on(line, cm)?, down * on(line, cm)?), &piece_of(line, cm, whole)?.turned(down)]);
        let rest = whole + by - cm;
        let made = bent(&long_line, |u| into * (take * soft((u - cm) / rest)));
        seam_to(&made, Vec2::ZERO, up, whole + by)
    };
    let new_back = seam(&back, at[0], -side)?;
    let new_front = seam(&backwards(&front), long(&front) - at[1], side)?;
    let hem = hem.turned(down);
    let hem = crate::lay_on::run::pulled(&hem, end(&new_front) - end(&hem));
    let hem = crate::lay_on::run::pulled_at_start(&hem, end(&new_back) - start(&hem));
    arm.parted(vec![(above, Affine::IDENTITY), (below, down)], Runs { cap, back: new_back, hem, front: backwards(&new_front) });
    Ok(())
}

/// The strip above the hem with its darts closed, and the facing of the slit standing on it.
struct Strip {
    /// The hem between the darts, from the back, and the tip of each dart.
    parts: Vec<Line>,
    tips: Vec<Point>,
}

impl Strip {
    /// Each part of the hem with how it turns; the part `still` with the slit stays.
    fn turns(&self, still: usize) -> Vec<Affine> {
        let shut = |i: usize| {
            // Dart `i` lies between the parts `i` and `i + 1`.
            let (tip, a, b) = (self.tips.get(i)?, end(self.parts.get(i)?), start(self.parts.get(i + 1)?));
            let (u, v) = (a - *tip, b - *tip);
            Some(Affine::rotate_about(v.cross(u).atan2(v.dot(u)), *tip))
        };
        let shut = |i: usize| shut(i).unwrap_or(Affine::IDENTITY);
        (0..self.parts.len())
            .map(|k| {
                let mut by = Affine::IDENTITY;
                if k > still {
                    (still..k).for_each(|i| by *= shut(i));
                } else {
                    (k..still).rev().for_each(|i| by *= shut(i).inverse());
                }
                by
            })
            .collect()
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = whole(w, 0, &mut out)?;
    let before = long(&arm.now.hem);
    let around = w.get("wrist") + w.get("meet");
    let share = 0.25 * (before - around);
    if share < 0.1 {
        return Err("The hem is too narrow for darts: use a wider sleeve or a smaller wrist".into());
    }
    let high = w.get("dartHigh");
    let was = arm.clone();
    // Both seams together take as much as one dart.
    let narrow = |take: f64| {
        let mut arm = was.clone();
        longer(&mut arm, w.get("openAt"), w.get("longer"), take).map(|()| arm)
    };
    let off = |take: f64| narrow(take).ok().map(|a| long(&a.now.hem) - (before - share));
    let take = crate::lay_on::run::solve(off, 0.5 * share, 0.05, [0.0, share + 1.0]).ok_or(NO_ROOM)?;
    arm = narrow(take)?;
    let up = arm.up();
    let hem = arm.now.hem.clone();
    let wide = long(&hem);
    // From the back: half a dart's room, the slit after a third, then two darts.
    let slit = 0.01 * w.get("slitAt") * wide;
    let rest = wide - slit;
    let middles = [0.5 * slit, slit + rest / 3.0, slit + 2.0 * rest / 3.0];
    if 0.5 * slit < 0.5 * share + 0.3 || rest / 3.0 < share + 0.3 {
        return Err("The darts have no room beside the slit: move the slit or make the wrist wider".into());
    }
    let mut strip = Strip { parts: vec![], tips: vec![] };
    let (mut runs, mut done) = (vec![], 0.0);
    for m in middles {
        let part = piece_of(&hem, done, m - 0.5 * share)?;
        let legs = dart(&hem, m - 0.5 * share, m + 0.5 * share, high, up)?;
        strip.tips.push(legs.nodes.get(1).map_or(arm.top, |n| n.p));
        runs.extend([part.clone(), legs]);
        strip.parts.push(part);
        done = m + 0.5 * share;
    }
    let last = piece_of(&hem, done, wide)?;
    runs.push(last.clone());
    strip.parts.push(last);
    let facing = facing(w, &arm, &strip, on(&hem, slit)?)?;
    arm.now.hem = chain(&runs.iter().collect::<Vec<_>>());
    out.say("Hem before", before, Unit::Cm);
    out.say("Hem when it is sewn", strip.parts.iter().map(long).sum(), Unit::Cm);
    out.say("Width of a dart", share, Unit::Cm);
    out.say("Each sleeve seam comes in at the hem by", take, Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = finished(&mut arm)?;
    let foot = on(&hem, slit)?;
    change.lines = slit_lines(w, foot, up)?;
    if !crate::shape::inside(&arm.now.outline().to_path(), foot + up * w.get("slit")) {
        return Err("The slit is too long for this sleeve".into());
    }
    out.changes.push(change);
    out.parts.push(hanging(facing, -up, 2));
    out.notes.push("Close the elbow dart only as width in the hem, and sew the darts before the facing");
    Ok(out)
}

/// The slit, and across it where the loops and their buttons sit.
fn slit_lines(w: &Work<'_>, foot: Point, up: Vec2) -> Res<Vec<Drawn>> {
    let long = w.get("slit");
    let mut lines = vec![drawn(straight(foot, foot + up * long), "Schlitz", Look::Cut)];
    let half = Vec2::new(-up.y, up.x) * 0.6;
    for k in 1..=w.count("loops") {
        let p = foot + up * (w.get("each") * k as f64);
        if w.get("each") * k as f64 > long - 0.5 {
            return Err("There is no room for so many loops: make the slit longer".into());
        }
        lines.push(drawn(straight(p - half, p + half), "Schlaufen", Look::Plain));
    }
    Ok(lines)
}

fn facing(w: &Work<'_>, arm: &Arm, strip: &Strip, foot: Point) -> Res<Part> {
    const NARROW: &str = "The facing has no room beside the slit: make it narrower";
    let (high, beside, slit) = (w.get("dartHigh"), w.get("wideFacing"), w.get("slit"));
    if slit < high + 0.5 {
        return Err("The slit must be longer than the darts".into());
    }
    let (up, side) = (arm.up(), arm.to_back());
    let turns = strip.turns(1);
    let Runs { back, front, .. } = &arm.now;
    let seams = [piece_of(back, long(back) - high, long(back))?, piece_of(front, 0.0, high)?];
    let turned = |i: usize, p: Point| turns.get(i).map_or(p, |by| *by * p);
    let whole_line = |i: usize, l: &Line| turns.get(i).map_or_else(|| l.clone(), |by| l.turned(*by));
    let base: Vec<Line> = strip.parts.iter().enumerate().map(|(i, l)| whole_line(i, l)).collect();
    let tips: Vec<Point> = strip.tips.iter().enumerate().map(|(i, p)| turned(i + 1, *p)).collect();
    let [t0, t1, t2] = tips.as_slice() else { return Err(NO_ROOM.into()) };
    let (sb, sf) = (whole_line(0, &seams[0]), whole_line(3, &seams[1]));
    // The upper edge from the front to the back, over the tips of the darts and round the slit.
    let ridge = straight(*t1, *t0);
    let post = |to: Vec2| {
        let p = foot + to * beside;
        hit(&ridge, p, up).and_then(|cm| crate::lay_on::run::at(&ridge, cm)).ok_or(NARROW)
    };
    let (a, b) = (post(-side)?, post(side)?);
    let round = foot + up * slit;
    let tongue = chain(&[
        &straight(a, round - side * beside),
        &curve(round - side * beside, up, round + up * beside, side),
        &curve(round + up * beside, side, round + side * beside, -up),
        &straight(round + side * beside, b),
    ]);
    let top = chain(&[&straight(end(&sf), *t2), &straight(*t2, *t1), &straight(*t1, a), &tongue, &straight(b, *t0), &straight(*t0, start(&sb))]);
    let hem = crate::book::arms::fitting::read::eased_all(&chain(&base.iter().collect::<Vec<_>>()), 1.2);
    let outline = close(&[&sb, &hem, &sf, &top]);
    if crosses_itself(&outline) {
        return Err(NARROW.into());
    }
    let mut part = Part::new("Beleg Ärmelsaum", outline);
    part.lines.push(drawn(straight(foot, round), "Schlitz", Look::Cut));
    Ok(part)
}

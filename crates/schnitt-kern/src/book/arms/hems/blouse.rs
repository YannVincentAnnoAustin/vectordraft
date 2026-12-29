//! A pleat across the sleeve above its hem, so that it falls over the cuff.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::HEM;
use crate::book::arms::fitting::read::{FOLD, INNER_FOLD, LAID, Res, across, arrow, at_seams, drawn, finished, on, whole};
use crate::book::arms::set_in::Runs;
use crate::book::arms::swapped;
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{chain, end, hit, long, solve, start, straight};
use crate::shape::{Line, Node, backwards};

pub const KEY: &str = "blouson";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve That Falls over the Cuff",
        chapter: CHAPTER,
        about: "A pleat across the sleeve above the hem gives length and width that fall over the cuff.",
        asks: vec![Ask::one(Pick::Seam, HEM)],
        fields: vec![
            Field::cm("pleatUp", "Pleat above the Hem", 4.0, 1.0, 15.0),
            Field::cm("pleatIn", "Cloth in the Pleat", 8.0, 1.0, 24.0),
            Field::cm("wider", "Wider at the Pleat, Each Seam", 4.0, 0.0, 12.0),
            Field::cm("backIn", "In Again at the Hem, Each Seam", 2.5, 0.0, 12.0),
            Field::cm("seamLow", "Seams Longer at the Hem by", 0.5, 0.0, 3.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = whole(w, 0, &mut out)?;
    let (high, deep) = (w.get("pleatUp"), w.get("pleatIn"));
    let (up, side) = (arm.up(), arm.to_back());
    let at = at_seams(&arm, high)?;
    let [above, below] = across(&arm, at)?;
    let Runs { cap, back, hem, front } = arm.now.clone();
    let before = long(&hem);
    // Straight from the underarm to the inner fold, and then in a curve to the hem.
    let seam = |line: &Line, cm: f64, out: Vec2, low: f64| -> Res<Line> {
        let (top, corner) = (start(line), end(line));
        let fold = on(line, cm)? - up * (0.5 * deep) + out * w.get("wider");
        let hem = corner - up * (deep + low) + out * (w.get("wider") - w.get("backIn"));
        let way = (fold - top).normalize();
        let v = hem - fold;
        let nodes = vec![
            Node::new(fold, fold, fold + way * (0.45 * v.hypot())),
            Node::new(hem, hem - v.normalize().lerp(-up - out * 0.25, 0.5) * (0.3 * v.hypot()), hem),
        ];
        Ok(chain(&[&straight(top, fold), &Line { nodes, closed: false }]))
    };
    let new_back = seam(&back, at[0], side, w.get("seamLow"))?;
    let down = backwards(&front);
    let apart = long(&front) - long(&back);
    let front_at = |low: f64| seam(&down, long(&down) - at[1], -side, low);
    let off = |low: f64| front_at(low).ok().map(|l| long(&l) - long(&new_back) - apart);
    let low = solve(off, w.get("seamLow"), 0.1, [-6.0, 9.0]).ok_or(NO_ROOM)?;
    let new_front = front_at(low)?;
    let moved = Affine::translate(-up * deep);
    let lines = pleat(&arm, [&new_back, &new_front], [on(&back, at[0])?, on(&front, at[1])?], deep)?;
    let hem = straight(end(&new_back), end(&new_front));
    arm.parted(vec![(above, Affine::IDENTITY), (below, moved)], Runs { cap, back: new_back, hem, front: backwards(&new_front) });
    arm.middle = moved * arm.middle;
    arm.new_hem(0.0);
    out.say("Hem before", before, Unit::Cm);
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    out.say("Cloth in the pleat", deep, Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = finished(&mut arm)?;
    change.notches = lines.iter().take(3).flat_map(|l| [start(&l.line), end(&l.line)]).collect();
    change.lines = lines;
    out.changes.push(change);
    out.notes.push("Shorten the sleeve first by only a third of the height of the cuff");
    out.notes.push("Take the rest of the hem into the cuff with Fit the Hem to the Cuff, and sew the seams before you lay the pleat");
    Ok(out)
}

/// The three lines across, each from seam to seam, and the arrow.
fn pleat(arm: &crate::book::arms::set_in::Arm, seams: [&Line; 2], first: [Point; 2], deep: f64) -> Res<Vec<crate::book::Drawn>> {
    let up = arm.up();
    let way = (first[0] - first[1]).normalize();
    let mut lines = vec![];
    let middle = first[0].midpoint(first[1]);
    for (share, name, look) in [(0.0, FOLD, Look::Fold), (0.5, INNER_FOLD, Look::Fold), (1.0, LAID, Look::Help)] {
        let p = middle - up * (deep * share);
        let ends = [(seams[0], way), (seams[1], -way)].map(|(l, v)| hit(l, p, v).and_then(|cm| crate::lay_on::run::at(l, cm)));
        let [Some(a), Some(b)] = ends else { return Err("The pleat would lie below the hem: set it higher".into()) };
        lines.push(drawn(straight(a, b), name, look));
    }
    lines.push(arrow(middle + way * 2.0, middle + way * 2.0 - up * deep));
    Ok(lines)
}

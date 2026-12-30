//! A shirt that is slipped over the head: a deep, narrow opening with a step in it, and a stand collar that runs down to it.

use kurbo::{Affine, Point, Vec2};

use super::half::Half;
use crate::book::clicks::{seam_of, within};
use crate::book::darts::shared::{Base, Res, replaced_segments};
use crate::book::details::draw::on_piece;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Change, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, between, chain, close, curve, cut, end, leaves, long, pulled, quarter, right, solve, start, straight};
use crate::measure::seams;
use crate::shape::{Line, backwards};

pub fn kind() -> Kind {
    Kind {
        key: "slipShirt",
        label: "Slip-On Shirt with a Stand Collar",
        chapter: "Shirts",
        about: "Gives a front on the fold a deep, narrow opening with a step, and draws the stand collar and the facing for it.",
        asks: vec![Ask::one(Pick::Seam, "Neck of the front"), Ask::one(Pick::Seam, "Neck of the back or of its yoke")],
        fields: vec![
            Field::cm("wider", "Neck Wider at the Shoulder by", 0.8, 0.0, 4.0),
            Field::cm("slitLow", "Opening Ends Below the Armhole by", 4.0, -8.0, 12.0),
            Field::cm("slitLong", "Opening up to the Step", 14.0, 4.0, 22.0),
            Field::cm("slitWide", "Half the Opening at the Step", 1.5, 0.3, 4.0),
            Field::cm("step", "Length of the Step", 4.0, 2.0, 8.0),
            Field::cm("high", "Height of the Collar", 4.0, 2.0, 8.0),
            Field::cm("bend", "Collar Bent at the Centre of the Back by", 1.0, 0.0, 4.0),
            Field::cm("tipLong", "End of the Collar on the Step", 1.5, 0.0, 4.0),
            Field::cm("tipUp", "End of the Collar Slanted Up by", 1.5, 0.0, 4.0),
            Field::cm("facing", "Width of the Facing at the Shoulder", 3.0, 1.5, 8.0),
            Field::cm("facingLow", "Facing Below the Opening", 2.5, 1.0, 8.0),
        ],
    }
}

/// The back or its yoke with a wider neck, and how long that is.
fn back(w: &Work<'_>, wider: f64) -> Res<(Change, f64)> {
    const NECK: &str = "Click the neck of half a back or of its yoke, from the centre to the shoulder";
    let (taken, given) = w.taken(1).ok_or(NO_ROOM)?;
    let own = seam_of(taken, given).filter(|_| given.piece.outline.closed).ok_or(NECK)?;
    let base = Base::new(w, taken.piece, &[])?;
    let old = &given.piece.outline;
    let run = between(old, own.from, own.to);
    // The neck leaves the centre squarely, so it is flatter there.
    let chord = (own.end - own.start).normalize();
    let flat = [leaves(&run).cross(chord).abs(), arrives(&run).cross(chord).abs()];
    let turned = flat[0] > flat[1];
    let line = if turned { backwards(old) } else { old.clone() };
    let n = line.nodes.len();
    let place = |k: usize| if turned { n - 1 - k } else { k };
    let (from, to) = if turned { (place(own.to), place(own.from)) } else { (own.from, own.to) };
    let neck = between(&line, from, to);
    let next = seams(&line).into_iter().find(|s| s.from == to).ok_or(NECK)?;
    let shoulder = between(&line, next.from, next.to);
    let before = seams(&line).into_iter().find(|s| s.to == from).ok_or(NECK)?;
    let square = arrives(&between(&line, before.from, before.to)).dot(leaves(&neck)).abs();
    if long(&neck) > 20.0 || long(&neck) < 4.0 || long(&shoulder) < wider + 3.0 || square > 0.35 {
        return Err(NECK.into());
    }
    let [_, rest] = cut(&shoulder, wider).ok_or(NECK)?;
    let new_neck = pulled(&neck, start(&rest) - end(&neck));
    let whole = close(&[&new_neck, &rest, &between(&line, next.to, from)]);
    let outline = if turned { backwards(&whole) } else { whole };
    let change = Change {
        piece: base.index,
        segments: replaced_segments(&outline, old),
        inner: Some(base.inner(&outline)),
        outline: Some(outline),
        ..Change::default()
    };
    Ok((change, long(&new_neck)))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let h = Half::of(w, 0, Role::Neck)?;
    if w.taken(1).is_some_and(|(t, _)| t.piece == h.t.base.index) {
        return Err("Click the neck of the front and the neck of the back on two pieces".into());
    }
    let (shoulder, holes, centre) = (h.shoulder()?, h.run(Role::Armhole), h.run(Role::Centre));
    let wider = w.get("wider");
    let (back, behind) = back(w, wider)?;
    let [_, rest] = cut(&shoulder, wider).filter(|_| wider < long(&shoulder) - 4.0).ok_or("The shoulder is too short for that")?;
    let tip = start(&rest);
    let low = end(&holes).y + w.get("slitLow");
    let high = low - w.get("slitLong");
    let half = w.get("slitWide");
    let (foot, near, corner) = (Point::new(0.0, low), Point::new(half, high), Point::new(half + w.get("step"), high));
    let fits = tip.y < high - 3.0 && tip.x > corner.x - 1.0 && low < start(&centre).y - 5.0;
    let opening = chain(&[&straight(foot, near), &straight(near, corner), &straight(corner, tip)]);
    let old = close(&[&h.run(Role::Neck), &shoulder, &holes, &h.run(Role::Side), &h.run(Role::Hem), &centre]);
    if !fits || !on_piece(&old, &opening) {
        return Err("The opening does not lie on this front with these measures".into());
    }
    let below = cut(&centre, start(&centre).y - low).ok_or(NO_ROOM)?[0].clone();
    // The end of the centre and the opening's are one place.
    let foot = end(&below);
    let opening = chain(&[&straight(foot, near), &straight(near, corner), &straight(corner, tip)]);
    let new = close(&[&opening, &rest, &holes, &h.run(Role::Side), &h.run(Role::Hem), &below]);
    let change = {
        let outline = h.page(&new);
        let base = &h.t.base;
        Change {
            piece: base.index,
            segments: replaced_segments(&outline, &base.given.piece.outline),
            inner: Some(base.inner(&outline)),
            outline: Some(outline),
            ..Change::default()
        }
    };
    // The collar goes on straight from the step over the shoulder and bends a little to the centre of the back.
    let up = (tip - corner).normalize();
    let aside = right(up);
    let bend = w.get("bend");
    let seam_back = |far: f64| {
        let to = tip + up * far + aside * bend;
        // The arc's end turns twice as far as its chord.
        let turn = 2.0 * bend.atan2(far);
        curve(tip, up, to, (Affine::rotate(turn) * up.to_point()).to_vec2())
    };
    let far = solve(|f| Some(long(&seam_back(f)) - behind), behind, 0.2, [0.5 * behind, 1.2 * behind]).ok_or(NO_ROOM)?;
    let sewn = seam_back(far);
    let tall = w.get("high");
    let end_way = arrives(&sewn);
    let (top_back, top_tip) = (end(&sewn) - right(end_way) * tall, tip - aside * tall);
    let upper = curve(top_tip, up, top_back, end_way);
    let long_end = w.get("tipLong");
    let on_step = corner - Vec2::new(long_end, 0.0);
    // The upper edge runs beside the seam down to the slanted end.
    let steep = (high - w.get("tipUp") - top_tip.y) / -up.y;
    let end_up = top_tip - up * steep;
    if long_end > w.get("step") || steep < 2.0 || end_up.x > on_step.x + 0.5 {
        return Err("The end of the collar does not fit on the step with these measures".into());
    }
    let collar = close(&[
        &Line::polyline([on_step, corner, tip]),
        &sewn,
        &straight(end(&sewn), top_back),
        &backwards(&upper),
        &Line::polyline([top_tip, end_up, on_step]),
    ]);
    // The facing beside the opening, round to the fold below it.
    let reach = w.get("facing");
    let outer = at(&rest, reach).filter(|_| reach < long(&rest) - 0.5).ok_or("The facing is wider than the shoulder")?;
    let bottom = Point::new(0.0, low + w.get("facingLow"));
    let turn_at = outer - up * ((low - 4.0 - outer.y) / -up.y);
    let edge = chain(&[&straight(outer, turn_at), &quarter(turn_at, -up, bottom, Vec2::new(-1.0, 0.0))]);
    let strip = cut(&rest, reach).ok_or(NO_ROOM)?[0].clone();
    let facing = close(&[&opening, &strip, &edge, &straight(bottom, foot)]);
    if turn_at.x < corner.x + 0.5 || !on_piece(&old, &edge) {
        return Err("The facing does not lie on this front with these measures".into());
    }
    let mut out = Outcome { changes: vec![change, back], ..Outcome::default() };
    let widest = end(&holes).x;
    let mut collar_part = Part::new("Stehkragen", h.page(&collar));
    let back_centre = h.to().inverse();
    collar_part.grain = Some((within(&collar_part.outline), back_centre * (Point::ZERO + right(end_way)) - back_centre * Point::ZERO));
    (collar_part.count, collar_part.fold) = (2, true);
    collar_part.notches = vec![back_centre * tip, back_centre * corner];
    let mut facing_part = h.part("Beleg vorne", &facing, None, &[]);
    (facing_part.count, facing_part.fold) = (1, true);
    let middle: Drawn = h.drawn(&straight(end(&sewn), top_back), "Stoffbruch", Look::Fold);
    collar_part.lines.push(middle);
    out.parts.push(h.aside(collar_part, Vec2::new(-(tall + 14.0), 0.0)));
    out.parts.push(h.aside(facing_part, Vec2::new(widest + 10.0, 0.0)));
    let neck = corner.distance(tip);
    out.say("Collar from the step to the centre of the back", long(&sewn) + neck, Unit::Cm);
    out.say("Neck from the step to the centre of the back", neck + behind, Unit::Cm);
    out.say("Whole edge the head goes through", 2.0 * (foot.distance(near) + w.get("step") + neck + behind), Unit::Cm);
    out.notes.push("Measure whether the head goes through the opening before you cut");
    out.notes.push("Cut the front, the collar and the facing on the fold");
    Ok(out)
}

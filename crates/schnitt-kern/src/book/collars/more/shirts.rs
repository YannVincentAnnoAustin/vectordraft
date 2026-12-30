//! Collars on a stand of their own: the stand and the collar that is sewn to it, two collars on one stand,
//! points that are folded, and a collar whose points run into the front band.

use kurbo::{Affine, Point, Vec2};

use super::common::{
    Halves, Lengths, QUARTER, Res, above, between, dipped, drawn, far, flow, layers, lower_back, lower_front, necks_asked, no_room, part, past, roll,
    say_necks, stretch, told, up_from, upper, way_at, whole, wider,
};
use crate::book::{Ask, Change, Drawn, Field, Inner, Kind, Look, Outcome, Pick, Unit, Work};
use crate::collar::curve::{along, ends, first, last, line, long, ring, rounded, solve, straight};
use crate::collar::laid::easy;
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::comes_from;
use crate::measure::{Seam, seam_line, seams};
use crate::shape::{Line, SAME, backwards};
use crate::split::crossings;

const LEVEL: Vec2 = Vec2::new(-1.0, 0.0);
const UP: Vec2 = Vec2::new(0.0, -1.0);

/// The measures of the stand and the collar on it, as their fields begin.
fn on_stand(fall: f64, front: f64) -> Vec<Field> {
    vec![
        Field::cm("stand", "Stand Height", 3.5, 1.0, 8.0),
        Field::cm("standFront", "Stand Height in Front", 3.0, 1.0, 8.0),
        Field::cm("fall", "Collar Height", fall, 1.0, 20.0),
        Field::cm("raise", "Raise the Collar's Seam at the Centre Back by", 1.2, 0.0, 10.0),
        Field::cm("front", "Collar's Front Edge", front, 1.0, 20.0),
        Field::cm("point", "Move the Point Forward by", 1.5, -10.0, 12.0),
        Field::cm("lift", "Raise the Stand at the Centre Back by", 0.7, 0.0, 5.0),
        Field::cm("frontRaise", "Raise the Seam in Front by", 1.4, 0.0, 5.0),
        Field::cm("overlap", "Overlap in Front", 1.5, 0.0, 10.0),
        Field::cm("standRound", "Rounded Corner of the Stand", 1.5, 0.0, 5.0),
    ]
}

pub fn kinds() -> Vec<Kind> {
    let mut double = vec![upper()];
    double.extend(on_stand(4.8, 7.0));
    double.extend([
        Field::cm("less", "Small Collar Narrower by", 1.0, 0.2, 5.0),
        Field::cm("shorter", "Small Collar Shorter in Front by", 1.5, 0.2, 5.0),
        wider(0.0),
        lower_front(0.0),
        lower_back(0.0),
        past(),
        roll(0.3),
    ]);
    vec![
        Kind {
            key: "doubleCollar",
            label: "Two Collars on One Stand",
            chapter: "Shirt Collars",
            about: "A small collar lies on a larger one, and both are sewn to the same stand.",
            asks: necks_asked(),
            fields: double,
        },
        Kind {
            key: "foldedPoints",
            label: "Collar Points to Fold",
            chapter: "Shirt Collars",
            about: "Cloth is added at the point of a finished collar, which is folded in there like paper.",
            asks: vec![Ask::one(Pick::Edge, "Point of the collar")],
            fields: vec![
                Field::cm("far", "Fold This Far Along the Outer Edge", 6.5, 1.0, 20.0),
                Field::cm("loose", "Extra at the New Corners", 0.5, 0.0, 3.0),
            ],
        },
        Kind {
            key: "plastron",
            label: "Collar with Points in the Front Band",
            chapter: "Shirt Collars",
            about: "A collar on a stand whose points lie flat on the front and are caught in the seam of the front band.",
            asks: necks_asked(),
            fields: vec![
                Field::cm("band", "Seam of the Front Band Behind the Centre Front", 1.25, 0.0, 6.0),
                Field::cm("long", "Point Caught in This Seam for", 14.0, 3.0, 40.0),
                Field::cm("neckShare", "Along the Neck from This Seam", 6.0, 1.0, 15.0),
                Field::cm("shoulder", "Along the Shoulder", 6.0, 1.0, 15.0),
                Field::cm("stand", "Stand Height", 2.5, 1.0, 8.0),
                Field::cm("fall", "Collar Height", 5.0, 1.0, 20.0),
                Field::cm("raise", "Raise the Collar's Seam at the Centre Back by", 1.2, 0.0, 10.0),
                Field::cm("edge", "Outer Edge Straight Behind for", 6.5, 1.0, 20.0),
                Field::cm("step", "Shoulder of the Front Laid This Much Farther", 2.0, 0.0, 10.0),
                Field::cm("lift", "Raise the Stand at the Centre Back by", 0.5, 0.0, 5.0),
                Field::cm("frontRaise", "Raise the Seam in Front by", 1.4, 0.0, 5.0),
                Field::cm("overlap", "Overlap in Front", 1.25, 0.0, 10.0),
                Field::cm("standRound", "Rounded Corner of the Stand", 1.2, 0.0, 5.0),
                wider(1.5),
                lower_front(2.5),
                lower_back(0.7),
            ],
        },
    ]
}

/// A stand and the seam of the collar on it. The centre back is at the origin, the front to the left.
pub struct Band {
    pub part: collar::Part,
    /// From the centre back to the centre front.
    pub top: Line,
    /// The seam of the collar, as long as that.
    pub seam: Line,
    necks: [f64; 2],
}

impl Band {
    pub fn new(w: &Work<'_>, necks: [f64; 2]) -> Res<Self> {
        let (height, lift, overlap) = (w.get("stand"), w.get("lift"), w.get("overlap"));
        let has = |key: &str| if w.kind.field(key).is_some() { w.get(key) } else { 0.0 };
        let in_front = if w.kind.field("standFront").is_some() { w.get("standFront") } else { height };
        let (slant, bow) = (has("slant"), has("bow"));
        let neck = necks[0] + necks[1];
        let sewn = dipped(neck, overlap, [lift, w.get("frontRaise")], if slant > 0.0 { 0.5 } else { QUARTER })?;
        let (v, on) = (along(&sewn, neck).ok_or_else(no_room)?, way_at(&sewn, neck)?);
        let v = if overlap > 0.0 { v } else { last(&sewn).ok_or_else(no_room)? };
        let low = sewn.nodes.get(1).ok_or_else(no_room)?.p;
        let up = if slant > 0.0 && overlap <= 0.0 {
            // The front edge leans back.
            Vec2::new(slant, -(in_front * in_front - slant * slant).max(0.01).sqrt())
        } else {
            in_front * up_from(on)
        };
        let (behind, front) = (Point::new(0.0, -lift - height), v + up);
        let top = flow(&[(behind, LEVEL), (low + 0.5 * (height + in_front) * UP, LEVEL), (front, on)]);
        let (end, comes) = (last(&sewn).ok_or_else(no_room)?, ends(&sewn).ok_or_else(no_room)?.1);
        let corner = if overlap > 0.0 { end + in_front * up_from(comes) } else { front };
        let mut around = vec![sewn.clone(), between(end, corner)];
        if overlap > 0.0 {
            around.push(between(corner, front));
        }
        around.push(backwards(&top));
        let outline = ring(&around.iter().collect::<Vec<_>>());
        let outline = if overlap > 0.0 { rounded(outline, corner, w.get("standRound")).map_err(told)? } else { outline };
        let mut part = collar::Part::new(What::Stand, outline, sewn.clone()).centred(Point::new(0.0, -lift), behind);
        for (mark, line, at) in [(Mark::Shoulder, &sewn, necks[1]), (Mark::CentreFront, &sewn, neck)] {
            part.notches.push((mark, along(line, at).ok_or_else(no_room)?));
        }
        part.notches.push((Mark::CentreFront, front));

        // The collar's seam comes down to the front from its own height and gets its length behind.
        let (whole, high) = (long(&top), behind.y - w.get("raise"));
        let seam = |x: f64| {
            let end = Point::new(x, high);
            if bow <= 0.0 {
                return line([easy(front, end, Vec2::new(1.0, 0.0))]);
            }
            let (chord, far) = (end - front, front.distance(end));
            let out = crate::collar::curve::left(chord / far);
            line([kurbo::CubicBez::new(front, front + chord / 3.0 + 1.6 * bow * out, end - Vec2::new(0.35 * far, 0.0), end)])
        };
        let x = solve((0.5 * front.x, 3.0), |x| long(&seam(x)) - whole).ok_or_else(|| told(CollarError::NoLength))?;
        Ok(Self { part, top, seam: backwards(&seam(x)), necks })
    }

    /// Where the collar's front edge begins, and its seam at the centre back.
    fn ends(&self) -> Res<(Point, Point)> {
        last(&self.seam).zip(first(&self.seam)).ok_or_else(no_room)
    }

    /// The front edge from the seam to the point, and the outer edge from there to the centre back.
    fn edges(&self, w: &Work<'_>, more: f64) -> Res<[Line; 2]> {
        let (from, back) = self.ends()?;
        let front = w.get("front");
        let tip = from + (front + more) * crate::collar::curve::turned(UP, -(w.get("point") / front).to_degrees());
        let top = back + (w.get("fall") + more) * UP;
        if tip.x > back.x - 2.0 {
            return Err(no_room());
        }
        Ok([between(from, tip), line([easy(tip, top, Vec2::new(1.0, 0.0))])])
    }

    /// The collar with these edges.
    pub fn collar(&self, what: What, seam: &Line, edges: &[Line; 2], round: f64) -> Res<collar::Part> {
        let (tip, top, back) = (first(&edges[1]).ok_or_else(no_room)?, last(&edges[1]).ok_or_else(no_room)?, self.ends()?.1);
        let outline = rounded(ring(&[seam, &edges[0], &edges[1]]), tip, round).map_err(told)?;
        let mut part = collar::Part::new(what, outline, seam.clone()).centred(back, top);
        let shoulder = self.shoulder()?;
        if let Some(p) = along(seam, shoulder).filter(|_| shoulder < long(seam)) {
            part.notches.push((Mark::Shoulder, p));
        }
        Ok(part)
    }

    /// How far from the centre back the shoulder is on the stand's upper edge.
    fn shoulder(&self) -> Res<f64> {
        let on = along(&self.part.sewn, self.necks[1]).ok_or_else(no_room)?;
        Ok(far(&self.top, on))
    }

    pub fn stand(&self) -> Res<collar::Part> {
        let mut part = self.part.clone();
        part.notches.push((Mark::Shoulder, along(&self.top, self.shoulder()?).ok_or_else(no_room)?));
        Ok(part)
    }

    pub fn say(&self, out: &mut Outcome) {
        out.say("Collar seam with overlap", long(&self.part.sewn), Unit::Cm);
        out.say("Upper edge of the stand", long(&self.top), Unit::Cm);
        out.say("Collar's seam to the stand", long(&self.seam), Unit::Cm);
    }
}

/// A shirt collar and its stand, in one of the shapes the choice of the kind has.
pub fn formed(w: &Work<'_>) -> Res<Outcome> {
    let of = Lengths::of(w)?;
    let band = Band::new(w, [of.necks.front, of.necks.back])?;
    let mut stand = part(band.stand()?);
    // The buttons sit on the centre front, evenly over the stand's height.
    let (low, high) = (along(&band.part.sewn, of.both()).ok_or_else(no_room)?, last(&band.top).ok_or_else(no_room)?);
    let count = w.count("buttons");
    if w.get("overlap") > 0.0 {
        for i in 1..=count {
            let at = low.lerp(high, i as f64 / (count + 1) as f64);
            stand.lines.push(drawn(between(at - Vec2::new(0.3, 0.0), at + Vec2::new(1.2, 0.0)), "Knopfloch", Look::Cut));
        }
    }
    let mut parts = vec![stand];
    for (what, more) in layers(w) {
        let edges = band.edges(w, more)?;
        let mut made = part(band.collar(what, &band.seam, &edges, w.get("round"))?);
        if w.on("tipButton") {
            let tip = last(&edges[0]).ok_or_else(no_room)?;
            let ways = [&backwards(&edges[0]), &edges[1]].map(|l| ends(l).map_or(Vec2::ZERO, |e| e.0));
            let inward = (ways[0] + ways[1]).normalize();
            made.lines.push(drawn(between(tip + 1.2 * inward, tip + 2.4 * inward), "Knopfloch", Look::Cut));
        }
        parts.push(made);
    }
    let mut out = of.made(w, parts);
    band.say(&mut out);
    whole(out)
}

pub fn double(w: &Work<'_>) -> Res<Outcome> {
    let of = Lengths::of(w)?;
    let band = Band::new(w, [of.necks.front, of.necks.back])?;
    let mut parts = vec![part(band.stand()?)];
    let plain = band.edges(w, 0.0)?;
    let (small_seam, small) = smaller(&band.seam, &plain, w.get("less"), w.get("shorter"))?;
    for (what, more) in layers(w) {
        let mut large = part(band.collar(what, &band.seam, &band.edges(w, more)?, 0.0)?);
        // The small collar ends on the seam of the large one, before its front.
        large.notches.push(last(&small_seam).ok_or_else(no_room)?);
        parts.push(large);
    }
    for (what, more) in layers(w) {
        let edges = larger(&small, more)?;
        let mut made = part(band.collar(what, &small_seam, &edges, 0.0)?);
        made.name = format!("{} klein", made.name);
        parts.push(made);
    }
    let mut out = of.made(w, parts);
    band.say(&mut out);
    out.say("Seam of the small collar", long(&small_seam), Unit::Cm);
    whole(out)
}

/// The seam and the edges of a collar within one with these: `less` narrower and `shorter` in front.
fn smaller(seam: &Line, edges: &[Line; 2], less: f64, shorter: f64) -> Res<(Line, [Line; 2])> {
    let (from, tip) = (first(&edges[0]).ok_or_else(no_room)?, last(&edges[0]).ok_or_else(no_room)?);
    let on = (tip - from).normalize();
    let beside = shorter * Vec2::new(-on.y, on.x);
    let inward = if beside.x > 0.0 { beside } else { -beside };
    let front = between(from + inward - 5.0 * on, tip + inward + 5.0 * on);
    let outer = crate::collar::curve::parallel(&backwards(&edges[1]), less).ok_or_else(no_room)?;
    let meet = |l: &Line| crossings(l, &front).into_iter().next().ok_or_else(no_room);
    let (low, high) = (meet(seam)?, meet(&outer)?);
    let small = [between(low, high), backwards(&stretch(&outer, 0.0, far(&outer, high))?)];
    Ok((stretch(seam, 0.0, far(seam, low))?, small))
}

/// The edges of a collar moved out by `more`.
fn larger([front, outer]: &[Line; 2], more: f64) -> Res<[Line; 2]> {
    if more <= 0.0 {
        return Ok([front.clone(), outer.clone()]);
    }
    let (from, tip, top) = (first(front).ok_or_else(no_room)?, last(front).ok_or_else(no_room)?, last(outer).ok_or_else(no_room)?);
    let tip = from + (tip.distance(from) + more) * (tip - from).normalize();
    Ok([between(from, tip), line([easy(tip, top + more * UP, Vec2::new(1.0, 0.0))])])
}

pub fn folded_points(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or_else(no_room)?;
    let old = &given.piece.outline;
    let all = seams(old);
    let corner = |s: &&Seam| s.start;
    let s = all.iter().min_by(|a, b| corner(a).distance(t.at).total_cmp(&corner(b).distance(t.at))).ok_or_else(no_room)?;
    let tip = s.start;
    let before = all.iter().find(|x| x.to == s.from).ok_or_else(no_room)?;
    if all.len() < 3 || tip.distance(t.at) > 1.0 {
        return Err("Click the point of the collar".into());
    }
    // The front edge is the shorter one of the two. Both run from the point here.
    let runs = [seam_line(old, s), backwards(&seam_line(old, before))];
    let [front, outer] = if long(&runs[0]) < long(&runs[1]) { [&runs[0], &runs[1]] } else { [&runs[1], &runs[0]] };
    let far_out = w.get("far");
    if far_out > long(outer) - 0.5 {
        return Err("The fold lies past the end of the outer edge".into());
    }
    let (p, q) = (along(outer, far_out).ok_or_else(no_room)?, last(front).ok_or_else(no_room)?);
    let middle = p.midpoint(q);
    let loose = w.get("loose");
    let out_over = |on: Point| {
        let m = Affine::reflect(tip, on - tip) * middle;
        m + loose * (m - on).normalize()
    };
    let (by_outer, by_front) = (out_over(p), out_over(q));

    // From where the front edge ends over the new corners to the fold on the outer edge, and on as it was.
    let rest = {
        let start = far(outer, p);
        stretch(outer, start, long(outer))?
    };
    let same_way = long(&runs[0]) >= long(&runs[1]);
    let others: Vec<Line> = all.iter().filter(|x| x.from != s.from && x.from != before.from).map(|x| seam_line(old, x)).collect();
    let around = Line::polyline([q, by_front, tip, by_outer, p]);
    let first_of = |a: Point| others.iter().position(|l| first(l).is_some_and(|b| b.distance(a) < SAME));
    let mut lines = vec![];
    // The rest of the outline runs on from the end of the outer edge, or into the front edge.
    let mut at = if same_way { last(outer) } else { last(front) }.ok_or_else(no_room)?;
    for _ in 0..others.len() {
        let l = first_of(at).and_then(|i| others.get(i)).ok_or_else(no_room)?;
        lines.push(l.clone());
        at = last(l).ok_or_else(no_room)?;
    }
    let outline = if same_way {
        ring(&[&around, &rest].into_iter().chain(&lines).collect::<Vec<_>>())
    } else {
        ring(&[&backwards(&around)].into_iter().chain(&lines).chain([&backwards(&rest)]).collect::<Vec<_>>())
    };
    let mut segments = comes_from(&outline, old);
    let on = |a: Point, b: Point| old.nearest(a.midpoint(b)).map(|n| n.seg);
    for (i, c) in outline.iter_segments().enumerate() {
        let near = |x: Point| c.p0.distance(x) < SAME || c.p3.distance(x) < SAME;
        if near(by_front) || near(by_outer) {
            segments.iter_mut().skip(i).take(1).for_each(|s| *s = if near(by_front) { on(tip, q) } else { on(tip, tip.lerp(p, 0.1)) });
        }
    }
    let inner = given.piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.clone(), from, divided: false }).collect();
    let fold = |a: Point, b: Point, look: Look| drawn(between(a, b), if look == Look::Fold { "Umbruch" } else { "Faltlinie" }, look);
    let lines: Vec<Drawn> = vec![fold(tip, p, Look::Fold), fold(tip, q, Look::Fold), fold(p, q, Look::Help), fold(tip, middle, Look::Help)];
    let mut out = Outcome::default();
    out.say("Front edge", long(front), Unit::Cm);
    out.say("Folded edge", p.distance(q), Unit::Cm);
    out.changes.push(Change { piece: t.piece, outline: Some(outline), segments, inner: Some(inner), lines, ..Change::default() });
    out.notes.push("Fold the new corners in along the dashed lines; do the same with upper and under collar");
    whole(out)
}

pub fn plastron(w: &Work<'_>) -> Res<Outcome> {
    let h = Halves::of(w)?;
    let necks = h.necks();
    let band = Band::new(w, necks)?;
    let (from, back) = band.ends()?;
    let top = back + w.get("fall") * UP;
    let (edge, step) = (w.get("edge"), w.get("step"));
    let (first_mark, second) = (top - Vec2::new(edge, 0.0), top - Vec2::new(edge + step, 0.0));
    let shoulder_on_seam = along(&band.seam, band.shoulder()?).ok_or_else(no_room)?;

    // The front, turned so that its shoulder runs through the shoulder's place on the collar's seam.
    let neck = h.body.neck();
    let (a, mark) = (h.body.shoulder_point(), h.body.over_shoulder(w.get("shoulder")).map_err(told)?);
    let inside = Point::new(w.get("band"), 0.0);
    let at_band = crossings(&neck, &between(inside - Vec2::new(0.0, 30.0), inside + Vec2::new(0.0, 30.0))).into_iter().next();
    let at_band =
        if w.get("band") > 0.01 { at_band.ok_or("The seam of the front band does not meet the neck")? } else { first(&neck).ok_or_else(no_room)? };
    let low = at_band + Vec2::new(0.0, w.get("long"));
    if low.y > h.body.low_point().y {
        return Err("The front is too short for points this long".into());
    }
    let (start, share) = (far(&neck, at_band), w.get("neckShare"));
    if start + share > long(&neck) - 0.5 || mark.distance(a) < 0.5 {
        return Err(no_room());
    }
    let angle = (shoulder_on_seam - second).atan2() - (mark - a).atan2();
    let by = Affine::translate(second.to_vec2()) * Affine::rotate(angle) * Affine::translate(-mark.to_vec2());
    let on_neck = stretch(&neck, start, start + share)?.turned(by);
    let (corner, end, tip) = (first(&on_neck).ok_or_else(no_room)?, last(&on_neck).ok_or_else(no_room)?, by * low);
    if tip.x > from.x + 3.0 || corner.y > top.y {
        return Err(no_room());
    }

    // The outer edge: level from the centre back, then in a hollow curve up to the neck of the front.
    let outer = {
        let near = first_mark - Vec2::new(0.45 * first_mark.distance(end), 0.0);
        line([kurbo::CubicBez::new(end, end.lerp(near, 0.55), near, first_mark), straight(first_mark, top)])
    };
    let outline = ring(&[&band.seam, &between(from, tip), &between(tip, corner), &on_neck, &outer]);
    let mut p = collar::Part::new(What::Collar, outline, band.seam.clone());
    p.centre = Some(between(back, top));
    p.fold = true;
    p.grain = UP;
    p.notches = vec![(Mark::CentreBack, back), (Mark::Shoulder, shoulder_on_seam), (Mark::Match, end), (Mark::Match, first_mark)];
    let mut made = part(p);
    // Each point is cut double on its own fold; the centre back is a seam.
    made.count = 2;
    made.lines.push(drawn(between(from, tip), "Umbruch", Look::Fold));
    if let Some(on) = crossings(&between(first_mark, first_mark + 2.0 * (from + 8.5 * UP - first_mark)), &between(from, tip)).first() {
        made.lines.push(drawn(between(first_mark, *on), "Kragenkante", Look::Help));
    }
    let mut out = Outcome::default();
    say_necks(&mut out, necks);
    band.say(&mut out);
    out.say("Collar's edge in the seam of the front band", tip.distance(corner), Unit::Cm);
    let bands_seam = between(at_band, Point::new(at_band.x, h.body.low_point().y)).turned(h.body.frame);
    let marks = [along(&neck, start + share).ok_or_else(no_room)?, low].map(|p| h.body.frame * p);
    let mut change = h.front_change().unwrap_or(Change { piece: h.front_number(), ..Change::default() });
    change.lines.push(drawn(bands_seam, "Leistennaht", Look::Plain));
    change.lines.push(drawn(between(marks[1], h.body.frame * (low + Vec2::new(1.0, 0.0))), "Kragenspitze", Look::Plain));
    change.notches.push(marks[0]);
    out.changes.push(change);
    out.changes.extend(h.back_change());
    out.parts = above(w, vec![part(band.stand()?), made]);
    out.notes.push("Try this collar in calico first and sew the points into the seam of the front band");
    whole(out)
}

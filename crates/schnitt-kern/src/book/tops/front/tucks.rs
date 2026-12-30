//! What the darts take up laid in small tucks under a slash from the armhole, or in two pleats at the top of a
//! slanted waist dart.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Bust, Moves, REACH};
use super::cuts::{dot, region, slash};
use super::gather::{noted, slashed, worn};
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::{Bit, Join, outline};
use crate::lay_on::run::{at, end, hit, leaves, long, part, pulled, right, straight};

const FORMS: &[(&str, &str)] = &[("armhole", "Tucks under a Slash from the Armhole"), ("waist", "Two Pleats above a Slanted Waist Dart")];

pub fn kind() -> Kind {
    Kind {
        key: "bustTucks",
        label: "Darts as Small Tucks",
        chapter: BUST,
        about: "Lays the darts in small stitched tucks under a slash from the armhole, or in two pleats at the top of a slanted waist dart.",
        asks: vec![Ask::one(Pick::Piece, FRONT)],
        fields: vec![
            Field::choice("form", "Form", FORMS),
            Field::cm("down", "Slash below the Neck Point by", 10.0, 2.0, 30.0).with("form", 0),
            Field::count("count", "Number of Tucks", 3.0, 1.0, 8.0).with("form", 0),
            Field::cm("first", "First Tuck from the End of the Slash", 4.0, 0.5, 20.0).with("form", 0),
            Field::cm("apart", "Distance between the Tucks", 3.0, 0.5, 10.0).with("form", 0),
            Field::cm("long", "Tuck Length", 7.0, 1.0, 20.0).with("form", 0),
            Field::cm("beside", "Dart Begins beside the Centre by", 3.0, 0.5, 15.0).with("form", 1),
            Field::cm("out", "Pleats End beside the Bust Point by", 4.0, 1.0, 8.0).with("form", 1),
            Field::cm("open", "Top of the Dart Left Open by", 8.0, 2.0, 15.0).with("form", 1),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let mut out = if w.count("form") == 0 { tucked(w, &b)? } else { pleated(w, &b)? };
    noted(&mut out, &b);
    Ok(out)
}

fn tucked(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let [s0, _] = b.role(Role::Shoulder);
    let o = b.open(s0, b.role(Role::Centre)[0] + 0.1)?;
    let ([_, top], tip) = (o.mouth(), b.tip);
    let (leg, down) = (tip - top, w.get("down"));
    let left = leg.hypot() - down;
    let deep = w.get("long");
    if left < deep + 1.0 {
        return Err("The tucks would reach the bust point. Make them shorter or set the slash higher".into());
    }
    let last = top + leg.normalize() * down;
    let [a0, a1] = b.role(Role::Armhole);
    let hole = o.arc(a0, a1)?;
    let cm = hit(&hole, last, -right(leg.normalize())).ok_or("The slash does not run to the armhole. Change its height")?;
    let line = straight(at(&hole, cm).ok_or(NO_ROOM)?, last);
    let made = slash(&o, &line, a0 + cm, None, false)?;
    let (edge, whole) = (&made.wide, long(&made.wide));
    let n = w.count("count");
    let (wide, narrow) = {
        let taken = whole - long(&made.plain);
        (taken / n as f64, taken * (left - deep) / left / n as f64)
    };
    let mut out = slashed(b, &made);
    let change = out.changes.first_mut().ok_or(NO_ROOM)?;
    let mut before = whole;
    for k in 0..n {
        let cm = whole - w.get("first") - w.get("apart") * k as f64;
        if cm + 0.5 * wide > before - 0.1 || cm - 0.5 * wide < 0.5 {
            return Err("The tucks have no room side by side. Take fewer, or change their distance".into());
        }
        before = cm - 0.5 * wide;
        let on = |x: f64| at(edge, x).ok_or(NO_ROOM);
        let along = leaves(&part(edge, cm, whole).ok_or(NO_ROOM)?);
        let foot = on(cm)? + right(along) * (deep * side(along, on(cm)?, tip));
        let legs = [-0.5, 0.5].map(|s| (on(cm + s * wide), foot + along * (s * narrow)));
        for (p, q) in legs {
            let p = p?;
            change.lines.push(Drawn { line: b.on_page(&straight(p, q)), name: "Steppnaht", look: Look::Plain });
            change.notches.push(b.point_on_page(p));
        }
        change.lines.push(Drawn { line: b.on_page(&straight(on(cm)?, foot)), name: "Faltenbruch", look: Look::Fold });
        let (p, q) = (on(cm - 0.5 * wide)?.lerp(foot, 0.4), on(cm + 0.5 * wide)?.lerp(foot, 0.4));
        change.lines.push(Drawn { line: b.on_page(&straight(p, q)), name: "Faltenpfeil", look: Look::Arrow });
    }
    out.say("Upper edge of the slash", long(&made.plain), Unit::Cm);
    out.say("Lower edge with the tucks sewn", whole - wide * n as f64, Unit::Cm);
    out.say("Width of each tuck at the slash", wide, Unit::Cm);
    out.say("Width of each tuck at its end", narrow, Unit::Cm);
    out.notes.push("Sew each tuck along its two lines before you close the slash");
    Ok(out)
}

/// On which side of the line that runs `along` through `p` lies `to`? 1 on the right.
fn side(along: Vec2, p: Point, to: Point) -> f64 {
    right(along).dot(to - p).signum()
}

/// Where the circles about `a` and `b` meet, nearer to `by`.
fn meet((a, r): (Point, f64), (b, s): (Point, f64), by: Point) -> Option<Point> {
    let (v, d) = (b - a, a.distance(b));
    let x = (d * d + r * r - s * s) / (2.0 * d);
    let y = (r * r - x * x).max(0.0).sqrt();
    if d < 1e-6 || x.abs() > r + 1e-9 {
        return None;
    }
    let (u, foot) = (v / d, a + v / d * x);
    [y, -y].map(|y| foot + Vec2::new(-u.y, u.x) * y).into_iter().min_by(|p, q| p.distance(by).total_cmp(&q.distance(by)))
}

fn pleated(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let waist: f64 = b.darts(Role::Hem).iter().map(|d| d.1).sum();
    let o = worn(b)?;
    let angle = o.flat.angle;
    let share = waist / angle;
    if !(0.02..0.98).contains(&share) {
        return Err(
            "This needs two open darts, one in the hem at the waist and one at the bust: move a part of the bust dart into the hem first".into()
        );
    }
    let [h0, c0] = b.role(Role::Hem);
    let h = c0 - w.get("beside");
    if b.darts(Role::Hem).iter().any(|d| h < d.0 + 0.5) || h < h0 + 1.0 {
        return Err("The slanted dart has to begin between the centre and the waist dart".into());
    }
    let tip = b.tip;
    // The waist dart goes to its new place first, then the other one into the leg of the slanted dart.
    let part_of = |s: f64| Affine::rotate_about(-angle * s, tip);
    let (first, second) = (part_of(share), part_of(1.0 - share));
    let low = o.point(h)?;
    let (out_by, open) = (w.get("out"), w.get("open"));
    let peak = tip + Vec2::new(out_by, 0.0);
    let far = low.distance(peak);
    if open > far - 2.0 {
        return Err("The dart has to stay sewn for at least 2 cm. Leave less of it open".into());
    }
    let (one, two) = ((low - peak).normalize(), (first * low - peak).normalize());
    // The front leg stays, the other one turns with the side.
    let near = peak + one * open;
    let (up, beyond, foot) = (second * peak, second * (peak + two * open), second * (peak + two * far));
    let left = tip - Vec2::new(out_by, 0.0);
    let mid = meet((left, left.distance(near)), (up, open), second * near).ok_or(NO_ROOM)?;
    let whole = o.close();
    let mut bits = o.bits(0.0, o.at, Affine::IDENTITY, o.closed())?;
    bits.extend(o.bits(o.at, h0, whole, Join::On)?);
    let mut hem = o.bits(h0, h, whole, Join::On)?;
    if let Some(l) = hem.last_mut() {
        l.line = pulled(&l.line, foot - end(&l.line));
    }
    bits.extend(hem);
    for (a, z) in [(foot, beyond), (beyond, mid), (mid, near), (near, low)] {
        bits.push(Bit::new(straight(a, z), Join::On));
    }
    bits.extend(o.bits(h, b.role(Role::Centre)[1], Affine::IDENTITY, Join::On)?);
    let new = outline(&bits, REACH);
    let t = dot(tip);
    let mut moves: Moves = o.flat.refined(&region(&[&o.arc(h, o.at)?, &t]), Affine::IDENTITY);
    moves.extend(o.flat.refined(&region(&[&o.arc(o.at, h)?, &t]), whole));
    let mut change = b.change(&new, &moves);
    // Both folds are laid to the line between the pleats: the cloth lies under the centre and under the side.
    for (fold, top) in [(near, left), (beyond, up)] {
        let mut draw = |a: Point, z: Point, name: &'static str, look: Look| change.lines.push(Drawn { line: b.on_page(&straight(a, z)), name, look });
        draw(fold, top, "Faltenbruch", Look::Fold);
        draw(mid, top, "Anlegelinie", Look::Plain);
        draw(fold.midpoint(mid), top, "Innerer Faltenbruch", Look::Help);
        draw(fold.lerp(top, 0.3), mid.lerp(top, 0.3), "Faltenpfeil", Look::Arrow);
    }
    change.notches.extend([near, mid, beyond].map(|p| b.point_on_page(p)));
    let mut out = Outcome::default();
    out.changes.push(change);
    out.say("Slanted dart, sewn part of both sides", far - open, Unit::Cm);
    out.say("Cloth in the pleat toward the centre", near.distance(mid), Unit::Cm);
    out.say("Cloth in the pleat toward the side", mid.distance(beyond), Unit::Cm);
    out.notes.push("Lay both pleats and sew the slanted dart from the hem up to them");
    Ok(out)
}

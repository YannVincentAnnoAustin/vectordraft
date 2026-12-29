//! A heart-shaped insert in front: a seam swings round the bust point, and the insert takes up the darts in
//! pleats that point to it.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Bust, Moves, Open, REACH};
use super::cuts::{dot, region};
use super::gather::noted;
use super::laid::on_part;
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::{Bit, Join, outline};
use crate::lay_on::run::{at, chain, curve, hit, leaves, long, part, right, straight};
use crate::pleats::{Hand, Kind as Lay, Pleat};
use crate::shape::{Line, backwards};

/// The seam passes the armhole this far above its notch (cm).
const ABOVE: f64 = 0.5;

pub fn kind() -> Kind {
    Kind {
        key: "heartInsert",
        label: "Heart-Shaped Insert with Pleats",
        chapter: BUST,
        about: "Cuts out the front in the shape of a heart and makes an insert for it, with the darts laid in pleats beside the bust.",
        asks: vec![Ask::one(Pick::Piece, FRONT)],
        fields: vec![
            Field::cm("inside", "Seam beside the Armhole by", 3.5, 1.0, 12.0),
            Field::cm("below", "Seam below the Bust Point by", 9.5, 3.0, 30.0),
            Field::cm("top", "Insert above the Armhole Notch by", 7.5, 2.0, 20.0),
            Field::count("count", "Number of Pleats", 3.0, 1.0, 6.0),
            Field::cm("apart", "Distance between the Pleats", 2.5, 0.8, 8.0),
        ],
    }
}

/// The seam from the neck to the lower end of the centre, and how far along it is beside the armhole.
fn seam(w: &Work<'_>, b: &Bust<'_>, o: &Open<'_>) -> Res<(Line, f64)> {
    let [a0, a1] = b.role(Role::Armhole);
    let hole = o.arc(a0, a1)?;
    let cm = b.notch() - a0 - ABOVE;
    let on = at(&hole, cm).ok_or(NO_ROOM)?;
    let along = leaves(&part(&hole, cm, a1 - a0).ok_or(NO_ROOM)?);
    let beside = on + right(along) * w.get("inside");
    let (top, low) = (o.point(b.role(Role::Shoulder)[0])?, o.point(b.role(Role::Hem)[1])?);
    let [h0, h1] = b.role(Role::Hem);
    let hem = o.arc(h0, h1)?;
    let under = hit(&hem, b.tip, Vec2::new(0.0, 1.0)).and_then(|cm| at(&hem, cm)).ok_or(NO_ROOM)?;
    if under.y - b.tip.y < w.get("below") + 1.0 {
        return Err("The front is too short for the seam. Set it nearer to the bust point".into());
    }
    let through = b.tip + (under - b.tip).normalize() * w.get("below");
    if beside.x < b.tip.x + 1.5 || beside.y > through.y - 2.0 || beside.y < top.y + 2.0 {
        return Err("The seam has no room between the bust point and the armhole. Set it nearer to the armhole".into());
    }
    let down = (beside - top).normalize();
    let (one, two) = ((through - beside).normalize(), (low - through).normalize());
    let middle = (one * 0.3 + two * 0.7).normalize();
    let last = (middle + Vec2::new(0.0, 0.6)).normalize();
    let upper = straight(top, beside);
    let cm = long(&upper);
    Ok((chain(&[&upper, &curve(beside, down, through, middle), &curve(through, middle, low, last)]), cm))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let tip = b.tip;
    let [c0, _] = b.role(Role::Centre);
    let centre = b.t.run(Role::Centre);
    let cm = hit(&centre, tip, Vec2::new(-1.0, 0.0)).ok_or(NO_ROOM)?;
    if cm < 5.0 || cm > long(&centre) - 2.0 {
        return Err("The centre has to run past the bust point".into());
    }
    let ([s0, _], [h0, _]) = (b.role(Role::Shoulder), b.role(Role::Hem));
    // The side stays: the seam is drawn on the front that is open at the centre.
    let o = b.open(c0 + cm, 0.5 * (b.role(Role::Side)[0] + h0))?;
    let (line, beside) = seam(w, &b, &o)?;
    let whole = long(&line);
    let head = beside - w.get("top");
    if head < 1.0 {
        return Err("The insert would reach the shoulder. Let it end lower".into());
    }
    let mut bits = o.bits(s0, c0, Affine::IDENTITY, Join::On)?;
    bits.push(Bit::new(backwards(&line), Join::On));
    let body = outline(&bits, REACH);
    let moves = o.flat.refined(&region(&[&o.arc(s0, c0)?, &backwards(&line)]), Affine::IDENTITY);
    let mut one = b.part("Vorderteil", &body, &moves);

    // The insert: its lower part lies as on the piece, the darts go into the cuts from the seam.
    let [low, high] = o.mouth();
    let n = w.count("count");
    let cuts: Vec<f64> = (1..=n).map(|k| head + w.get("apart") * k as f64).collect();
    let [first, last] = [cuts.first().copied().unwrap_or(head), cuts.last().copied().unwrap_or(head)];
    if last > beside + 0.4 * (whole - beside) {
        return Err("The pleats have no room beside the bust. Take fewer, or set them closer".into());
    }
    let there = o.point(c0)?;
    let up = low - there;
    let home = Affine::rotate_about(-up.atan2() - std::f64::consts::FRAC_PI_2, tip);
    let step = |k: usize| home * Affine::rotate_about(-o.flat.angle * (n - k) as f64 / n as f64, tip);
    let sew = |x: f64, y: f64| part(&line, x, y).ok_or(NO_ROOM);
    let begin = at(&line, head).ok_or(NO_ROOM)?;
    let across = right(leaves(&sew(head, whole)?));
    let chord = (high - begin).normalize();
    // Square to the seam, but always well rounded.
    let bow = chord.cross(across).atan2(chord.dot(across)).max(0.36);
    let way = |by: f64| Affine::rotate(by) * chord.to_point();
    let edge = curve(begin, way(bow).to_vec2(), high, way(-bow).to_vec2());
    let t = dot(tip);
    // Down along the seam with an opening at each cut, up the centre and back over the rounded top.
    let mut bits = vec![Bit::new(sew(head, first)?.turned(step(0)), Join::On)];
    let mut moves: Moves = o.flat.refined(&region(&[&sew(head, first)?, &t, &backwards(&edge)]), step(0));
    let mut mouths = vec![];
    for (k, cm) in cuts.iter().enumerate() {
        let p = at(&line, *cm).ok_or(NO_ROOM)?;
        let (a, z) = (step(k) * p, step(k + 1) * p);
        let next = sew(*cm, cuts.get(k + 1).copied().unwrap_or(whole))?;
        bits.push(Bit::new(straight(a, tip), Join::On));
        bits.push(Bit::new(straight(tip, z), Join::On));
        bits.push(Bit::new(next.turned(step(k + 1)), Join::On));
        let strip = if k + 1 < n { region(&[&next, &t]) } else { region(&[&next, &straight(there, low), &t]) };
        moves.extend(o.flat.refined(&strip, step(k + 1)));
        mouths.push(a.midpoint(z));
        one.notches.push(b.point_on_page(p));
    }
    one.notches.push(b.point_on_page(begin));
    bits.push(Bit::new(straight(home * there, home * low), Join::On));
    bits.push(Bit::new(backwards(&edge).turned(step(0)), Join::On));
    let mut two = b.part("Einsatz", &outline(&bits, REACH), &moves);
    let above = b.point_on_page(step(0) * begin);
    let tip_there = b.point_on_page(tip);
    let fold = |p: &Point| {
        let at = b.point_on_page(*p);
        // The folds point down: the cloth lies under the part above.
        Pleat::of_dart(at, Lay::OneWay { under: Hand::of(at, tip_there, above) })
    };
    let pleats: Vec<Pleat> = mouths.iter().map(fold).collect();
    let laid = on_part(&mut two, &pleats, b.point_on_page(home * there.lerp(low, 0.3) + Vec2::new(0.5, 0.0)))?;
    (one.count, two.count) = (2, 4);
    let mut out = Outcome::default();
    out.say("Seam of the insert with the pleats laid, on both parts", whole - head, Unit::Cm);
    out.say("Cloth in each pleat", laid.pleats.first().map_or(0.0, |l| l.width[0]), Unit::Cm);
    out.say("Upper edge of the insert", long(&edge), Unit::Cm);
    out.parts = vec![one, two];
    out.notes.push("Lay the pleats before you sew the insert in. It is cut four times: two of them are its facing");
    noted(&mut out, &b);
    Ok(out)
}

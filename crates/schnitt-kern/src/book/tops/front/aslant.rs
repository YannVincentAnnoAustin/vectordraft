//! A whole front with a slash from one side to the bust point of the other half: it looks wrapped.

use kurbo::{Affine, Vec2};

use super::bust::{Bust, Moves, REACH};
use super::cuts::{dot, region};
use super::gather::{GATHER_FROM, GATHER_TO, below, up_side, worn};
use super::laid::on_part;
use super::wrap::OVER;
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{NO_ROOM, Outcome, Unit, Work};
use crate::bridge::{Bit, Join, bridged, outline};
use crate::lay_on::run::{at, chain, curve, end, long, part};
use crate::pleats::{Hand, Kind, Pleat};
use crate::shape::backwards;

/// The pleats end at the other side this far above the hem, or this far up the armhole (cm).
const ENDS: [f64; 2] = [11.0, 2.0];

const OFF: &str = "The pleats run off the piece at the waist: set the seam at the side above the waist, or cut the front at the waist first";

pub fn run(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let o = worn(b)?;
    let side = up_side(&o, w.get("side"))?;
    let (from, to) = (o.point(side)?, OVER * b.tip);
    if from.y < to.y + 2.0 {
        return Err("The slash has to begin lower at the side than the bust point".into());
    }
    let chord = (to - from).normalize();
    let level = Vec2::new(-1.0, 0.0);
    let line = curve(from, level, to, chord * (2.0 * level.dot(chord)) - level);
    let whole = long(&line);
    let q = below(&line, b.tip);
    let [n1, n2] = [w.get("last"), whole - w.get("smooth")];
    if q < n1 + 0.2 || q > n2 - 0.2 || at(&line, q).is_none_or(|p| p.y < b.tip.y + 0.5) {
        return Err("The bust point has to lie above the gathers. Let them end nearer to the side or begin nearer to the end of the slash".into());
    }
    // Above the slash the dart of this half goes into it. Below it all turns about the bust point of the other half.
    let close = o.close();
    let low = OVER * close * OVER;
    let sew = |x: f64, y: f64, by: Affine| part(&line, x, y).map(|l| l.turned(by)).ok_or(NO_ROOM);
    let gathers = bridged(&[sew(n1, q, close)?, sew(q, n2, Affine::IDENTITY)?], 7.0);
    let above = chain(&[&sew(0.0, n1, close)?, &gathers, &sew(n2, whole, Affine::IDENTITY)?]);

    let [c0, c1] = b.role(Role::Centre);
    let mirrored = |bits: Vec<Bit>| -> Vec<Bit> {
        // The same bits the other way round: how one goes on belongs to the one before it now.
        let joins: Vec<Join> = bits.iter().map(|b| b.join).collect();
        let n = bits.len();
        let join = |i: usize| if i + 1 < n { joins.get(n - 2 - i).copied().unwrap_or(Join::On) } else { Join::On };
        bits.iter().rev().enumerate().map(|(i, b)| Bit::new(backwards(&b.line), join(i))).collect()
    };
    let mut bits = o.bits(0.0, o.at, Affine::IDENTITY, o.closed())?;
    bits.extend(o.bits(o.at, side, close, Join::On)?);
    bits.push(Bit::new(above.clone(), Join::On));
    bits.push(Bit::new(backwards(&line).turned(low), Join::On));
    bits.extend(o.bits(side, b.role(Role::Side)[1], low, Join::On)?);
    bits.extend(o.bits(b.role(Role::Side)[1], c0, low, Join::On)?);
    // The other half: its lower and outer part, and from the closed dart on the neck.
    let mut rest = o.bits(0.0, o.at, OVER, o.closed())?;
    rest.extend(o.bits(o.at, c0, low * OVER, Join::On)?);
    bits.extend(mirrored(rest));
    let new = outline(&bits, REACH);

    let t = dot(b.tip);
    let (lead, tail) = (sew(0.0, q, Affine::IDENTITY)?, sew(q, whole, Affine::IDENTITY)?);
    let halves = [
        (region(&[&o.arc(0.0, o.at)?, &t, &tail]), Affine::IDENTITY),
        (region(&[&o.arc(o.at, side)?, &lead, &t]), close),
        (region(&[&o.arc(side, c0)?, &backwards(&line)]), low),
    ];
    let mut moves: Moves = vec![];
    for (l, by) in &halves {
        moves.extend(o.flat.refined(l, *by));
    }
    // The other half, seen turned over.
    let turned = line.turned(OVER);
    let inner = region(&[&o.arc(0.0, o.at)?, &dot(b.tip), &backwards(&turned)]);
    let outer = region(&[&o.arc(o.at, c0)?, &turned]);
    moves.extend(o.flat.refined(&inner, OVER));
    moves.extend(o.flat.refined(&outer, low * OVER));

    let mut whole_front = b.part("Vorderteil ganz", &new, &moves);
    for (cm, by) in [(n1, close), (n2, Affine::IDENTITY)] {
        let p = at(&line, cm).ok_or(NO_ROOM)?;
        whole_front.notches.push(b.point_on_page(by * p));
        whole_front.notches.push(b.point_on_page(low * p));
    }
    let [a0, a1] = b.role(Role::Armhole);
    let [_, s1] = b.role(Role::Side);
    let edge = o.arc(side, s1)?;
    let ends = [o.point(s1 - ENDS[0])?, o.point((a1 - ENDS[1]).max(a0))?];
    let begins = [2.0 / 3.0, 1.0 / 3.0].map(|s| at(&edge, long(&edge) * s));
    let hold = b.point_on_page(at(&o.arc(c1 - 2.0, c1)?, 1.0).ok_or(NO_ROOM)? + Vec2::new(0.5, 0.0));
    let mut pleats = vec![];
    for (from, to) in begins.into_iter().zip(ends).rev().take(w.count("pleats")) {
        let (from, to) = (b.point_on_page(low * from.ok_or(NO_ROOM)?), b.point_on_page(low * OVER * to));
        // The part below lies on top.
        let under = Hand::of(from, to, b.point_on_page(low * end(&edge)));
        pleats.push(Pleat::new(from, to, Kind::OneWay { under }, [w.get("deep"), 0.0]));
    }
    if !pleats.is_empty() {
        on_part(&mut whole_front, &pleats, hold).map_err(|_| OFF)?;
    }
    let mut out = Outcome::default();
    out.say(GATHER_TO, n2 - n1, Unit::Cm);
    out.say(GATHER_FROM, long(&gathers), Unit::Cm);
    out.say("Side below the slash with the pleats laid", long(&edge), Unit::Cm);
    out.say("Seam from the side to the first notch, on both edges", n1, Unit::Cm);
    whole_front.count = 1;
    out.parts = vec![whole_front];
    out.notes.push("Gather the upper edge of the slash between the notches to the length above");
    out.notes.push("The piece is not the same on both sides: cut it once, with the right side of the cloth up");
    Ok(out)
}

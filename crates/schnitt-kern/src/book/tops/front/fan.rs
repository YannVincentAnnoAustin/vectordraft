//! Width between two seams: one gets longer and is gathered, the other one stays or opens as well.

use kurbo::{Affine, Shape, Vec2};

use super::BUST;
use super::cuts::{dot, region};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res};
use crate::book::shape::torso::moved_on;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::{Bit, Join, bridged, outline, stretched_evenly, wedge};
use crate::lay_on::run::{at, between, end, leaves, long, part, pulled, pulled_at_start, start, straight};
use crate::shape::{Line, backwards, inside};

/// Edges are evened out this far on either side of a cut (cm).
const REACH: f64 = 5.0;

pub fn kind() -> Kind {
    Kind {
        key: "seamFan",
        label: "Fullness between Two Seams",
        chapter: BUST,
        about: "Cuts the piece from one seam to another and opens the cuts, so that the first seam gets longer and can be gathered.",
        asks: vec![Ask::one(Pick::Seam, "Seam that gets longer"), Ask::one(Pick::Seam, "Seam that stays, on the other side")],
        fields: vec![
            Field::count("count", "Number of Cuts", 3.0, 1.0, 12.0),
            Field::cm("open", "Open Each Cut by", 3.0, 0.0, 20.0),
            Field::cm("other", "Open It at the Other Seam by", 0.0, 0.0, 20.0),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (((a, given), (b, _)), n) = (w.taken(0).zip(w.taken(1)).ok_or(NO_ROOM)?, w.count("count"));
    if a.piece != b.piece {
        return Err("Both seams have to be on the same piece".into());
    }
    let (one, two) = seam_of(a, given).zip(seam_of(b, given)).ok_or(NO_ROOM)?;
    if (one.from, one.to) == (two.from, two.to) {
        return Err("Click two different seams".into());
    }
    let (open, other) = (w.get("open"), w.get("other"));
    if open.max(other) < 0.05 {
        return Err("Open the cuts by something".into());
    }
    let given_line = &given.piece.outline;
    let turned = given_line.signed_area() < 0.0;
    let line = if turned { backwards(given_line) } else { given_line.clone() };
    let count = line.nodes.len();
    let ends =
        |s: &crate::measure::Seam| if turned { [count - 1 - s.to % count, count - 1 - s.from % count] } else { [s.from % count, s.to % count] };
    let ([a0, a1], [b0, b1]) = (ends(&one), ends(&two));
    let run = |i: usize, k: usize| if i == k { dot(line.nodes.get(i).map(|n| n.p).unwrap_or_default()) } else { between(&line, i, k) };
    let (long_one, after, short, before) = (run(a0, a1), run(a1, b0), run(b0, b1), run(b1, a0));

    // From the start of the first seam to its end, strip by strip.
    let (la, lb) = (long(&long_one), long(&short));
    let share = |k: usize| k as f64 / (n + 1) as f64;
    let path = line.to_path();
    let mut zones = vec![Affine::IDENTITY];
    for k in 1..=n {
        let (p, q) = (at(&long_one, la * share(k)).ok_or(NO_ROOM)?, at(&short, lb * (1.0 - share(k))).ok_or(NO_ROOM)?);
        if (1..20).any(|i| !inside(&path, p.lerp(q, 0.02 + 0.048 * f64::from(i)))) {
            return Err("The cuts would run over a dart or an edge. Turn the dart to another place first".into());
        }
        let way = leaves(&part(&long_one, la * share(k), la).ok_or(NO_ROOM)?);
        let square = Vec2::new(-(q - p).y, (q - p).x).normalize();
        let square = if square.dot(way) < 0.0 { -square } else { square };
        let by = if (open - other).abs() < 1e-6 {
            // Apart along both seams.
            let back = leaves(&part(&short, lb * (1.0 - share(k)), lb).ok_or(NO_ROOM)?);
            Affine::translate((way - back).normalize() * open)
        } else {
            // Both openings lie on lines that meet where there would be none.
            let zero = p.lerp(q, open / (open - other));
            let turn = if open > other { wedge(p, zero, square, open) } else { wedge(q, zero, square, other) };
            turn.ok_or("The cuts can't be opened that far")?
        };
        zones.push(zones.last().copied().unwrap_or(Affine::IDENTITY) * by);
    }
    // The longer part of the rest stays where it is.
    let home = if long(&after) > long(&before) { zones.last().map_or(Affine::IDENTITY, |z| z.inverse()) } else { Affine::IDENTITY };
    zones.iter_mut().for_each(|z| *z = home * *z);
    let strips = |l: &Line, back: bool| -> Res<Vec<Line>> {
        let whole = long(l);
        let one = |k: usize| {
            part(l, whole * share(k), whole * share(k + 1)).map(|p| p.turned(zones.get(if back { n - k } else { k }).copied().unwrap_or(home)))
        };
        (0..=n).map(one).collect::<Option<Vec<_>>>().ok_or_else(|| NO_ROOM.to_owned())
    };
    let (wide, rest) = (strips(&long_one, false)?, strips(&short, true)?);
    let gathers = bridged(&wide, REACH);
    let (first, last) = (zones.first().copied().unwrap_or(home), zones.last().copied().unwrap_or(home));
    // The other seam: as long as it was, or wider as well. Its neighbours go along with its ends.
    let whole = bridged(&rest, REACH);
    let low = if other > 0.0 { whole.clone() } else { stretched_evenly(&whole, lb) };
    let far = long(&low);
    let shift = [start(&low) - start(&whole), end(&low) - end(&whole)];
    let mut top = gathers.clone();
    let mut bits = vec![];
    if a1 == b0 {
        top = pulled(&top, shift[0]);
    } else {
        bits.push(Bit::new(pulled(&after.turned(last), shift[0]), Join::On));
    }
    bits.push(Bit::new(low, Join::On));
    if b1 == a0 {
        top = pulled_at_start(&top, shift[1]);
    } else {
        bits.push(Bit::new(pulled_at_start(&before.turned(first), shift[1]), Join::On));
    }
    bits.insert(0, Bit::new(top, Join::On));
    let new = outline(&bits, REACH);
    let new = if turned { backwards(&new) } else { new };

    let mut moves = vec![];
    for (k, by) in zones.iter().enumerate() {
        let (top, low) = (
            part(&long_one, la * share(k), la * share(k + 1)).ok_or(NO_ROOM)?,
            part(&short, lb * (1.0 - share(k + 1)), lb * (1.0 - share(k))).ok_or(NO_ROOM)?,
        );
        let r = match (k == 0, k == n) {
            (true, _) => region(&[&top, &low, &before]),
            (_, true) => region(&[&top, &after, &low]),
            _ => region(&[&top, &low]),
        };
        moves.push((r, *by));
    }
    let base = Base::new(w, a.piece, &[])?;
    let change = moved_on(&base, new, &moves);
    let mut out = Outcome::default();
    out.changes.push(change);
    out.say("Gather to", la, Unit::Cm);
    out.say("Length of the edge that is gathered", long(&gathers), Unit::Cm);
    if other > 0.0 {
        out.say("Gather the other seam to", lb, Unit::Cm);
        out.say("Its length now", far, Unit::Cm);
    } else {
        out.say("Length of the seam that stays", far, Unit::Cm);
    }
    let shown = |k: usize| Some(straight(at(&long_one, la * share(k))?, at(&short, lb * (1.0 - share(k)))?));
    out.shown = (1..=n).filter_map(shown).collect();
    out.notes.push("Gather the longer seam to its old length");
    Ok(out)
}

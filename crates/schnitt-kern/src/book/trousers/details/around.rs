//! A yoke all around: over the front and the back, with a piece of its own over the side seam.

use kurbo::{Affine, Point};

use super::{BACK, FRONT, Field, Kind, Leg, NARROW, Outcome, Part, Res, Run, WAIST, Work};
use super::{change, clipped, cm, cut_from, drawn, kind, leg, line, on_leg, said};
use crate::lay_on::run::pulled_at_start;
use crate::trousers::strip::{Strip, cut_strip, over};
use crate::trousers::waist::{Waist, restored};

pub(super) fn kinds() -> Vec<Kind> {
    vec![kind(
        WAIST,
        "yokeAround",
        "Yoke All Around",
        "A yoke is cut off front and back with the darts closed in it, and what is left of a dart below goes off at the side and the centre.",
        vec![FRONT, BACK],
        vec![
            Field::cm("high", "Height of the Yoke", 8.5, 3.0, 16.0),
            Field::cm("before", "Side Piece in Front of the Side Seam", 5.0, 0.0, 12.0),
            Field::cm("behind", "Side Piece Behind the Side Seam", 5.0, 0.0, 12.0),
        ],
    )]
}

/// The yoke over one half of the leg, and what goes from it to the side piece: from the cut line to the side.
struct Half {
    main: Part,
    side: Option<[Run; 2]>,
    /// Up the side seam.
    seam: [Point; 2],
    low: f64,
    sewn: f64,
}

/// Take what is left of the darts of `leg` below the yoke off at the side and at the centre, half of it each.
fn closed_below(leg: &mut Leg, low: &Run) -> Res<()> {
    let rest: f64 = leg.darts().iter().map(crate::trousers::waist::Dart::wide).sum();
    if rest <= 0.0 {
        return Ok(());
    }
    let mut edge = low.fitted(leg.side.end(), leg.centre.start());
    edge.from.iter_mut().for_each(|f| *f = None);
    let side = leg.side.length();
    restored(leg, &Waist { seams: vec![edge], darts: vec![] }, rest, 0.5, low.length(), side).map_err(said)?;
    leg.fit_lines();
    Ok(())
}

fn half(piece: usize, before: &Leg, now: &mut Leg, name: &str, high: f64, beside: f64) -> Res<Half> {
    let (strip, _) = cut_strip(now, 0.0, high).map_err(said)?;
    closed_below(now, &strip.low)?;
    clipped(now);
    if crate::shape::crosses_itself(&now.outline()) {
        return Err(NARROW.into());
    }
    let long = before.side.length();
    let centre = before.centre.part(0.0, high);
    let up = before.side.part(long - high, long);
    let Strip { top, low, .. } = &strip;
    let seam = [low.start(), top.start()];
    let (ring, side) = if beside > 0.05 {
        if low.length() < beside + 2.0 || top.length() < beside + 2.0 {
            return Err(NARROW.into());
        }
        let ((out_top, top), (out_low, low)) = (top.split_along(beside), low.split_along(beside));
        let cut = Run::straight([low.start(), top.start()], None);
        (Run::ring([top, centre, low.back(), cut]), Some([out_top, out_low]))
    } else {
        (strip.ring(centre, &up), None)
    };
    let main = cut_from(piece, before, name, ring, 2);
    Ok(Half { main, side, seam, low: low.length(), sewn: now.waist_width() })
}

/// Both sides of the yoke laid together along the side seam, the back's half on the left, and how long the lower edge is.
fn side_piece([front, back]: [&Half; 2], at: (usize, &Leg)) -> Option<(Part, f64)> {
    let flat = Affine::scale_non_uniform(-1.0, 1.0);
    let lay = over(back.seam.map(|p| flat * p), front.seam) * flat;
    let (low, top) = (front.seam[0].midpoint(lay * back.seam[0]), front.seam[1].midpoint(lay * back.seam[1]));
    let from = |r: Run, p: Point| Run { line: pulled_at_start(&r.line, p - r.start()), from: r.from };
    let behind = back.side.clone().map(|all| all.map(|r| Run { from: vec![None; r.from.len()], ..r.turned(lay) }));
    let before = front.side.clone();
    if behind.is_none() && before.is_none() {
        return None;
    }
    // Each half from the side out; without one the piece ends at the side seam.
    let half = |side: Option<[Run; 2]>| side.map(|[t, l]| [from(t, top), from(l, low)]);
    let ends = |side: Option<[Run; 2]>| -> (f64, Run) {
        let Some([t, l]) = half(side) else { return (0.0, Run::straight([top, low], None)) };
        let cut = Run::straight([t.end(), l.end()], None);
        (l.length(), t.then(cut).then(l.back()))
    };
    let ((one, right), (two, left)) = (ends(before), ends(behind));
    let mut p = cut_from(at.0, at.1, "Passe Seite", Run::ring([right, left.back()]), 2);
    p.lines = on_leg(at.1, [drawn(line([low, top]), "Seitennaht", crate::book::Look::Help)]);
    let home = at.1.home();
    p.grain = Some((home * low.midpoint(top), crate::trousers::run::unit(home * low - home * top)));
    Some((p, one + two))
}

pub(super) fn yoke(w: &Work<'_>) -> Res<Outcome> {
    let [(f, was_front), (b, was_back)] = [leg(w, 0).map_err(said)?, leg(w, 1).map_err(said)?];
    if f == b {
        return Err(crate::trousers::TrouserError::OnePiece.to_string());
    }
    let high = w.get("high");
    let (mut front, mut back) = (was_front.clone(), was_back.clone());
    let widths = [front.waist_width(), back.waist_width()];
    let one = half(f, &was_front, &mut front, "Passe vorne", high, w.get("before"))?;
    let two = half(b, &was_back, &mut back, "Passe hinten", high, w.get("behind"))?;
    let mut out = Outcome::default();
    let side = side_piece([&one, &two], (f, &was_front));
    cm(&mut out, "Waist before, front and back", widths[0] + widths[1]);
    for (h, [low, sewn]) in [&one, &two]
        .into_iter()
        .zip([["Lower edge of the yoke, front", "Trousers under it, front"], ["Lower edge of the yoke, back", "Trousers under it, back"]])
    {
        cm(&mut out, low, h.low);
        cm(&mut out, sewn, h.sewn);
    }
    out.parts = vec![one.main, two.main];
    if let Some((p, low)) = side {
        cm(&mut out, "Lower edge of the side piece", low);
        out.parts.push(p);
        out.notes.push("Round the edges of the side piece where the side seam was");
        if w.get("before") < 0.05 || w.get("behind") < 0.05 {
            out.notes.push("The side piece lies on one side of the side seam only");
        }
    }
    out.changes = vec![change(w, f, &was_front, front), change(w, b, &was_back, back)];
    Ok(out)
}

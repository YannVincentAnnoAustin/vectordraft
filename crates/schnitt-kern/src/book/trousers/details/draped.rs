//! Trousers with deep folds under a yoke in front: the side seam moves to the back, and the leg opens like a fan
//! from the hem up.

use kurbo::{Point, Vec2};

use super::{BACK, Drawn, FOLDS, FRONT, Field, Kind, Leg, Look, NARROW, Outcome, Part, Res, Run, Work};
use super::{at_crease, change, clipped, cm, cut_from, drawn, kind, on_leg, said};
use crate::cut::CutError;
use crate::pleats::{Hand, Kind as Laying, Pleat, PleatError, lay};
use crate::shape::{Line, Piece};
use crate::spread::SpreadError;
use crate::trousers::legs::Pair;
use crate::trousers::side::Moves;
use crate::trousers::strip::closing;

/// How far a pleat may start from the edge (cm).
const REACH: f64 = 0.1;

pub(super) fn kinds() -> Vec<Kind> {
    vec![kind(
        FOLDS,
        "drapedYoke",
        "Draped Front Under a Yoke",
        "The side seam moves to the back, and under a yoke that is cut on in front the leg opens in deep folds that run out at the hem.",
        vec![FRONT, BACK],
        vec![
            Field::cm("atWaist", "Side Seam to the Back, at the Waist", 7.5, 0.0, 12.0),
            Field::cm("atHip", "Side Seam to the Back, from the Hip Down", 10.5, 0.0, 14.0),
            Field::cm("yoke", "Height of the Yoke", 9.0, 4.0, 15.0),
            Field::count("folds", "Folds at Each End", 2.0, 1.0, 4.0),
            Field::cm("deep", "Cloth in Each Fold", 4.0, 1.0, 12.0),
            Field::cm("first", "First Fold from the End", 1.0, 0.3, 6.0),
            Field::cm("apart", "Between the Folds", 3.0, 0.5, 8.0),
            Field::cm("deeper", "Crotch Deeper by", 1.0, 0.0, 4.0),
        ],
    )]
}

pub(super) fn run(w: &Work<'_>) -> Res<Outcome> {
    let ([f, b], before) = super::super::pair(w).map_err(said)?;
    let mut now = before.clone();
    if w.get("deeper") > 0.0 {
        now = now.crotch([0.0; 2], w.get("deeper")).map_err(said)?;
    }
    let widths = [now.front.waist_width(), now.back.waist_width()];
    let now = now.side_moved(Moves { waist: w.get("atWaist"), hip: w.get("atHip"), hem: w.get("atHip") }).map_err(said)?;
    let moved = [now.front.waist_width(), now.back.waist_width()];
    let mut out = Outcome::default();
    let Pair { front, back } = now;
    let seams = [front.side.length(), back.side.length()];
    let (made, yoke, own) = fanned(w, f, &before.front, front)?;
    out.changes = vec![made, change(w, b, &before.back, back)];
    out.parts.extend(own);
    cm(&mut out, "Waist before, front and back", widths[0] + widths[1]);
    cm(&mut out, "Waist now, front and back", moved[0] + moved[1]);
    cm(&mut out, "Side seam, front", seams[0]);
    cm(&mut out, "Side seam, back", seams[1]);
    cm(&mut out, "Lower edge of the yoke", yoke[0]);
    cm(&mut out, "Edge under it with the folds laid", yoke[1]);
    cm(&mut out, "Cloth in the folds", 2.0 * f64::from(w.count("folds") as u32) * w.get("deep"));
    out.notes.push("Lay the folds at the front end towards the centre and the ones at the side towards the back, then sew the yoke on");
    out.notes.push("Ease in up to 1 cm of the inner seam of the back when you press it");
    Ok(out)
}

type Fanned = (crate::book::Change, [f64; 2], Option<Part>);

fn fanned(w: &Work<'_>, piece: usize, before: &Leg, mut front: Leg) -> Res<Fanned> {
    let high = w.get("yoke");
    let ([left, right], dart) = at_crease(&mut front, 9.0)?;
    let (a, b) = (left.end(), right.start());
    let corner = match dart {
        Some(d) => {
            let m = d.a.midpoint(d.b);
            m + high * crate::trousers::run::unit(d.tip - m)
        }
        None => a + Vec2::new(0.0, high),
    };
    let long = front.side.length();
    let (below, beside) = front.side.split_along(long - high);
    if below.end().y > front.crotch().y - 2.0 || corner.y > front.crotch().y - 2.0 {
        return Err(NARROW.into());
    }
    let mut edge = left.fitted(below.end(), corner);
    if edge.line.nodes.len() > 2 && crate::shape::crosses_itself(&Run::ring([edge.clone(), Run::straight([corner, below.end()], None)]).line) {
        edge = Run::straight([below.end(), corner], None);
    }
    edge.from.iter_mut().for_each(|f| *f = None);
    // The leg under the yoke: it opens from the hem up.
    let middle = Run::straight([corner, b], None);
    front.waist = edge.clone().then(middle).then(right.clone());
    front.side = below;
    clipped(&mut front);
    let whole = edge.length();
    let count = w.count("folds");
    let (first, apart, deep) = (w.get("first"), w.get("apart"), w.get("deep"));
    let reach = first + apart * count.saturating_sub(1) as f64;
    if 2.0 * reach + apart > whole {
        return Err("The yoke is too short for so many folds".into());
    }
    let mut pleats = vec![];
    let hem = &front.hem;
    // The folds run out at the hem, spread between the crease and the side.
    let crease = super::across(hem, Point::ORIGIN, Vec2::new(0.0, 1.0)).ok_or(NARROW)?;
    let half = hem.split(&crease).1;
    for at_side in [true, false] {
        for k in 0..count {
            let far = first + apart * k as f64;
            let place = if at_side { far } else { whole - far };
            let share = place / whole;
            let top = edge.split_along(place).0.end();
            let low = half.split_along(half.length() * (1.0 - share)).0.end();
            let under = if at_side { Hand::Left } else { Hand::Right };
            pleats.push(Pleat::new(top, low, Laying::OneWay { under }, [deep, 0.0]));
        }
    }
    let ring = Run::ring([front.waist.clone(), front.centre.clone(), front.inseam.clone(), front.hem.clone(), front.side.clone()]);
    let page = Piece { outline: ring.line.clone(), inner: front.inner.iter().map(|i| i.line.clone()).collect() };
    let hold = Point::new(front.centre.start().x - 1.0, front.seat());
    let made = lay(&page, &pleats, Some(hold), REACH).map_err(|e| match e {
        PleatError::Spread(SpreadError::Line(CutError::Crosses)) => {
            "A fold runs over the side seam: enter more at “First Fold from the End”".to_owned()
        }
        e => e.to_string(),
    })?;
    let from: Vec<Option<usize>> = made.from.iter().map(|s| ring.from.get(*s).copied().flatten()).collect();
    let laid = Run { line: made.outline, from };
    // The yoke closes the dart and hangs on the centre from the corner of the cut.
    let turn = dart.map(|_| closing(a, corner, b));
    let own = Run::ring([left.clone(), Run::straight([a, corner], None), edge.back(), beside.clone()]);
    // Where the ends of the side seam went.
    let went = |p: Point| {
        let on = |l: &Line| l.nearest(p).is_some_and(|n| n.distance < 1e-6);
        made.parts.iter().find(|(l, _)| on(l)).map_or(p, |(_, by)| *by * p)
    };
    let (low, top) = (went(front.side.start()), went(edge.start()));
    let mut now = front.clone();
    now.hem = laid.from_to(front.inseam.end(), low);
    now.side = laid.from_to(low, top);
    now.inner = made
        .inner
        .into_iter()
        .filter_map(|i| Some(crate::trousers::Inner { line: i.line, from: front.inner.get(i.from)?.from, divided: i.divided }))
        .collect();
    now.moved = made.parts.iter().map(|(l, by)| (l.turned(*by), *by)).collect();
    let part = if let Some(turn) = turn {
        let around = edge.back().then(beside.clone()).then(left.clone()).turned(turn);
        now.waist = laid.from_to(top, corner).then(around).then(right);
        now.moved.insert(0, (own.line.turned(turn), turn));
        None
    } else {
        now.waist = laid.from_to(top, front.centre.start());
        if crate::shape::crosses_itself(&own.line) {
            return Err("The yoke must be higher than the darts are long".into());
        }
        Some(cut_from(piece, before, "Passe vorne", own, 2))
    };
    if crate::shape::crosses_itself(&now.outline()) {
        return Err("The yoke would lie over the folds: make the folds less deep or the yoke lower".into());
    }
    let home = before.home();
    let mut c = change(w, piece, before, now);
    let mut lines: Vec<Drawn> = vec![];
    for p in made.pleats {
        lines.extend(p.marks.into_iter().map(|(_, line)| drawn(line, "Falte", Look::Fold)));
        lines.extend(p.arrows.into_iter().map(|line| drawn(line, "Faltenrichtung", Look::Arrow)));
        c.notches.extend(p.notches.into_iter().map(|p| home * p));
    }
    c.lines = on_leg(before, lines);
    Ok((c, [edge.length(), whole], part))
}

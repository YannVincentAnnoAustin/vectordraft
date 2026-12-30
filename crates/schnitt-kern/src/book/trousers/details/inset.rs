//! A side piece without a side seam, set into the leg along a curve, and a strip to trim a seam with.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::{Ask, BACK, FRONT, Field, Kind, Leg, Look, NARROW, Outcome, Part, Pick, Res, Run, SEAMS, Unit, Work};
use super::{across, change, clipped, cm, cut_from, drawn, kind, leg, line, said};
use crate::book::Change;
use crate::book::details::draw::{cut, stitch};
use crate::lay_on::run::{pulled, pulled_at_start};
use crate::shape::{Line, Node};

const DOWN: Vec2 = Vec2::new(0.0, 1.0);
/// How steeply the curve may run into the corner of the waist and the side, against the waist (degrees). It is the first
/// that keeps it clear of the darts.
const LEAN: [f64; 7] = [25.0, 35.0, 45.0, 55.0, 65.0, 75.0, 85.0];

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            SEAMS,
            "sideInset",
            "Side Piece Without a Side Seam",
            "A curve from the hem beside the crease up to the waist at the side cuts off both sides of the leg, and they are joined to one piece.",
            vec![FRONT, BACK],
            vec![Field::cm("beside", "Beside the Crease at the Hem", 1.5, 0.0, 8.0)],
        ),
        kind(
            SEAMS,
            "trimStrip",
            "Strip in a Seam",
            "A strip as long as the clicked seam, narrow and straight below and wider towards the top.",
            vec![Ask::one(Pick::Seam, "Seam the strip is sewn into")],
            vec![
                Field::cm("low", "Width Below", 3.0, 0.5, 20.0),
                Field::cm("high", "Width at the Top", 6.0, 0.5, 30.0),
                Field::cm("straight", "Even Width Up to", 45.0, 0.0, 120.0),
                Field::tick("double", "Cut Double", true),
                Field::tick("other", "Start from the Other End", false),
            ],
        ),
    ]
}

/// The side of one half of the leg, cut off along a curve: its parts above and below the knee, with the side seam upright.
struct Side {
    leg: Leg,
    /// The curve from the hem to the waist.
    curve: Run,
    /// Where the side seam touches the upright line above the knee, from the knee up.
    touch: f64,
    /// Above the knee: the side seam up from there and the curve down to the knee, laid on the upright line.
    seam: Run,
    upper: Run,
    /// Below: the curve down to the hem, and the hem to the side.
    lower: Run,
    hem: Run,
}

fn side(before: &Leg, beside: f64) -> Res<Side> {
    let mut leg = before.clone();
    let knee = leg.knee().ok_or_else(|| crate::trousers::TrouserError::NoKnee.to_string())?;
    let at_hem = across(&leg.hem, Point::new(-beside, 0.0), DOWN).ok_or(NARROW)?;
    let (inner, outer) = leg.hem.split(&at_hem);
    let k = Point::new(at_hem.p.x, knee);
    let top = leg.side.end();
    let bow = |lean: f64| {
        let into = (Affine::rotate(lean.to_radians()) * (-leg.waist.out()).to_point()).to_vec2();
        // It never comes nearer to the centre than it is at the knee.
        let reach = ((k.x - top.x) / (-into.x).max(1e-6)).min(0.4 * (k.y - top.y));
        (reach > 1.0).then(|| Run::curve(k, k - 0.55 * (k.y - top.y) * DOWN, top - reach * into, top, None))
    };
    let clear = |bow: &Run| !crate::shape::crosses_itself(&Run::ring([bow.clone(), leg.waist.clone(), leg.centre.clone(), leg.inseam.clone()]).line);
    let bow = LEAN.into_iter().filter_map(bow).find(clear);
    let bow = bow.ok_or("The curve runs into the dart: cut off a yoke first or choose another place at the hem")?;
    let curve = Run::straight([at_hem.p, k], None).then(bow);
    let s = leg.side.at_height(knee).ok_or(NARROW)?;
    let (low, high) = leg.side.split(&s);
    let on_axis = Affine::translate(-s.p.to_vec2());
    // The side seam touches the upright line at the knee and about at the crotch: above that no point of it lies beyond.
    let far = |p: Point| (p.x - s.p.x).atan2(s.p.y - p.y);
    let points = high.line.iter_segments().flat_map(|c| (1..=40).map(move |i| c.eval(f64::from(i) / 40.0)));
    let widest = points.filter(|p| p.y < leg.crotch().y).min_by(|a, b| far(*a).total_cmp(&far(*b))).ok_or(NARROW)?;
    let up = Affine::rotate(-far(widest)) * on_axis;
    let corner = low.start() - s.p;
    let down = Affine::rotate(corner.x.atan2(corner.y)) * on_axis;
    let (below, above) = curve.split_along(at_hem.p.distance(k));
    leg.hem = inner;
    leg.side = curve.clone();
    clipped(&mut leg);
    if crate::shape::crosses_itself(&leg.outline()) {
        return Err(NARROW.into());
    }
    Ok(Side {
        leg,
        curve,
        touch: -(up * widest).y,
        seam: high.turned(up),
        upper: above.back().turned(up),
        lower: below.back().turned(down),
        hem: outer.turned(down),
    })
}

/// `run` with its end or its start at `p`.
fn ending(run: &Run, p: Point) -> Run {
    Run { line: pulled(&run.line, p - run.end()), from: run.from.clone() }
}

fn starting(run: &Run, p: Point) -> Run {
    Run { line: pulled_at_start(&run.line, p - run.start()), from: run.from.clone() }
}

pub(super) fn inset(w: &Work<'_>) -> Res<Outcome> {
    let legs = [leg(w, 0).map_err(said)?, leg(w, 1).map_err(said)?];
    if legs[0].0 == legs[1].0 {
        return Err(crate::trousers::TrouserError::OnePiece.to_string());
    }
    let beside = w.get("beside");
    let [front, back] = [side(&legs[0].1, beside)?, side(&legs[1].1, beside)?];
    // Both side seams run up the same upright line to where the first of them leaves it.
    let tip = Point::new(0.0, -front.touch.max(back.touch));
    let foot = Point::new(0.0, 0.5 * (front.hem.end().y + back.hem.end().y));
    let mut long = vec![];
    let mut halves = vec![];
    let mut knees = vec![];
    for s in [&front, &back] {
        // The leg of the dart is no seam: it takes over none of the allowance the side seam had.
        let mut up = s.seam.split(&s.seam.at_height(tip.y).ok_or(NARROW)?).1;
        up.from.iter_mut().for_each(|f| *f = None);
        // At the knee the upper and the lower part lie over each other: the edge runs through the middle.
        let middle = s.upper.end().midpoint(s.lower.start());
        let edge = ending(&s.upper, middle).then(starting(&s.lower, middle));
        long.push([s.curve.length(), edge.length()]);
        knees.push(middle);
        halves.push(starting(&up, tip).then(edge).then(ending(&s.hem, foot)));
    }
    let [Some(right), Some(left)] = [halves.first(), halves.get(1)] else { return Err(NARROW.into()) };
    let mirror = Affine::scale_non_uniform(-1.0, 1.0);
    let mut left = left.turned(mirror).back();
    left.from.iter_mut().for_each(|f| *f = None);
    let ring = Run::ring([right.clone(), left]);
    if crate::shape::crosses_itself(&ring.line) {
        return Err(NARROW.into());
    }
    let (piece, was) = &legs[0];
    let mut p = cut_from(*piece, was, "Seitenteil ohne Seitennaht", ring, 2);
    let home = was.home();
    let marks = [knees.first().copied(), knees.get(1).map(|k| mirror * *k)];
    p.notches = marks.into_iter().flatten().map(|k| home * k).collect();
    p.lines = vec![drawn(line([tip, foot]).turned(home), "Lage der Seitennaht", Look::Help)];
    p.grain = Some((home * Point::new(0.0, 0.5 * foot.y), home * Point::new(0.0, 1.0) - home * Point::ORIGIN));
    let open = [&front, &back].map(|s| s.seam.end());
    let mut out = Outcome { parts: vec![p], ..Outcome::default() };
    for (s, (piece, was)) in [&front, &back].into_iter().zip(&legs) {
        let mut c: Change = change(w, *piece, was, s.leg.clone());
        c.notches = s.curve.line.nodes.get(1).map(|n| was.home() * n.p).into_iter().collect();
        out.changes.push(c);
    }
    let names = [
        ["Curved seam, front", "Side piece along it, front", "Stretch the side piece at the knee, front"],
        ["Curved seam, back", "Side piece along it, back", "Stretch the side piece at the knee, back"],
    ];
    for ([own, other], [a, b, c]) in long.iter().zip(names) {
        cm(&mut out, a, *own);
        cm(&mut out, b, *other);
        cm(&mut out, c, own - other);
    }
    cm(&mut out, "Dart at the top of the side piece", open[0].distance(mirror * open[1]));
    out.notes.push("Stretch the edges of the side piece at the knee with the iron before you sew it in");
    Ok(out)
}

pub(super) fn strip(w: &Work<'_>) -> Res<Outcome> {
    let (t, given, seam) = w.seam(0).ok_or(crate::book::details::draw::NO_SEAM)?;
    let long = seam.length;
    let (low, high) = (w.get("low"), w.get("high"));
    let straight = w.get("straight").min(0.75 * long);
    let mut nodes = vec![Node::corner((0.0, 0.0)), Node::corner((high, 0.0))];
    let from = long - straight;
    if (high - low).abs() > 0.01 {
        nodes = vec![
            Node::corner((0.0, 0.0)),
            Node::new((high, 0.0), (high, 0.0), (high, 0.45 * from)),
            Node::new((low, from), (low, 0.55 * from), (low, from)),
        ];
        if straight < 0.05 {
            nodes.pop();
            nodes.push(Node::new((low, long), (low, 0.55 * long), (low, long)));
        }
    }
    if straight > 0.05 || (high - low).abs() <= 0.01 {
        nodes.push(Node::corner((low, long)));
    }
    nodes.push(Node::corner((0.0, long)));
    let mut p = Part::new("Zierstreifen", Line { nodes, closed: true });
    p = cut(p, if w.on("double") { 4 } else { 2 }, DOWN);
    p.lines = vec![stitch(line([Point::ORIGIN, Point::new(0.0, long)]))];
    let mut out = Outcome { parts: vec![p], ..Outcome::default() };
    // The same place on the seam and on the strip.
    if straight > 0.05 {
        let outline = &given.piece.outline;
        let run = crate::measure::seams(outline).get(t.seam).map(|s| crate::lay_on::run::between(outline, s.from, s.to)).ok_or(NARROW)?;
        let up = given.up.unwrap_or(-DOWN);
        let ends = [crate::lay_on::run::start(&run), crate::lay_on::run::end(&run)];
        let starts_low = ((ends[1] - ends[0]).dot(up) > 0.0) != w.on("other");
        let mark = crate::lay_on::run::at(&run, if starts_low { straight } else { long - straight }).ok_or(NARROW)?;
        out.changes = vec![Change { piece: t.piece, notches: vec![mark], ..Change::default() }];
        if let Some(p) = out.parts.first_mut() {
            p.notches = vec![Point::new(0.0, from)];
        }
    }
    out.say("Seam on the piece", long, Unit::Cm);
    out.say("Edge of the strip that is sewn in", long, Unit::Cm);
    out.notes.push("The straight edge is sewn into the seam, the curved one stays free");
    Ok(out)
}

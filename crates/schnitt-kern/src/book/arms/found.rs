//! Front, back and sleeve, read from a click on the armhole or on the cap.

use kurbo::{ParamCurve, Point, Vec2};

use super::walk::{CURVE, Edge, SIDE, Shifted, Stretch, along, bulge, from_end, hollow, way};
use crate::book::{Given, Taken};
use crate::cut::Amount;
use crate::lay_on::run::{at, chain, end, long, start};
use crate::lay_on::{Body, Sleeve, SleeveHalf, WholeSleeve};
use crate::measure::{place_on, seams};
use crate::meet::hits;
use crate::shape::{Line, Piece, backwards};

const NO_ARMHOLE: &str = "Click the armhole: the curve between the shoulder and the side seam";
const NO_YOKE: &str = "Click the armhole of half a front or back; if its yoke is a piece of its own, lay the two together first";
const NO_CAP: &str = "Click the cap of the sleeve: the curve that is sewn into the armhole";
const ODD: &str = "The sleeve needs a cap, a hem and a seam on either side of them";
const WHOLE: &str = "Use half of this piece, from the centre to the side seam";
const STUCK: &str = "A dart lies in the armhole or in the shoulder: move it to the waist or to the side first";
const UPPER: &str = "This is the upper part of a sleeve with two seams: use a sleeve in one piece, for example from a blouse";
const HALVES: &str = "Click the caps of both halves of the sleeve";

/// The book sets the notch about here on the armhole, as a part of its length from the underarm.
pub const NOTCH: [f64; 2] = [0.32, 0.36];
/// Notches between these parts of the armhole can be the ones where the sleeve is set in.
const NOTCHES: [f64; 2] = [0.1, 0.62];
/// How far a notch of the sleeve may be from where the one of the armhole would be (cm).
const NEAR: f64 = 2.5;
/// How far the top of a sleeve may be from the highest place of its cap (cm along the cap).
const TOP: f64 = 3.0;

/// Where notches are taken from: none for those on the pieces, or a part of each armhole.
pub type Share = Option<[f64; 2]>;

/// Front or back.
pub struct BodyAt {
    /// The number of the piece, and its edge as it was given.
    pub number: usize,
    pub was: Line,
    pub piece: Piece,
    pub neck: Point,
    pub shoulder: Point,
    pub notch: Point,
    pub underarm: Point,
    pub hem: Point,
    /// The tip of a dart the armhole can be opened at.
    pub dart: Option<Point>,
    /// The darts that had to be moved out of the way, one after the other.
    pub shifts: Vec<Shifted>,
    /// The ends of the centre.
    pub centre: [Point; 2],
    /// How the grain lies.
    pub down: Vec2,
    pub armhole: f64,
    /// From the underarm to the notch.
    pub low: f64,
    pub on_piece: bool,
}

impl BodyAt {
    pub fn body(&self) -> Body<'_> {
        let Self { neck, shoulder, notch, underarm, hem, dart, .. } = *self;
        Body { piece: &self.piece, neck, shoulder, notch, underarm, hem, dart }
    }

    /// Where a place on the edge was on the piece as it was given.
    pub fn back(&self, p: Point) -> Point {
        self.shifts.iter().rev().fold(p, |p, s| s.back(p))
    }
}

/// Which way a dart in the armhole goes, in the order they are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Hem,
    Side,
    Centre,
}

struct Around {
    armhole: Stretch,
    shoulder: Stretch,
    neck: Stretch,
    side: Stretch,
    hem: Stretch,
    centre: Stretch,
}

fn around(e: &Edge, seam: usize) -> Result<Around, String> {
    let n = e.at.all.len();
    let armhole = e.whole(seam, CURVE);
    if n < 5 || armhole.seams().count() + 4 > n {
        return Err(NO_ARMHOLE.into());
    }
    let two = |after: bool| e.whole(armhole.beside(after), CURVE);
    // The next edge, past a dart with uneven legs, as the pocket of a tailored jacket has one in the side.
    let next = |s: Stretch, after: bool| {
        let past = |s: Stretch| {
            let step = |i: usize| if after { (i + 1) % n } else { (i + n - 1) % n };
            std::iter::successors(Some(s.beside(after)), |i| Some(step(*i))).take(n).find(|i| !e.at.is_leg(*i)).unwrap_or(s.beside(after))
        };
        let far = past(s);
        let on = e.whole(far, SIDE);
        if far != s.beside(after) && way(&e.run(s)).dot(way(&e.run(on))) > 0.9 { past(on) } else { far }
    };
    // The side and the hem are longer than the shoulder and the neckline.
    let reach = |after: bool| {
        let near = two(after);
        e.long(near) + e.long(e.whole(next(near, after), CURVE))
    };
    let after = reach(true) > reach(false);
    let side = e.whole(armhole.beside(after), SIDE);
    let shoulder = e.whole(armhole.beside(!after), CURVE);
    let (hem, neck) = (e.whole(next(side, after), CURVE), e.whole(next(shoulder, !after), CURVE));
    let centre = e.whole(neck.beside(!after), CURVE);
    // From a neckline the same way leads to the armhole, which is longer.
    if e.long(armhole) < 14.0 && e.long(neck) > 1.2 * e.long(armhole) {
        return Err(NO_ARMHOLE.into());
    }
    if side.has(armhole.first) || side == shoulder || hem == neck || shoulder.has(armhole.first) {
        return Err(NO_ARMHOLE.into());
    }
    // Below a yoke of its own a back has neither shoulder nor neckline, so the edge after "the neck" is the hem.
    if hem.has(centre.first) {
        return Err(NO_YOKE.into());
    }
    Ok(Around { armhole, shoulder, neck, side, hem, centre })
}

/// Is there a second armhole, as on a front that is not halved?
fn doubled(e: &Edge, a: &Around) -> bool {
    let own = e.long(a.armhole);
    (0..e.at.all.len()).filter(|i| !a.armhole.has(*i) && !e.at.is_leg(*i)).any(|i| {
        let s = e.whole(i, CURVE);
        (e.long(s) - own).abs() < 0.02 * own && bulge(&e.run(s), e.line) < -0.5
    })
}

/// The front (0) or the back (1) whose armhole was clicked. `turn` changes where a dart that is in the way
/// goes first.
pub fn body(taken: &Taken, given: &Given, which: usize, share: Share, turn: usize) -> Result<BodyAt, String> {
    let mut piece = given.piece.clone();
    let all = seams(&piece.outline);
    let seam = all.get(taken.seam).ok_or(NO_ARMHOLE)?;
    let mut click = place_on(&piece.outline, seam, 0.5 * seam.length);
    let mut shifts: Vec<Shifted> = vec![];
    for _ in 0..5 {
        let outline = piece.outline.clone();
        let e = Edge::of(&outline);
        let a = around(&e, e.at(click).ok_or(NO_ARMHOLE)?)?;
        let hole = e.run(a.armhole);
        if e.darts(a.armhole).is_empty() && bulge(&hole, &outline) > -0.05 * start(&hole).distance(end(&hole)) {
            return Err(NO_ARMHOLE.into());
        }
        if doubled(&e, &a) {
            return Err(WHOLE.into());
        }
        let hem = e.run(a.hem);
        let near = [a.armhole, a.shoulder, a.neck].into_iter().flat_map(|s| e.darts(s)).next();
        let Some(tip) = near else { return Ok(BodyAt { number: taken.piece, ..read(piece, &e, &a, given, shifts, which, share) }) };
        let ways = if which == 0 { [To::Hem, To::Side, To::Centre] } else { [To::Centre, To::Hem, To::Side] };
        let shift = (0..3).filter_map(|k| ways.get((k + turn) % 3)).find_map(|to| shifted(&piece, &e, &a, tip, *to, &hem)).ok_or(STUCK)?;
        click = shift.moved(click);
        piece = shift.piece.clone();
        shifts.push(shift);
    }
    Err(STUCK.into())
}

/// The dart at `tip` turned into another edge. The corner of centre and hem stays where it is.
fn shifted(piece: &Piece, e: &Edge, a: &Around, tip: Point, to: To, hem: &Line) -> Option<Shifted> {
    let (side, centre) = (e.run(a.side), e.run(a.centre));
    let corner = [start(&centre), end(&centre)].into_iter().min_by(|p, q| {
        let far = |p: &Point| hem.nearest(*p).map_or(f64::INFINITY, |n| n.distance);
        far(p).total_cmp(&far(q))
    })?;
    let down = down(e, a);
    let to = match to {
        To::Hem => {
            let ray = kurbo::Line::new(tip, tip + down * 300.0);
            let hit = |s: kurbo::CubicBez| hits(&s, ray).into_iter().map(move |h| s.eval(h.on_curve));
            hem.iter_segments().flat_map(hit).min_by(|p, q| p.distance(tip).total_cmp(&q.distance(tip)))?
        }
        To::Side => {
            let near = end_near(&e.run(a.armhole), &side);
            let side = from_end(side, near);
            at(&side, 0.25 * long(&side))?
        }
        To::Centre => centre.nearest(tip)?.p,
    };
    Shifted::of(piece, tip, to, corner, Amount::Percent(100.0))
}

/// The end of `line` that `other` touches.
fn end_near(line: &Line, other: &Line) -> Point {
    let far = |p: Point| start(other).distance(p).min(end(other).distance(p));
    if far(start(line)) < far(end(line)) { start(line) } else { end(line) }
}

/// Down along the centre, or along the side when that is no upright edge.
fn down(e: &Edge, a: &Around) -> Vec2 {
    let hole = e.run(a.armhole);
    let side = e.run(a.side);
    let side = way(&from_end(side.clone(), end_near(&hole, &side)));
    let centre = e.run(a.centre);
    let neck = e.run(a.neck);
    let centre = way(&from_end(centre.clone(), end_near(&neck, &centre)));
    if centre.dot(side) > 0.82 { centre } else { side }
}

fn read(piece: Piece, e: &Edge, a: &Around, given: &Given, shifts: Vec<Shifted>, which: usize, share: Share) -> BodyAt {
    let hole = e.run(a.armhole);
    let (side, shoulder) = (e.run(a.side), e.run(a.shoulder));
    let under = end_near(&hole, &side);
    let hole = from_end(hole, under);
    let armhole = long(&hole);
    let usual = NOTCH.get(which).copied().unwrap_or(0.35);
    let known = given.notches.iter().map(|p| shifts.iter().fold(*p, |p, s| s.moved(p)));
    let known = known.filter_map(|p| along(&hole, p)).map(|cm| cm / armhole).filter(|t| (NOTCHES[0]..NOTCHES[1]).contains(t));
    let known = known.min_by(|p, q| (p - usual).abs().total_cmp(&(q - usual).abs()));
    let part = match share {
        Some(s) => s.get(which).copied().unwrap_or(usual),
        None => known.unwrap_or(usual),
    };
    let notch = at(&hole, part * armhole).unwrap_or(under);
    let tips = crate::cut::dart_tips(&piece.outline);
    let dart = tips.into_iter().min_by(|p, q| p.distance(notch).total_cmp(&q.distance(notch)));
    BodyAt {
        number: 0,
        was: given.piece.outline.clone(),
        neck: end(&from_end(shoulder.clone(), end(&hole))),
        shoulder: end(&hole),
        notch,
        underarm: under,
        hem: end(&from_end(side.clone(), under)),
        dart,
        shifts,
        centre: [start(&e.run(a.centre)), end(&e.run(a.centre))],
        down: down(e, a),
        armhole,
        low: part * armhole,
        on_piece: known.is_some(),
        piece,
    }
}

/// Half a sleeve as its edge: along the cap from the underarm to the top, and the ends of its seams at the hem.
#[derive(Clone)]
pub struct HalfAt {
    pub piece: Piece,
    pub cap: Line,
    pub hem: Point,
    /// The lower end of the seam along the upper arm, when the sleeve is divided there.
    pub hem_top: Option<Point>,
    pub notch: Point,
}

/// The sleeve: its front half, then its back half. A whole one has the same piece twice.
pub struct SleeveAt {
    pub halves: [HalfAt; 2],
    /// The lower end of a line down the middle.
    pub middle: Option<Point>,
    /// The numbers of the pieces.
    pub pieces: [usize; 2],
}

impl SleeveAt {
    pub fn whole(&self) -> Option<WholeSleeve<'_>> {
        let [f, b] = &self.halves;
        (f.hem_top.is_none()).then(|| WholeSleeve {
            piece: &f.piece,
            top: end(&f.cap),
            notches: [f.notch, b.notch],
            underarms: [start(&f.cap), start(&b.cap)],
            hems: [f.hem, b.hem],
            middle: self.middle,
        })
    }

    pub fn sleeve(&self) -> Sleeve<'_> {
        if let Some(w) = self.whole() {
            return Sleeve::Whole(w);
        }
        let half = |h: &HalfAt| (end(&h.cap), h.hem_top.unwrap_or(h.hem), h.notch, start(&h.cap), h.hem);
        let of = |i: usize| {
            let h = &self.halves[i];
            let (top, hem, notch, underarm, hem_under) = half(h);
            SleeveHalf { piece: &h.piece, top, hem, notch, underarm, hem_under }
        };
        Sleeve::Halves([of(0), of(1)])
    }

    pub fn cap(&self) -> f64 {
        self.halves.iter().map(|h| long(&h.cap)).sum()
    }
}

/// The sleeve whose cap was clicked, or the caps of its two halves. `lows` is how long the armholes are from
/// the underarm to the notch; `swapped` when its front is at the back.
pub fn sleeve(clicks: &[(Taken, Given)], lows: Option<[f64; 2]>, share: Share, swapped: bool) -> Result<SleeveAt, String> {
    let (taken, given) = clicks.first().ok_or(NO_CAP)?;
    let other = clicks.iter().skip(1).find(|(t, _)| t.piece != taken.piece);
    let mut middle = None;
    let (mut halves, mut pieces, mut notches) = match other {
        Some((t, g)) => ([half(taken, given)?, half(t, g)?], [taken.piece, t.piece], [given.notches.clone(), g.notches.clone()]),
        None => {
            let (halves, at) = whole(taken, given)?;
            middle = at;
            (halves, [taken.piece; 2], [given.notches.clone(), given.notches.clone()])
        }
    };
    if back_first(&halves, &notches) != swapped {
        halves.reverse();
        pieces.reverse();
        notches.reverse();
    }
    for ((i, h), own) in halves.iter_mut().enumerate().zip(&notches) {
        let whole = long(&h.cap);
        let usual = share.and_then(|s| s.get(i).copied()).unwrap_or(NOTCH[i]) * whole;
        // The back has half a centimetre to spare below its notch.
        let wanted = lows.map_or(usual, |l| l[i] + if i == 1 { 0.5 } else { 0.0 });
        let near = own.iter().filter_map(|p| along(&h.cap, *p)).filter(|cm| (cm - wanted).abs() < if share.is_none() { NEAR } else { 0.0 });
        let cm = near.min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs())).unwrap_or(wanted);
        h.notch = at(&h.cap, cm).filter(|_| cm > 0.5 && cm < whole - 1.0).ok_or("The armhole and the cap of the sleeve do not go together")?;
    }
    Ok(SleeveAt { halves, middle, pieces })
}

/// Two notches beside each other mark the back; otherwise the front is the half that is more hollow.
fn back_first(halves: &[HalfAt; 2], notches: &[Vec<Point>; 2]) -> bool {
    let double = |i: usize| {
        let on: Vec<f64> = notches[i].iter().filter_map(|p| along(&halves[i].cap, *p)).collect();
        on.iter().enumerate().any(|(k, a)| on.iter().skip(k + 1).any(|b| (0.2..2.0).contains(&(a - b).abs())))
    };
    match (double(0), double(1)) {
        (true, false) => return true,
        (false, true) => return false,
        _ => {}
    }
    let depth = |h: &HalfAt| hollow(&h.cap, h.hem);
    depth(&halves[1]) > depth(&halves[0])
}

fn mark(taken: &Taken, given: &Given) -> Result<usize, String> {
    if taken.seam < seams(&given.piece.outline).len() { Ok(taken.seam) } else { Err(NO_CAP.into()) }
}

fn whole(taken: &Taken, given: &Given) -> Result<([HalfAt; 2], Option<Point>), String> {
    let outline = &given.piece.outline;
    let e = Edge::of(outline);
    let cap = e.whole(mark(taken, given)?, CURVE);
    if e.at.all.len() < 4 || cap.seams().count() + 3 > e.at.all.len() {
        return Err(NO_CAP.into());
    }
    if !e.darts(cap).is_empty() {
        return Err("A dart lies in the cap: close it or move it first".into());
    }
    let sides = [e.whole(cap.beside(false), SIDE), e.whole(cap.beside(true), SIDE)];
    if sides[0] == sides[1] || sides[0].has(cap.first) || sides[1].has(cap.first) {
        return Err(ODD.into());
    }
    let run = e.run(cap);
    let (a, b) = (start(&run), end(&run));
    let ends = [from_end(e.run(sides[0]), a), from_end(e.run(sides[1]), b)];
    let lean = |s: &Line, other: Point| way(s).dot((other - start(s)).normalize());
    // Of half a sleeve, the cap runs up to one of its seams.
    if (lean(&ends[0], b) - lean(&ends[1], a)).abs() > 0.6 {
        return Err(HALVES.into());
    }
    if bulge(&run, outline) < 1.0 {
        return Err(NO_CAP.into());
    }
    // The upper part of a sleeve with two seams reaches much farther down at its back than at its front.
    let down = (way(&ends[0]) + way(&ends[1])).normalize();
    if ((b - a).normalize().dot(down)).abs() > 0.25 {
        return Err(UPPER.into());
    }
    let hem = [end(&ends[0]), end(&ends[1])];
    let v = b - a;
    let high = |cm: &f64| at(&run, *cm).map_or(0.0, |p| (v.cross(p - a) / v.hypot()).abs());
    let all = long(&run);
    let highest = (0..=200).map(|k| all * f64::from(k) / 200.0).max_by(|p, q| high(p).total_cmp(&high(q))).unwrap_or(0.5 * all);
    // A line down the middle tells the top, then a notch, then the highest place.
    let middle = given.piece.inner.iter().filter(|l| !l.closed).filter_map(|l| {
        let one = |p: Point, q: Point| {
            let cm = along(&run, p)?;
            let low = outline.nearest(q).filter(|n| n.distance < 0.5)?.p;
            let far = |h: Point| low.distance(h) > 0.2 * hem[0].distance(hem[1]);
            ((cm - highest).abs() < TOP && far(hem[0]) && far(hem[1]) && along(&run, low).is_none()).then_some((cm, low))
        };
        one(start(l), end(l)).or_else(|| one(end(l), start(l)))
    });
    // The sleeve may show its folds, too.
    let middle = middle.min_by(|p, q| (p.0 - highest).abs().total_cmp(&(q.0 - highest).abs()));
    let known = given.notches.iter().filter_map(|p| along(&run, *p)).filter(|cm| (cm - highest).abs() < TOP);
    let known = known.min_by(|p, q| (p - highest).abs().total_cmp(&(q - highest).abs()));
    let top = middle.map(|m| m.0).or(known).unwrap_or(highest);
    let [first, last] = crate::lay_on::run::cut(&run, top).ok_or(NO_CAP)?;
    let one = |cap: Line, hem: Point| HalfAt { piece: given.piece.clone(), notch: start(&cap), cap, hem, hem_top: None };
    Ok(([one(first, hem[0]), one(backwards(&last), hem[1])], middle.map(|m| m.1)))
}

fn half(taken: &Taken, given: &Given) -> Result<HalfAt, String> {
    let e = Edge::of(&given.piece.outline);
    let cap = e.whole(mark(taken, given)?, CURVE);
    if e.at.all.len() < 4 || cap.seams().count() + 3 > e.at.all.len() || !e.darts(cap).is_empty() {
        return Err(NO_CAP.into());
    }
    let run = e.run(cap);
    let sides = [cap.beside(false), cap.beside(true)].map(|i| e.whole(i, SIDE));
    let lines = [from_end(e.run(sides[0]), start(&run)), from_end(e.run(sides[1]), end(&run))];
    // The top is where the seam goes back along the cap.
    let lean = |s: &Line, other: Point| way(s).dot((other - start(s)).normalize());
    let first_is_top = lean(&lines[0], end(&run)) > lean(&lines[1], start(&run));
    let (top, under) = if first_is_top { (0, 1) } else { (1, 0) };
    let cap = if first_is_top { backwards(&run) } else { run };
    let hem = end(&lines[under]);
    Ok(HalfAt { piece: given.piece.clone(), notch: start(&cap), cap, hem, hem_top: Some(end(&lines[top])) })
}

/// The cap in one line from the front to the back.
pub fn whole_cap(s: &SleeveAt) -> Line {
    let [f, b] = &s.halves;
    chain(&[&f.cap, &backwards(&b.cap)])
}

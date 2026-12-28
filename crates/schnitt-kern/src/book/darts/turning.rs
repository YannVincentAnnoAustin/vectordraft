//! Darts turned to other places one after the other: what moved, and what every edge was before.

use std::f64::consts::PI;

use kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen, Point, Vec2};

use super::super::clicks::within;
use super::super::{Change, Inner};
use super::shared::{Base, ONE_TIP, REACH, Res, centre, origins, said};
use crate::closed::{OpenDart, open_darts};
use crate::cut::{Cut, Side};
use crate::measure::length;
use crate::shape::{Line, Node, Piece, STRAIGHT, backwards, bend, inside};

/// One turn: the part within `region` moved by `by`, everything else by `rest`.
struct Step {
    region: BezPath,
    by: Affine,
    rest: Affine,
}

pub struct Turning {
    pub piece: Piece,
    /// The line of the clicked piece that each of the lines comes from, and whether it is a part of it.
    from: Vec<(usize, bool)>,
    steps: Vec<Step>,
    /// The outline before the first of them.
    was: Line,
    /// A place that stays.
    hold: Option<Point>,
}

impl Turning {
    pub fn new(base: &Base<'_>) -> Self {
        let inner = base.inner(&base.piece.outline);
        let piece = Piece { outline: base.piece.outline.clone(), inner: inner.iter().map(|i| i.line.clone()).collect() };
        Self {
            from: inner.iter().map(|i| (i.from, i.divided)).collect(),
            hold: centre(&piece.outline).map(|(p, _)| p),
            was: piece.outline.clone(),
            piece,
            steps: vec![],
        }
    }

    /// A piece whose lines are its own.
    pub fn of(piece: Piece, hold: Option<Point>) -> Self {
        Self { from: (0..piece.inner.len()).map(|i| (i, false)).collect(), hold, was: piece.outline.clone(), piece, steps: vec![] }
    }

    /// Close `share` (0 to 1) of `dart` and open the piece along `line` instead, which runs from the edge to the
    /// dart's tip. Returns the new dart, and what is left of the old one.
    pub fn open(&mut self, dart: &OpenDart, line: &Line, share: f64) -> Res<(OpenDart, Option<OpenDart>)> {
        let cut = Cut::plan_along(&self.piece, line, REACH).map_err(said)?;
        let near = |side: Side| {
            let at = |e: &Point| cut.region(side).segments().any(|s| s.start().distance(*e) < 1e-5 || s.end().distance(*e) < 1e-5);
            dart.ends.iter().any(at)
        };
        let fits = |side: &Side| near(*side) && cut.dart(*side).is_some_and(|d| (d.angle.abs() - dart.angle).abs() < 1e-6);
        let holds = |side: &Side| self.hold.is_some_and(|p| cut.contains(*side, p));
        let mut sides: Vec<Side> = [cut.smaller(), cut.smaller().other()].into_iter().filter(fits).collect();
        sides.sort_by_key(holds);
        let side = *sides.first().ok_or("This dart can't be turned there: another dart lies between")?;
        let angle = cut.dart(side).map_or(0.0, |d| d.angle) * share;
        let made = cut.turn(side, angle);
        let (by, rest) = if holds(&side) { (Affine::IDENTITY, made.by.inverse()) } else { (made.by, Affine::IDENTITY) };
        self.steps.push(Step { region: cut.region(side).clone(), by, rest });
        self.piece.outline = made.outline.turned(rest);
        let mut inner = vec![];
        let mut from = vec![];
        for i in made.inner {
            if let Some((k, divided)) = i.from.and_then(|k| self.from.get(k)) {
                from.push((*k, *divided || i.divided));
                inner.push(i.line.turned(rest));
            }
        }
        (self.piece.inner, self.from) = (inner, from);
        let all = open_darts(&self.piece.outline);
        let find = |ends: &[Point], angle: f64| {
            let goes = |p: Point| ends.iter().any(|e| (by * *e).distance(p) < 1e-5 || (rest * *e).distance(p) < 1e-5);
            all.iter().find(|d| d.tip.distance(dart.tip) < ONE_TIP && (d.angle - angle).abs() < 1e-6 && d.ends.iter().all(|e| goes(*e))).copied()
        };
        // A corner in the line is no end of the dart.
        let corners: Vec<Point> = line.nodes.iter().map(|n| n.p).chain([cut.start()]).collect();
        let new = find(&corners, dart.angle * share).ok_or(super::super::NO_ROOM)?;
        let mut ends = [by * cut.start(), rest * cut.start()];
        if (ends[0] - new.tip).cross(ends[1] - new.tip) * (new.ends[0] - new.tip).cross(new.ends[1] - new.tip) < 0.0 {
            ends.swap(0, 1);
        }
        let new = OpenDart { ends, ..new };
        Ok((new, find(&dart.ends, dart.angle * (1.0 - share))))
    }

    /// Where the place `p` on the piece as it was is now.
    pub fn go(&self, p: Point) -> Point {
        self.motion_at(p) * p
    }

    /// How the part of the piece moved that the place `p` was on.
    pub fn motion_at(&self, p: Point) -> Affine {
        // A little within the edge there is no doubt which part it is on.
        let area = self.was.to_path();
        let mut around = (0..16).map(|k| p + Vec2::from_angle(f64::from(k) * PI / 8.0) * 0.02);
        let near = around.find(|q| inside(&area, *q)).unwrap_or(p);
        self.steps.iter().fold(Affine::IDENTITY, |all, s| if inside(&s.region, all * near) { s.by * all } else { s.rest * all })
    }

    /// Where a place of the piece as it is now can have been.
    pub fn back(&self, p: Point) -> Vec<Point> {
        let mut all = vec![p];
        for s in self.steps.iter().rev() {
            all = all.iter().flat_map(|p| [s.rest.inverse() * *p, s.by.inverse() * *p]).collect();
        }
        all
    }

    /// The parts between the darts at `tip`, where they are now, and how they came there.
    fn moved(&self, tip: Point) -> Vec<(Line, Affine)> {
        let mut line = self.piece.outline.clone();
        let Some(first) = line.nodes.iter().position(|n| n.p.distance(tip) < 1e-6) else { return vec![] };
        line.start_at(first);
        let mut at: Vec<usize> = line.nodes.iter().enumerate().filter(|(_, n)| n.p.distance(tip) < 1e-6).map(|(i, _)| i).collect();
        // Over a dart that is closed now lie two parts that moved differently.
        let old: Vec<Point> = open_darts(&self.was).into_iter().filter(|d| d.tip.distance(tip) < ONE_TIP).flat_map(|d| d.ends).collect();
        let shut = |i: &usize| {
            let was = line.nodes.get(*i).map(|n| self.back(n.p)).unwrap_or_default();
            old.chunks(2).any(|e| e.iter().all(|e| was.iter().any(|p| p.distance(*e) < 1e-3)))
        };
        let more: Vec<usize> = (0..line.nodes.len()).filter(shut).collect();
        at.extend(more.iter().filter(|i| !at.contains(i)).copied().collect::<Vec<_>>());
        at.sort_unstable();
        at.push(line.nodes.len());
        let part = |w: &[usize]| {
            let mut nodes = line.nodes.get(*w.first()?..*w.last()?)?.to_vec();
            if let Some(end) = line.nodes.get(*w.last()?).filter(|n| n.p.distance(tip) > 1e-6) {
                nodes.push(end.without_out());
            }
            if nodes.first()?.p.distance(tip) > 1e-6 {
                nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
                nodes.push(Node::corner(tip));
            }
            let part = Line { nodes, closed: true };
            let mut q = within(&part);
            let mut by = Affine::IDENTITY;
            for s in self.steps.iter().rev() {
                let was = s.by.inverse() * q;
                let step = if inside(&s.region, was) { s.by } else { s.rest };
                q = step.inverse() * q;
                by *= step;
            }
            Some((part, by))
        };
        at.windows(2).filter_map(part).filter(|(_, by)| *by != Affine::IDENTITY).collect()
    }

    /// The change of the clicked piece, with these darts of it ended earlier, by their lengths.
    pub fn change(&self, base: &Base<'_>, tip: Point, short: &[(OpenDart, f64)]) -> Res<(Change, Vec<OpenDart>)> {
        let (outline, short) = shortened(&self.piece.outline, short)?;
        let change = Change {
            piece: base.index,
            segments: origins(&outline, &base.given.piece.outline, &|p| self.back(p)),
            inner: Some(
                self.piece
                    .inner
                    .iter()
                    .zip(&self.from)
                    .map(|(l, (from, divided))| Inner { line: l.clone(), from: *from, divided: *divided })
                    .collect(),
            ),
            moved: self.moved(tip),
            outline: Some(outline),
            ..Change::default()
        };
        Ok((change, short))
    }
}

/// `outline` with each of these darts ended earlier, and the darts as they are then.
pub fn shortened(outline: &Line, short: &[(OpenDart, f64)]) -> Res<(Line, Vec<OpenDart>)> {
    let mut out = outline.clone();
    let mut darts = vec![];
    for (d, by) in short {
        let mut tip = d.tip;
        if *by > 0.0 {
            (out, tip) = shorter(&out, d, *by).ok_or("The dart is too short for that")?;
        }
        darts.push(OpenDart { tip, ..*d });
    }
    Ok((out, darts))
}

/// Where the legs of `d` are in the outline: its first end, the tip and the other end, as far on as needed.
fn run(outline: &Line, d: &OpenDart) -> Option<[usize; 3]> {
    let n = outline.nodes.len();
    let at = |k: usize| outline.nodes.get(k % n).map(|k| k.p);
    let all = (0..n).filter(|i| at(*i).is_some_and(|p| p.distance(d.tip) < 1e-5)).filter_map(|i| {
        let near = |k: &usize, p: Point| at(*k).is_some_and(|q| q.distance(p) < 1e-5);
        let from = (1..=n.min(40)).map(|k| i + n - k).find(|k| near(k, d.ends[0]))?;
        let to = (1..=n.min(40)).map(|k| i + n + k).find(|k| near(k, d.ends[1]))?;
        Some([from, i + n, to])
    });
    // Several darts may have the tip: the way there and back is the shortest at its own.
    all.min_by_key(|r| r[2] - r[0])
}

/// Both legs of `d`, from the edge to its tip.
fn legs(outline: &Line, d: &OpenDart) -> Option<[Line; 2]> {
    let [a, b, c] = run(outline, d)?;
    let n = outline.nodes.len();
    let part = |r: std::ops::RangeInclusive<usize>| {
        let mut nodes: Vec<Node> = r.filter_map(|k| outline.nodes.get(k % n).copied()).collect();
        nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
        nodes.last_mut().into_iter().for_each(|n| *n = n.without_out());
        Line { nodes, closed: false }
    };
    Some([part(a..=b), backwards(&part(b..=c))])
}

/// The length of the edge without the legs of its darts. `known` are darts whose legs have corners.
pub fn bare(outline: &Line, known: &[OpenDart]) -> f64 {
    let on = |d: &OpenDart, known: &OpenDart| {
        let legs = legs(outline, known).into_iter().flatten().flat_map(|l| l.nodes).collect::<Vec<_>>();
        d.tip.distance(known.tip) < 1e-6 && d.ends.iter().all(|e| legs.iter().any(|n| n.p.distance(*e) < 1e-5))
    };
    let all = open_darts(outline).into_iter().filter(|d| !known.iter().any(|k| on(d, k)));
    let all: Vec<OpenDart> = all.chain(known.iter().copied()).collect();
    let legs: f64 = all.iter().filter_map(|d| legs(outline, d)).flatten().map(|l| length(&l)).sum();
    length(outline) - legs
}

pub fn leg_lengths(outline: &Line, d: &OpenDart) -> [f64; 2] {
    legs(outline, d).map_or([0.0; 2], |l| l.map(|l| length(&l)))
}

/// The place `cm` along an open line, and the line up to it.
fn upto(line: &Line, cm: f64) -> Option<(Point, Line)> {
    let mut left = cm;
    for (i, s) in line.iter_segments().enumerate() {
        let long = s.arclen(1e-9);
        if left <= long || i + 1 == line.segments() {
            let mut out = line.clone();
            let k = out.insert(i, s.inv_arclen(left.clamp(0.0, long), 1e-9))?;
            out.nodes.truncate(k + 1);
            return Some((out.nodes.last()?.p, out));
        }
        left -= long;
    }
    None
}

/// End `d` earlier by `by`. Curved legs keep their course up to there and stay equally long.
fn shorter(outline: &Line, d: &OpenDart, by: f64) -> Option<(Line, Point)> {
    let both = legs(outline, d)?;
    let long = length(&both[0]).min(length(&both[1]));
    if long < 3.0 * by {
        return None;
    }
    let (a, b) = (upto(&both[0], long - by)?.0, upto(&both[1], long - by)?.0);
    let across = if a.distance(b) < 1e-9 { return None } else { (b - a).normalize() };
    let straight = |l: &Line| l.segments() == 1 && l.iter_segments().all(|s| bend(&s) < STRAIGHT);
    let made = |tip: Point| {
        both.each_ref().map(|l| {
            let mut out = if straight(l) {
                Line { nodes: l.nodes.first().copied().into_iter().collect(), closed: false }
            } else {
                upto(l, long - 2.0 * by).map(|u| u.1).unwrap_or_default()
            };
            let last = out.nodes.len().saturating_sub(1);
            let ahead = crate::measure::directions(&out, last).0.filter(|_| !straight(l));
            if let Some(n) = out.nodes.last_mut() {
                n.h_out = ahead.map_or(n.p, |v| n.p + v * 0.4 * n.p.distance(tip));
            }
            out.nodes.push(Node::corner(tip));
            out
        })
    };
    let at = |x: f64| a.midpoint(b) + across * x;
    let off = |x: f64| {
        let [l, r] = made(at(x));
        length(&l) - length(&r)
    };
    let (mut lo, mut hi) = (-by, by);
    if off(lo) > 0.0 || off(hi) < 0.0 {
        return None;
    }
    for _ in 0..50 {
        let x = 0.5 * (lo + hi);
        if off(x) > 0.0 { hi = x } else { lo = x }
    }
    let tip = at(0.5 * (lo + hi));
    let [l, r] = made(tip);
    let [from, _, to] = run(outline, d)?;
    let n = outline.nodes.len();
    let (from, to) = (from % n, to % n);
    let mut out = outline.clone();
    out.start_at(to);
    let keep = (from + n - to) % n;
    let mut nodes: Vec<Node> = out.nodes.get(..=keep)?.to_vec();
    nodes.last_mut()?.h_out = l.nodes.first()?.h_out;
    nodes.extend(l.nodes.iter().skip(1));
    let back = backwards(&r);
    nodes.last_mut()?.h_out = back.nodes.first()?.h_out;
    let last = back.nodes.len().checked_sub(1)?;
    nodes.extend(back.nodes.get(1..last)?);
    nodes.first_mut()?.h_in = back.nodes.last()?.h_in;
    Some((Line { nodes, closed: true }, tip))
}

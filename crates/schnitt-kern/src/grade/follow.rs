//! Collars, bands, cuffs and yokes: pieces that go along with the seams they are sewn to. Those are found by
//! their length.

use super::anatomy::{Anatomy, at, long};
use super::find::{Around, EQUAL, Lines, Tube};
use super::roles::{On, Roles, level, total};
use super::{Class, copy::Copied};

/// A collar or a band may be this much longer than its seam, for the overlap, or this much shorter (cm).
const OVERLAP: f64 = 4.5;
const SHORTER: f64 = 1.0;
/// The back's shoulder may be eased onto the front's by this much (cm).
const EASED: f64 = 0.8;
/// A single seam must be as long as this exactly: many lengths are nearly alike by chance (cm).
const EXACT: f64 = 0.015;
/// Shorter seams say nothing (cm).
const SHORT: f64 = 5.0;

/// A yoke: sewn below to the top of a piece, and at the shoulder to another one.
#[derive(Clone, Debug)]
pub(super) struct Yoke {
    pub piece: usize,
    pub main: Vec<usize>,
    /// The seam it is sewn to, and that seam's number among the edges of its piece.
    pub on: On,
    pub edge: usize,
    pub shoulder: Vec<usize>,
    pub armhole: Option<Vec<usize>>,
}

/// Another piece that follows a seam.
#[derive(Clone, Debug)]
pub(super) struct Strip {
    pub piece: usize,
    pub main: Vec<usize>,
    /// The seams it is sewn to, each so many times.
    pub on: Vec<(f64, usize, Vec<usize>)>,
}

pub(super) fn yokes(l: &Lines<'_>, classes: &[Class], said: &[Option<Class>], copies: &[Option<Copied>]) -> Vec<Yoke> {
    let n = l.lines.len();
    let high = |i: usize| {
        let y = || l.lines[i].nodes.iter().map(|p| p.p.y);
        y().fold(f64::MIN, f64::max) - y().fold(f64::MAX, f64::min)
    };
    let edge = |i: usize, e: usize| long(&l.lines[i], &l.parts[i].edges[e].segs);
    let mut out = vec![];
    for i in (0..n).filter(|i| said[*i].is_none() && copies[*i].is_none() && classes[*i] != Class::Sleeve && high(*i) < 25.0) {
        let count = l.parts[i].edges.len();
        let mut order: Vec<usize> = (0..count).filter(|m| edge(i, *m) > 8.0).collect();
        if l.parts[i].keen {
            order.sort_by(|a, b| edge(i, *b).total_cmp(&edge(i, *a)));
        }
        let below = order.into_iter().find_map(|m| {
            let tops = (0..n)
                .filter(|k| *k != i && classes[*k] == Class::Body && high(*k) > high(i))
                .flat_map(|k| l.parts[k].top.iter().map(move |e| (k, *e)));
            tops.into_iter().find(|(k, e)| (edge(*k, *e) - edge(i, m)).abs() < EQUAL).map(|on| (m, on))
        });
        let Some((m, (k, e))) = below else { continue };
        let others = || (0..n).filter(|o| *o != i && *o != k).flat_map(|o| (0..l.parts[o].edges.len()).map(move |e| (o, e)));
        let meets = |s: &usize| {
            *s != m && edge(i, *s) > SHORT && level(l, i, *s) && others().any(|(o, e)| level(l, o, e) && (edge(o, e) - edge(i, *s)).abs() < EASED)
        };
        let Some(s) = (0..count).find(meets) else { continue };
        // Between the two lies the armhole.
        let armhole = [(m + 1) % count, (m + count - 1) % count].into_iter().find(|a| (a + 1) % count == s || (a + count - 1) % count == s);
        let segs = |e: usize| l.parts[i].edges[e].segs.clone();
        out.push(Yoke { piece: i, main: segs(m), on: (k, l.parts[k].edges[e].segs.clone()), edge: e, shoulder: segs(s), armhole: armhole.map(segs) });
    }
    out
}

/// Seams that a collar, a band or a cuff may be sewn to: all necks, all waists, the hems and so on.
fn places(l: &Lines<'_>, tubes: &[Tube], roles: &Roles, yokes: &[Yoke], whole: bool) -> Vec<Vec<On>> {
    let edges =
        |t: &Tube, list: fn(&Anatomy) -> &[usize]| -> Vec<On> { t.pieces.iter().map(|i| (*i, l.parts[*i].segs(list(&l.parts[*i])))).collect() };
    let mut necks = roles.necks.clone();
    for y in yokes {
        let part = &l.parts[y.piece];
        let own = |segs: &Vec<usize>| *segs == y.shoulder || *segs == y.main || y.armhole.as_ref() == Some(segs);
        let n = part.edges.len();
        let after = |e: usize| [(e + 1) % n, (e + n - 1) % n].iter().any(|k| part.edges[*k].segs == y.shoulder);
        necks.extend((0..n).filter(|e| after(*e) && !own(&part.edges[*e].segs)).map(|e| (y.piece, part.edges[e].segs.clone())));
    }
    let mut out = vec![necks];
    for t in tubes {
        out.push(edges(t, |a| &a.hem));
        match t.shape {
            Around::Skirt | Around::Bustier => out.push(edges(t, |a| &a.top)),
            Around::Leg => out.push(t.pieces.iter().map(|i| (*i, waist_of(l, t, *i))).collect()),
            Around::Bodice | Around::Sleeve => {}
        }
    }
    let armholes: Vec<On> = roles.armholes.iter().cloned().chain(yokes.iter().filter_map(|y| Some((y.piece, y.armhole.clone()?)))).collect();
    if !whole {
        out.push(armholes);
    }
    out.retain(|p| total(l, p) > SHORT);
    out
}

/// The waist seam of a part of trousers: from its outer side as far as it runs level.
pub(super) fn waist_of(l: &Lines<'_>, tube: &Tube, i: usize) -> Vec<usize> {
    use super::anatomy::Hand;
    let part = &l.parts[i];
    let left_low = tube.under.iter().any(|(s, _)| *s == (i, Hand::Left));
    let order: Vec<usize> = if left_low { part.top.iter().rev().copied().collect() } else { part.top.clone() };
    let flat = |e: &&usize| {
        let edge = &part.edges[**e];
        let v = at(&l.lines[i], edge.to) - at(&l.lines[i], edge.from);
        v.y.abs() < v.x.abs()
    };
    let run: Vec<usize> = order.iter().take_while(flat).copied().collect();
    part.segs(&run)
}

/// What every one of `strips` is sewn to, the surest first; those left over follow nothing.
pub(super) fn strips(l: &Lines<'_>, strips: &[usize], tubes: &[Tube], roles: &Roles, yokes: &[Yoke], whole: bool) -> Vec<Strip> {
    let groups = places(l, tubes, roles, yokes, whole);
    // A single seam counts, too, unless it is sewn to another piece already.
    // One of several, such as the waist of the front, only does so when there is a strip for each of them.
    let fits = |i: usize, on: &On| {
        let long_on = long(&l.lines[on.0], &on.1);
        l.parts[i].edges.iter().any(|e| (long(&l.lines[i], &e.segs) - long_on).abs() < EXACT)
    };
    let covered = |g: &&Vec<On>| {
        let mut free: Vec<usize> = strips.to_vec();
        g.iter().all(|on| free.iter().position(|i| fits(*i, on)).map(|k| free.remove(k)).is_some())
    };
    let mut single: Vec<On> = groups.iter().filter(covered).flatten().cloned().collect();
    let mut left: Vec<usize> = strips.to_vec();
    let mut out: Vec<Strip> = vec![];
    while !left.is_empty() {
        let mut best: Option<(f64, Strip)> = None;
        for i in &left {
            let part = &l.parts[*i];
            let mut runs: Vec<Vec<usize>> = part.edges.iter().map(|e| e.segs.clone()).collect();
            runs.extend([&part.top, &part.hem].into_iter().filter(|r| r.len() > 1).map(|r| part.segs(r)));
            let longest = part.edges.iter().map(|e| long(&l.lines[*i], &e.segs)).fold(0.0, f64::max);
            for run in runs {
                let own = long(&l.lines[*i], &run);
                if own < SHORT || own < 0.55 * longest {
                    continue;
                }
                let mut offer = |cost: f64, on: Vec<(f64, usize, Vec<usize>)>| {
                    if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                        best = Some((cost, Strip { piece: *i, main: run.clone(), on }));
                    }
                };
                for g in &groups {
                    for times in [1.0, 2.0].into_iter().take(if whole { 1 } else { 2 }) {
                        let more = own - times * total(l, g);
                        if (-SHORTER..OVERLAP).contains(&more) {
                            let cost = if more.abs() < EQUAL { more.abs() } else { 0.5 + if more > 0.0 { 0.3 * more } else { -more } };
                            offer(cost, g.iter().map(|(k, s)| (times, *k, s.clone())).collect());
                        }
                    }
                }
                for (k, s) in &single {
                    let off = (own - long(&l.lines[*k], s)).abs();
                    if off < EXACT {
                        offer(0.1 + off, vec![(1.0, *k, s.clone())]);
                    }
                }
            }
        }
        let Some((_, strip)) = best else { break };
        left.retain(|i| *i != strip.piece);
        let free = l.parts[strip.piece].edges.iter().filter(|e| e.segs.iter().all(|s| !strip.main.contains(s)));
        single.extend(free.map(|e| (strip.piece, e.segs.clone())));
        out.push(strip);
    }
    out
}

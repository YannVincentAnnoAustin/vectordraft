//! Half a front or back of a jacket, a waistcoat or a shirt: the seams beside the armhole may be cut by the slit of
//! a pocket, the hem may have a dart or a point, and the neck may be deep. Told from its armhole.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res};
use crate::book::shape::torso::{NO_WAIST, Read, Role, Torso};
use crate::book::{Given, NO_ROOM, Taken, Work};
use crate::lay_on::run::{between, end, far_along, long, start};
use crate::measure::{Seam, place_on, seams};
use crate::over::{Seams, over};
use crate::shape::{Line, SAME, backwards};

pub const HALF: &str = "Use half a front or back, from the centre to the side, with a neck, a shoulder, an armhole, a side seam and a hem";
const PIECE: &str = "Click a seam of a closed piece";
/// The centre leaves the way down by no more than this (the sine).
const UPRIGHT: f64 = 0.27;
/// A shoulder falls no more steeply than this (the sine): what does is a side seam seen upside down.
const STEEP: f64 = 0.8;
/// A seam this close to a line of the page is meant to follow it (the cosine).
const SQUARE: f64 = 0.985;
/// A piece without a grain whose long seams run down the page most likely lies upright on it.
const SURER: f64 = 1.0;
/// The shortest armhole and the shortest centre (cm).
const LEAST: f64 = 8.0;

/// The piece of the click for ask `i`, which was on its part `role`.
pub fn half<'a>(w: &Work<'a>, i: usize, role: Role) -> Res<Torso<'a>> {
    let (t, given) = w.taken(i).ok_or(NO_ROOM)?;
    at(w, t, given, Some(role))
}

/// The piece of the click `t`, which was on its part `role` if one is named.
pub fn at<'a>(w: &Work<'a>, t: &Taken, given: &Given, role: Option<Role>) -> Res<Torso<'a>> {
    let place = seam_of(t, given).map_or(t.at, |s| place_on(&given.piece.outline, &s, 0.5 * s.length));
    let hint = role.map(|r| (r, place));
    if !given.piece.outline.closed {
        return Err(PIECE.into());
    }
    let base = Base::new(w, t.piece, &[])?;
    let read = read(&base.piece.outline, given.up, hint);
    match read {
        Some(read) => Ok(Torso::found(base, read)),
        None => Torso::read(base, hint).map_err(|_| role.map_or(HALF, asked).into()),
    }
}

fn asked(role: Role) -> &'static str {
    match role {
        Role::Armhole => "Click the armhole of half a front or back; if its yoke is a piece of its own, lay the two together first",
        Role::Neck => "Click the neck of half a front or back",
        Role::Shoulder => "Click the shoulder of half a front or back; if its yoke is a piece of its own, lay the two together first",
        Role::Centre => "Click the centre of half a front or back",
        Role::Side => "Click the side seam of half a front or back",
        Role::Hem => "Click the hem of half a front or back",
    }
}

fn read(outline: &Line, up: Option<Vec2>, hint: Option<(Role, Point)>) -> Option<Read> {
    let up = up.filter(|u| u.hypot() > SAME && u.is_finite());
    let down = -up.unwrap_or(Vec2::new(0.0, -1.0)).normalize();
    let first = best(outline, down, hint);
    if up.is_some() && first.is_some() {
        return first.map(|r| r.1);
    }
    // Without a grain a piece that lies aslant is as upright as its longest straight seams, and it may be turned by quarters.
    let plain = |s: &Seam| s.length > 25.0 && s.start.distance(s.end) > 0.98 * s.length;
    let mut along: Vec<_> = seams(outline).into_iter().filter(|s| up.is_none() && plain(s)).collect();
    along.sort_by(|a, b| b.length.total_cmp(&a.length));
    let square = |v: Vec2| [Vec2::new(v.x.signum(), 0.0), Vec2::new(0.0, v.y.signum())].into_iter().find(|q| q.dot(v) > SQUARE).unwrap_or(v);
    let long: Vec<Vec2> = along.iter().take(4).map(|s| square((s.end - s.start).normalize())).collect();
    let sure = if long.iter().any(|v| v.dot(down).abs() > SQUARE) { SURER } else { 0.0 };
    let first = first.map(|(score, r)| (score + sure, r));
    let long = long.into_iter().flat_map(|v| [v, -v]);
    let all = first.into_iter().chain(long.filter_map(|down| best(outline, down, hint)));
    all.reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|r| r.1)
}

/// The best way to read the outline when this is the way down, and how sure that is.
fn best(outline: &Line, down: Vec2, hint: Option<(Role, Point)>) -> Option<(f64, Read)> {
    let mut best: Option<(f64, Read)> = None;
    for turned in [false, true] {
        let line = if turned { backwards(outline) } else { outline.clone() };
        // Seen so that the outline runs from x to y.
        let out = Vec2::new(down.y, -down.x) * if line.signed_area() < 0.0 { -1.0 } else { 1.0 };
        let to = Affine::new([out.x, down.x, out.y, down.y, 0.0, 0.0]);
        let line = line.turned(to);
        let at = Seams::of(&line);
        for i in (0..at.all.len()).filter(|i| !at.is_leg(*i)) {
            let Some((score, ends)) = parts(&line, &at, i, hint.map(|(r, p)| (r, to * p))) else { continue };
            if best.as_ref().is_some_and(|b| b.0 >= score) {
                continue;
            }
            // From the top of the centre on, which is the origin.
            let (n, first) = (line.nodes.len(), ends[0]);
            let mut whole = line.clone();
            whole.start_at(first);
            let top = -start(&whole).to_vec2();
            let ends = ends.map(|k| (k + n - first) % n);
            best = Some((score, (whole.turned(Affine::translate(top)), ends, Affine::translate(top) * to, turned)));
        }
    }
    best
}

/// Where the six parts begin when seam `i` is the armhole, and how sure that is.
fn parts(line: &Line, at: &Seams, i: usize, hint: Option<(Role, Point)>) -> Option<(f64, [usize; 6])> {
    let n = at.all.len();
    let own = at.all.get(i)?;
    let (top, under) = (own.start, own.end);
    if under.y - top.y < LEAST {
        return None;
    }
    // The shoulder ends here, beyond its darts it begins.
    let mut last = (i + n - 1) % n;
    if at.is_leg(last) {
        last = at.beyond(i, false)?.1;
    }
    let first = over(line, last).and_then(|o| o.seams.first().copied()).unwrap_or(last);
    let tip = at.all.get(first)?;
    let wide = top - tip.start;
    if !(2.0..32.0).contains(&wide.x) || wide.y < -1.0 || wide.normalize().y > STEEP {
        return None;
    }
    // The armhole is hollow.
    let hole = between(line, own.from, own.to);
    let looks = hole.iter_segments().flat_map(|s| [s.p0, s.eval(0.5)]);
    let hollow = looks.map(|p| (under - top).cross(p - top) / (under - top).hypot()).fold(0.0, f64::max);
    if under.x < tip.start.x || hollow < 0.2 {
        return None;
    }
    // Side, hem, centre and neck follow: their corners are the outermost ones.
    let rest: Vec<usize> = (1..n).map(|k| (i + k) % n).take_while(|k| *k != first).collect();
    let corner = |k: &usize| at.all.get(*k).map(|s| s.end);
    let far = |all: &[usize], way: Vec2| -> Option<usize> {
        let deep = |k: &usize| corner(k).map_or(f64::MIN, |p| p.to_vec2().dot(way));
        (0..all.len()).max_by(|a, b| all.get(*a).map_or(f64::MIN, deep).total_cmp(&all.get(*b).map_or(f64::MIN, deep)))
    };
    let side = far(&rest, Vec2::new(1.0, 1.0))?;
    let more = rest.get(side + 1..)?;
    let hem = far(more, Vec2::new(-1.0, 1.0))?;
    let (low, foot) = (corner(rest.get(side)?)?, corner(more.get(hem)?)?);
    let up = more.get(hem + 1..)?;
    if low.y - under.y < 2.0 || low.x - foot.x < 4.0 || up.len() < 2 {
        return None;
    }
    // The centre goes on up as long as it stays upright.
    let upright = |k: &usize| at.all.get(*k).is_some_and(|s| (s.end - s.start).normalize().x.abs() < UPRIGHT && s.end.y < s.start.y);
    let count = up.iter().take_while(|k| upright(k)).count().clamp(1, up.len() - 1);
    let high = corner(up.get(count - 1)?)?;
    if foot.y - high.y < LEAST || tip.start.x - high.x < 2.0 || high.y < tip.start.y - 1.0 {
        return None;
    }
    let from = |k: Option<&usize>| k.and_then(|k| at.all.get(*k)).map(|s| s.from);
    let ends = [from(up.get(count))?, tip.from, own.from, own.to, from(more.first())?, from(up.first())?];
    if let Some((role, p)) = hint {
        let k = [Role::Neck, Role::Shoulder, Role::Armhole, Role::Side, Role::Hem, Role::Centre].iter().position(|r| *r == role)?;
        let run = between(line, *ends.get(k)?, *ends.get((k + 1) % 6)?);
        if run.nearest(p).is_none_or(|q| q.distance > 0.05) {
            return None;
        }
    }
    Some((hollow + 0.02 * (under.y - top.y), ends))
}

/// The slit of a pocket in a side seam: where the seam breaks off and where it goes on, with what lies between.
pub struct Broken {
    /// The upper seam down to the slit, what leads to the lower one, and that one down to the hem.
    pub parts: [Line; 3],
}

impl Broken {
    pub fn length(&self) -> f64 {
        long(&self.parts[0]) + long(&self.parts[2])
    }
}

/// The side seam where a slit or a step divides it. None when it runs through.
pub fn broken(t: &Torso<'_>) -> Option<Broken> {
    broken_side(&t.run(Role::Side))
}

pub fn broken_side(side: &Line) -> Option<Broken> {
    let all: Vec<Line> = seams(side).iter().map(|s| between(side, s.from, s.to)).collect();
    // The stretches that run down belong to the seam, those that run across to the slit.
    let down = |l: &Line| {
        let v = end(l) - start(l);
        v.y > 0.5 * v.x.abs() && v.y > 0.6 * long(l)
    };
    let first = all.iter().position(|l| !down(l)).filter(|k| *k > 0)?;
    let last = all.iter().rposition(|l| !down(l))?;
    let cm = |k: usize| all.iter().take(k).map(long).sum::<f64>();
    let whole = long(side);
    let part = |a: f64, b: f64| crate::lay_on::run::part(side, a, b);
    let parts = [part(0.0, cm(first))?, part(cm(first), cm(last + 1))?, part(cm(last + 1), whole)?];
    // It leads back to where it broke off, or nearly.
    (long(&parts[2]) > 1.0 && start(&parts[2]).distance(end(&parts[0])) < 6.0).then_some(Broken { parts })
}

/// How long the side seam is without the slit in it.
pub fn side_length(t: &Torso<'_>) -> f64 {
    broken(t).map_or_else(|| t.bare(Role::Side), |b| b.length())
}

/// The ends of the dart in `hem` whose tip is there, the one nearer to the start of the hem first: its legs may bend.
pub fn mouth(hem: &Line, tip: Point) -> Option<[Point; 2]> {
    /// No dart is wider (cm).
    const WIDEST: f64 = 9.0;
    let i = hem.nodes.iter().position(|n| n.p.distance(tip) < 0.01)?;
    let p = |k: usize| hem.nodes.get(k).map(|n| n.p);
    let mut out = None;
    for k in 1..=i.min(hem.nodes.len() - 1 - i) {
        let (a, b) = (p(i - k)?, p(i + k)?);
        if (a.distance(tip) - b.distance(tip)).abs() > 0.3 || a.distance(b) > WIDEST {
            break;
        }
        out = Some([a, b]);
    }
    out
}

/// Where two straight lines without ends meet, each through a point in a direction.
pub fn lines_meet(p: Point, u: Vec2, q: Point, v: Vec2) -> Option<Point> {
    let cross = u.normalize().cross(v.normalize());
    (cross.abs() > 0.02).then(|| p + u * ((q - p).cross(v) / u.cross(v)))
}

/// The height of the waist on the common drawing: at the place clicked for ask `i`, at a notch where the side comes in, or
/// where it comes in most.
pub fn waist(w: &Work<'_>, i: usize, t: &Torso<'_>) -> Res<Point> {
    let clicked = w.taken(i).filter(|(c, _)| c.piece == t.base.index).map(|(c, _)| c.at);
    if clicked.is_none() && !w.all(i).is_empty() {
        return Err("Click the waist on the side seam of the same piece".into());
    }
    if clicked.is_none()
        && let Some(p) = notched(t)
    {
        return Ok(p);
    }
    // Above the slit that breaks the seam off, where it is narrowest.
    if clicked.is_none()
        && let Some(b) = broken(t)
    {
        let upper = &b.parts[0];
        let all = upper.iter_segments().flat_map(|s| (0..=24).map(move |k| s.eval(f64::from(k) / 24.0)));
        let low = all.filter(|p| far_along(upper, *p) > 8.0).min_by(|p, q| p.x.total_cmp(&q.x));
        return low.ok_or_else(|| NO_WAIST.into());
    }
    t.waist(clicked)
}

/// The notch on the side seam nearest to where the waist can be, when the seam comes in there or is straight.
fn notched(t: &Torso<'_>) -> Option<Point> {
    let side = t.run(Role::Side);
    let whole = long(&side);
    let on = |p: &Point| {
        let q = side.nearest(t.to * *p).filter(|n| n.distance < 0.05)?;
        Some(q.p).filter(|p| (8.0..whole - 3.0).contains(&far_along(&side, *p)))
    };
    let all: Vec<Point> = t.base.given.notches.iter().filter_map(on).collect();
    // The narrowest of them.
    all.into_iter().min_by(|a, b| a.x.total_cmp(&b.x))
}

/// The side piece between front and back, clicked at its armhole for ask `i`: seen as a piece whose centre is the seam
/// to the back and whose side is the seam to the front.
pub fn panel<'a>(w: &Work<'a>, i: usize) -> Res<Torso<'a>> {
    const SIDE_PIECE: &str = "Click the armhole of a side piece that lies between the front and the back";
    let (t, given) = w.taken(i).ok_or(NO_ROOM)?;
    if !given.piece.outline.closed {
        return Err(PIECE.into());
    }
    let base = Base::new(w, t.piece, &[])?;
    let own = seam_of(t, given).ok_or(NO_ROOM)?;
    let (line, back) = (&given.piece.outline, backwards(&given.piece.outline));
    let last = line.nodes.len().saturating_sub(1);
    // Where the armhole ends the front begins, and that end is the lower one.
    let place = |k: usize| last.saturating_sub(k);
    let ways = [(line.clone(), own.from, own.to, false), (back, place(own.to), place(own.from), true)];
    ways.into_iter().find_map(|w| sided(&w, given.up)).map(|read| Torso::found(base, read)).ok_or_else(|| SIDE_PIECE.into())
}

fn sided((line, from, to, turned): &(Line, usize, usize, bool), up: Option<Vec2>) -> Option<Read> {
    let n = line.nodes.len();
    let p = |k: usize| line.nodes.get(k % n).map(|k| k.p);
    let others: Vec<usize> = (1..n).map(|k| (to + k) % n).take_while(|k| k != from).collect();
    let middle = p(*from)?.midpoint(p(*to)?);
    let far = others.iter().filter_map(|k| p(*k)).max_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))?;
    let up = up.filter(|u| u.hypot() > SAME && u.is_finite());
    let page = -up.unwrap_or(Vec2::new(0.0, -1.0)).normalize();
    let chord = (far - middle).normalize();
    let down = if up.is_some() || page.dot(chord) > 0.94 { page } else { chord };
    let out = Vec2::new(down.y, -down.x) * if line.signed_area() < 0.0 { -1.0 } else { 1.0 };
    let to_common = Affine::new([out.x, down.x, out.y, down.y, 0.0, 0.0]);
    let to_common = Affine::translate(-(to_common * p(*from)?).to_vec2()) * to_common;
    let seen = |k: usize| p(k).map(|p| to_common * p);
    let (a, b) = (seen(*from)?, seen(*to)?);
    if b.x - a.x < 3.0 || b.y < a.y - 0.5 {
        return None;
    }
    let least = |way: Vec2| {
        let deep = |k: &usize| seen(*k).map_or(f64::MIN, |p| p.to_vec2().dot(way));
        others.iter().copied().max_by(|a, b| deep(a).total_cmp(&deep(b)))
    };
    let (low, foot) = (least(Vec2::new(1.0, 1.0))?, least(Vec2::new(-1.0, 1.0))?);
    let (l, f) = (seen(low)?, seen(foot)?);
    if l.y - b.y < LEAST || f.y - a.y < LEAST || l.x - f.x < 2.0 {
        return None;
    }
    let mut line = line.clone();
    line.start_at(*from);
    let place = |k: usize| (k + n - from) % n;
    Some((line.turned(to_common), [0, 0, 0, place(*to), place(low), place(foot)], to_common, *turned))
}

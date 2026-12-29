//! Trousers: what the front and the back of one leg are made of, and changing them.
//!
//! A [`Leg`] is read from its outline and one seam on it, the inner leg seam. The other seams follow from
//! it, whichever way the outline runs and however the piece lies on the page. All work is done in a frame
//! of the leg: the hem lies level with its middle at the origin, the crease runs straight up from there, the
//! side is on the left and the centre on the right (cm, y down). The outline goes along the waist from the
//! side to the centre, down the centre to the crotch, down the inner leg, back along the hem, and up the side.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::measure::{directions, seams};
use crate::shape::{Line, Node, Piece, SAME, backwards, inside};

pub mod bib;
pub mod draft;
pub mod fit;
pub mod hem;
pub mod leggings;
pub mod legs;
pub mod opened;
pub mod overall;
mod run;
pub mod special;
pub mod waist;
pub mod yoke;

pub use run::Run;
use run::{pt, unit};

/// A bend of more than this ends a seam; a leg that flares from the knee bends less (degrees).
const CORNER: f64 = 40.0;
/// How near a place counts as on the edge (cm).
const ON: f64 = 0.4;
/// The knee is this share of the inner leg below the crotch, when no line says where it is.
const KNEE: f64 = 0.41;
/// The seat line is this far above the crotch, when no line says where it is (cm).
const SEAT: f64 = 8.0;
/// A leg shorter than this has no knee (cm).
const SHORT: f64 = 45.0;

/// Why trousers can't be changed like that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrouserError {
    #[error("Click the inner leg seam, from the crotch down to the hem")]
    NotInner,
    #[error("Front and back must be two pieces")]
    OnePiece,
    #[error("There is no dart at the waist of this piece")]
    NoDart,
    #[error("These measures leave no room for the piece")]
    NoRoom,
    #[error("The new hem would lie above the crotch")]
    TooShort,
    #[error("The waist can't be lowered below the hip")]
    TooLow,
    #[error("The yoke must end above the crotch")]
    YokeTooLow,
    #[error("The dart ends above the edge of the yoke: make the yoke narrower")]
    DartAbove,
    #[error("The waist is too wide for this hip")]
    WaistWide,
    #[error("This leg has no knee: measure from the hem or by the inner seam")]
    NoKnee,
    #[error("Trousers and bodice must be four pieces")]
    FourPieces,
    #[error("There is no room for these pleats: make them fewer or less deep")]
    PleatRoom,
    #[error("Click the waist of the bodice")]
    NoWaist,
    #[error("The dart is too small for this much")]
    DartGone,
}

/// A line on the piece, and the one it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Inner {
    pub line: Line,
    pub from: usize,
    pub divided: bool,
}

/// A part of the piece that moved as it was: where it is now, and how it came there.
pub type Moved = (Line, Affine);

/// The front or the back of a leg.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub waist: Run,
    pub centre: Run,
    pub inseam: Run,
    pub hem: Run,
    pub side: Run,
    pub inner: Vec<Inner>,
    /// Parts that moved, in the frame of the leg.
    pub moved: Vec<Moved>,
    /// From the page to the frame.
    frame: Affine,
    /// The outline on the page runs the other way round.
    against: bool,
    was: Line,
}

/// A piece after its change, on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub outline: Line,
    pub segments: Vec<Option<usize>>,
    pub inner: Vec<Inner>,
    pub moved: Vec<Moved>,
}

fn turn_at(line: &Line, i: usize) -> f64 {
    match directions(line, i) {
        (Some(a), Some(b)) => a.cross(b).atan2(a.dot(b)).abs().to_degrees(),
        _ => 180.0,
    }
}

impl Leg {
    /// The leg whose inner seam is number `seam` of the outline of `piece`, as [`seams`] counts them.
    pub fn read(piece: &Piece, seam: usize) -> Result<Self, TrouserError> {
        let bad = TrouserError::NotInner;
        let mut line = piece.outline.clone();
        let n = line.nodes.len();
        let s = seams(&line).get(seam).copied().ok_or(bad)?;
        if !line.closed || n < 5 {
            return Err(bad);
        }
        let (mut from, mut to) = (s.from, s.to);
        for _ in 0..n {
            if turn_at(&line, from) < CORNER {
                from = (from + n - 1) % n;
            }
            if turn_at(&line, to) < CORNER {
                to = (to + 1) % n;
            }
        }
        let at = |i: usize| piece.outline.nodes.get(i).map(|n| n.p).unwrap_or_default();
        let way = unit(at(to) - at(from));
        let along = |p: Point| (p - at(from)).dot(way);
        let (low, high) = piece.outline.nodes.iter().map(|n| along(n.p)).fold((0.0, 0.0), |(a, b): (f64, f64), v| (a.min(v), b.max(v)));
        // Beyond the crotch lies the whole hip, beyond the hem nothing.
        let against = high - along(at(to)) > -low;
        if against {
            line = backwards(&line);
            (from, to) = (n - 1 - to, n - 1 - from);
        }
        let old = |i: usize| if against { (2 * n - 2 - i) % n } else { i };
        let on = |mut i: usize, step: usize| {
            for _ in 0..n {
                i = (i + step) % n;
                if turn_at(&line, i) >= CORNER {
                    break;
                }
            }
            i
        };
        let (crotch, hem_in) = (from, to);
        let hem_out = on(hem_in, 1);
        let top = on(hem_out, 1);
        let centre = on(crotch, n - 1);
        let steps = |a: usize, b: usize| (b + n - a) % n;
        if steps(hem_in, hem_out) + steps(hem_out, top) + steps(top, centre) + steps(centre, crotch) + steps(crotch, hem_in) != n || top == centre {
            return Err(bad);
        }
        let run = |a: usize, b: usize| {
            let mut nodes: Vec<Node> = (0..=steps(a, b)).filter_map(|k| line.nodes.get((a + k) % n).copied()).collect();
            if let Some(n) = nodes.first_mut() {
                *n = n.without_in();
            }
            if let Some(n) = nodes.last_mut() {
                *n = n.without_out();
            }
            Run { line: Line { nodes, closed: false }, from: (0..steps(a, b)).map(|k| Some(old((a + k) % n))).collect() }
        };
        let place = |i: usize| line.nodes.get(i).map(|n| n.p).unwrap_or_default();
        let (inner, outer) = (place(hem_in), place(hem_out));
        let middle = inner.midpoint(outer);
        let x = unit(inner - outer);
        let mut y = Vec2::new(-x.y, x.x);
        if (place(crotch) - middle).dot(y) > 0.0 {
            y = -y;
        }
        let o = middle.to_vec2();
        let frame = Affine::new([x.x, y.x, x.y, y.y, -o.dot(x), -o.dot(y)]);
        let mut out = Self {
            waist: run(top, centre),
            centre: run(centre, crotch),
            inseam: run(crotch, hem_in),
            hem: run(hem_in, hem_out),
            side: run(hem_out, top),
            inner: piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.turned(frame), from, divided: false }).collect(),
            moved: vec![],
            frame,
            against,
            was: piece.outline.clone(),
        };
        for r in [&mut out.waist, &mut out.centre, &mut out.inseam, &mut out.hem, &mut out.side] {
            *r = r.turned(frame);
        }
        // The waist is above the crotch, and the side is longer than the inner leg by the whole hip.
        let fits = out.crotch().y < -3.0 && out.waist.start().y < out.crotch().y - 5.0 && out.waist.end().y < out.crotch().y - 5.0;
        // All five corners point outwards; at the crotch the centre comes in flatter than the inner leg goes on.
        let around = [&out.waist, &out.centre, &out.inseam, &out.hem, &out.side, &out.waist];
        let convex = around.windows(2).all(|r| matches!(r, [a, b] if a.into_end().cross(b.out()) > 0.0));
        let flat = out.centre.into_end().x > out.inseam.out().x.abs();
        if fits && convex && flat && out.side.length() > out.inseam.length() + 5.0 { Ok(out) } else { Err(bad) }
    }

    pub fn crotch(&self) -> Point {
        self.inseam.start()
    }

    /// Its outline in the frame.
    pub fn outline(&self) -> Line {
        self.closed().line
    }

    fn closed(&self) -> Run {
        let all = [&self.waist, &self.centre, &self.inseam, &self.hem, &self.side];
        let mut out = all.into_iter().fold(Run::default(), |a, r| a.then(r.clone()));
        if let Some(last) = out.line.nodes.pop()
            && let Some(first) = out.line.nodes.first_mut()
        {
            first.h_in = if last.h_in == last.p { first.p } else { first.p + (last.h_in - last.p) };
        }
        out.line.closed = true;
        out
    }

    /// The piece on the page. What did not change is exactly as it was.
    pub fn write(&self) -> Written {
        let home = self.frame.inverse();
        let Run { line, from: mut segments } = self.closed();
        let mut outline = line.turned(home);
        let keep = |p: Point, pick: fn(&Node) -> [Point; 3]| self.was.nodes.iter().flat_map(pick).find(|q| q.distance(p) < 1e-9).unwrap_or(p);
        for n in &mut outline.nodes {
            let [p, h_in, h_out] = [n.p, n.h_in, n.h_out].map(|p| keep(p, |n| [n.p, n.h_in, n.h_out]));
            *n = Node { p, h_in, h_out, ..*n };
        }
        if self.against {
            outline = backwards(&outline);
            segments.reverse();
            segments.rotate_left(1);
        }
        let inner = self.inner.iter().map(|i| Inner { line: i.line.turned(home), ..i.clone() }).collect();
        let moved = self.moved.iter().map(|(l, by)| (l.turned(home), home * *by * self.frame)).collect();
        Written { outline, segments, inner, moved }
    }

    /// From the frame to the page.
    pub fn home(&self) -> Affine {
        self.frame.inverse()
    }

    /// Where the knee is: the level line drawn there, or else a share of the inner leg. None for a short leg.
    pub fn knee(&self) -> Option<f64> {
        let long = self.hem_height() - self.crotch().y;
        let at = |share: f64| self.crotch().y + share * long;
        (long > SHORT).then(|| self.level_line(at(0.3), at(0.55)).unwrap_or(at(KNEE)))
    }

    /// The height of the seat line: drawn, or else as high above the crotch as it usually is.
    pub fn seat(&self) -> f64 {
        let y = self.crotch().y;
        let top = self.waist.end().y.max(self.waist.start().y) + 2.0;
        self.level_line(y - 12.0, y - 4.0).unwrap_or(y - SEAT).max(top)
    }

    /// The height of a level line drawn from edge to edge between two heights.
    fn level_line(&self, from: f64, to: f64) -> Option<f64> {
        let (was, now) = (self.was.turned(self.frame), self.outline());
        let level = |i: &Inner| {
            let (a, b) = (i.line.nodes.first()?.p, i.line.nodes.last()?.p);
            let on = |p: Point| [&was, &now].iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < 0.3));
            let flat = (a.y - b.y).abs() < 0.03 * (a.x - b.x).abs();
            let y = 0.5 * (a.y + b.y);
            (flat && on(a) && on(b) && y > from && y < to).then_some(y)
        };
        self.inner.iter().find_map(level)
    }

    pub fn hem_height(&self) -> f64 {
        0.5 * (self.hem.start().y + self.hem.end().y)
    }

    /// The places at the side and at the inner leg or the centre at the height `y`.
    pub fn at(&self, y: f64) -> Option<[Point; 2]> {
        let side = self.side.at_height(y)?;
        let other = if y < self.crotch().y { self.centre.at_height(y) } else { self.inseam.at_height(y) };
        Some([side.p, other?.p])
    }

    /// How wide it is at the height `y`.
    pub fn wide(&self, y: f64) -> f64 {
        self.at(y).map_or(0.0, |[a, b]| b.x - a.x)
    }

    pub fn hem_width(&self) -> f64 {
        self.hem.length()
    }

    /// The width of the leg just below the crotch.
    pub fn thigh(&self) -> f64 {
        self.wide(self.crotch().y + 1e-6)
    }

    /// From the centre at the seat line to the inner seam carried on up to it.
    pub fn crotch_width(&self) -> f64 {
        let (y, tip) = (self.seat(), self.crotch());
        let slope = self.inseam.along(6.0f64.min(0.5 * self.inseam.length())).map_or(Vec2::ZERO, |p| tip - p.p);
        let beyond = if slope.y < -1e-3 { tip.x + slope.x / slope.y * (y - tip.y) } else { tip.x };
        self.centre.at_height(y).map_or(0.0, |c| beyond - c.p.x)
    }

    /// Lines drawn from edge to edge run to the new edge.
    pub(crate) fn fit_lines(&mut self) {
        let (was, now) = (self.was.turned(self.frame), self.outline());
        for i in &mut self.inner {
            let [a, b] = i.line.nodes.as_mut_slice() else { continue };
            if a.h_out != a.p || b.h_in != b.p || a.p.distance(b.p) < 1.0 {
                continue;
            }
            let on = |p: Point| was.nearest(p).is_some_and(|n| n.distance < ON);
            let ray = kurbo::Line::new(a.p - 100.0 * unit(b.p - a.p), b.p + 100.0 * unit(b.p - a.p));
            let near = |p: Point| {
                let all = now.iter_segments().flat_map(|s| crate::meet::hits(&s, ray)).map(|h| ray.eval(h.on_line));
                all.min_by(|x, y| x.distance(p).total_cmp(&y.distance(p))).filter(|q| on(p) && q.distance(p) < 40.0)
            };
            let ends = (near(a.p).unwrap_or(a.p), near(b.p).unwrap_or(b.p));
            if ends.0.distance(ends.1) > 1.0 {
                (*a, *b) = (Node::corner(ends.0), Node::corner(ends.1));
            }
        }
    }

    /// Move the lines on the parts, each with the part it lies on, and remember the parts. A line that runs
    /// over more than one of them is divided. Each part is its edge as it was and its motion.
    pub(crate) fn carry(&mut self, parts: &[(Line, Affine)]) {
        let mut out = vec![];
        for i in &self.inner {
            let at: Vec<Point> = parts.iter().flat_map(|(l, _)| crate::split::meetings(&i.line, l)).collect();
            let pieces = crate::cut::divide_at(&i.line, &at);
            let divided = i.divided || pieces.len() > 1;
            for line in pieces {
                let looks: Vec<Point> = line.iter_segments().flat_map(|s| (1..6).map(move |k| s.eval(f64::from(k) / 6.0))).collect();
                let on = |l: &Line| 2 * looks.iter().filter(|p| inside(&l.to_path(), **p)).count() > looks.len();
                let by = parts.iter().find(|(l, _)| on(l)).map_or(Affine::IDENTITY, |(_, by)| *by);
                out.push(Inner { line: line.turned(by), from: i.from, divided });
            }
        }
        self.inner = out;
        self.moved.extend(parts.iter().map(|(l, by)| (l.turned(*by), *by)));
    }

    /// Notches at `old` places of the edge go to the same height on the new edge.
    pub fn carry_notches(&mut self, old: &Self, notches: &[Point]) {
        let runs = |l: &Self| [l.side.clone(), l.inseam.clone(), l.centre.clone(), l.waist.clone(), l.hem.clone()];
        let (then, now) = (runs(old), runs(self));
        for p in notches.iter().map(|p| self.frame * *p) {
            let far = |r: &Run| r.line.nearest(p).map_or(f64::INFINITY, |n| n.distance);
            let Some(k) = (0..then.len()).min_by(|a, b| then.get(*a).map_or(0.0, &far).total_cmp(&then.get(*b).map_or(0.0, &far))) else { continue };
            let Some(run) = now.get(k) else { continue };
            let to = if k < 2 { run.at_height(p.y).map(|h| h.p) } else { None }.or_else(|| run.line.nearest(p).map(|n| n.p));
            let carried = self.moved.iter().any(|(l, by)| inside(&l.turned(by.inverse()).to_path(), p));
            if let Some(to) = to.filter(|to| !carried && to.distance(p) > SAME) {
                let around = |r: f64| Line::polygon([pt(to.x - r, to.y - r), pt(to.x + r, to.y - r), pt(to.x + r, to.y + r), pt(to.x - r, to.y + r)]);
                self.moved.push((around(0.6), Affine::translate(to - p)));
            }
        }
    }
}

/// The lengths of the side and the inner seam.
pub fn lengths(leg: &Leg) -> [f64; 2] {
    [leg.side.length(), leg.inseam.length()]
}

/// Make the seams of `back` as long again beside those of `front` as they were, by its hem corners.
pub(crate) fn even_hems(front: &Leg, back: &mut Leg, before: [[f64; 2]; 2]) -> Result<(), TrouserError> {
    let [f, b] = before;
    let now = lengths(front);
    let side = back.side.back().with_length(now[0] + b[0] - f[0]).ok_or(TrouserError::NoRoom)?.back();
    let inseam = back.inseam.with_length(now[1] + b[1] - f[1]).ok_or(TrouserError::NoRoom)?;
    set_hem(back, side, inseam);
    Ok(())
}

/// The seams of `leg` with new lower ends, and the hem between them.
pub(crate) fn set_hem(leg: &mut Leg, side: Run, inseam: Run) {
    let n = leg.hem.line.nodes.len();
    if let Some(p) = leg.hem.line.nodes.first_mut() {
        *p = crate::split::moved(*p, inseam.end());
    }
    if let Some(p) = leg.hem.line.nodes.get_mut(n.saturating_sub(1)) {
        *p = crate::split::moved(*p, side.start());
    }
    (leg.side, leg.inseam) = (side, inseam);
}

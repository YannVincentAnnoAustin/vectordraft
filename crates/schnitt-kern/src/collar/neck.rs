//! Half a front or back with its neck, looked at in one way whatever way it lies: its centre runs down
//! at x = 0 from the neck's end at the origin, the piece lies to the right, and its outline runs from
//! there along the neck up to the shoulder.

use kurbo::{Affine, Point, Vec2};

use super::curve::{line, long, rounded};
use super::{Changed, CollarError, Field as F, Half, Settings};
use crate::facing::comes_from;
use crate::lapel::{straight, turned_back};
use crate::measure::{Seam, directions, place_on, seams};
use crate::shape::{Line, Node, Piece, SAME, STRAIGHT, bend, crosses_itself};

/// The neck's ends count as equally high below this: it is a whole neck, not half of one (cm).
const LEVEL: f64 = 0.3;
/// How much of the shoulder has to stay (cm).
const LEAST: f64 = 1.0;
/// A seam beside the neck that is this long is the centre and no shoulder (cm).
const NO_SHOULDER: f64 = 25.0;
/// A neck lower than this is moved without stretching it upwards (cm).
const LOW: f64 = 0.5;

/// How long half of the neck is, whichever way the piece lies and whether it is half a piece or a whole one.
pub(crate) fn half_length(half: Half<'_>) -> Result<f64, CollarError> {
    let outline = &half.piece.outline;
    let s = *seams(outline).get(half.neck).filter(|_| outline.closed).ok_or(CollarError::NoOutline)?;
    Ok(if (s.start.y - s.end.y).abs() < LEVEL { 0.5 * s.length } else { s.length })
}

#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub outline: Line,
    /// For each segment, the piece's own it lies on or takes the place of.
    from: Vec<Option<usize>>,
    /// The points where the neck reaches the shoulder and where the centre ends below.
    top: usize,
    low: usize,
    /// How much of the neck lies past the centre, to the left.
    past: f64,
    /// Leads back to where the piece lies.
    pub frame: Affine,
    /// The piece's outline runs the other way.
    against: bool,
    changed: bool,
}

impl Body {
    pub fn new(half: Half<'_>, past: f64) -> Result<Self, CollarError> {
        let all = seams(&half.piece.outline);
        let s = *all.get(half.neck).ok_or(CollarError::NoOutline)?;
        let beside = |of: Option<&Seam>| of.map_or(0.0, |x| x.length);
        let (before, after) = (beside(all.iter().find(|x| x.to == s.from)), beside(all.iter().find(|x| x.from == s.to)));
        // A seam much too long for a shoulder is the centre, however the piece lies.
        let against = if after > NO_SHOULDER.max(2.0 * before) {
            true
        } else if before > NO_SHOULDER.max(2.0 * after) {
            false
        } else if (s.start.y - s.end.y).abs() < LEVEL {
            return Err(CollarError::WholePiece);
        } else {
            s.start.y < s.end.y
        };
        Self::with_shoulder(half, past, against)
    }

    /// The same however the piece lies on the page: `against` when its neck starts at the shoulder.
    pub fn with_shoulder(half: Half<'_>, past: f64, against: bool) -> Result<Self, CollarError> {
        let old = &half.piece.outline;
        let s = *seams(old).get(half.neck).filter(|_| old.closed && old.nodes.len() > 3).ok_or(CollarError::NoOutline)?;
        let n = old.nodes.len();
        let own: Vec<Option<usize>> = (0..n).map(Some).collect();
        let (mut outline, mut from) = if against { turned_back(old, &own) } else { (old.clone(), own) };
        let first = if against { n - 1 - s.to } else { s.from };
        let top = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
        outline.start_at(first);
        from.rotate_left(first);
        let all = seams(&outline);
        let low = all.last().filter(|c| c.to == 0 && all.len() > 3).map(|c| c.from).ok_or(CollarError::NoOutline)?;
        let down = -directions(&outline, 0).0.ok_or(CollarError::NoOutline)?;
        let (zero, up) = (outline.nodes.first().ok_or(CollarError::NoOutline)?.p, outline.nodes.get(top).ok_or(CollarError::NoOutline)?.p);
        let across = Vec2::new(down.y, -down.x);
        let across = if across.dot(up - zero) < 0.0 { -across } else { across };
        let frame = Affine::new([across.x, across.y, down.x, down.y, zero.x, zero.y]) * Affine::translate((past, 0.0));
        let outline = outline.turned(frame.inverse());
        let body = Self { outline, from, top, low, past, frame, against, changed: false };
        let a = body.shoulder_point();
        if a.x < LEAST || a.y > 0.0 { Err(CollarError::Lies) } else { Ok(body) }
    }

    /// Where neck and shoulder meet.
    pub fn shoulder_point(&self) -> Point {
        self.outline.nodes.get(self.top).map_or(Point::ZERO, |n| n.p)
    }

    /// Where the centre ends below.
    pub fn low_point(&self) -> Point {
        self.outline.nodes.get(self.low).map_or(Point::ZERO, |n| n.p)
    }

    fn shoulder_seam(&self) -> Result<Seam, CollarError> {
        seams(&self.outline).into_iter().find(|s| s.from == self.top).ok_or(CollarError::NoOutline)
    }

    /// The shoulder's far end.
    pub fn shoulder_end(&self) -> Result<Point, CollarError> {
        Ok(self.shoulder_seam()?.end)
    }

    pub fn shoulder_length(&self) -> Result<f64, CollarError> {
        Ok(self.shoulder_seam()?.length)
    }

    /// The way along the shoulder from the neck.
    pub fn along_shoulder(&self) -> Result<Vec2, CollarError> {
        directions(&self.outline, self.top).1.ok_or(CollarError::NoOutline)
    }

    /// The place `cm` along the shoulder from the neck.
    pub fn on_shoulder(&self, cm: f64) -> Result<Point, CollarError> {
        let s = self.shoulder_seam()?;
        Ok(place_on(&self.outline, &s, cm.min(0.9 * s.length)))
    }

    /// The same, straight on where the shoulder is shorter, as it runs once a dart beside the neck is closed.
    pub fn over_shoulder(&self, cm: f64) -> Result<Point, CollarError> {
        if cm <= self.shoulder_length()? { self.on_shoulder(cm) } else { Ok(self.shoulder_point() + cm * self.along_shoulder()?) }
    }

    /// Does an open dart lie in the shoulder?
    pub fn has_shoulder_dart(&self) -> bool {
        let Ok(seam) = self.shoulder_seam() else { return false };
        let ends = [seam.start, seam.end];
        crate::closed::open_darts(&self.outline).iter().any(|d| d.ends.iter().any(|e| ends.iter().any(|p| p.distance(*e) < 0.05)))
    }

    /// The neck from the centre to the shoulder.
    pub fn neck(&self) -> Line {
        let part: Vec<Node> = self.outline.nodes.iter().take(self.top + 1).copied().collect();
        let mut whole = Line { nodes: part, closed: false };
        if self.past > 0.0
            && let Some(at) = whole.nearest(Point::ZERO)
            && let Some(i) = whole.insert(at.seg, at.t)
        {
            whole.nodes.drain(..i);
        }
        line(whole.iter_segments())
    }

    /// The neck `wider` at the shoulder and lower at the centre. It keeps its shape.
    pub fn deepen(&mut self, wider: f64, lower: f64) -> Result<(), CollarError> {
        if wider <= 0.0 && lower <= 0.0 {
            return Ok(());
        }
        let (was, seam) = (self.shoulder_point(), self.shoulder_seam()?);
        if seam.length < wider + LEAST {
            return Err(if self.has_shoulder_dart() { CollarError::DartInShoulder } else { CollarError::ShortShoulder });
        }
        let to = if wider > 0.0 { place_on(&self.outline, &seam, wider) } else { was };
        let mut leaves = self.outline.nodes.get(self.top).filter(|n| n.h_out != n.p).map(|n| n.h_out);
        if wider > 0.0 {
            let on = self.outline.nearest(to).ok_or(CollarError::NoOutline)?;
            let count = self.outline.nodes.len();
            let at = self.outline.insert(on.seg, on.t).ok_or(CollarError::ShortShoulder)?;
            if self.outline.nodes.len() > count {
                self.from.insert(at, self.from.get(on.seg).copied().flatten());
                self.low += 1;
            }
            leaves = self.outline.nodes.get(at).filter(|n| n.h_out != n.p).map(|n| n.h_out);
            self.outline.nodes.drain(self.top + 1..=at);
            self.from.drain(self.top..at);
            self.low -= at - self.top;
        }
        let wide = to.x / was.x;
        let high = if was.y < -LOW { (to.y - lower) / was.y } else { 1.0 };
        if high.is_nan() || high <= 0.0 {
            return Err(CollarError::Lies);
        }
        let slant = to.y - lower - high * was.y;
        let moved = |p: Point| {
            let x = if p.x > 0.0 { wide * p.x } else { p.x };
            Point::new(x, high * p.y + lower + slant * (x / to.x).clamp(0.0, 1.0))
        };
        for n in self.outline.nodes.iter_mut().take(self.top) {
            *n = Node { p: moved(n.p), h_in: moved(n.h_in), h_out: moved(n.h_out), ..*n };
        }
        if let Some(n) = self.outline.nodes.get_mut(self.top) {
            *n = Node { p: to, h_in: if n.h_in == n.p { to } else { moved(n.h_in) }, h_out: leaves.unwrap_or(to), ..*n };
        }
        if let Some(n) = self.outline.nodes.first_mut() {
            n.h_in = n.p;
        }
        if self.low_point().y < lower + LEAST || crosses_itself(&self.outline) {
            return Err(CollarError::NoRoom);
        }
        let by = Affine::translate((0.0, -lower));
        self.outline = self.outline.turned(by);
        self.frame *= by.inverse();
        self.changed = true;
        Ok(())
    }

    /// Is the centre a straight edge down to the hem?
    pub fn check_edge(&self) -> Result<(), CollarError> {
        let edge = seams(&self.outline).into_iter().find(|s| s.from == self.low && s.to == 0).ok_or(CollarError::NotStraight)?;
        if straight(&self.outline, &edge) { Ok(()) } else { Err(CollarError::NotStraight) }
    }

    /// The piece goes on past its centre by `overlap` up to where `line` begins, and `line` leads from there
    /// to the shoulder in place of the neck; its first `edges` segments belong to the front edge.
    pub fn rebuild(&mut self, overlap: f64, line: &Line, edges: usize) -> Result<(), CollarError> {
        let n = self.outline.nodes.len();
        let mut last = self.low;
        if overlap > 0.0 || self.check_edge().is_err() {
            // A centre that is shaped farther down stays as it is there.
            let near = self.outline.segment(n - 1).is_some_and(|c| bend(&c) <= STRAIGHT && c.p0.x.abs() < STRAIGHT);
            if overlap > 0.0 || !near {
                self.check_edge()?;
            } else {
                last = n - 1;
            }
        }
        let low = self.low_point();
        let (edge, neck) = (self.from.get(last).copied().flatten(), self.from.first().copied().flatten());
        let mut nodes: Vec<Node> = self.outline.nodes.get(self.top..=last).unwrap_or(&[]).to_vec();
        let mut from = self.from.get(self.top..last).unwrap_or(&[]).to_vec();
        if let Some(n) = nodes.last_mut() {
            *n = n.without_out();
        }
        if overlap > 0.0 {
            from.push(from.last().copied().flatten());
            nodes.push(Node::corner(low - Vec2::new(overlap, 0.0)));
        }
        self.low = if last == n - 1 && last != self.low { self.low - self.top } else { nodes.len() - 1 };
        let ([.., last], Some(shoulder)) = (line.nodes.as_slice(), nodes.first_mut()) else { return Err(CollarError::NoRoom) };
        (shoulder.p, shoulder.h_in) = (last.p, last.h_in);
        from.push(edge);
        from.extend((0..line.segments()).map(|i| if i < edges { edge } else { neck }));
        nodes.extend(line.nodes.iter().take(line.nodes.len() - 1));
        self.outline = Line { nodes, closed: true };
        self.from = from;
        // The neck begins at the shoulder now, and runs round the outline to its last point.
        self.top = 0;
        self.changed = true;
        if crosses_itself(&self.outline) { Err(CollarError::NoRoom) } else { Ok(()) }
    }

    /// Take `outline` instead, whose segments come from those of the present one as `on` says. New ones
    /// belong to the one before them.
    pub fn replace(&mut self, outline: Line, on: Vec<Option<usize>>) -> Result<(), CollarError> {
        if crosses_itself(&outline) {
            return Err(CollarError::NoRoom);
        }
        let mut before = on.iter().rev().flatten().next().copied();
        let of = |i: Option<usize>| {
            before = i.or(before);
            before.and_then(|i| self.from.get(i).copied().flatten())
        };
        let from = on.into_iter().map(of).collect();
        let low = self.low_point();
        self.low = outline.nodes.iter().position(|n| n.p.distance(low) < SAME).unwrap_or(self.low);
        (self.outline, self.from, self.changed) = (outline, from, true);
        Ok(())
    }

    /// Round the corner at `at`. The neck can't be asked for any more then.
    pub fn round(&mut self, at: Point, reach: f64) -> Result<(), CollarError> {
        if reach <= 0.0 {
            return Ok(());
        }
        let made = rounded(self.outline.clone(), at, reach)?;
        let on = comes_from(&made, &self.outline);
        self.replace(made, on)
    }

    /// The outline from its point `from` on to its point `to`.
    pub fn stretch(&self, from: Point, to: Point) -> Result<Line, CollarError> {
        let n = self.outline.nodes.len();
        let at = |p: Point| self.outline.nodes.iter().position(|k| k.p.distance(p) < SAME).ok_or(CollarError::NoRoom);
        let (first, last) = (at(from)?, at(to)?);
        Ok(line((0..(last + n - first) % n).filter_map(|k| self.outline.segment((first + k) % n))))
    }

    pub fn is_changed(&self) -> bool {
        self.changed
    }

    /// The changed piece where it lies, with the seam `sewn` that takes the collar.
    pub fn changed(&self, half: Half<'_>, sewn: &Line) -> Changed {
        let line = self.outline.turned(self.frame);
        let (outline, segments) = if self.against { turned_back(&line, &self.from) } else { (line, self.from.clone()) };
        let piece = Piece { outline, inner: half.piece.inner.clone() };
        let from = (0..piece.inner.len()).collect();
        Changed { piece, from, segments, sewn: sewn.turned(self.frame), roll: None }
    }
}

/// Front and back with their necks as wide and deep as `set` says, and how long half of each neck is.
pub(crate) struct Necks {
    pub front: f64,
    pub back: f64,
    pub changed: [Option<Changed>; 2],
}

/// How long half of the neck is once it is `wider` and `lower`, and the piece where that changes it.
pub(crate) fn one_neck(half: Half<'_>, wider: f64, lower: f64, past: f64) -> Result<(f64, Option<Changed>), CollarError> {
    if wider <= 0.0 && lower <= 0.0 && past <= 0.0 {
        return Ok((half_length(half)?, None));
    }
    let mut body = Body::new(half, past)?;
    body.deepen(wider, lower)?;
    let neck = body.neck();
    Ok((long(&neck), body.is_changed().then(|| body.changed(half, &neck))))
}

pub(crate) fn necks(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Necks, CollarError> {
    let wider = set.get(F::Wider);
    let (front, new_front) = one_neck(front, wider, set.get(F::LowerFront), set.get(F::Past))?;
    let (back, new_back) = one_neck(back, wider, set.get(F::LowerBack), 0.0)?;
    if front < LEAST || back < LEAST { Err(CollarError::NoRoom) } else { Ok(Necks { front, back, changed: [new_front, new_back] }) }
}

//! The seam allowance: from the seam line of a piece to its cutting line.
//!
//! Every seam (a stretch from corner to corner, as [`crate::measure::seams`] finds them) has its
//! own width, and every corner its own way in which the allowances of its two seams meet. A dart
//! gets no allowance inside; the cutting line runs across its mouth so that it fits once the dart
//! is folded closed.
//!
//! How it is done: each seam is moved outwards on its own. The ends are then joined corner by
//! corner. Finally the piece, the strip beside every seam and the corners are looked at as one
//! covered area, and the cutting line is the outer boundary of that area. So wherever allowances lie
//! on each other - in tight inner curves, at inner corners, beside short seams - what is covered
//! twice falls away, and the cutting line never crosses itself.

mod check;
mod contour;
mod corner;
pub mod corners;
pub(crate) mod edge;
mod fold;
pub mod keep;
mod roof;

pub use check::{CLOSE, Deviation, check};
pub use fold::towards_centre;
pub use roof::{DartAt, darts};

use std::fmt;

use kurbo::{Affine, CubicBez, Point};

use crate::measure::{self, Seam};
use crate::shape::{Line, Node};
use contour::Cover;
use corner::{Arm, How, Join, Place, Spot};
use edge::{Edge, Seg};

/// The width of an allowance (cm) where its seam starts and where it ends. In between it changes
/// evenly along the seam. It is measured square to the seam line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Width {
    pub start: f64,
    pub end: f64,
}

impl Width {
    pub fn even(width: f64) -> Self {
        Self { start: width, end: width }
    }

    fn is_none(self) -> bool {
        self.start == 0.0 && self.end == 0.0
    }
}

/// The allowance of the seam in a mitred corner (cm); no more than half of the narrower allowance there.
pub const MITRE: f64 = 1.0;

/// How the allowances of two seams meet. *First* is the seam before the corner along the outline,
/// *second* the one after it.
///
/// At an inner corner (more than 180° of cloth) the two allowances lie on each other, and there is
/// only one way: their edges end where they cross.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Corner {
    /// Both edges run on straight until they meet. A spike that reaches farther along the
    /// corner's bisector than [`Plan::limit`] allows is cut off square to the bisector there.
    #[default]
    Extend,
    /// The first seam is sewn first: its seam line runs on to the edge of the second seam's
    /// allowance, and from there its allowance ends square to it. The edges of the two pieces that
    /// are sewn together then are equally long.
    SquareToFirst,
    /// The same, with the second seam sewn first.
    SquareToSecond,
    /// The first seam's allowance is folded over at its seam line, as a hem is: it ends in the
    /// mirror image of the second seam's allowance, so that it lies on the piece edge to edge.
    MirrorFirst,
    /// The same, with the second seam's allowance folded over.
    MirrorSecond,
    /// Both allowances are folded over, as those of a hem and of a slit are, and meet in a seam that
    /// runs from the corner to where their edges cross on the piece: a mitred corner. That seam gets
    /// an allowance of [`MITRE`].
    Mitre,
    /// A straight bevel between the ends of the two edges, each as long as its seam.
    Blunt,
}

impl Corner {
    /// Every shape a corner can have.
    pub const ALL: [Self; 7] =
        [Self::Extend, Self::SquareToFirst, Self::SquareToSecond, Self::MirrorFirst, Self::MirrorSecond, Self::Mitre, Self::Blunt];

    /// Its name in the document and in commands.
    pub fn name(self) -> &'static str {
        match self {
            Self::Extend => "extend",
            Self::SquareToFirst => "squareFirst",
            Self::SquareToSecond => "squareSecond",
            Self::MirrorFirst => "mirrorFirst",
            Self::MirrorSecond => "mirrorSecond",
            Self::Mitre => "mitre",
            Self::Blunt => "blunt",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }

    /// The same shape with the other seam taken first.
    pub fn swapped(self) -> Self {
        match self {
            Self::SquareToFirst => Self::SquareToSecond,
            Self::SquareToSecond => Self::SquareToFirst,
            Self::MirrorFirst => Self::MirrorSecond,
            Self::MirrorSecond => Self::MirrorFirst,
            other => other,
        }
    }
}

/// The side a closed dart is folded to, along the outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fold {
    /// Towards the seam before the dart.
    #[default]
    Start,
    /// Towards the seam after it.
    End,
}

/// What allowance a piece gets.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The width of every seam, in the order of [`crate::measure::seams`]. A dart whose two legs have none
    /// gets a roof; with a width a leg is a seam like any other, as far as there is room.
    pub seams: Vec<Width>,
    /// Corner `i` lies between seam `i` and the next one; the last corner is where the first seam
    /// starts. Those at a dart without allowance (its tip and both ends of its mouth) are not looked at.
    pub corners: Vec<Corner>,
    pub fold: Fold,
    /// The corners ([`DartAt::corner`]) of the darts that are folded to the other side than [`Self::fold`].
    pub over: Vec<usize>,
    /// How far from the corner two edges may meet, as a multiple of the larger of their widths
    /// there; 1 or more.
    pub limit: f64,
}

impl Plan {
    /// The usual [`Plan::limit`].
    pub const LIMIT: f64 = 2.5;

    /// The same width everywhere but on the legs of darts, and all edges run on to their corners.
    pub fn even(outline: &Line, width: f64) -> Self {
        let n = measure::seams(outline).len();
        let mut seams = vec![Width::even(width); n];
        for d in darts(outline) {
            for i in [d.corner, (d.corner + 1) % n] {
                seams.iter_mut().skip(i).take(1).for_each(|w| *w = Width::default());
            }
        }
        Self { seams, corners: vec![Corner::Extend; n], fold: Fold::Start, over: vec![], limit: Self::LIMIT }
    }
}

/// Why there is no cutting line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AllowanceError {
    #[error("The seam line is not closed")]
    NotClosed,
    #[error("The seam line has a point that is not a number")]
    NotFinite,
    #[error("The seam line surrounds no area")]
    NoArea,
    #[error("The seam line crosses itself. Correct the outline there, then the seam allowance can be drawn")]
    CrossesItself,
    #[error("The piece has {seams} seams, but {widths} widths are given")]
    SeamCount { seams: usize, widths: usize },
    #[error("The piece has {corners} corners, but {given} are described")]
    CornerCount { corners: usize, given: usize },
    #[error("The width of seam {} is not a length from 0 to 100 cm", seam + 1)]
    BadWidth { seam: usize },
    #[error("The limit for spikes must be 1 or more")]
    BadLimit,
    #[error("The allowances of this piece lie on each other in a way that gives no cutting line")]
    Tangled,
}

/// Something about the cutting line worth knowing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteKind {
    /// The spike of a corner was cut off.
    SpikeCut { corner: usize },
    /// The corner could not be made as asked: it is an inner corner, or the edges would meet too
    /// far away. The edges run on until they meet instead.
    CornerExtended { corner: usize, asked: Corner },
    /// The allowance is folded over at a seam line that is not straight. The mirror image is taken
    /// across its direction at the corner, which fits nearly, not exactly.
    CurvedFold { corner: usize },
    /// A part of the seam is hollow and tighter than its width, so the allowance is wider there.
    TightCurve { seam: usize },
    /// The dart with its tip at this corner is bridged by a roof.
    DartRoof { corner: usize },
    /// The legs of the dart differ by so many centimetres; the cutting line has a step there.
    UnequalLegs { corner: usize, by: f64 },
    /// The seams beside the dart leave no room for a roof; its mouth is bridged straight. Or
    /// another dart begins right beside it, and then its mouth stays open.
    NoRoof { corner: usize },
    /// The allowances of two parts of the piece touch and enclose a gap, which is cut with them.
    Gap,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    /// The place on the seam line it is about; for a gap, on its edge.
    pub at: Point,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            NoteKind::SpikeCut { corner } => write!(f, "The spike at corner {} is cut off", corner + 1),
            // Shown to people, who see the place and count no corners.
            NoteKind::CornerExtended { .. } => write!(f, "A corner cannot be made that way; its edges run on until they meet"),
            NoteKind::CurvedFold { corner } => {
                write!(f, "The seam line folded at corner {} is curved, so its allowance fits only nearly", corner + 1)
            }
            NoteKind::TightCurve { seam } => write!(f, "Seam {} is tighter than its allowance, which is wider there", seam + 1),
            NoteKind::DartRoof { corner } => write!(f, "The dart at corner {} has a roof", corner + 1),
            NoteKind::UnequalLegs { corner, by } => write!(f, "The legs of the dart at corner {} differ by {by:.2} cm", corner + 1),
            // This one is shown to people, who see the place and count no corners.
            NoteKind::NoRoof { .. } => write!(f, "There is no room for a roof over the dart"),
            NoteKind::Gap => write!(f, "Two allowances touch and enclose a gap"),
        }
    }
}

/// A cutting line.
#[derive(Clone, Debug, PartialEq)]
pub struct Allowance {
    /// Closed, and running the same way round as the seam line.
    pub cut_line: Line,
    pub notes: Vec<Note>,
}

/// The cutting line around `outline`, with the allowance `plan` asks for.
pub fn allowance(outline: &Line, plan: &Plan) -> Result<Allowance, AllowanceError> {
    let seams = checked(outline, plan)?;
    // Everything is worked out on an outline that turns from x to y; another one is mirrored.
    let flip = if outline.signed_area() < 0.0 { Affine::FLIP_X } else { Affine::IDENTITY };
    let work = Work::new(&outline.turned(flip), &seams, plan);
    let (segs, mut notes) = work.cut_line()?;
    let mut cut_line = to_line(segs);
    if flip != Affine::IDENTITY {
        cut_line = cut_line.turned(flip);
        notes.iter_mut().for_each(|n| n.at = flip * n.at);
    }
    Ok(Allowance { cut_line, notes })
}

/// The seams of the outline, when it and the plan are fit to work with.
fn checked(outline: &Line, plan: &Plan) -> Result<Vec<Seam>, AllowanceError> {
    if !outline.closed || outline.nodes.is_empty() {
        return Err(AllowanceError::NotClosed);
    }
    if !outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite()) {
        return Err(AllowanceError::NotFinite);
    }
    if outline.signed_area().abs() < 1e-3 {
        return Err(AllowanceError::NoArea);
    }
    let seams = measure::seams(outline);
    if plan.seams.len() != seams.len() {
        return Err(AllowanceError::SeamCount { seams: seams.len(), widths: plan.seams.len() });
    }
    if plan.corners.len() != seams.len() {
        return Err(AllowanceError::CornerCount { corners: seams.len(), given: plan.corners.len() });
    }
    let fits = |w: f64| (0.0..=100.0).contains(&w);
    if let Some(seam) = plan.seams.iter().position(|w| !fits(w.start) || !fits(w.end)) {
        return Err(AllowanceError::BadWidth { seam });
    }
    if !(plan.limit >= 1.0 && plan.limit.is_finite()) {
        return Err(AllowanceError::BadLimit);
    }
    if crosses_itself(outline) {
        return Err(AllowanceError::CrossesItself);
    }
    Ok(seams)
}

/// Do two segments cross away from their ends? Passing through one point twice is no crossing: a
/// piece with two darts at one tip does.
pub fn crosses_itself(outline: &Line) -> bool {
    let segs: Vec<Seg> = outline.iter_segments().map(Seg::new).collect();
    let inner = |s: &Seg, u: f64| s.at(u).distance(s.start()).min(s.at(u).distance(s.end())) > 1e-4;
    let meets = |a: &Seg, b: &Seg| {
        let parallel = a.is_line() && b.is_line() && a.start_dir().cross(b.start_dir()).abs() < 1e-9;
        !parallel && contour::crossings(a, b).iter().any(|(u, v)| inner(a, *u) && inner(b, *v))
    };
    segs.iter().enumerate().any(|(i, a)| segs.iter().skip(i + 1).any(|b| a.bounds().overlaps(b.bounds()) && meets(a, b)))
}

/// One seam with its allowance.
struct Part {
    seam: Seam,
    curves: Vec<CubicBez>,
    width: Width,
    edge: Edge,
    straight: bool,
}

/// From one seam to the next one that has an edge: over a corner, or over a dart.
struct Link {
    first: usize,
    next: usize,
    dart: Option<DartAt>,
}

struct Work<'a> {
    parts: Vec<Part>,
    links: Vec<Link>,
    darts: Vec<DartAt>,
    plan: &'a Plan,
    outline: Vec<Seg>,
}

impl<'a> Work<'a> {
    fn new(outline: &Line, seams: &[Seam], plan: &'a Plan) -> Self {
        let n = outline.nodes.len();
        let mut parts: Vec<Part> = vec![];
        for (seam, width) in seams.iter().zip(&plan.seams) {
            let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
            let curves: Vec<CubicBez> = (0..count).filter_map(|k| outline.segment((seam.from + k) % n)).collect();
            let mut edge = edge::moved(&curves, *width);
            halve(&mut edge.segs);
            let straight = curves.iter().all(|c| crate::shape::bend(c) < 1e-6);
            // The points of the seam as they are on this outline, which may be mirrored.
            let at = |i: usize, p: Point| outline.nodes.get(i).map_or(p, |n| n.p);
            let seam = Seam { start: at(seam.from, seam.start), end: at(seam.to, seam.end), ..*seam };
            parts.push(Part { seam, curves, width: *width, edge, straight });
        }
        let darts = darts(outline);
        let links = links(&parts, &darts);
        Self { parts, links, darts, plan, outline: outline.iter_segments().map(Seg::new).collect() }
    }

    fn part(&self, i: usize) -> Option<&Part> {
        self.parts.get(i % self.parts.len().max(1))
    }

    fn cut_line(&self) -> Result<(Vec<Seg>, Vec<Note>), AllowanceError> {
        let mut notes = vec![];
        let mut joins = self.links.iter().map(|l| self.join(l, &mut notes)).collect::<Option<Vec<_>>>().ok_or(AllowanceError::Tangled)?;
        let (edges, mut lines) = self.trimmed(&mut joins).ok_or(AllowanceError::Tangled)?;
        let mut cover = Cover::new(&self.outline);
        for ((link, join), edge) in self.links.iter().zip(&joins).zip(&edges) {
            lines.extend(edge);
            lines.extend(&join.between);
            cover.add(&self.strip(link.first, edge), &self.corner(link, join));
        }
        // Where an allowance turned inside out leaves nothing beside a seam, the seam line itself is the edge.
        let plain = |i: usize| self.links.iter().any(|l| l.first == i) && self.part(i).is_some_and(|p| p.width.is_none());
        let seams = self.parts.iter().enumerate().filter(|(i, _)| !plain(*i));
        lines.extend(seams.flat_map(|(_, p)| &p.curves).map(|c| Seg::new(*c)));
        for (i, p) in self.parts.iter().enumerate() {
            notes.extend(p.edge.tight.map(|at| Note { kind: NoteKind::TightCurve { seam: i }, at }));
        }
        notes.extend(self.open_darts().map(|d| Note { kind: NoteKind::NoRoof { corner: d.corner }, at: d.tip }));
        let round = contour::outer(&lines, &cover).ok_or(AllowanceError::Tangled)?;
        notes.extend(round.holes.iter().map(|at| Note { kind: NoteKind::Gap, at: *at }));
        let tight = self.parts.iter().any(|p| p.edge.tight.is_some());
        let segs = tidied(round.segs);
        Ok((if tight { tidied(contour::without_slits(segs)) } else { segs }, notes))
    }

    /// The darts without allowance that no roof could be made for, because of a dart right beside them.
    fn open_darts(&self) -> impl Iterator<Item = &DartAt> {
        let none = |i: usize| self.part(i).is_some_and(|p| p.width.is_none());
        let linked = |d: &DartAt| self.links.iter().any(|l| l.dart.is_some_and(|o| o.corner == d.corner));
        self.darts.iter().filter(move |d| none(d.corner) && none(d.corner + 1) && !linked(d))
    }

    /// The seam's edge as it arrives at its end, and as it arrives backwards at its start.
    fn arms(&self, link: &Link) -> Option<(Arm, Arm)> {
        let (a, b) = (self.part(link.first)?, self.part(link.next)?);
        let (mut from, mut to) = (a.edge.segs.clone(), b.edge.segs.clone());
        if link.first == link.next {
            // One seam on both sides: each arm is its half of it.
            let half = from.len() / 2;
            from.drain(..half);
            to.truncate(half);
        }
        let dir = |s: Option<&CubicBez>, end: bool| s.map(|c| if end { Seg::new(*c).end_dir() } else { -Seg::new(*c).start_dir() });
        let first = Arm { segs: from, dir: dir(a.curves.last(), true)?, width: a.width.end, straight: a.straight };
        let second = Arm { segs: edge::reversed(&to), dir: dir(b.curves.first(), false)?, width: b.width.start, straight: b.straight };
        Some((first, second))
    }

    fn join(&self, link: &Link, notes: &mut Vec<Note>) -> Option<Join> {
        let (a, b) = self.arms(link)?;
        let corner = self.part(link.first)?.seam.end;
        if let Some(dart) = &link.dart {
            let fold = fold::folded(self.plan.fold, self.plan.over.contains(&dart.corner));
            let r = roof::roof(&a, &b, dart, corner, fold, self.plan.limit);
            let mut note = |kind| notes.push(Note { kind, at: dart.tip });
            note(if r.straight { NoteKind::NoRoof { corner: dart.corner } } else { NoteKind::DartRoof { corner: dart.corner } });
            r.step.into_iter().for_each(|by| note(NoteKind::UnequalLegs { corner: dart.corner, by }));
            return Some(r.join);
        }
        let asked = self.plan.corners.get(link.first).copied().unwrap_or_default();
        let place = Place { p: corner, convex: a.dir.cross(-b.dir) >= 0.0, reach: self.plan.limit * a.width.max(b.width) };
        let join = corner::solve(asked, &a, &b, place);
        let kind = match join.how {
            How::AsAsked => None,
            How::SpikeCut => Some(NoteKind::SpikeCut { corner: link.first }),
            How::Extended => Some(NoteKind::CornerExtended { corner: link.first, asked }),
            How::CurvedFold => Some(NoteKind::CurvedFold { corner: link.first }),
        };
        notes.extend(kind.map(|kind| Note { kind, at: corner }));
        Some(join)
    }

    /// Every linked seam's edge between its two corners. Where a seam is so short that both its
    /// corners take away all of its edge, they are joined loosely instead, and the boundary of the
    /// covered area sorts it out. Also what was cut off of the seams without allowance, whose
    /// edge is the seam line itself.
    fn trimmed(&self, joins: &mut [Join]) -> Option<(Vec<Vec<Seg>>, Vec<Seg>)> {
        let n = self.links.len();
        for _ in 0..=n {
            let mut out = vec![];
            let mut rest = vec![];
            let mut loosen = vec![];
            for i in 0..n {
                let before = (i + n - 1) % n;
                let part = self.part(self.links.get(i)?.first)?;
                let segs = &part.edge.segs;
                let count = if self.links.get(before)?.first == self.links.get(before)?.next { segs.len() / 2 } else { segs.len() };
                let back = joins.get(before)?.b;
                let start = Spot { seg: count.checked_sub(back.seg + 1)?, u: 1.0 - back.u };
                let end = joins.get(i)?.a;
                let end = Spot { seg: end.seg + if n == 1 { segs.len() / 2 } else { 0 }, u: end.u };
                if part.width.is_none() {
                    rest.extend(between(segs, Spot { seg: 0, u: 0.0 }, start).into_iter().flatten());
                    rest.extend(between(segs, end, Spot { seg: segs.len().saturating_sub(1), u: 1.0 }).into_iter().flatten());
                }
                match between(segs, start, end) {
                    Some(edge) => out.push(edge),
                    None => loosen.extend([before, i]),
                }
            }
            if loosen.is_empty() {
                return Some((out, rest));
            }
            for i in loosen {
                let link = self.links.get(i)?;
                let (a, b) = self.arms(link)?;
                let place = Place { p: self.part(link.first)?.seam.end, convex: link.dart.is_some() || a.dir.cross(-b.dir) >= 0.0, reach: 0.0 };
                *joins.get_mut(i)? = corner::loose(&a, &b, place);
            }
        }
        None
    }

    /// Around the strip between a seam and its edge. A seam without allowance may still have a
    /// sliver, where a corner cuts a bent edge off with a straight line.
    fn strip(&self, i: usize, edge: &[Seg]) -> Vec<Seg> {
        let Some(p) = self.part(i) else { return vec![] };
        let seam: Vec<Seg> = p.curves.iter().map(|c| Seg::new(*c)).collect();
        edge.iter().copied().chain(edge::reversed(&seam)).collect()
    }

    /// Around the area between the corner and what joins the two edges there; with a dart, the dart too.
    fn corner(&self, link: &Link, join: &Join) -> Vec<Seg> {
        let Some((a, b)) = self.arms(link) else { return vec![] };
        let on = |arm: &Arm, s: Spot| arm.segs.get(s.seg).map(|l| l.at(s.u));
        let (Some(from), Some(to), Some(first)) = (on(&a, join.a), on(&b, join.b), self.part(link.first)) else { return vec![] };
        let corner = first.seam.end;
        let mut round = vec![Seg::line(corner, from)];
        round.extend(&join.between);
        match link.dart {
            Some(d) => {
                let legs = [d.corner, d.corner + 1].into_iter().filter_map(|i| self.part(i)).flat_map(|p| &p.curves).map(|c| Seg::new(*c));
                let legs: Vec<Seg> = legs.collect();
                round.extend(legs.last().map(|l| Seg::line(to, l.end())));
                round.extend(edge::reversed(&legs));
            }
            None => round.push(Seg::line(to, corner)),
        }
        round
    }
}

/// How the seams follow each other: around the outline, over the darts whose legs get nothing. A
/// dart right beside another one has no edge to continue, and its legs stay seams without allowance.
fn links(parts: &[Part], darts: &[DartAt]) -> Vec<Link> {
    let n = parts.len();
    let none = |i: usize| parts.get(i % n).is_some_and(|p| p.width.is_none());
    let mut leg = vec![false; n];
    let mut taken = vec![];
    for d in darts.iter().filter(|d| n > 2 && none(d.corner) && none(d.corner + 1)) {
        let legs = [d.corner % n, (d.corner + 1) % n];
        let beside = [(d.corner + n - 1) % n, (d.corner + 2) % n];
        let is_leg = |i: &usize| leg.get(*i).copied().unwrap_or(true);
        if legs.iter().chain(&beside).any(is_leg) || taken.iter().any(|t| legs.contains(t)) {
            continue;
        }
        legs.iter().for_each(|i| leg.iter_mut().skip(*i).take(1).for_each(|l| *l = true));
        taken.extend(beside);
    }
    let is_leg = |i: usize| leg.get(i % n).copied().unwrap_or(false);
    let link = |i: usize| {
        let dart = darts.iter().find(|d| is_leg(i + 1) && d.corner == (i + 1) % n).copied();
        Link { first: i, next: (i + if dart.is_some() { 3 } else { 1 }) % n, dart }
    };
    (0..n).filter(|i| !is_leg(*i)).map(link).collect()
}

/// Divide a single stretch in two, so that an edge has a half for each of its ends.
fn halve(segs: &mut Vec<Seg>) {
    if let &[one] = segs.as_slice() {
        *segs = vec![one.part(0.0, 0.5), one.part(0.5, 1.0)];
    }
}

/// The stretches from `start` to `end`; `None` when there is nothing between them.
fn between(segs: &[Seg], start: Spot, end: Spot) -> Option<Vec<Seg>> {
    if (start.seg, start.u) >= (end.seg, end.u) || (start.seg == end.seg && end.u - start.u < 1e-9) {
        return None;
    }
    let mut out = vec![];
    for (i, s) in segs.iter().enumerate().take(end.seg + 1).skip(start.seg) {
        let (from, to) = (if i == start.seg { start.u } else { 0.0 }, if i == end.seg { end.u } else { 1.0 });
        if to - from > 1e-12 {
            out.push(s.part(from, to));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Put together again what belongs together, and drop stretches that are nothing but rounding.
fn tidied(segs: Vec<Seg>) -> Vec<Seg> {
    const TINY: f64 = 1e-5;
    let mut out: Vec<Seg> = vec![];
    for s in segs.into_iter().filter(|s| s.start().distance(s.end()) > TINY || !s.is_line()) {
        match out.last().and_then(|l| l.joined(&s)) {
            Some(one) => out.last_mut().into_iter().for_each(|l| *l = one),
            None => out.push(s),
        }
    }
    while out.len() > 2 {
        let Some(one) = out.last().zip(out.first()).and_then(|(l, f)| l.joined(f)) else { break };
        out.pop();
        out.first_mut().into_iter().for_each(|f| *f = one);
    }
    out
}

fn to_line(segs: Vec<Seg>) -> Line {
    let n = segs.len();
    let mut nodes = vec![];
    for (i, s) in segs.iter().enumerate() {
        let Some(before) = segs.get((i + n - 1) % n) else { continue };
        let p = s.start();
        let h_in = if before.is_line() { p } else { before.end_moved(p).c.p2 };
        let h_out = if s.is_line() { p } else { s.c.p1 };
        let mut node = Node::new(p, h_in, h_out);
        node.smooth = h_in != p && h_out != p && before.end_dir().cross(s.start_dir()).abs() < 0.01 && before.end_dir().dot(s.start_dir()) > 0.0;
        nodes.push(node);
    }
    Line { nodes, closed: true }
}

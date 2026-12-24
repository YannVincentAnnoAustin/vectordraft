//! The kinds of set-in sleeves for one armhole. They share the cap of the half-wide one and differ in
//! where the fold lines run below it, where the seams lie, and how the hem ends.

use kurbo::{Affine, CubicBez, ParamCurve, Point, Shape, Vec2};

use super::fan::{Fan, Slash, open};
use super::{
    ARM_BELOW, BACK_EASE, BACK_FOLD, Check, ELBOW_LINE, FRONT_FOLD, Fold, Frame, HEM_UP, Mark, Measures, SEAM_MARKS, SET_IN, SleeveError, Unfolded,
    across_arm, along_line, at_height, elbow_of, evened, mirror, sleeve, unfolded,
};
use crate::cut::divide_at;
use crate::measure::{directions, length, segment_length};
use crate::meet::hits;
use crate::shape::{Line, Node, Piece, backwards, crosses_itself};

/// How far the narrow sleeve's front fold line is set in, at the elbow and at the hem (cm).
const NARROW_IN: f64 = 2.0;
/// The seams that don't meet the side seam lie so far from the front fold line (cm), the narrow
/// sleeve's at the hem a little farther, where it shows less.
const BESIDE: f64 = 2.0;
const NARROW_BESIDE_HEM: f64 = 3.0;
/// The tip of the narrow sleeve's elbow dart lies so far behind the back fold line (cm).
const TIP_BACK: f64 = 1.0;
/// The back seam of the sleeve in two parts leaves the armhole so far below the back fold line, along
/// it, and passes the elbow so far from that line on either part (cm).
const BACK_SEAM: f64 = 4.5;
const ELBOW_APART: f64 = 1.0;
/// The slanting hem of a sleeve with a cuff falls to its lowest place over this width (cm).
const HEM_RUN: f64 = 14.0;
/// How much a sleeve with a cuff is opened when nothing else is asked for (cm).
const WIDER: f64 = 6.0;
/// The elbow of a sleeve that ends above or near it is so far below the underarm line (cm).
const SHORT_ELBOW: f64 = 20.0;
/// A cut from the hem to the cap opens at most so far (cm), and by at most this angle (radians).
const ONE_GAP: f64 = 8.0;
const GAP_TURNS: f64 = 0.5;
/// How far, and how steeply, the fold lines of a short sleeve can be set in for a narrow hem.
const FARTHEST_IN: f64 = 4.0;
const STEEPEST: f64 = 0.2;
/// The narrowest hem of a sleeve without an opening (cm).
const NARROW_HEM: f64 = 14.0;
/// The seams of a short sleeve are at least about so long (cm).
const SHORT_SEAM: f64 = 3.0;
/// How far the parts of a sleeve lie apart (cm).
const APART: f64 = 3.0;
/// How exactly a hem is as wide as was asked (cm).
const EXACT: f64 = 1e-7;

/// What a sleeve is like below its cap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Half wide, with one seam, which meets the side seam.
    #[default]
    Half,
    /// Narrow, with one seam and an elbow dart.
    Narrow,
    /// An upper sleeve and an under sleeve.
    Two,
    /// Straight and wide, gathered or pleated into a cuff.
    Cuff,
    /// Ending above the elbow.
    Short,
    /// Ending at or a little below the elbow.
    ToElbow,
}

impl Kind {
    pub const ALL: [Self; 6] = [Self::Half, Self::Narrow, Self::Two, Self::Cuff, Self::Short, Self::ToElbow];

    /// Its name in commands.
    pub fn key(self) -> &'static str {
        match self {
            Self::Half => "half",
            Self::Narrow => "narrow",
            Self::Two => "twoSeams",
            Self::Cuff => "cuff",
            Self::Short => "short",
            Self::ToElbow => "elbow",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Its hem can come out by itself, from the armhole and the length.
    pub fn free_hem(self) -> bool {
        matches!(self, Self::Cuff | Self::Short | Self::ToElbow)
    }
}

/// What a sleeve is to be like (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    /// From the top of the cap to the hem; with a cuff, to the lower edge of that.
    pub length: f64,
    /// Around the hem, before it is gathered. Without it the hem of a short or a wide sleeve comes out
    /// by itself.
    pub hem: Option<f64>,
    /// As in [`Measures`].
    pub lower: f64,
    pub less: f64,
    /// The half-wide sleeve has an elbow dart.
    pub dart: bool,
    /// How far the back seam of the sleeve in two parts bends out above the elbow, on each part.
    pub bend: f64,
    /// The cuff: around the wrist when it is closed, how high, and how far it goes on past the button and
    /// past the buttonhole.
    pub cuff: f64,
    pub high: f64,
    pub lap: f64,
    /// The slit above the cuff; 0 for none.
    pub slit: f64,
}

impl Plan {
    /// The usual measures of a sleeve of this kind.
    pub fn of(kind: Kind) -> Self {
        let m = Measures::default();
        let (length, hem) = match kind {
            Kind::Half => (m.length, Some(m.hem)),
            Kind::Narrow => (m.length, Some(19.0)),
            Kind::Two => (m.length, Some(18.0)),
            Kind::Cuff => (m.length, None),
            Kind::Short => (24.0, None),
            Kind::ToElbow => (40.0, None),
        };
        Self { kind, length, hem, lower: m.lower, less: m.less, dart: m.dart, bend: 0.8, cuff: 19.0, high: 5.0, lap: 1.5, slit: 7.0 }
    }
}

/// One piece of a sleeve.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: &'static str,
    pub piece: Piece,
    /// What the piece's inner lines are.
    pub names: Vec<&'static str>,
    pub marks: Vec<Mark>,
    /// Where the grain line runs through, and its direction.
    pub grain: (Point, Vec2),
}

impl Part {
    fn moved(self, by: Vec2) -> Self {
        let by = Affine::translate(by);
        let Self { name, piece, names, marks, grain: (at, along) } = self;
        let piece = Piece { outline: piece.outline.turned(by), inner: piece.inner.iter().map(|l| l.turned(by)).collect() };
        Self { name, piece, names, marks: marks.into_iter().map(|m| Mark { at: by * m.at, ..m }).collect(), grain: (by * at, along) }
    }
}

/// A sleeve of any kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Sleeves {
    /// Its pieces, beside each other.
    pub parts: Vec<Part>,
    /// The marks that belong to it on the two armholes.
    pub on_front: Point,
    pub on_back: Point,
    pub check: Check,
}

/// The sleeve `p` describes for the armhole made of the seams `front` and `back`, as [`sleeve`] takes them.
pub fn sleeves(front: &Line, back: &Line, p: &Plan) -> Result<Sleeves, SleeveError> {
    let f = Frame::of(front, back, p.lower, p.less)?;
    let given = [p.length, p.hem.unwrap_or(0.0), p.bend, p.cuff, p.high, p.lap, p.slit];
    if !given.iter().all(|v| v.is_finite()) || p.length > 300.0 {
        return Err(SleeveError::NoSleeve);
    }
    let (parts, check) = match p.kind {
        Kind::Half => {
            let usual = Measures::default();
            let m = Measures { length: p.length, hem: p.hem.unwrap_or(usual.hem), lower: p.lower, less: p.less, dart: p.dart };
            let s = sleeve(front, back, &m)?;
            let grain = Point::new(f.crown.x, s.piece.outline.to_path().bounding_box().center().y);
            (vec![Part { name: "Ärmel", piece: s.piece, names: s.names.to_vec(), marks: s.marks, grain: (grain, Vec2::new(0.0, 1.0)) }], s.check)
        }
        Kind::Narrow => narrow(&f, p)?,
        Kind::Two => two(&f, p)?,
        Kind::Cuff => cuffed(&f, p)?,
        Kind::Short | Kind::ToElbow => short(&f, p)?,
    };
    Ok(Sleeves { parts, on_front: f.on_front, on_back: f.on_back, check })
}

/// How much lower the cap of the sleeve `p` has to be (its `lower`) for the upper arm to be `arm` wide.
pub fn lower_for_arm(front: &Line, back: &Line, p: &Plan, arm: f64) -> Result<f64, SleeveError> {
    let across = Frame::of(front, back, Measures::default().lower, p.less)?;
    // From a cap as high as half the armhole to one of 6 cm.
    let (mut low, mut high) = (-0.2 * across.across, across.under - 0.2 * across.across - 6.0);
    // The upper arm of a sleeve with a dart does not depend on how wide the hem is.
    let hem = if matches!(p.kind, Kind::Half | Kind::Narrow) { Some(18.0) } else { p.hem };
    let wider = |lower: f64| match sleeves(front, back, &Plan { lower, hem, ..*p }) {
        Ok(s) => Ok(s.check.arm),
        // The straight sleeve is wider than its hem was to be, or its cap has no height left.
        Err(SleeveError::HemAtLeast(_) | SleeveError::NoSleeve) => Ok(f64::INFINITY),
        Err(SleeveError::HemAtMost(_) | SleeveError::LongerThan(_) | SleeveError::TooShort) => Ok(0.0),
        Err(e) => Err(e),
    };
    // The highest caps cannot be drawn around every armhole.
    while low < high - 0.5 && wider(low)?.is_infinite() {
        low += 0.25;
    }
    if !(arm.is_finite() && wider(low)? <= arm) {
        return Err(SleeveError::ArmTooNarrow);
    }
    for _ in 0..50 {
        let middle = 0.5 * (low + high);
        if wider(middle)? <= arm { low = middle } else { high = middle }
    }
    match (wider(low)?, wider(high)?) {
        (is, _) if (is - arm).abs() < 0.01 => Ok(low),
        (_, above) if above.is_finite() && above > arm => Err(SleeveError::ArmTooNarrow),
        _ => Err(SleeveError::ArmTooWide),
    }
}

/// Upward and downward, a bound named in tenths of a centimetre.
fn at_least(cm: f64) -> u32 {
    (cm * 10.0 - 1e-6).ceil().max(0.0) as u32
}

fn at_most(cm: f64) -> u32 {
    (cm * 10.0 + 1e-6).floor().max(0.0) as u32
}

/// Make the sleeve with a hem that comes out exactly `asked` wide along its edge: drawing it over the
/// front fold line without a corner makes it a little longer than straight.
fn exact<T>(asked: f64, make: impl Fn(f64) -> Result<T, SleeveError>, hem: impl Fn(&T) -> f64) -> Result<T, SleeveError> {
    let mut width = asked;
    let mut made = make(width)?;
    for _ in 0..12 {
        let off = asked - hem(&made);
        if off.abs() < EXACT {
            break;
        }
        width += off;
        made = make(width)?;
    }
    Ok(made)
}

/// The elbow of a long sleeve whose hem is at `hem_front` at the front.
fn long_elbow(f: &Frame, hem_front: f64) -> Result<f64, SleeveError> {
    // The elbow line is half the way down, less 1 cm, and at least 10.5 cm below the underarm line.
    let least = f.under + 2.0 * (SEAM_MARKS + 2.0) + HEM_UP - f.top;
    elbow_of(f, hem_front).map_err(|_| SleeveError::LongerThan(at_least(least)))
}

/// The hem of a sleeve with an elbow: it falls from `start` over `half` its width to the height of `hem`,
/// where it ends in front of the back fold line run on straight.
fn hem_end(start: Point, half: f64, hem: f64, back: [Point; 2]) -> Result<Point, SleeveError> {
    if half < 0.5 * NARROW_HEM - 0.1 {
        return Err(SleeveError::HemAtLeast(at_least(NARROW_HEM)));
    }
    let farthest = at_height(back[0], back[1], hem).x - 0.1;
    let end = start.x + (half * half - HEM_UP * HEM_UP).sqrt();
    if end > farthest {
        return Err(SleeveError::HemAtMost(at_most(2.0 * (farthest - start.x).hypot(HEM_UP))));
    }
    Ok(Point::new(end, hem))
}

/// The underside of the armhole from the front mark over the side seam to the back fold line, smooth where
/// the sleeve has no seam.
fn underside(f: &Frame) -> Line {
    let mut nodes = f.under_front.nodes.clone();
    let mut back = backwards(&f.under_back()).nodes.into_iter();
    let arrives = directions(&f.under_front, nodes.len().saturating_sub(1)).0;
    if let Some((n, next)) = nodes.last_mut().zip(back.next()) {
        let out = next.h_out - n.p;
        let on = arrives.filter(|a| a.dot(out) > 0.85 * out.hypot());
        n.h_out = on.map_or(next.h_out, |a| n.p + a * out.hypot());
        n.smooth = on.is_some() && n.h_in != n.p;
    }
    nodes.extend(back);
    Line { nodes, closed: false }
}

/// Where the straight line from `a` through `b` first meets `line`.
fn meets(line: &Line, a: Point, b: Point) -> Option<Point> {
    let long = kurbo::Line::new(a - (b - a), b);
    line.iter_segments().find_map(|c| hits(&c, long).first().map(|h| c.eval(h.on_curve)))
}

/// `line` in two parts at `at`.
fn halves(line: &Line, at: Point) -> Option<[Line; 2]> {
    <[Line; 2]>::try_from(divide_at(line, &[at])).ok()
}

/// Two marks on each of the two edges of a seam, as far from the elbow as usual on the shorter one and
/// as far from the seam's ends on the other: what one edge is longer lies between them.
fn pairs(edges: [[&Line; 2]; 2]) -> [[Mark; 2]; 2] {
    let near = |i: usize| edges.iter().filter_map(|e| e.get(i)).map(|l| length(l)).fold(f64::MAX, f64::min);
    let from = [near(0), near(1)].map(|l| l - SEAM_MARKS.min(0.8 * l));
    edges.map(|[upper, lower]| {
        [Mark { name: "Naht oben", at: along_line(upper, from[0]) }, Mark { name: "Naht unten", at: along_line(&backwards(lower), from[1]) }]
    })
}

fn straight(a: Point, b: Point) -> Line {
    Line::polyline([a, b])
}

fn narrow(f: &Frame, p: &Plan) -> Result<(Vec<Part>, Check), SleeveError> {
    let hem = f.top + p.length;
    let hem_front = hem - HEM_UP;
    let elbow = long_elbow(f, hem_front)?;
    let folds = [f.front_mark, Point::new(NARROW_IN, elbow), Point::new(NARROW_IN, hem_front)];
    let back_elbow = Point::new(f.width - SET_IN, elbow);
    let none = SleeveError::NoSleeve;
    let under = underside(f);
    let beside = Vec2::new(BESIDE, 0.0);
    let seam_top = meets(&under, folds[0] + beside, folds[1] + beside).ok_or(none)?;
    let [under_front, under_back] = halves(&under, seam_top).ok_or(none)?;
    let make = |width: f64| {
        let back_hem = hem_end(folds[2], 0.5 * width, hem, [f.back_top, back_elbow])?;
        let seam_hem = folds[2].lerp(back_hem, NARROW_BESIDE_HEM / (back_hem.x - folds[2].x));
        let seam = [seam_top, folds[1] + beside, seam_hem];
        let back = [f.back_top, back_elbow, back_hem];
        let mut u = unfolded(f, [&folds, &back], [&under_front, &backwards(&under_back)], &seam, Some(TIP_BACK)).ok_or(none)?;
        straight_start(&mut u, folds[2]);
        Ok(u)
    };
    let u = exact(p.hem.unwrap_or(NARROW_HEM), make, |u| u.hem)?;

    let around_cap = length(&u.cap);
    let from_side = length(&f.under_front) - length(&under_front);
    let mut marks = vec![Mark { name: "Äe", at: f.front_mark }, Mark { name: "Schulter", at: f.crown }];
    // The sleeve's seam lies before the side seam, which gets a mark of its own.
    marks.push(Mark { name: "h.Äe", at: along_line(&u.cap, around_cap - from_side - f.below - BACK_EASE) });
    marks.push(Mark { name: "Seitennaht", at: along_line(&u.cap, around_cap - from_side) });
    marks.extend(seam_marks(&u));
    let elbow_line = Line::polyline([u.front_seam[1], folds[1], u.tip, u.back_seam[1]]);
    let check = Check { elbow: length(&elbow_line), hem: u.hem, ..one_seam(f, &u) };
    let inner = vec![elbow_line, Line::polyline(folds), straight(f.back_top, back_elbow)];
    Ok((vec![whole(f, u.outline, inner, vec![ELBOW_LINE, FRONT_FOLD, BACK_FOLD], marks)], check))
}

fn seam_marks(u: &Unfolded) -> impl Iterator<Item = Mark> + use<> {
    let [a, b] = [u.front_seam, u.back_seam].map(|[top, middle, end]| [straight(top, middle), straight(middle, end)]);
    pairs([[&a[0], &a[1]], [&b[0], &b[1]]]).into_iter().flatten()
}

/// What is to say about a sleeve with one seam, but for its elbow and hem.
fn one_seam(f: &Frame, u: &Unfolded) -> Check {
    let along = |[a, b, c]: Fold| a.distance(b) + b.distance(c);
    Check {
        ease: length(&u.cap) - f.round,
        arm: across_arm(u.front_seam, u.back_seam, below(u)),
        stretch: along(u.back_seam) - along(u.front_seam),
        ..Check::of(f)
    }
}

/// How far below the underarm the upper arm is measured: on a very short sleeve half the way to its hem.
fn below(u: &Unfolded) -> f64 {
    ARM_BELOW.min(0.5 * (u.front_seam[2].y - u.front_seam[0].y))
}

/// The one piece of a sleeve with one seam.
fn whole(f: &Frame, outline: Line, inner: Vec<Line>, names: Vec<&'static str>, marks: Vec<Mark>) -> Part {
    let grain = Point::new(f.crown.x, outline.to_path().bounding_box().center().y);
    Part { name: "Ärmel", piece: Piece { outline, inner }, names, marks, grain: (grain, Vec2::new(0.0, 1.0)) }
}

fn two(f: &Frame, p: &Plan) -> Result<(Vec<Part>, Check), SleeveError> {
    if !(0.0..=3.0).contains(&p.bend) {
        return Err(SleeveError::BendTooFar);
    }
    let none = SleeveError::NoSleeve;
    let hem = f.top + p.length;
    let hem_front = hem - HEM_UP;
    let elbow = long_elbow(f, hem_front)?;
    let folds = [f.front_mark, Point::new(SET_IN, elbow), Point::new(0.0, hem_front)];
    let back_elbow = Point::new(f.width - SET_IN, elbow);
    let back_fold = mirror(f.back_top, back_elbow);
    let (outer, inner) = (back_elbow + Vec2::new(ELBOW_APART, 0.0), back_elbow - Vec2::new(ELBOW_APART, 0.0));

    // The front seam lies on the underside, the back one, too: what the under sleeve is narrower there,
    // the upper one is wider, mirrored at the fold lines.
    let under = underside(f);
    let beside = Vec2::new(BESIDE, 0.0);
    let seam_top = meets(&under, folds[0] + beside, folds[1] + beside).ok_or(none)?;
    let [under_front, rest] = halves(&under, seam_top).ok_or(none)?;
    let left = length(&rest) - BACK_SEAM;
    if left < 3.0 {
        return Err(none);
    }
    let [middle, under_back] = halves(&rest, along_line(&rest, left)).ok_or(none)?;
    let front_upper = mirror(folds[0], folds[1]);
    let front_lower = mirror(folds[1], folds[2]);
    let cap = f.cap(&under_front, front_upper, &backwards(&under_back), back_fold);

    let make = |width: f64| {
        let end = hem_end(folds[2], 0.5 * width, hem, [f.back_top, back_elbow])?;
        let seam = [seam_top, folds[1] + beside, folds[2].lerp(end, BESIDE / (end.x - folds[2].x))];
        let front = [front_upper * seam[0], (front_upper * seam[1]).midpoint(front_lower * seam[1]), front_lower * seam[2]];

        let mut nodes = cap.clone();
        back_edge(&mut nodes, outer, end, p.bend);
        nodes.push(evened(end, folds[2], front[2], folds[1]));
        nodes.extend([Node::new(front[2], front[2].lerp(folds[2], 1.0 / 3.0), front[2]), Node::corner(front[1])]);
        let upper = Line { nodes, closed: true };

        let mut nodes = middle.nodes.clone();
        back_edge(&mut nodes, inner, end, p.bend);
        nodes.extend([seam[2], seam[1]].map(Node::corner));
        let under = Line { nodes, closed: true };

        // The hem follows the end of the back edge on both.
        let (n, k) = (cap.len() + 1, middle.nodes.len() + 1);
        let around = segment_length(&upper, n) + segment_length(&upper, n + 1) + segment_length(&under, k);
        let ok = |l: &Line| l.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite()) && !crosses_itself(l);
        if ok(&upper) && ok(&under) { Ok((upper, under, around, front, seam)) } else { Err(none) }
    };
    let (upper, lower, hem, front, seam) = exact(p.hem.unwrap_or(NARROW_HEM), make, |m| m.2)?;

    let run = |l: &Line, from: usize, to: usize| Line { nodes: l.nodes.get(from..=to).unwrap_or(&[]).to_vec(), closed: false };
    let (n, k) = (cap.len(), middle.nodes.len());
    let back_edges = [[run(&upper, n - 1, n), run(&upper, n, n + 1)], [run(&lower, k - 1, k), run(&lower, k, k + 1)]];
    let front_edges = [front, seam].map(|[a, b, c]| [straight(a, b), straight(b, c)]);
    let [front_marks, back_marks] = [&front_edges, &back_edges].map(|[a, b]| pairs([[&a[0], &a[1]], [&b[0], &b[1]]]));
    let along = |[a, b]: &[Line; 2]| length(a) + length(b);

    // The back mark is so far from the front one, over the side seam.
    let (around_front, around_middle) = (length(&under_front), length(&middle));
    let back_mark = length(&f.under_front) + f.below + BACK_EASE - around_front;
    let mut on_upper = vec![Mark { name: "Äe", at: f.front_mark }, Mark { name: "Schulter", at: f.crown }];
    let mut on_under = vec![Mark { name: "Seitennaht", at: along_line(&middle, length(&f.under_front) - around_front) }];
    if back_mark <= around_middle {
        on_under.push(Mark { name: "h.Äe", at: along_line(&middle, back_mark) });
    } else {
        let cap = Line { nodes: cap.clone(), closed: false };
        on_upper.push(Mark { name: "h.Äe", at: along_line(&cap, length(&cap) - (back_mark - around_middle)) });
    }
    on_upper.extend(front_marks[0].into_iter().chain(back_marks[0]));
    on_under.extend(front_marks[1].into_iter().chain(back_marks[1]));

    let elbows = [Line::polyline([front[1], folds[1], outer]), straight(seam[1], inner)];
    let level = f.raised + ARM_BELOW;
    let cap = Line { nodes: cap, closed: false };
    let check = Check {
        ease: length(&cap) + around_middle - f.round,
        arm: width_at(&upper, level) + width_at(&lower, level),
        elbow: elbows.iter().map(length).sum(),
        hem,
        stretch: along(&front_edges[1]) - along(&front_edges[0]),
        back_ease: along(&back_edges[0]) - along(&back_edges[1]),
        ..Check::of(f)
    };
    let [upper_elbow, under_elbow] = elbows;
    let down = Vec2::new(0.0, 1.0);
    let under_grain = seam[1].midpoint(inner);
    let boxes = [&upper, &lower].map(|l| l.to_path().bounding_box());
    let mut first = whole(f, upper, vec![upper_elbow, Line::polyline(folds)], vec![ELBOW_LINE, FRONT_FOLD], on_upper);
    first.name = "Oberärmel";
    let second = Part {
        name: "Unterärmel",
        piece: Piece { outline: lower, inner: vec![under_elbow] },
        names: vec![ELBOW_LINE],
        marks: on_under,
        grain: (under_grain, down),
    };
    let second = second.moved(Vec2::new(boxes[0].x1 + APART - boxes[1].x0, 0.0));
    Ok((vec![first, second], check))
}

/// Go on from the last of `nodes` down the back edge of one part: over `elbow` straight to `hem`. Above the
/// elbow it bends out by `bend` and runs into the lower part without a corner.
fn back_edge(nodes: &mut Vec<Node>, elbow: Point, hem: Point, bend: f64) {
    let mut at = Node::corner(elbow);
    if let Some(top) = nodes.last_mut() {
        top.h_out = top.p;
        top.smooth = false;
        let chord = elbow - top.p;
        let out = Vec2::new(chord.y, -chord.x).normalize();
        let up = (elbow - hem).normalize();
        let slant = up.dot(out);
        // Halfway a curve is three eighths of what its handles are off the chord together; where it is
        // farthest off, a little more.
        let mut off = bend * 8.0 / 3.0;
        for _ in 0..if bend > 0.0 { 12 } else { 0 } {
            let long = chord.hypot() / 3.0;
            let (reach, by) = if slant > 1e-3 { (long.min(0.9 * off / slant), up) } else { (long, -chord.normalize()) };
            at.h_in = elbow + by * reach;
            at.smooth = slant > 1e-3;
            top.h_out = top.p + chord / 3.0 + out * (off - (by * reach).dot(out));
            let curve = CubicBez::new(top.p, top.h_out, at.h_in, elbow);
            let most = (1..40).map(|k| (curve.eval(f64::from(k) / 40.0) - top.p).dot(out)).fold(0.0, f64::max);
            off *= bend / most.max(0.1 * bend);
        }
    }
    nodes.push(at);
    nodes.push(Node::corner(hem));
}

/// How wide `outline` is at height `y`.
fn width_at(outline: &Line, y: f64) -> f64 {
    let level = kurbo::Line::new((-1_000.0, y), (1_000.0, y));
    let xs: Vec<f64> = outline.iter_segments().flat_map(|c| hits(&c, level).into_iter().map(move |h| c.eval(h.on_curve).x)).collect();
    let (from, to) = xs.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    (to - from).max(0.0)
}

/// A sleeve without a dart, unfolded: its fold lines run on straight, and its seam beside the front one
/// meets the side seam. `hem` is a point of the hem and its direction toward the back.
struct Tube {
    folds: [Fold; 2],
    unfolded: Unfolded,
}

fn tube(f: &Frame, folds: [[Point; 2]; 2], hem: (Point, Vec2), elbow: Option<f64>) -> Option<Tube> {
    let end = |[a, b]: [Point; 2]| kurbo::Line::new(a, b).crossing_point(kurbo::Line::new(hem.0, hem.0 + hem.1));
    let [front, back] = folds;
    let (front_hem, back_hem) = (end(front)?, end(back)?);
    let level = |a: Point, b: Point| elbow.map_or(a.midpoint(b), |y| at_height(a, b, y));
    let front = [front[0], level(front[0], front_hem), front_hem];
    let back = [back[0], level(back[0], back_hem), back_hem];
    let side = f.side;
    let seam_hem = end([side, side + (front_hem - front[0])])?;
    let seam = [side, level(side, seam_hem), seam_hem];
    let ordered = side.x > front[0].x + 0.5 && front_hem.x < seam_hem.x && seam_hem.x < back_hem.x - 1.0;
    let mut unfolded = ordered.then(|| unfolded(f, [&front, &back], [&f.under_front, &f.under_back()], &seam, None))??;
    straight_start(&mut unfolded, front_hem);
    Some(Tube { folds: [front, back], unfolded })
}

/// Let the hem start at the front seam straight, as it does at the back one: the two ends lie on one line
/// when the seam is sewn.
fn straight_start(u: &mut Unfolded, front_hem: Point) {
    let end = u.front_seam[2];
    let Some(i) = u.outline.nodes.iter().position(|n| n.p == end).filter(|i| *i > 0) else { return };
    u.hem -= segment_length(&u.outline, i - 1);
    if let Some(n) = u.outline.nodes.get_mut(i) {
        n.h_in = end.lerp(front_hem, 1.0 / 3.0);
    }
    u.hem += segment_length(&u.outline, i - 1);
}

/// Leave out points in the middle of a straight edge.
fn without_idle(line: Line) -> Line {
    let n = line.nodes.len();
    let at = |i: usize| line.nodes.get(i % n.max(1)).copied();
    let idle = |i: usize| {
        let (Some(a), Some(b), Some(c)) = (at(i + n - 1), at(i), at(i + 1)) else { return false };
        let plain = a.h_out == a.p && b.h_in == b.p && b.h_out == b.p && c.h_in == c.p;
        plain && (b.p - a.p).normalize().cross((c.p - b.p).normalize()).abs() < 1e-7
    };
    Line { nodes: (0..n).filter(|i| !idle(*i)).filter_map(at).collect(), closed: line.closed }
}

/// A sleeve without a dart, opened toward its hem until that is wide enough.
struct Opened {
    outline: Line,
    fan: Option<Fan>,
    hem: f64,
}

/// Cut at the crown first when `crown_first`, at the back fold line first otherwise, and at more places the
/// more there is to open.
fn opened(f: &Frame, t: &Tube, asked: f64, crown_first: bool) -> Result<Opened, SleeveError> {
    let u = &t.unfolded;
    let outline = without_idle(u.outline.clone());
    let more = asked - u.hem;
    if more < 1e-6 {
        return Ok(Opened { outline, fan: None, hem: u.hem });
    }
    let none = SleeveError::NoSleeve;
    let upright = |x: f64| {
        let level = kurbo::Line::new((x, -1_000.0), (x, 1_000.0));
        let ys = outline.iter_segments().flat_map(|c| hits(&c, level).into_iter().map(move |h| c.eval(h.on_curve).y));
        let (from, to) = ys.fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)));
        Slash { cap: Point::new(x, from), hem: Point::new(x, to) }
    };
    let crown = Slash { cap: f.crown, ..upright(f.crown.x) };
    // The cut at the front goes to a point the cap has already, when there is one.
    let front = 0.5 * (u.front_seam[1].x + f.crown.x);
    let front = upright(if (front - f.front_line.x).abs() < 1.0 { f.front_line.x } else { front });
    let back = Slash { cap: f.back_top, hem: t.folds[1][2] };
    let sets: [Vec<Slash>; 3] = if crown_first {
        [vec![crown], vec![crown, back], vec![front, crown, back]]
    } else {
        [vec![back], vec![crown, back], vec![front, crown, back]]
    };
    // A short sleeve is evenly wide with three cuts; two would pull it to the back.
    let sets = sets.iter().filter(|s| !(crown_first && s.len() == 2));
    let widest = |s: &[Slash]| s.iter().map(|s| 2.0 * s.cap.distance(s.hem) * (0.5 * GAP_TURNS).sin()).fold(f64::MAX, f64::min);
    let count = |s: &[Slash]| s.len() as f64;
    let mut found = None;
    let mut most = 0.0;
    for s in sets {
        let each = more / count(s);
        most = widest(s) * count(s);
        if each <= widest(s) && (each <= ONE_GAP || s.len() == 3) {
            found = Some(s);
            break;
        }
    }
    let slashes = found.ok_or(SleeveError::HemAtMost(at_most(u.hem + most)))?;
    let upright = slashes.iter().position(|s| s.cap == f.crown);
    let ends = [u.back_seam[2], u.front_seam[2]];
    let hem_of = |fan: &Fan| fan.hem.iter().map(|i| segment_length(&fan.outline, *i)).sum::<f64>();
    let make = |width: f64| open(&outline, ends, slashes, (width - u.hem).max(0.0) / count(slashes), upright).ok_or(none);
    let fan = exact(asked, make, hem_of)?;
    if crosses_itself(&fan.outline) {
        return Err(none);
    }
    Ok(Opened { outline: fan.outline.clone(), hem: hem_of(&fan), fan: Some(fan) })
}

/// The one piece of a sleeve without a dart, and what is to say about it. `elbow` is its height on the
/// fold lines.
fn from_tube(f: &Frame, t: &Tube, o: &Opened, elbow: Option<f64>) -> (Part, Check) {
    let u = &t.unfolded;
    let moved = |p: Point| o.fan.as_ref().map_or(p, |fan| fan.moved(p));
    let open_at = |y: f64| o.fan.as_ref().map_or(0.0, |fan| fan.open_at(y));
    let mut marks = vec![Mark { name: "Äe", at: f.front_mark }, Mark { name: "Schulter", at: f.crown }];
    if elbow.is_some_and(|y| u.front_seam[2].y - y > SEAM_MARKS + 1.0) {
        marks.extend(seam_marks(u));
    } else {
        marks.extend([u.front_seam, u.back_seam].map(|s| Mark { name: "Naht", at: s[0].midpoint(s[2]) }));
    }
    let mut marks: Vec<Mark> = marks.into_iter().map(|m| Mark { at: moved(m.at), ..m }).collect();

    let parts_of = |line: &[Point]| o.fan.as_ref().map_or_else(|| vec![Line::polyline(line.iter().copied())], |fan| fan.line(line));
    let elbow_line = [u.front_seam[1], t.folds[0][1], t.folds[1][1], u.back_seam[1]];
    let mut inner = vec![];
    let mut names = vec![];
    if elbow.is_some() {
        inner.extend(parts_of(&elbow_line));
        names.resize(inner.len(), ELBOW_LINE);
    }
    // The back fold line opens; it is no line any more then.
    let back_opens = o
        .fan
        .as_ref()
        .is_some_and(|fan| fan.moved(t.folds[1][2] + Vec2::new(1e-3, 0.0)).distance(fan.moved(t.folds[1][2] - Vec2::new(1e-3, 0.0))) > 0.01);
    for (fold, name, there) in [(t.folds[0], FRONT_FOLD, true), (t.folds[1], BACK_FOLD, !back_opens)] {
        if there {
            inner.extend(parts_of(&[fold[0], fold[2]]));
            names.resize(inner.len(), name);
        }
    }
    // Measured where it is now: smooth over the ends of the cuts, it can be a trifle longer or shorter.
    let end = moved(u.back_seam[0]);
    let to = o.outline.nodes.iter().position(|n| n.p.distance(end) < 1e-6).map_or(0, |i| i + 1);
    let cap = Line { nodes: o.outline.nodes.get(..to).unwrap_or(&[]).to_vec(), closed: false };
    let cap = if o.fan.is_some() { cap } else { u.cap.clone() };
    marks.insert(2, Mark { name: "h.Äe", at: along_line(&cap, length(&cap) - f.below - BACK_EASE) });
    let level = 0.5 * (u.front_seam[0].y + u.back_seam[0].y) + below(u);
    let mut check = one_seam(f, u);
    check.ease = length(&cap) - f.round;
    check.arm += open_at(level);
    check.elbow = elbow.map_or(0.0, |y| length(&Line::polyline(elbow_line)) + open_at(y));
    check.hem = o.hem;
    (whole(f, o.outline.clone(), inner, names, marks), check)
}

fn cuffed(f: &Frame, p: &Plan) -> Result<(Vec<Part>, Check), SleeveError> {
    if !((2.0..=8.0).contains(&p.high) && (0.5..=4.0).contains(&p.lap) && (10.0..=60.0).contains(&p.cuff)) {
        return Err(SleeveError::NoCuff);
    }
    if !(0.0..=15.0).contains(&p.slit) {
        return Err(SleeveError::SlitTooLong);
    }
    let hem_front = f.top + p.length - HEM_UP;
    let elbow = long_elbow(f, hem_front)?;
    // Half the cuff's height is left on the sleeve, which falls over the cuff by that much.
    let start = Point::new(0.0, hem_front - 0.5 * p.high);
    let slope = Vec2::new((HEM_RUN * HEM_RUN - HEM_UP * HEM_UP).sqrt(), HEM_UP);
    let back_end = start + slope * (f.width / slope.x);
    let t = tube(f, [[f.front_mark, start], [f.back_top, back_end]], (start, slope), Some(elbow)).ok_or(SleeveError::NoSleeve)?;
    let straight_hem = t.unfolded.hem;
    let asked = p.hem.unwrap_or(straight_hem + WIDER);
    if asked < straight_hem - 1e-6 {
        return Err(SleeveError::HemAtLeast(at_least(straight_hem)));
    }
    if asked < p.cuff {
        return Err(SleeveError::CuffTooWide);
    }
    let o = opened(f, &t, asked, false)?;
    let (mut part, mut check) = from_tube(f, &t, &o, Some(elbow));
    if p.slit > 0.0 {
        // In the middle of the gap at the back fold line.
        let gap = o.fan.as_ref().and_then(|fan| fan.gaps.last().copied());
        let from = match gap {
            Some([a, b]) => o.outline.nearest(a.midpoint(b)).map_or(a, |near| near.p),
            None => back_end,
        };
        let top = o.fan.as_ref().map_or(f.back_top, |fan| fan.moved(f.back_top));
        part.piece.inner.push(straight(from, from + (top - from).normalize() * p.slit));
        part.names.push("Schlitz");
        part.marks.push(Mark { name: "Schlitz", at: from });
    }

    let long = p.cuff + 2.0 * p.lap;
    let b = part.piece.outline.to_path().bounding_box();
    let line = |x: f64| straight(Point::new(x, 0.0), Point::new(x, p.high));
    let ends = [p.lap, p.lap + p.cuff];
    let cuff = Part {
        name: "Bündchen",
        piece: Piece { outline: Line::polygon([(0.0, 0.0), (long, 0.0), (long, p.high), (0.0, p.high)]), inner: ends.map(line).to_vec() },
        names: vec!["Übertritt", "Untertritt"],
        marks: ends.map(|x| Mark { name: "Bündchen", at: Point::new(x, 0.0) }).to_vec(),
        grain: (Point::new(0.5 * long, 0.5 * p.high), Vec2::new(1.0, 0.0)),
    };
    check.cuff = long;
    check.gather = check.hem - p.cuff;
    Ok((vec![part, cuff.moved(Vec2::new(b.center().x - 0.5 * long, b.y1 + APART))], check))
}

fn short(f: &Frame, p: &Plan) -> Result<(Vec<Part>, Check), SleeveError> {
    let none = SleeveError::NoSleeve;
    let least = f.under - f.top + SHORT_SEAM;
    if p.length < least {
        return Err(SleeveError::LongerThan(at_least(least)));
    }
    let elbow = f.under + SHORT_ELBOW;
    let asked = Point::new(f.crown.x, f.top + p.length);
    let has_elbow = (asked.y > elbow + 2.0).then_some(elbow);
    // The sleeve with its fold lines set in by `by` at the elbow line, as long as it was asked to be
    // below the top of the cap.
    let make = |by: f64| {
        let front = [f.front_mark, Point::new(by, elbow)];
        let back = [f.back_top, Point::new(f.width - by, elbow)];
        let along = if p.kind == Kind::Short {
            // Square to the back fold line.
            let down = back[1] - back[0];
            Vec2::new(down.y, -down.x)
        } else {
            // As the hem of the long sleeve runs.
            let wide = at_height(back[0], back[1], asked.y).x - at_height(front[0], front[1], asked.y).x;
            Vec2::new(wide, HEM_UP)
        };
        let mut through = asked;
        let mut made = tube(f, [front, back], (through, along), has_elbow).ok_or(none)?;
        for _ in 0..8 {
            let edge =
                meets(&backwards(&made.unfolded.outline), Point::new(asked.x, asked.y + 20.0), Point::new(asked.x, asked.y - 5.0)).ok_or(none)?;
            let off = asked.y - edge.y;
            if off.abs() < EXACT {
                break;
            }
            through.y += off;
            made = tube(f, [front, back], (through, along), has_elbow).ok_or(none)?;
        }
        Ok(made)
    };
    let reach = (asked.y - f.front_mark.y) / (elbow - f.front_mark.y);
    let farthest = (FARTHEST_IN / reach).min(STEEPEST * (elbow - f.front_mark.y));
    let mut t = make(SET_IN.min(farthest))?;
    let mut hem = t.unfolded.hem;
    if let Some(asked) = p.hem {
        let widest = make(0.0)?;
        if asked >= widest.unfolded.hem {
            t = widest;
        } else {
            let tightest = make(farthest)?.unfolded.hem;
            if asked < tightest - 1e-6 {
                return Err(SleeveError::HemAtLeast(at_least(tightest)));
            }
            // The hem gets narrower at both fold lines, twice each.
            let (mut wide, mut tight) = (0.0, farthest);
            for _ in 0..40 {
                let by = 0.5 * (wide + tight);
                t = make(by)?;
                if (t.unfolded.hem - asked).abs() < EXACT {
                    break;
                }
                if t.unfolded.hem > asked { wide = by } else { tight = by }
            }
        }
        hem = asked;
    }
    let o = opened(f, &t, hem, true)?;
    let (part, check) = from_tube(f, &t, &o, has_elbow);
    Ok((vec![part], check))
}

//! The set-in sleeve that belongs to an armhole. It is drawn folded, from the front fold line at the
//! left to the back one at the right, and then unfolded: the part of the underside at the front is
//! mirrored at the front fold line, the part at the back at the back one.
//!
//! All measures of the armhole come from its two seams: how long they are, how high, and how wide.

use kurbo::{Affine, ParamCurve, Point, Shape, Vec2};

use crate::cut::divide_at;
use crate::measure::{directions, length, place_on, seams};
use crate::meet::hits;
use crate::over::{Over, over};
use crate::shape::{Line, Node, Piece, backwards, crosses_itself};

/// How far the elbow line is above the middle between the underarm line and the hem (cm).
const ELBOW_UP: f64 = 1.0;
/// How far the front end of the hem is above the back end (cm).
const HEM_UP: f64 = 2.0;
/// How far the fold lines are set in at the elbow (cm).
const SET_IN: f64 = 1.0;
/// How far the cap bends out between the front line and its top, and between its top and the back (cm).
const FRONT_BEND: f64 = 1.2;
const BACK_BEND: f64 = 1.0;
/// The underarm point lies so far above the underarm line (cm).
const UNDER_UP: f64 = 0.5;
/// What the sleeve has to spare between its seam and the back mark (cm).
const BACK_EASE: f64 = 0.5;
/// The marks on the sleeve's seam lie so far above and below the elbow line (cm).
const SEAM_MARKS: f64 = 9.5;
/// The width of the upper arm is measured so far below the underarm points (cm).
const ARM_BELOW: f64 = 5.0;

/// Why there is no sleeve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SleeveError {
    #[error("This seam is no armhole: it must bend from the shoulder down to the side seam")]
    NoArmhole,
    #[error("The hem is too wide for an elbow dart: make it narrower or leave the dart out")]
    HemTooWide,
    #[error("The sleeve is too short to be drawn: draw it longer and cut it off")]
    TooShort,
    #[error("With these measures there is no sleeve")]
    NoSleeve,
    #[error("A dart that cannot be closed lies in the armhole. Draw the sleeve first, or turn the dart to another place")]
    DartInArmhole,
}

/// An upper arm narrower than this is most likely made from a part of an armhole (cm). Usual are 28 to 36.
pub const NARROW_ARM: f64 = 22.0;

/// The whole armhole that seam number `seam` of `outline` is a part of: an open dart in it counts as
/// closed. It is where it is on the piece at its lower end, beside the side seam.
pub fn armhole(outline: &Line, seam: usize) -> Result<Over, SleeveError> {
    let whole = over(outline, seam).ok_or(SleeveError::NoArmhole)?;
    if whole.blocked { Err(SleeveError::DartInArmhole) } else { Ok(whole.lowest_stays()) }
}

/// What the sleeve is to be like (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// From the top of the cap to the hem.
    pub length: f64,
    /// Around the hem, when there is an elbow dart.
    pub hem: f64,
    /// Added to a fifth of the armhole's width, by which the cap is lower than half the armhole's
    /// height. More makes the cap flatter and the sleeve wider.
    pub lower: f64,
    /// Taken off half the way around the armhole. More makes the sleeve narrower, with less ease.
    pub less: f64,
    /// The back fold line bends at the elbow, which leaves a dart there. Without it the fold lines run
    /// on straight, and the hem is as wide as they leave it.
    pub dart: bool,
}

impl Default for Measures {
    fn default() -> Self {
        Self { length: 60.0, hem: 22.0, lower: 1.0, less: 0.5, dart: true }
    }
}

/// What there is to check on a sleeve (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Around the armhole, its two heights together, and how wide it is.
    pub round: f64,
    pub high: f64,
    pub across: f64,
    /// The folded sleeve's width, and the height of its cap.
    pub width: f64,
    pub cap: f64,
    /// How much longer the cap is than the armhole.
    pub ease: f64,
    /// Around the upper arm, and around the hem with the dart closed.
    pub arm: f64,
    pub hem: f64,
    /// How much longer the back edge of the sleeve's seam is than the front one, which is stretched.
    pub stretch: f64,
}

/// A mark on a seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub name: &'static str,
    pub at: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sleeve {
    /// The sleeve, with its elbow line and its two fold lines.
    pub piece: Piece,
    pub names: [&'static str; 3],
    pub marks: Vec<Mark>,
    /// The marks that belong to them on the two armholes.
    pub on_front: Point,
    pub on_back: Point,
    pub check: Check,
}

/// One armhole seam: from the shoulder down to the side seam, which lies to the right.
struct Armhole {
    line: Line,
    /// From the pieces' place to this one, and back.
    mirrored: bool,
    high: f64,
    across: f64,
    under: Point,
}

impl Armhole {
    fn of(seam: &Line) -> Result<Self, SleeveError> {
        let mut line = seam.clone();
        line.closed = false;
        let ends = |l: &Line| Some((l.nodes.first()?.p, l.nodes.last()?.p));
        let (first, last) = ends(&line).filter(|(a, b)| a.is_finite() && b.is_finite()).ok_or(SleeveError::NoArmhole)?;
        if first.y > last.y {
            line = backwards(&line);
        }
        let bounds = line.to_path().bounding_box();
        let under = first.y.max(last.y);
        let side = if first.y > last.y { first.x } else { last.x };
        // The armhole bends away from the side seam.
        let mirrored = bounds.x1 - side > side - bounds.x0;
        if mirrored {
            line = line.turned(MIRROR);
        }
        let under = Point::new(if mirrored { -side } else { side }, under);
        let bounds = line.to_path().bounding_box();
        let (high, across) = (under.y - bounds.y0, under.x - bounds.x0);
        let deep = under.y > bounds.y1 - 0.5 && high > across && across > 1.0 && high < 200.0;
        if !deep {
            return Err(SleeveError::NoArmhole);
        }
        Ok(Self { line, mirrored, high, across, under })
    }

    /// The part of the armhole from `up` above the underarm point down to that point.
    fn lower(&self, up: f64) -> Option<Line> {
        let y = self.under.y - up;
        let level = kurbo::Line::new((self.under.x - 1_000.0, y), (self.under.x + 1_000.0, y));
        let places = |c: kurbo::CubicBez| hits(&c, level).into_iter().map(move |h| c.eval(h.on_curve));
        // The last place on the way down.
        let at = self.line.iter_segments().flat_map(places).last()?;
        divide_at(&self.line, &[at]).pop()
    }

    /// The place on the piece of a place on this line.
    fn back(&self, p: Point) -> Point {
        if self.mirrored { MIRROR * p } else { p }
    }
}

const MIRROR: Affine = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

/// The mirror line through `a` and `b`.
fn mirror(a: Point, b: Point) -> Affine {
    Affine::reflect(a, b - a)
}

/// Where the straight line through `a` and `b` is at height `y`.
fn at_height(a: Point, b: Point, y: f64) -> Point {
    a + (b - a) * ((y - a.y) / (b.y - a.y))
}

/// How long the handles are, as a share of the way to where the tangents of `a` (toward `corner`) and
/// `b` meet, so that the curve bends `by` off its chord in the middle.
fn share(a: Point, corner: Point, b: Point, by: f64) -> f64 {
    let chord = b - a;
    let off = ((corner - a).cross(chord) / chord.hypot()).abs();
    (by / (0.75 * off)).clamp(0.2, 0.9)
}

/// The sleeve for the armhole made of the seams `front` and `back`, each an open line on its piece,
/// which stands upright (y points down).
pub fn sleeve(front: &Line, back: &Line, m: &Measures) -> Result<Sleeve, SleeveError> {
    let (front, back) = (Armhole::of(front)?, Armhole::of(back)?);
    let round = length(&front.line) + length(&back.line);
    let (high, across) = (front.high + back.high, front.across + back.across);
    let none = SleeveError::NoSleeve;
    let measures = [m.length, m.hem, m.lower, m.less];
    if !measures.iter().all(|v| v.is_finite()) || m.length > 300.0 {
        return Err(none);
    }

    // The folded sleeve. The front fold line starts at x = 0.
    let top = 0.2 * across + m.lower;
    let under = 0.5 * high;
    let front_mark = Point::new(0.0, under - 0.25 * across);
    let hem = top + m.length;
    let hem_front = hem - HEM_UP;
    let elbow = under + 0.5 * (hem_front - under) - ELBOW_UP;
    let slant = 0.5 * round - m.less;
    let rise = front_mark.y - top;
    let cap = under - top;
    if !(rise > 1.0 && slant > rise + 1.0) {
        return Err(none);
    }
    if elbow < under + SEAM_MARKS + 1.0 {
        return Err(SleeveError::TooShort);
    }
    let width = (slant * slant - rise * rise).sqrt();
    let crown = Point::new(0.5 * width + 1.0, top);
    let front_corner = Point::new(0.5 * crown.x, top);
    let front_line = front_mark.midpoint(front_corner);
    let aid = Point::new(0.5 * width - 1.0, under);
    let edge = Point::new(width, top + 0.25 * across + 0.5);
    // Half a centimetre in on the slanting line to the crown.
    let back_top = edge + (crown - edge).normalize() * 0.5;

    let front_elbow = Point::new(SET_IN, elbow);
    let back_elbow = Point::new(width - SET_IN, elbow);
    let (front_hem, back_hem) = if m.dart {
        let start = Point::new(SET_IN, hem_front);
        let half = 0.5 * m.hem;
        if half <= HEM_UP + 1.0 || half > 200.0 {
            return Err(none);
        }
        let end = Point::new(start.x + (half * half - HEM_UP * HEM_UP).sqrt(), hem);
        // The dart opens between the hem's end and the fold line run on straight.
        if end.x > at_height(back_top, back_elbow, hem).x - 0.1 {
            return Err(SleeveError::HemTooWide);
        }
        (start, end)
    } else {
        (at_height(front_mark, front_elbow, hem_front), at_height(back_top, back_elbow, hem))
    };

    // The lower part of the front armhole is the sleeve's, too: laid on at the front mark and turned
    // so that it ends on the raised underarm line.
    let raised = under - UNDER_UP;
    let own = front.lower(0.25 * across).ok_or(SleeveError::NoArmhole)?;
    let (from, to) = own.nodes.first().zip(own.nodes.last()).map(|(a, b)| (a.p, b.p)).ok_or(SleeveError::NoArmhole)?;
    let reach = to - from;
    let sine = (raised - front_mark.y) / reach.hypot();
    if !(-1.0..=1.0).contains(&sine) {
        return Err(none);
    }
    let turn = sine.asin() - reach.atan2();
    let lay = Affine::translate(front_mark.to_vec2()) * Affine::rotate(turn) * Affine::translate(-from.to_vec2());
    let under_front = own.turned(lay);
    let seam_top = lay * to;

    // The seam runs beside the front fold line, always as far from it.
    let beside = seam_top.x - at_height(front_mark, front_elbow, raised).x;
    let seam_elbow = Point::new(front_elbow.x + beside, elbow);
    let on_hem = (front_hem.x + beside - front_hem.x) / (back_hem.x - front_hem.x);
    let seam_hem = front_hem.lerp(back_hem, on_hem);
    if !(beside > 0.5 && seam_top.x < aid.x && on_hem < 0.9 && back_hem.x < back_elbow.x + 20.0) {
        return Err(none);
    }

    // Unfold it.
    let front_upper = mirror(front_mark, front_elbow);
    let front_lower = mirror(front_elbow, front_hem);
    let back_fold = mirror(back_top, back_elbow);
    let front_seam = [front_upper * seam_top, (front_upper * seam_elbow).midpoint(front_lower * seam_elbow), front_lower * seam_hem];
    let back_seam = [seam_top, seam_elbow, seam_hem].map(|p| back_fold * p);

    let nodes = backwards(&under_front.turned(front_upper)).nodes;
    // From the front mark the cap follows the straight line to the middle; it starts in the
    // direction the armhole arrives in.
    let along = front_line - front_mark;
    let so_far = Line { nodes, closed: false };
    let arrives = directions(&so_far, so_far.nodes.len().saturating_sub(1)).0;
    let mut nodes = so_far.nodes;
    if let Some(n) = nodes.last_mut() {
        let arrives = arrives.unwrap_or_else(|| along.normalize());
        n.p = front_mark;
        n.h_out = front_mark + arrives * (along.hypot() / 3.0);
        n.smooth = true;
    }
    let k = share(front_line, front_corner, crown, FRONT_BEND);
    nodes.push(Node { smooth: true, ..Node::new(front_line, front_line - along / 3.0, front_line.lerp(front_corner, k)) });
    // The back of the cap arrives in the direction in which the underside goes on once unfolded.
    let raised_aid = at_height(back_top, aid, raised);
    let away = (back_fold * raised_aid - back_top).normalize();
    let chord = back_top - crown;
    let bends = |v: Vec2| (v.cross(chord) / chord.hypot()).abs();
    let handle = (BACK_BEND / (0.375 * (bends(Vec2::new(1.0, 0.0)) + bends(away)))).clamp(0.1 * chord.hypot(), 0.6 * chord.hypot());
    nodes.push(Node { smooth: true, ..Node::new(crown, crown.lerp(front_corner, k), crown + Vec2::new(handle, 0.0)) });
    nodes.push(Node { smooth: true, ..Node::new(back_top, back_top - away * handle, back_fold * back_top.lerp(raised_aid, 0.65)) });
    let [back_under, back_side, back_end] = back_seam;
    nodes.push(Node::new(back_under, back_fold * seam_top.lerp(raised_aid, 0.6), back_under));
    let cap_line = Line { nodes: nodes.clone(), closed: false };
    let around_cap = length(&cap_line);
    nodes.push(Node::corner(back_side));
    nodes.push(Node::corner(back_end));
    if m.dart {
        nodes.extend([back_fold * back_hem, back_elbow, back_hem].map(Node::corner));
    } else {
        nodes.push(evened(back_end, back_hem, front_hem, back_elbow));
    }
    let [front_under, front_side, front_end] = front_seam;
    nodes.push(evened(back_hem, front_hem, front_end, front_elbow));
    nodes.push(Node::corner(front_end));
    nodes.push(Node::corner(front_side));
    let mut outline = Line { nodes, closed: true };
    // The hem's two ends are straight on into its curve.
    if !m.dart
        && let Some(n) = outline.nodes.iter_mut().find(|n| n.p == back_end)
    {
        n.h_out = back_end.lerp(back_hem, 1.0 / 3.0);
    }
    if outline.nodes.iter().any(|n| !(n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite())) || crosses_itself(&outline) {
        return Err(none);
    }

    let own_ends = outline.nearest(front_side).zip(outline.nearest(back_side));
    let elbow_line = own_ends.map(|_| Line::polyline([front_side, front_elbow, back_elbow, back_side])).ok_or(none)?;
    let inner = vec![
        elbow_line,
        Line::polyline([front_mark, front_elbow, front_hem]),
        Line::polyline(if m.dart { vec![back_top, back_elbow] } else { vec![back_top, back_elbow, back_hem] }),
    ];

    // The back mark is a quarter of the back armhole's height up; the sleeve has a little to spare.
    let below = back.lower(0.25 * back.high).ok_or(SleeveError::NoArmhole)?;
    let on_back = below.nodes.first().map(|n| back.back(n.p)).ok_or(SleeveError::NoArmhole)?;
    let back_mark = seams(&cap_line).first().map(|s| (*s, around_cap - length(&below) - BACK_EASE)).map(|(s, cm)| {
        let whole = crate::measure::Seam { to: cap_line.nodes.len() - 1, length: around_cap, end: back_under, ..s };
        place_on(&cap_line, &whole, cm)
    });
    let mut marks = vec![Mark { name: "Äe", at: front_mark }, Mark { name: "Schulter", at: crown }];
    marks.extend(back_mark.map(|at| Mark { name: "h.Äe", at }));
    for [from, middle, to] in [front_seam, back_seam] {
        for (end, name) in [(from, "Naht oben"), (to, "Naht unten")] {
            let way = end - middle;
            marks.push(Mark { name, at: middle + way.normalize() * SEAM_MARKS.min(0.8 * way.hypot()) });
        }
    }

    let level = 0.5 * (front_under.y + back_under.y) + ARM_BELOW;
    let across_arm = |a: Point, b: Point| at_height(a, b, level).x;
    let along_seam = |[a, b, c]: [Point; 3]| a.distance(b) + b.distance(c);
    let check = Check {
        round,
        high,
        across,
        width,
        cap,
        ease: around_cap - round,
        arm: across_arm(back_under, back_side) - across_arm(front_under, front_side),
        hem: 2.0 * front_hem.distance(back_hem),
        stretch: along_seam(back_seam) - along_seam(front_seam),
    };
    Ok(Sleeve {
        piece: Piece { outline, inner },
        names: ["Ellenbogenlinie", "Vordere Ärmelmitte", "Hintere Ärmelmitte"],
        marks,
        on_front: front.back(from),
        on_back,
        check,
    })
}

/// The point `p` of the hem between `before` and `after`, where it crosses the fold line that comes
/// from `fold`: the hem runs through it square to that line, without a corner.
fn evened(before: Point, p: Point, after: Point, fold: Point) -> Node {
    let down = (p - fold).normalize();
    let square = Vec2::new(-down.y, down.x);
    let side = |q: Point| square * ((q - p).dot(square) / 3.0);
    Node { smooth: true, ..Node::new(p, p + side(before), p + side(after)) }
}

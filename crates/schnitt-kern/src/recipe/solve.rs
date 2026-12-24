//! Working out the objects of a pattern file one after the other, as the file lists them: every
//! object only hangs on earlier ones.
//!
//! What an object means is only taken as known where the files, their users' documentation and
//! geometry agree. Anything else is told as unsolved, not guessed.

use std::collections::HashMap;

use kurbo::common::solve_cubic;
use kurbo::{Affine, ParamCurve, ParamCurveArclen, Point, Vec2};
use roxmltree::Node as Element;

use super::formula::{Formula, FormulaError, plain_name};
use super::measures::bare;
use super::{Fault, Unsolved, names_measure};
use crate::block::{self, Handle, Reader, calculated, direction, within};
use crate::measure::segment_length;
use crate::shape::{Line, SAME};

/// Nothing lies farther out than this (cm).
const FAR: f64 = 1e5;
/// So many segments of curves are measured or cut at most.
const MOST_WORK: usize = 300_000;
/// How exactly a place on a curve is worked out (cm).
const EXACT: f64 = 1e-9;

/// The values that do not hang on the drawing.
pub(super) struct Values {
    /// The variables, with their `#`.
    pub variables: HashMap<String, Result<f64, FormulaError>>,
    /// The measures without their `@`, in the file's unit.
    pub measures: HashMap<String, f64>,
}

impl Values {
    /// What `name` stands for, unless it is something of the drawing.
    pub fn of(&self, name: &str) -> Result<f64, FormulaError> {
        if name.starts_with('#') {
            return match self.variables.get(name) {
                Some(Ok(v)) => Ok(*v),
                Some(Err(e)) => Err(e.clone().within(name)),
                None => Err(FormulaError::Unknown(name.to_owned())),
            };
        }
        let known = names_measure(name).then(|| self.measures.get(&bare(name))).flatten();
        known.copied().ok_or_else(|| FormulaError::Unknown(name.to_owned()))
    }
}

/// A curve with what formulas call it.
#[derive(Clone)]
struct Curve {
    line: Line,
    /// `Spl` or `SplPath` and the names of the points at its ends. None for one that has no name we know.
    name: Option<(&'static str, String, String)>,
}

/// What an object turns out to be.
enum Made {
    Point(Point),
    Curve(Curve),
    Copies(Vec<Copy>),
    Nothing,
}

/// One copy that an operation makes: its id, its name if it is a point, and what it is.
type Copy = (String, String, Made);

pub(super) struct Solver<'v> {
    values: &'v Values,
    /// Centimetres to one unit of the file.
    scale: f64,
    points: HashMap<String, Point>,
    curves: HashMap<String, Curve>,
    /// What an object is called when it is told, by its id.
    titles: HashMap<String, String>,
    /// The points by their names. None for one that was not worked out or whose name is there twice.
    named: HashMap<String, Option<Point>>,
    /// Lengths and angles of curves by their names, in the file's unit.
    lengths: HashMap<String, Option<f64>>,
    /// The names of copied points, by their ids.
    copied: HashMap<String, String>,
    work: usize,
}

/// The line of a point tool: through a point in a direction of length 1.
type Axis = (Point, Vec2);

fn unit(v: Vec2) -> Result<Vec2, Fault> {
    if v.hypot() < SAME { Err(Fault::NoDirection) } else { Ok(v.normalize()) }
}

/// The angle of `v` in degrees from 0 up to 360, where y grows downwards.
fn degrees(v: Vec2) -> f64 {
    let angle = (-v.y).atan2(v.x).to_degrees().rem_euclid(360.0);
    // A hair below 360 is a level line, too.
    if angle > 360.0 - 1e-9 { 0.0 } else { angle }
}

/// Where two lines meet, however far they run.
fn meeting((p, u): Axis, (q, v): Axis) -> Result<Point, Fault> {
    let cross = u.cross(v);
    if cross.abs() < 1e-9 {
        return Err(Fault::NoMeeting);
    }
    Ok(p + u * ((q - p).cross(v) / cross))
}

/// Where the circle around `center` cuts the axis: how far along it, the nearer one first.
fn on_circle((p, u): Axis, center: Point, radius: f64) -> Result<[f64; 2], Fault> {
    let middle = (center - p).dot(u);
    let off = (p + u * middle).distance(center);
    if off.is_nan() || off > radius + EXACT {
        return Err(Fault::NoMeeting);
    }
    let half = (radius * radius - off * off).max(0.0).sqrt();
    Ok([middle - half, middle + half])
}

/// What two circles share, right of the way from the first centre to the second, or left of it.
fn circles((a, r): (Point, f64), (b, s): (Point, f64), right: bool) -> Result<Point, Fault> {
    let u = unit(b - a)?;
    let d = a.distance(b);
    let along = (d * d + r * r - s * s) / (2.0 * d);
    let square = r * r - along * along;
    if r < 0.0 || s < 0.0 || square < -EXACT {
        return Err(Fault::NoMeeting);
    }
    let side = if right { 1.0 } else { -1.0 };
    Ok(a + u * along + Vec2::new(-u.y, u.x) * (side * square.max(0.0).sqrt()))
}

impl<'v> Solver<'v> {
    pub fn new(scale: f64, values: &'v Values) -> Self {
        Self {
            values,
            scale,
            points: HashMap::new(),
            curves: HashMap::new(),
            titles: HashMap::new(),
            named: HashMap::new(),
            lengths: HashMap::new(),
            copied: HashMap::new(),
            work: 0,
        }
    }

    /// Work out one draft block. What could not be told comes back.
    pub fn draft(&mut self, draft: &Element<'_, '_>) -> Vec<Unsolved> {
        let block = draft.attribute("name").unwrap_or_default().trim().to_owned();
        let mut unsolved = vec![];
        for e in calculated(draft) {
            let title = title(&e);
            if let Some(id) = e.attribute("id") {
                self.titles.insert(id.to_owned(), title.clone());
            }
            let made = self.make(&e).and_then(|made| if fits(&made) { Ok(made) } else { Err(Fault::Far) });
            match made {
                Ok(made) => self.keep(e.attribute("id").unwrap_or_default(), e.attribute("name").unwrap_or_default(), made),
                Err(fault) => {
                    if e.has_tag_name("point") {
                        self.name(e.attribute("name").unwrap_or_default(), None);
                    }
                    self.forget(&e, &title);
                    unsolved.push(Unsolved { block: block.clone(), object: title, fault });
                }
            }
        }
        unsolved
    }

    /// What was worked out, for putting the blocks together.
    pub fn reader(self) -> Reader {
        let curves = self.curves.into_iter().map(|(id, c)| (id, c.line)).collect();
        Reader { scale: self.scale, points: self.points, curves, names: self.copied, ..Reader::default() }
    }

    fn keep(&mut self, id: &str, name: &str, made: Made) {
        match made {
            Made::Point(p) => {
                self.points.insert(id.to_owned(), p);
                self.name(name, Some(p));
            }
            Made::Curve(curve) => {
                self.curves.insert(id.to_owned(), curve);
            }
            Made::Copies(copies) => {
                for (id, name, made) in copies {
                    if matches!(made, Made::Point(_)) {
                        self.copied.insert(id.clone(), name.clone());
                    }
                    self.titles.insert(id.clone(), if name.is_empty() { id.clone() } else { name.clone() });
                    self.keep(&id, &name, made);
                }
            }
            Made::Nothing => {}
        }
    }

    fn name(&mut self, name: &str, p: Option<Point>) {
        let name = plain_name(name);
        if !name.is_empty() {
            let twice = self.named.contains_key(&name);
            self.named.insert(name, p.filter(|_| !twice));
        }
    }

    /// Remember the names of the copies that an operation could not make, so that what hangs on them
    /// can tell.
    fn forget(&mut self, e: &Element<'_, '_>, title: &str) {
        let suffix = e.attribute("suffix").unwrap_or_default();
        let ids = |part| within(e, part).filter_map(|n| n.attribute("idObject")).map(str::to_owned).collect::<Vec<_>>();
        for id in ids("destination") {
            self.titles.insert(id, title.to_owned());
        }
        for source in ids("source") {
            if let Some(name) = self.titles.get(&source).map(|t| format!("{t}{suffix}")) {
                self.name(&name, None);
            }
        }
    }

    fn length_name(&mut self, name: String, value: f64) {
        let twice = self.lengths.contains_key(&name);
        self.lengths.insert(name, (!twice).then_some(value));
    }

    // ---- Names in formulas ----

    fn value(&self, name: &str, current: Option<f64>) -> Result<f64, FormulaError> {
        if name == "CurrentLength" {
            return current.ok_or_else(|| FormulaError::Unknown(name.to_owned()));
        }
        if let Some(known) = self.lengths.get(name) {
            return known.ok_or_else(|| FormulaError::Several(name.to_owned()));
        }
        if let Some(ends) = name.strip_prefix("Line_") {
            let (a, b) = self.between(ends, name)?;
            return Ok(a.distance(b) / self.scale);
        }
        if let Some(ends) = name.strip_prefix("AngleLine_") {
            let (a, b) = self.between(ends, name)?;
            return if a.distance(b) < SAME {
                Err(FormulaError::NoNumber("two points lie on each other, so they have no angle"))
            } else {
                Ok(degrees(b - a))
            };
        }
        self.values.of(name)
    }

    /// The two points that `ends` names, as in `A_B`. A name may hold a `_` itself.
    fn between(&self, ends: &str, whole: &str) -> Result<(Point, Point), FormulaError> {
        let halves = ends.match_indices('_').filter_map(|(i, _)| Some((ends.get(..i)?, ends.get(i + 1..)?)));
        let mut both = halves.filter_map(|(a, b)| Some((self.named.get(a)?, a, self.named.get(b)?, b)));
        let Some((a, a_name, b, b_name)) = both.next() else { return Err(FormulaError::Unknown(whole.to_owned())) };
        if both.next().is_some() {
            return Err(FormulaError::Several(whole.to_owned()));
        }
        let lost = |name: &str| FormulaError::Lost(name.to_owned());
        Ok((a.ok_or_else(|| lost(a_name))?, b.ok_or_else(|| lost(b_name))?))
    }

    // ---- What an object is made of ----

    /// The number that the attribute `name` gives.
    fn number(&self, e: &Element<'_, '_>, name: &str, current: Option<f64>) -> Result<f64, Fault> {
        let text = e.attribute(name).ok_or_else(|| Fault::Attribute(name.to_owned()))?;
        let value = Formula::read(text).and_then(|f| f.value(|n| self.value(n, current)));
        value.map_err(|why| Fault::Formula { name: name.to_owned(), why })
    }

    fn cm(&self, e: &Element<'_, '_>, name: &str) -> Result<f64, Fault> {
        Ok(self.number(e, name, None)? * self.scale)
    }

    fn at(&self, e: &Element<'_, '_>, name: &str) -> Result<Point, Fault> {
        let id = e.attribute(name).ok_or_else(|| Fault::Attribute(name.to_owned()))?;
        self.points.get(id).copied().ok_or_else(|| self.lost(id))
    }

    fn lost(&self, id: &str) -> Fault {
        Fault::HangsOn(self.titles.get(id).cloned().unwrap_or_else(|| id.to_owned()))
    }

    fn towards(&self, e: &Element<'_, '_>, name: &str) -> Result<Vec2, Fault> {
        Ok(direction(self.number(e, name, None)?))
    }

    /// The line through the points `a` and `b` name.
    fn axis(&self, e: &Element<'_, '_>, a: &str, b: &str) -> Result<Axis, Fault> {
        let (a, b) = (self.at(e, a)?, self.at(e, b)?);
        Ok((a, unit(b - a)?))
    }

    // ---- The objects ----

    fn make(&mut self, e: &Element<'_, '_>) -> Result<Made, Fault> {
        let unknown = || Fault::Kind(format!("{} {}", e.tag_name().name(), e.attribute("type").unwrap_or_default()).trim().to_owned());
        match e.tag_name().name() {
            "point" => match self.point(e)? {
                Some(p) => Ok(Made::Point(p)),
                None => Err(unknown()),
            },
            "line" => {
                self.at(e, "firstPoint")?;
                self.at(e, "secondPoint")?;
                Ok(Made::Nothing)
            }
            "spline" => self.spline(e)?.map(Made::Curve).ok_or_else(unknown),
            "arc" | "elArc" => self.arc(e)?.map(|line| Made::Curve(Curve { line, name: None })).ok_or_else(unknown),
            "operation" => self.operation(e)?.map(Made::Copies).ok_or_else(unknown),
            _ => Err(unknown()),
        }
    }

    /// The place of a point. None when its kind is not known.
    fn point(&mut self, e: &Element<'_, '_>) -> Result<Option<Point>, Fault> {
        Ok(Some(match e.attribute("type").unwrap_or_default() {
            "single" => Point::new(self.cm(e, "x")?, self.cm(e, "y")?),
            "endLine" => self.at(e, "basePoint")? + self.towards(e, "angle")? * self.cm(e, "length")?,
            "alongLine" => {
                let (a, b) = (self.at(e, "firstPoint")?, self.at(e, "secondPoint")?);
                let length = self.number(e, "length", Some(a.distance(b) / self.scale))? * self.scale;
                // No length needs no direction.
                if length == 0.0 { a } else { a + unit(b - a)? * length }
            }
            "normal" => {
                let (a, u) = self.axis(e, "firstPoint", "secondPoint")?;
                // Square to the left of the way to the second point, and turned on from there.
                a + direction(degrees(u) + 90.0 + self.number(e, "angle", None)?) * self.cm(e, "length")?
            }
            "bisector" => {
                let (a, b, c) = (self.at(e, "firstPoint")?, self.at(e, "secondPoint")?, self.at(e, "thirdPoint")?);
                b + unit(unit(a - b)? + unit(c - b)?)? * self.cm(e, "length")?
            }
            "height" => {
                let (a, u) = self.axis(e, "p1Line", "p2Line")?;
                a + u * (self.at(e, "basePoint")? - a).dot(u)
            }
            "intersectXY" => Point::new(self.at(e, "firstPoint")?.x, self.at(e, "secondPoint")?.y),
            "lineIntersect" => meeting(self.axis(e, "p1Line1", "p2Line1")?, self.axis(e, "p1Line2", "p2Line2")?)?,
            "lineIntersectAxis" => meeting(self.axis(e, "p1Line", "p2Line")?, (self.at(e, "basePoint")?, self.towards(e, "angle")?))?,
            "shoulder" => {
                let (a, u) = self.axis(e, "p1Line", "p2Line")?;
                let (b, from, length) = (self.at(e, "p2Line")?, self.at(e, "pShoulder")?, self.cm(e, "length")?);
                // The line is only drawn out beyond its second point.
                if length <= from.distance(b) { b } else { a + u * on_circle((a, u), from, length)?[1] }
            }
            "triangle" => self.triangle(e)?,
            "pointOfContact" => {
                let axis = self.axis(e, "firstPoint", "secondPoint")?;
                let reach = axis.0.distance(self.at(e, "secondPoint")?);
                let places = on_circle(axis, self.at(e, "center")?, self.cm(e, "radius")?)?;
                // The one between the points is meant. Two of them, or none, leave it open.
                let within: Vec<f64> = places.into_iter().filter(|t| (-EXACT..=reach + EXACT).contains(t)).collect();
                match within[..] {
                    [t] => axis.0 + axis.1 * t,
                    [t, s] if (s - t).abs() < SAME => axis.0 + axis.1 * t,
                    _ => return Err(Fault::Several),
                }
            }
            "pointOfIntersectionCircles" => {
                let right = match e.attribute("crossPoint") {
                    Some("1") => true,
                    Some("2") => false,
                    _ => return Err(Fault::Attribute("crossPoint".into())),
                };
                circles((self.at(e, "c1Center")?, self.cm(e, "c1Radius")?), (self.at(e, "c2Center")?, self.cm(e, "c2Radius")?), right)?
            }
            "curveIntersectAxis" => self.cut_by_axis(e, "curve")?,
            "arcIntersectAxis" => self.cut_by_axis(e, "arc")?,
            "cutSpline" => self.cut_at(e, "spline")?,
            "cutSplinePath" => self.cut_at(e, "splinePath")?,
            "cutArc" => self.cut_at(e, "arc")?,
            _ => return Ok(None),
        }))
    }

    /// The place on an axis from which two points are seen at a right angle.
    fn triangle(&self, e: &Element<'_, '_>) -> Result<Point, Fault> {
        let (p, u) = self.axis(e, "axisP1", "axisP2")?;
        let (a, b) = (self.at(e, "firstPoint")?, self.at(e, "secondPoint")?);
        let places = on_circle((p, u), a.midpoint(b), a.distance(b) / 2.0)?.map(|t| p + u * t);
        // One of the two points itself makes no triangle.
        let real: Vec<Point> = places.into_iter().filter(|q| q.distance(a) > SAME && q.distance(b) > SAME).collect();
        match real[..] {
            [q] => Ok(q),
            [q, r] if q.distance(r) < SAME => Ok(q),
            [] => Err(Fault::NoMeeting),
            _ => Err(Fault::Several),
        }
    }

    fn curve(&mut self, e: &Element<'_, '_>, name: &str) -> Result<Curve, Fault> {
        let id = e.attribute(name).ok_or_else(|| Fault::Attribute(name.to_owned()))?;
        let curve = self.curves.get(id).cloned().ok_or_else(|| self.lost(id))?;
        self.worked(curve.line.segments())?;
        Ok(curve)
    }

    fn worked(&mut self, more: usize) -> Result<(), Fault> {
        self.work += more;
        if self.work > MOST_WORK { Err(Fault::TooMuch) } else { Ok(()) }
    }

    /// Where the axis from a point meets a curve: the nearest place in its direction, else the
    /// nearest one behind it.
    fn cut_by_axis(&mut self, e: &Element<'_, '_>, name: &str) -> Result<Point, Fault> {
        let (from, u) = (self.at(e, "basePoint")?, self.towards(e, "angle")?);
        let curve = self.curve(e, name)?;
        let (mut ahead, mut behind): (Option<Crossing>, Option<Crossing>) = (None, None);
        let nearer = |best: &Option<Crossing>, far: f64| best.as_ref().is_none_or(|b| far.abs() < b.far.abs());
        for (seg, s) in curve.line.iter_segments().enumerate() {
            // How far off the axis the curve is, as a polynomial of its parameter.
            let [a, b, c, d] = [s.p0, s.p1, s.p2, s.p3].map(|p| u.cross(p - from));
            for t in solve_cubic(a, 3.0 * (b - a), 3.0 * (a - 2.0 * b + c), d - a + 3.0 * (b - c)) {
                // An end of the curve that lies on the axis counts.
                let t = if (-1e-7..=1.0 + 1e-7).contains(&t) { t.clamp(0.0, 1.0) } else { continue };
                let far = (s.eval(t) - from).dot(u);
                let best = if far > -SAME { &mut ahead } else { &mut behind };
                if nearer(best, far) {
                    *best = Some(Crossing { seg, t, p: s.eval(t), far });
                }
            }
        }
        let place = match (ahead, behind) {
            // Whether the nearer one or the one ahead is meant differs from program to program.
            (Some(a), Some(b)) if b.far.abs() < a.far => return Err(Fault::Several),
            (Some(a), _) if a.far < SAME => return Err(Fault::Several),
            (Some(a), _) => a,
            (None, Some(b)) => b,
            (None, None) => return Err(Fault::NoMeeting),
        };
        self.parts(e, &curve, place.seg, place.t);
        Ok(place.p)
    }

    /// The point so far along a curve, from its start or, backward, from its end.
    fn cut_at(&mut self, e: &Element<'_, '_>, name: &str) -> Result<Point, Fault> {
        let curve = self.curve(e, name)?;
        let lengths: Vec<f64> = (0..curve.line.segments()).map(|i| segment_length(&curve.line, i)).collect();
        let whole: f64 = lengths.iter().sum();
        let length = self.number(e, "length", Some(whole / self.scale))? * self.scale;
        let mut left = match e.attribute("direction").unwrap_or("forward") {
            "forward" => length,
            "backward" => whole - length,
            _ => return Err(Fault::Attribute("direction".into())),
        };
        if !(left > 0.0 && left < whole) {
            return Err(Fault::OffCurve);
        }
        for (seg, l) in lengths.iter().enumerate() {
            if left <= *l
                && let Some(s) = curve.line.segment(seg)
            {
                let t = s.inv_arclen(left, EXACT);
                self.parts(e, &curve, seg, t);
                return Ok(s.eval(t));
            }
            left -= l;
        }
        Err(Fault::OffCurve)
    }

    /// Note the lengths of the two parts that the point of `e` cuts a curve into.
    fn parts(&mut self, e: &Element<'_, '_>, curve: &Curve, seg: usize, t: f64) {
        let (Some((kind, start, end)), Some(s)) = (&curve.name, curve.line.segment(seg)) else { return };
        let point = plain_name(e.attribute("name").unwrap_or_default());
        let sum = |r: std::ops::Range<usize>| r.map(|i| segment_length(&curve.line, i)).sum::<f64>();
        let into = if t > 0.0 { s.subsegment(0.0..t).arclen(1e-7) } else { 0.0 };
        let first = sum(0..seg) + into;
        let last = sum(seg..curve.line.segments()) - into;
        self.length_name(format!("{kind}_{start}_{point}"), first / self.scale);
        self.length_name(format!("{kind}_{point}_{end}"), last / self.scale);
    }

    fn handle(&self, e: &Element<'_, '_>, angle: &str, length: &str) -> Result<Handle, Fault> {
        Ok((self.number(e, angle, None)?, self.cm(e, length)?))
    }

    fn spline(&mut self, e: &Element<'_, '_>) -> Result<Option<Curve>, Fault> {
        let knots: Vec<Element<'_, '_>> = e.children().filter(|n| n.has_tag_name("pathPoint")).collect();
        self.worked(knots.len() + 1)?;
        let mut handles = None;
        let line = match e.attribute("type").unwrap_or_default() {
            "simpleInteractive" => {
                let (first, last) = (self.handle(e, "angle1", "length1")?, self.handle(e, "angle2", "length2")?);
                handles = Some(("Spl", first, last));
                block::curve((self.at(e, "point1")?, first), (self.at(e, "point4")?, last))
            }
            "cubicBezier" => block::bezier(&[self.at(e, "point1")?, self.at(e, "point2")?, self.at(e, "point3")?, self.at(e, "point4")?]),
            "pathInteractive" => {
                let knot =
                    |k: &Element<'_, '_>| Ok((self.at(k, "pSpline")?, self.handle(k, "angle1", "length1")?, self.handle(k, "angle2", "length2")?));
                let all = knots.iter().map(knot).collect::<Result<Vec<_>, Fault>>()?;
                if let (Some(first), Some(last)) = (all.first(), all.last()) {
                    handles = Some(("SplPath", first.2, last.1));
                }
                block::path(all)
            }
            "cubicBezierPath" => block::bezier(&knots.iter().map(|k| self.at(k, "pSpline")).collect::<Result<Vec<_>, Fault>>()?),
            _ => return Ok(None),
        };
        let ends = match (knots.first(), knots.last()) {
            (Some(a), Some(b)) => a.attribute("pSpline").zip(b.attribute("pSpline")),
            _ => e.attribute("point1").zip(e.attribute("point4")),
        };
        let kind = if knots.is_empty() { "Spl" } else { "SplPath" };
        // A second curve between the same points has a name of its own, which we do not know.
        let alone = e.attribute("duplicate").is_none_or(|d| d.trim() == "0");
        let title = |id: &str| self.titles.get(id).map(|n| plain_name(n));
        let name = ends.filter(|_| alone).and_then(|(a, b)| Some((kind, title(a)?, title(b)?)));
        if let Some((kind, a, b)) = &name {
            let length = (0..line.segments()).map(|i| segment_length(&line, i)).sum::<f64>();
            self.length_name(format!("{kind}_{a}_{b}"), length / self.scale);
            if let Some((_, first, last)) = handles {
                for (i, (angle, length)) in [(1, first), (2, last)] {
                    // Whether an angle beyond a whole turn is told as it is written is not known.
                    if (0.0..360.0).contains(&angle) {
                        self.length_name(format!("Angle{i}{kind}_{a}_{b}"), angle);
                    }
                    self.length_name(format!("C{i}Length{kind}_{a}_{b}"), length / self.scale);
                }
            }
        }
        Ok(Some(Curve { line, name }))
    }

    fn arc(&mut self, e: &Element<'_, '_>) -> Result<Option<Line>, Fault> {
        self.worked(1)?;
        let center = self.at(e, "center")?;
        let from = self.number(e, "angle1", None)?;
        let line = match (e.tag_name().name(), e.attribute("type").unwrap_or_default()) {
            ("arc", "simple") => {
                let r = self.cm(e, "radius")?;
                block::arc(center, (r, r), from, self.number(e, "angle2", None)?, 0.0)
            }
            ("arc", "arcWithLength") => {
                let r = self.cm(e, "radius")?;
                let turn = (self.cm(e, "length")? / r).to_degrees();
                // It cannot run around more than once.
                if !(turn > 0.0 && turn <= 360.0) {
                    return Err(Fault::OffCurve);
                }
                block::arc(center, (r, r), from, from + turn, 0.0)
            }
            ("elArc", "simple") => {
                let turn = if e.has_attribute("rotationAngle") { self.number(e, "rotationAngle", None)? } else { 0.0 };
                block::arc(center, (self.cm(e, "radius1")?, self.cm(e, "radius2")?), from, self.number(e, "angle2", None)?, turn)
            }
            _ => return Ok(None),
        };
        if line.nodes.len() < 2 { Err(Fault::Attribute("radius".into())) } else { Ok(Some(line)) }
    }

    /// The copies an operation makes of points and curves.
    fn operation(&mut self, e: &Element<'_, '_>) -> Result<Option<Vec<Copy>>, Fault> {
        let by = match e.attribute("type").unwrap_or_default() {
            "flippingByLine" => {
                let (a, u) = self.axis(e, "p1Line", "p2Line")?;
                Affine::reflect(a, u)
            }
            "rotation" => Affine::rotate_about(-self.number(e, "angle", None)?.to_radians(), self.at(e, "center")?),
            "moving" => {
                // Around which point it turns, and whether before or after the move, is not known for sure.
                if e.has_attribute("rotationAngle") && self.number(e, "rotationAngle", None)? != 0.0 {
                    return Err(Fault::Kind("operation moving with a rotation".into()));
                }
                Affine::translate(self.towards(e, "angle")? * self.cm(e, "length")?)
            }
            _ => return Ok(None),
        };
        let ids =
            |part: &'static str| within(e, part).filter(|n| n.has_tag_name("item")).map(|n| n.attribute("idObject")).collect::<Option<Vec<_>>>();
        let (Some(from), Some(to)) = (ids("source"), ids("destination")) else { return Err(Fault::Attribute("idObject".into())) };
        if from.len() != to.len() || from.is_empty() {
            return Err(Fault::Attribute("destination".into()));
        }
        let suffix = e.attribute("suffix").unwrap_or_default();
        let mut copies = vec![];
        for (from, to) in from.into_iter().zip(to) {
            if let Some(p) = self.points.get(from) {
                let name = self.titles.get(from).map(|t| format!("{t}{suffix}")).unwrap_or_default();
                copies.push((to.to_owned(), name, Made::Point(by * *p)));
            } else if let Some(line) = self.curves.get(from).map(|c| c.line.turned(by)) {
                self.worked(line.segments())?;
                copies.push((to.to_owned(), String::new(), Made::Curve(Curve { line, name: None })));
            } else {
                return Err(self.lost(from));
            }
        }
        Ok(Some(copies))
    }
}

/// A place where a curve crosses an axis.
struct Crossing {
    seg: usize,
    t: f64,
    p: Point,
    /// How far along the axis (cm).
    far: f64,
}

/// What an object is called: a point by its name, anything else by its kind and its number.
fn title(e: &Element<'_, '_>) -> String {
    let name = e.attribute("name").unwrap_or_default().trim();
    if e.has_tag_name("point") && !name.is_empty() {
        return name.to_owned();
    }
    format!("{} {}", e.tag_name().name(), e.attribute("id").unwrap_or_default()).trim().to_owned()
}

/// Is everything within reach?
fn fits(made: &Made) -> bool {
    let near = |p: Point| p.x.abs() < FAR && p.y.abs() < FAR;
    match made {
        Made::Point(p) => near(*p),
        Made::Curve(c) => c.line.nodes.iter().all(|n| near(n.p) && near(n.h_in) && near(n.h_out)),
        Made::Copies(copies) => copies.iter().all(|(_, _, m)| fits(m)),
        Made::Nothing => true,
    }
}

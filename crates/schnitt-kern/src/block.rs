//! Basic blocks: the draft blocks of a pattern file (`.sm2d`) whose points, lines and curves have
//! been made independent there. Such a block holds nothing but numbers, so it is read, not
//! calculated.
//!
//! Lengths in a file are in the file's unit, y grows downwards, and angles are degrees that turn
//! from x to the top.

use std::collections::HashMap;

use kurbo::{Affine, Arc, CubicBez, PathEl, Point, Shape, Vec2};
use roxmltree::Node as Element;

use crate::areas::JOIN;
use crate::shape::{Line, Node, SAME};

/// So often at most the ends are looked at again.
const LOOKS: usize = 12;
/// Ends of lines that miss another line by less are moved onto it (cm).
pub const GAP: f64 = 0.1;
/// The most objects that are read from one block.
pub const MOST: usize = 20_000;

/// A line or curve of a block.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub line: Line,
    /// It is drawn dashed or dotted, as construction lines are.
    pub dashed: bool,
}

/// The name of a point, and where it is written.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub name: String,
    pub point: Point,
    pub at: Point,
}

/// A draft block, in centimetres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub name: String,
    pub lines: Vec<Drawn>,
    pub labels: Vec<Label>,
    /// How many of its objects still hang on formulas or on each other. Their places are unknown,
    /// so the block is only whole when there are none.
    pub dependent: usize,
}

/// Why a file is no pattern.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BlockError {
    #[error("This is not a pattern file: {0}")]
    NotXml(String),
    #[error("This is not a pattern file")]
    NotAPattern,
    #[error("The unit of the pattern file is unknown: {0}")]
    Unit(String),
    #[error("The pattern file has too many objects")]
    TooMany,
}

/// What was done so that the lines of a block meet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tidied {
    /// Lines that lay exactly on another one and were left out.
    pub doubles: usize,
    /// Ends that were moved onto a line they missed.
    pub moved: usize,
    /// The farthest of these moves (cm).
    pub farthest: f64,
}

/// All draft blocks of a pattern file.
pub fn read(text: &str) -> Result<Vec<Block>, BlockError> {
    let document = roxmltree::Document::parse(text).map_err(|e| BlockError::NotXml(e.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "pattern" {
        return Err(BlockError::NotAPattern);
    }
    // A comment may divide its text.
    let unit = root.children().find(|n| n.has_tag_name("unit"));
    let unit: String = unit.iter().flat_map(|n| n.children()).filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
    let unit = unit.trim();
    let scale = match unit {
        "cm" => 1.0,
        "mm" => 0.1,
        "inch" => 2.54,
        _ => return Err(BlockError::Unit(unit.chars().take(40).collect())),
    };
    let drafts: Vec<Element<'_, '_>> = root.children().filter(|n| n.has_tag_name("draftBlock") || n.has_tag_name("draw")).collect();
    let objects =
        |d: &Element<'_, '_>| d.children().filter(|n| n.has_tag_name("calculation")).flat_map(|c| c.children()).filter(Element::is_element).count();
    if drafts.iter().map(objects).sum::<usize>() > MOST {
        return Err(BlockError::TooMany);
    }
    // A line of one block may run to a point of another one.
    let mut reader = Reader { scale, points: HashMap::new() };
    for point in drafts.iter().flat_map(calculated).filter(|n| n.has_tag_name("point")) {
        if let (Some(id), Some(at)) = (point.attribute("id"), reader.single(&point)) {
            reader.points.insert(id.to_owned(), at);
        }
    }
    Ok(drafts.iter().map(|d| reader.block(d)).collect())
}

fn calculated<'a, 'i>(draft: &Element<'a, 'i>) -> impl Iterator<Item = Element<'a, 'i>> + use<'a, 'i> {
    draft.children().filter(|n| n.has_tag_name("calculation")).flat_map(|c| c.children()).filter(Element::is_element)
}

/// A number, but no formula.
fn number(e: &Element<'_, '_>, name: &str) -> Option<f64> {
    e.attribute(name)?.trim().parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e7)
}

/// The direction of an angle in degrees, where y grows downwards.
fn direction(degrees: f64) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec2::new(cos, -sin)
}

struct Reader {
    /// Centimetres to one unit of the file.
    scale: f64,
    /// The places of the free points, by their ids.
    points: HashMap<String, Point>,
}

impl Reader {
    fn length(&self, e: &Element<'_, '_>, name: &str) -> Option<f64> {
        number(e, name).map(|v| v * self.scale)
    }

    fn single(&self, e: &Element<'_, '_>) -> Option<Point> {
        (e.attribute("type") == Some("single")).then_some(())?;
        Some(Point::new(self.length(e, "x")?, self.length(e, "y")?))
    }

    fn at(&self, e: &Element<'_, '_>, name: &str) -> Option<Point> {
        self.points.get(e.attribute(name)?).copied()
    }

    fn block(&self, draft: &Element<'_, '_>) -> Block {
        let mut block = Block { name: draft.attribute("name").unwrap_or_default().trim().to_owned(), ..Block::default() };
        for e in calculated(draft) {
            let line = match e.tag_name().name() {
                "point" => {
                    match self.single(&e) {
                        Some(point) if e.attribute("showPointName") != Some("false") => {
                            let off = |name: &str| self.length(&e, name).filter(|v| v.abs() < 100.0).unwrap_or(0.0);
                            let name = e.attribute("name").unwrap_or_default().trim().to_owned();
                            block.labels.push(Label { name, point, at: point + (off("mx"), off("my")) });
                        }
                        Some(_) => {}
                        None => block.dependent += 1,
                    }
                    continue;
                }
                "line" => self.straight(&e),
                "spline" => self.curve(&e),
                "arc" => self.arc(&e, false),
                "elArc" => self.arc(&e, true),
                // Turned, moved or mirrored copies.
                "operation" => None,
                _ => continue,
            };
            let pen = e.attribute("lineType").or_else(|| e.attribute("penStyle")).unwrap_or("solidLine");
            match line {
                None => block.dependent += 1,
                Some(_) if pen == "none" => {}
                Some(line) if line.nodes.len() < 2 => {}
                Some(line) => block.lines.push(Drawn { line, dashed: pen != "solidLine" }),
            }
        }
        block.labels.retain(|l| !l.name.is_empty());
        block
    }

    fn straight(&self, e: &Element<'_, '_>) -> Option<Line> {
        let (a, b) = (self.at(e, "firstPoint")?, self.at(e, "secondPoint")?);
        Some(if a.distance(b) < SAME { Line::default() } else { Line::polyline([a, b]) })
    }

    fn curve(&self, e: &Element<'_, '_>) -> Option<Line> {
        let handle = |p: Point, e: &Element<'_, '_>, angle: &str, length: &str| Some(p + self.length(e, length)? * direction(number(e, angle)?));
        let knots = || e.children().filter(|n| n.has_tag_name("pathPoint"));
        match e.attribute("type")? {
            "simpleInteractive" => {
                let (a, b) = (self.at(e, "point1")?, self.at(e, "point4")?);
                let (h, k) = (handle(a, e, "angle1", "length1")?, handle(b, e, "angle2", "length2")?);
                Some(open(vec![Node::new(a, a, h), Node::new(b, k, b)]))
            }
            "cubicBezier" => {
                let [a, h, k, b] = ["point1", "point2", "point3", "point4"].map(|p| self.at(e, p));
                Some(open(vec![Node::new(a?, a?, h?), Node::new(b?, k?, b?)]))
            }
            "pathInteractive" => {
                let nodes = knots().map(|k| {
                    let p = self.at(&k, "pSpline")?;
                    // The first handle leads back, the second one on.
                    Some(Node::new(p, handle(p, &k, "angle1", "length1")?, handle(p, &k, "angle2", "length2")?))
                });
                Some(open(nodes.collect::<Option<Vec<Node>>>()?))
            }
            "cubicBezierPath" => {
                let points = knots().map(|k| self.at(&k, "pSpline")).collect::<Option<Vec<Point>>>()?;
                // Knots at every third place, with their handles between them.
                let near =
                    |i: usize, other: Option<usize>, p: Point| other.filter(|_| i < points.len()).and_then(|o| points.get(o)).copied().unwrap_or(p);
                let whole = points.len() - points.len().saturating_sub(1) % 3;
                let nodes = points.iter().take(whole).enumerate().step_by(3).map(|(i, p)| {
                    let out = (i + 1 < whole).then_some(i + 1);
                    Node::new(*p, near(i, i.checked_sub(1), *p), near(i, out, *p))
                });
                Some(open(nodes.collect()))
            }
            _ => None,
        }
    }

    fn arc(&self, e: &Element<'_, '_>, ellipse: bool) -> Option<Line> {
        (e.attribute("type") == Some("simple")).then_some(())?;
        let center = self.at(e, "center")?;
        let (a, b) =
            if ellipse { (self.length(e, "radius1")?, self.length(e, "radius2")?) } else { (self.length(e, "radius")?, self.length(e, "radius")?) };
        let (from, to) = (number(e, "angle1")?, number(e, "angle2")?);
        let turn = if ellipse { e.attribute("rotationAngle").map_or(Some(0.0), |_| number(e, "rotationAngle"))? } else { 0.0 };
        if !(a > 0.0 && b > 0.0) {
            return Some(Line::default());
        }
        let mut sweep = (to - from).rem_euclid(360.0);
        if sweep < 1e-9 {
            sweep = 360.0;
        }
        // An angle says where a ray from the centre meets the ellipse.
        let on = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let ray = (sin / b).atan2(cos / a);
            // As many whole turns as the angle itself.
            ray + ((degrees.to_radians() - ray) / std::f64::consts::TAU).round() * std::f64::consts::TAU
        };
        let (start, end) = (on(from), on(from + sweep));
        let arc = Arc::new(center, (a, b), -start, start - end, -turn.to_radians());
        Some(from_path(arc.path_elements(1e-6)))
    }
}

/// The curve through `nodes`; one that ends where it begins is closed.
fn open(mut nodes: Vec<Node>) -> Line {
    let closed = nodes.len() > 2 && nodes.first().zip(nodes.last()).is_some_and(|(a, b)| a.p.distance(b.p) < SAME);
    if closed && let Some(last) = nodes.pop() {
        nodes.iter_mut().take(1).for_each(|n| n.h_in = last.h_in);
    }
    Line { nodes, closed }
}

fn from_path(path: impl Iterator<Item = PathEl>) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for el in path {
        match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => nodes.push(Node::corner(p)),
            PathEl::CurveTo(h, k, p) => {
                nodes.iter_mut().last().into_iter().for_each(|n| n.h_out = h);
                nodes.push(Node { h_in: k, ..Node::corner(p) });
            }
            PathEl::QuadTo(..) | PathEl::ClosePath => {}
        }
    }
    let inner = nodes.len().saturating_sub(2);
    nodes.iter_mut().skip(1).take(inner).for_each(|n| n.smooth = true);
    open(nodes)
}

impl Block {
    /// What the lines and names take up.
    pub fn bounds(&self) -> Option<kurbo::Rect> {
        let lines = self.lines.iter().map(|d| d.line.to_path().bounding_box());
        lines.reduce(|a, b| a.union(b))
    }

    pub fn turned(mut self, by: Affine) -> Self {
        self.lines.iter_mut().for_each(|d| d.line = d.line.turned(by));
        self.labels.iter_mut().for_each(|l| (l.point, l.at) = (by * l.point, by * l.at));
        self
    }

    /// Leave out lines that lie on another one, and let ends that miss a line by less than [`GAP`]
    /// meet it, so that the lines enclose the areas they are meant to.
    pub fn tidy(&mut self) -> Tidied {
        let mut done = Tidied::default();
        let mut kept: Vec<Drawn> = vec![];
        // A solid line counts before a dashed one.
        for solid in [true, false] {
            for d in self.lines.iter().filter(|d| d.dashed != solid) {
                if kept.iter().any(|k| same(&k.line, &d.line)) {
                    done.doubles += 1;
                } else {
                    kept.push(d.clone());
                }
            }
        }
        self.lines = kept;
        // An end that moved can leave another one behind that lay on its line: look again.
        let mut ends = std::collections::BTreeSet::new();
        for _ in 0..LOOKS {
            let any = self.close_gaps(&mut ends, &mut done.farthest);
            done.moved = ends.len();
            if !any {
                break;
            }
        }
        done
    }

    /// Move every end that misses a line onto it once, and note it in `ends`. Did any move?
    fn close_gaps(&mut self, ends: &mut std::collections::BTreeSet<(usize, bool)>, farthest: &mut f64) -> bool {
        let mut any = false;
        for i in 0..self.lines.len() {
            for last in [false, true] {
                let Some((from, to)) = self.missed(i, last) else { continue };
                let Some(d) = self.lines.get_mut(i) else { continue };
                let node = if last { d.line.nodes.last_mut() } else { d.line.nodes.first_mut() };
                if let Some(n) = node {
                    *n = n.turned(Affine::translate(to - from));
                }
                ends.insert((i, last));
                *farthest = farthest.max(from.distance(to));
                any = true;
            }
        }
        any
    }

    /// The end of line `i` when it touches no other line but one passes nearby: where it is, and the
    /// place on that line. The end of another line is preferred.
    fn missed(&self, i: usize, last: bool) -> Option<(Point, Point)> {
        let line = &self.lines.get(i)?.line;
        if line.closed {
            return None;
        }
        let end = if last { line.nodes.last() } else { line.nodes.first() }?.p;
        let others = || self.lines.iter().enumerate().filter(move |(k, _)| *k != i).map(|(_, d)| &d.line);
        let near: Vec<(f64, Point)> = others().filter_map(|l| l.nearest(end)).map(|n| (n.distance, n.p)).filter(|(d, _)| *d < GAP).collect();
        if near.iter().any(|(d, _)| *d < JOIN) {
            return None;
        }
        let ends = others().filter(|l| !l.closed).flat_map(|l| [l.nodes.first(), l.nodes.last()]).flatten().map(|n| (n.p.distance(end), n.p));
        let nearest = |a: &(f64, Point), b: &(f64, Point)| a.0.total_cmp(&b.0);
        let to = ends.filter(|(d, _)| *d < GAP).min_by(nearest).or_else(|| near.into_iter().min_by(nearest))?.1;
        // A line shorter than the gap would vanish.
        let length: f64 = line.iter_segments().map(|s: CubicBez| s.p0.distance(s.p3)).sum();
        (length > 2.0 * GAP).then_some((end, to))
    }
}

/// Do two lines run over the same points, either way round?
fn same(a: &Line, b: &Line) -> bool {
    let near = |p: Point, q: Point| p.distance(q) < JOIN;
    let alike = |n: &Node, m: &Node, back: bool| {
        let (h_in, h_out) = if back { (m.h_out, m.h_in) } else { (m.h_in, m.h_out) };
        near(n.p, m.p) && near(n.h_in, h_in) && near(n.h_out, h_out)
    };
    a.closed == b.closed
        && a.nodes.len() == b.nodes.len()
        && (a.nodes.iter().zip(&b.nodes).all(|(n, m)| alike(n, m, false)) || a.nodes.iter().zip(b.nodes.iter().rev()).all(|(n, m)| alike(n, m, true)))
}

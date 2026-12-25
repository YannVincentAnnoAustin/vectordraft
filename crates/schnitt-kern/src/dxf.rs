//! Pattern pieces as a DXF file for programs that sew clothes in 3D: the exchange format of the clothing
//! trade (AAMA, ASTM D6673), which is a plain DXF of release 12 with fixed layers. Each piece is a block
//! in true size, one unit of the file being a millimetre, and y points up there as it does not here.
//!
//! The format has no curves: they become short straight lines that stay within [`EXACT`] of them. Every
//! point of an edge says whether the edge turns there or runs on in a curve.

use std::fmt::Write as _;

use kurbo::{CubicBez, ParamCurve, Point, Shape as _};

use crate::allowance::keep;
use crate::measure::{directions, seams};
use crate::overlap::overlaps_itself;
use crate::shape::{Line, bend};
use crate::unfold::unfold;

/// How far a drawn line may be off its curve at most (cm): 0.04 mm.
const EXACT: f64 = 0.004;
/// A notch nearer to a point of the edge than this is at that point (cm).
const AT_POINT: f64 = 0.01;
/// The edge turns by more than this at a point that is no part of a curve (degrees).
const TURNS: f64 = 1.0;
/// The widest circle that is a drill hole (cm).
const DRILL: f64 = 1.0;
/// Units of the file in a centimetre.
const PER_CM: f64 = 10.0;
/// The height of the texts and from one to the next (mm).
const LETTERS: f64 = 5.0;
const NEXT_LINE: f64 = 8.0;
/// The longest name of a block, and of a text.
const NAME: usize = 31;
const TEXT: usize = 200;

/// The layers of the format that are used here.
mod layer {
    /// The outermost line of the piece, and what is written on it.
    pub const EDGE: u8 = 1;
    pub const TURN: u8 = 2;
    pub const CURVE: u8 = 3;
    pub const NOTCH: u8 = 4;
    pub const GRAIN: u8 = 7;
    pub const INNER: u8 = 8;
    pub const DRILL: u8 = 13;
    pub const SEWING: u8 = 14;
    pub const ALL: [u8; 8] = [EDGE, TURN, CURVE, NOTCH, GRAIN, INNER, DRILL, SEWING];
}

/// A finished piece (cm, y down).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub size: String,
    /// How often it is cut; 0 says nothing about it.
    pub count: u32,
    pub material: String,
    pub note: String,
    /// The line it is cut along: the seam line when it has no allowance.
    pub edge: Line,
    /// The seam line inside `edge`, when that has an allowance.
    pub sewing: Option<Line>,
    /// Places on `edge`.
    pub notches: Vec<Point>,
    pub grain: Option<[Point; 2]>,
    /// The lines on it. A small circle is a drill hole.
    pub inner: Vec<Line>,
}

/// What a vertex of the edge is.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Turn,
    Curve,
    /// On a straight line that goes on, for a notch or as it was drawn.
    Between,
}

/// `line` as points with straight lines between them, with a point at each of the `stops` on it; and
/// where the stops came to lie.
fn straightened(line: &Line, stops: &[Point]) -> (Vec<(Point, Kind)>, Vec<Point>) {
    let mut at: Vec<Point> = vec![];
    let mut inside: Vec<(usize, f64, Point)> = vec![];
    for near in stops.iter().filter_map(|p| line.nearest(*p)) {
        let Some(s) = line.segment(near.seg) else { continue };
        let end = [s.p0, s.p3].into_iter().find(|e| e.distance(near.p) < AT_POINT);
        at.push(end.unwrap_or(near.p));
        if end.is_none() {
            inside.push((near.seg, near.t, near.p));
        }
    }
    inside.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    inside.dedup();
    let curved: Vec<bool> = line.iter_segments().map(|s| bend(&s) > 1e-6).collect();
    let kind = |i: usize| {
        let turns = match directions(line, i) {
            (Some(a), Some(b)) => a.cross(b).atan2(a.dot(b)).abs() > TURNS.to_radians(),
            _ => true,
        };
        // Where a curve goes over into a straight line is a turn, too, so that the line stays straight.
        let before = curved.get(i.checked_sub(1).unwrap_or(curved.len().saturating_sub(1))).copied().unwrap_or(false);
        match (turns, before, curved.get(i).copied().unwrap_or(false)) {
            (false, true, true) => Kind::Curve,
            (false, false, false) => Kind::Between,
            _ => Kind::Turn,
        }
    };
    let mut out = vec![];
    for (i, (node, s)) in line.nodes.iter().zip(line.iter_segments()).enumerate() {
        out.push((node.p, kind(i)));
        let curved = curved.get(i).copied().unwrap_or(false);
        let mut from = 0.0;
        let stops = inside.iter().filter(|(seg, ..)| *seg == i).map(|(_, t, p)| (*t, *p)).chain([(1.0, s.p3)]);
        for (to, p) in stops {
            let part = s.subsegment(from..to);
            let n = if curved { steps(&part) } else { 1 };
            out.extend((1..n).map(|k| (part.eval(f64::from(k) / f64::from(n)), Kind::Curve)));
            if to < 1.0 {
                out.push((p, if curved { Kind::Curve } else { Kind::Between }));
            }
            from = to;
        }
    }
    if !line.closed {
        out.extend(line.nodes.last().map(|n| (n.p, Kind::Turn)));
    }
    (out, at)
}

/// Into how many equal steps of its parameter a curve is divided, so that no chord is farther than
/// [`EXACT`] from it: a chord over the step h is off by at most h² · max|B″| / 8.
fn steps(c: &CubicBez) -> u32 {
    let second = |a: Point, b: Point, c: Point| ((a - b) - (b - c)).hypot() * 6.0;
    let most = second(c.p0, c.p1, c.p2).max(second(c.p1, c.p2, c.p3));
    (most / (8.0 * EXACT)).sqrt().ceil().clamp(1.0, 2_000.0) as u32
}

/// The middle of `line` when it is a circle so small that it can only mean a hole to be drilled.
fn drill(line: &Line) -> Option<Point> {
    let path = line.to_path();
    let around = path.bounding_box();
    let (width, height) = (around.width(), around.height());
    let round = std::f64::consts::FRAC_PI_4 * width * height;
    let is_circle =
        line.closed && width > 0.0 && width <= DRILL && (width - height).abs() < 0.02 * width && (path.area().abs() - round).abs() < 0.02 * round;
    is_circle.then(|| around.center())
}

/// `text` in the characters that every program reads in such a file: umlauts written out.
fn plain(text: &str, most: usize) -> String {
    let mut out = String::new();
    for c in text.trim().chars() {
        match c {
            ' '..='~' => out.push(c),
            'ä' | 'æ' => out.push_str("ae"),
            'ö' | 'œ' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' | 'Æ' => out.push_str("Ae"),
            'Ö' | 'Œ' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            'à'..='å' => out.push('a'),
            'è'..='ë' => out.push('e'),
            'ì'..='ï' => out.push('i'),
            'ò'..='õ' | 'ø' => out.push('o'),
            'ù'..='û' => out.push('u'),
            'À'..='Å' => out.push('A'),
            'È'..='Ë' => out.push('E'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            '×' => out.push('x'),
            '–' | '—' => out.push('-'),
            '„' | '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            '½' => out.push_str("1/2"),
            c if c.is_whitespace() || c.is_control() => out.push(' '),
            _ => out.push('_'),
        }
    }
    // Only one-byte characters are left.
    out.truncate(most);
    out
}

/// A name for a block that no other in `taken` has: letters, digits, `-` and `_`.
fn block_name(name: &str, taken: &mut Vec<String>) -> String {
    let clean: String = plain(name, NAME - 4).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let clean = if clean.is_empty() { "Teil".to_owned() } else { clean };
    let is_taken = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    let numbered = (2..).map(|i| format!("{clean}_{i}"));
    let free = std::iter::once(clean.clone()).chain(numbered).find(|n| !is_taken(n)).unwrap_or(clean);
    taken.push(free.clone());
    free
}

/// The file being written.
struct Out {
    text: String,
    /// The place in the drawing (cm) that is the file's origin.
    origin: Point,
}

impl Out {
    fn pair(&mut self, code: u16, value: impl std::fmt::Display) {
        // Writing to a string never fails.
        let _ = write!(self.text, "{code:>3}\r\n{value}\r\n");
    }

    fn begin(&mut self, entity: &str, layer: u8) {
        self.pair(0, entity);
        self.pair(8, layer);
    }

    fn xy(&mut self, codes: [u16; 2], [x, y]: [f64; 2]) {
        for (code, v) in codes.into_iter().zip([x, y]) {
            // No minus in front of zero.
            let v = if v.abs() < 5e-5 { 0.0 } else { v };
            self.pair(code, format_args!("{v:.4}"));
        }
    }

    /// The place `p` of the drawing in the file: millimetres, y up.
    fn place(&self, p: Point) -> [f64; 2] {
        [(p.x - self.origin.x) * PER_CM, (self.origin.y - p.y) * PER_CM]
    }

    fn at(&mut self, codes: [u16; 2], p: Point) {
        self.xy(codes, self.place(p));
    }

    fn point(&mut self, layer: u8, p: Point) {
        self.begin("POINT", layer);
        self.at([10, 20], p);
    }

    fn text(&mut self, at: [f64; 2], text: &str) {
        self.begin("TEXT", layer::EDGE);
        self.xy([10, 20], at);
        self.pair(40, format_args!("{LETTERS:.1}"));
        self.pair(1, plain(text, TEXT));
    }

    /// `line` on `layer`, with its points as turns and curves when it is an `edge`. Returns where the
    /// `stops` lie on it.
    fn line(&mut self, layer: u8, line: &Line, edge: bool, stops: &[Point]) -> Vec<Point> {
        let (points, at) = straightened(line, stops);
        if points.len() < 2 {
            return at;
        }
        self.begin("POLYLINE", layer);
        self.pair(66, 1);
        self.xy([10, 20], [0.0; 2]);
        self.pair(70, u8::from(line.closed));
        for (p, _) in &points {
            self.begin("VERTEX", layer);
            self.at([10, 20], *p);
        }
        self.begin("SEQEND", layer);
        for (p, kind) in points.into_iter().filter(|_| edge) {
            match kind {
                Kind::Turn => self.point(layer::TURN, p),
                Kind::Curve => self.point(layer::CURVE, p),
                Kind::Between => {}
            }
        }
        at
    }

    fn part(&mut self, part: &Part, block: &str) {
        self.begin("BLOCK", layer::EDGE);
        self.pair(2, block);
        self.pair(70, 0);
        self.xy([10, 20], [0.0; 2]);
        let notches = self.line(layer::EDGE, &part.edge, true, &part.notches);
        if let Some(sewing) = &part.sewing {
            self.line(layer::SEWING, sewing, true, &[]);
        }
        for p in notches {
            self.point(layer::NOTCH, p);
        }
        if let Some([a, b]) = part.grain {
            self.begin("LINE", layer::GRAIN);
            self.at([10, 20], a);
            self.at([11, 21], b);
        }
        for line in &part.inner {
            match drill(line) {
                Some(middle) => self.point(layer::DRILL, middle),
                None => drop(self.line(layer::INNER, line, false, &[])),
            }
        }
        let middle = part.edge.to_path().bounding_box().center();
        let [x, y] = self.place(middle);
        let count = if part.count == 0 { String::new() } else { part.count.to_string() };
        let texts =
            [("Piece Name", &part.name), ("Size", &part.size), ("Quantity", &count), ("Material", &part.material), ("Annotation", &part.note)];
        for (i, (what, value)) in texts.into_iter().filter(|(_, v)| !v.trim().is_empty()).enumerate() {
            self.text([x, y - NEXT_LINE * i as f64], &format!("{what}: {}", value.trim()));
        }
        self.begin("ENDBLK", layer::EDGE);
    }
}

/// The file with these parts, as they lie beside each other; `style` is the name of the garment.
pub fn write(style: &str, parts: &[Part]) -> String {
    let around = parts.iter().map(|p| p.edge.to_path().bounding_box()).reduce(|a, b| a.union(b)).unwrap_or_default();
    let mut out = Out { text: String::new(), origin: Point::new(around.x0, around.y1) };
    out.pair(0, "SECTION");
    out.pair(2, "HEADER");
    out.pair(9, "$ACADVER");
    out.pair(1, "AC1009");
    out.pair(0, "ENDSEC");
    out.pair(0, "SECTION");
    out.pair(2, "TABLES");
    out.pair(0, "TABLE");
    out.pair(2, "LTYPE");
    out.pair(70, 1);
    out.pair(0, "LTYPE");
    out.pair(2, "CONTINUOUS");
    out.pair(70, 0);
    out.pair(3, "Solid line");
    out.pair(72, 65);
    out.pair(73, 0);
    out.pair(40, "0.0");
    out.pair(0, "ENDTAB");
    out.pair(0, "TABLE");
    out.pair(2, "LAYER");
    out.pair(70, layer::ALL.len());
    for number in layer::ALL {
        out.pair(0, "LAYER");
        out.pair(2, number);
        out.pair(70, 0);
        out.pair(62, 7);
        out.pair(6, "CONTINUOUS");
    }
    out.pair(0, "ENDTAB");
    out.pair(0, "ENDSEC");
    out.pair(0, "SECTION");
    out.pair(2, "BLOCKS");
    let mut blocks = vec![];
    for part in parts {
        let name = block_name(&part.name, &mut blocks);
        out.part(part, &name);
    }
    out.pair(0, "ENDSEC");
    out.pair(0, "SECTION");
    out.pair(2, "ENTITIES");
    for block in &blocks {
        out.begin("INSERT", layer::EDGE);
        out.pair(2, block);
        out.xy([10, 20], [0.0; 2]);
    }
    let size = parts.iter().map(|p| p.size.trim()).find(|s| !s.is_empty()).unwrap_or_default();
    let texts = [("Style Name", style.trim()), ("Sample Size", size), ("Units", "METRIC")];
    for (i, (what, value)) in texts.into_iter().filter(|(_, v)| !v.is_empty()).enumerate() {
        out.text([0.0, -NEXT_LINE * (i + 2) as f64], &format!("{what}: {value}"));
    }
    out.pair(0, "ENDSEC");
    out.pair(0, "EOF");
    out.text
}

/// The number of the seam of a half piece that lies on the fold, when there is no doubt about it: the
/// only straight one with a width of 0 in `widths` that is no leg of a dart; else the only one of them,
/// or of all when none has a width of 0, along the `grain`. The piece must lie on one side of it.
pub fn fold_of(piece: &crate::Piece, widths: Option<&[f64]>, grain: Option<[Point; 2]>) -> Option<usize> {
    let all = seams(&piece.outline);
    let legs = keep::first(&piece.outline);
    let can = |i: &usize| {
        let leg = legs.get(*i).is_none_or(|g| g.width == 0.0);
        !leg && unfold(piece, *i).is_ok_and(|u| !overlaps_itself(&u.piece.outline))
    };
    let straight: Vec<usize> = (0..all.len()).filter(can).collect();
    let none = |i: &usize| widths.and_then(|w| w.get(*i)).is_some_and(|w| *w == 0.0);
    let given: Vec<usize> = straight.iter().copied().filter(none).collect();
    if let [only] = given.as_slice() {
        return Some(*only);
    }
    let [a, b] = grain?;
    let along = |i: &usize| {
        all.get(*i).is_some_and(|s| {
            let (v, w) = (s.end - s.start, b - a);
            v.cross(w).abs() < TURNS.to_radians() * v.hypot() * w.hypot()
        })
    };
    let from = if given.is_empty() { straight } else { given };
    match from.into_iter().filter(along).collect::<Vec<_>>().as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

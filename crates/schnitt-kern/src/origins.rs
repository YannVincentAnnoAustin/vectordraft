//! Which piece of a block a line was drawn for. Two pieces that lie on each other in a draft, such
//! as the front and the back of trousers, share its page but not its construction lines.

use std::collections::{HashMap, HashSet};

use kurbo::{Point, Shape};
use roxmltree::Node as Element;

use crate::areas::JOIN;
use crate::block::{Block, Cutout, calculated};
use crate::draft::off;
use crate::shape::{Line, inside};

/// The attributes of an object that name no other object.
const PLAIN: [&str; 26] = [
    "id",
    "name",
    "mx",
    "my",
    "x",
    "y",
    "length",
    "length1",
    "length2",
    "angle",
    "angle1",
    "angle2",
    "radius",
    "radius1",
    "radius2",
    "c1Radius",
    "c2Radius",
    "cRadius",
    "rotationAngle",
    "aScale",
    "crossPoint",
    "hCrossPoint",
    "vCrossPoint",
    "duplicate",
    "lineWeight",
    "color",
];

/// Ends less than this apart across or along make a line that runs straight across or along (cm).
const LEVEL: f64 = 0.1;

/// What the objects of a block hang on, and what its pieces are made from.
pub(crate) struct Origins<'a> {
    parents: HashMap<&'a str, Vec<&'a str>>,
    /// For each piece everything its outline hangs on.
    pieces: Vec<HashSet<&'a str>>,
}

/// The other objects that `e` names.
fn named<'a>(e: &Element<'a, '_>) -> Vec<&'a str> {
    e.descendants().flat_map(|n| n.attributes().filter(|a| !PLAIN.contains(&a.name())).map(|a| a.value()).collect::<Vec<_>>()).collect()
}

impl<'a> Origins<'a> {
    pub fn new(draft: &Element<'a, '_>) -> Self {
        let mut parents: HashMap<&str, Vec<&str>> = calculated(draft).filter_map(|e| Some((e.attribute("id")?, named(&e)))).collect();
        let known: HashSet<&str> = parents.keys().copied().collect();
        parents.values_mut().for_each(|p| p.retain(|id| known.contains(id)));
        Self { parents, pieces: vec![] }
    }

    /// Note the next piece, whose outline runs over the objects `over`.
    pub fn add_piece<'b>(&mut self, over: impl Iterator<Item = &'b str>) {
        let mut all = HashSet::new();
        let mut next: Vec<&str> = over.filter_map(|id| self.parents.get_key_value(id)).map(|(id, _)| *id).collect();
        while let Some(id) = next.pop() {
            if all.insert(id) {
                next.extend(self.parents.get(id).into_iter().flatten());
            }
        }
        self.pieces.push(all);
    }

    /// What `id` hangs on, going back as far as something that a piece hangs on as well.
    fn behind(&self, id: &str) -> Vec<&'a str> {
        let mut out = vec![];
        let mut seen = HashSet::new();
        let mut next: Vec<&str> = self.parents.get(id).cloned().unwrap_or_default();
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            if self.pieces.iter().any(|all| all.contains(id)) {
                out.push(id);
            } else {
                next.extend(self.parents.get(id).into_iter().flatten());
            }
        }
        out
    }

    /// The pieces that `line`, which `e` draws, is for: those it is the edge or a dart of, or else
    /// those that hang on all that it is drawn between.
    pub fn pieces_of(&self, e: &Element<'_, '_>, line: &Line, pieces: &[Cutout]) -> Vec<usize> {
        let which = |on: &dyn Fn(&Cutout) -> bool| pieces.iter().enumerate().filter(|(_, p)| on(p)).map(|(i, _)| i).collect::<Vec<_>>();
        let drawn = which(&|p| std::iter::once(&p.outline).chain(p.inner.iter().map(|d| &d.line)).any(|l| off(line, std::slice::from_ref(l)) == 0));
        if !drawn.is_empty() {
            return drawn;
        }
        let ends = e.attribute("id").map(|id| self.behind(id)).unwrap_or_default();
        let of = |all: &HashSet<&str>| !ends.is_empty() && ends.iter().all(|id| all.contains(id));
        let all: Vec<usize> = self.pieces.iter().enumerate().filter(|(_, all)| of(all)).map(|(i, _)| i).collect();
        // The second piece is worked out from the first one. A slanted line from the edge of only one of
        // them is that one's; those across and along, such as the hip line, serve both.
        let (Some(a), Some(b)) = (line.nodes.first(), line.nodes.last()) else { return all };
        let level = (a.p.x - b.p.x).abs() < LEVEL || (a.p.y - b.p.y).abs() < LEVEL;
        let touched = which(&|p| [a.p, b.p].iter().any(|q| p.outline.nearest(*q).is_some_and(|n| n.distance < JOIN)));
        match touched.as_slice() {
            [only] if !level && all.len() > 1 && all.contains(only) => touched,
            _ => all,
        }
    }
}

/// So many places across and as many down are looked at to tell whether two pieces lie on each other.
const LOOKS: u32 = 24;

/// Does most of the smaller one of two pieces lie on the other?
fn on_each_other(a: &Cutout, b: &Cutout) -> bool {
    let (small, large) = if a.outline.signed_area().abs() < b.outline.signed_area().abs() { (a, b) } else { (b, a) };
    let (small, large) = (small.outline.to_path(), large.outline.to_path());
    let bounds = small.bounding_box();
    let at = |k: u32| (f64::from(k) + 0.5) / f64::from(LOOKS);
    let places =
        (0..LOOKS).flat_map(|i| (0..LOOKS).map(move |k| Point::new(bounds.x0 + at(i) * bounds.width(), bounds.y0 + at(k) * bounds.height())));
    let (mut all, mut both) = (0, 0);
    for p in places.filter(|p| inside(&small, *p)) {
        all += 1;
        both += usize::from(inside(&large, p));
    }
    2 * both > all
}

/// Let the lines of `block` lie on the pieces beside theirs, too: a hip line drawn for the front runs on
/// over the back next to it. Only pieces that lie on each other keep theirs apart.
pub(crate) fn beside(block: &mut Block) {
    let n = block.pieces.len();
    let pair = |i: usize, k: usize| block.pieces.get(i).zip(block.pieces.get(k)).is_some_and(|(a, b)| i != k && on_each_other(a, b));
    let stacked: Vec<Vec<bool>> = (0..n).map(|i| (0..n).map(|k| pair(i, k)).collect()).collect();
    let apart = |i: usize, of: &[usize]| of.iter().any(|k| stacked.get(i).and_then(|row| row.get(*k)).copied().unwrap_or_default());
    for d in block.lines.iter_mut().filter(|d| !d.of.is_empty()) {
        d.of = (0..n).filter(|i| d.of.contains(i) || !apart(*i, &d.of)).collect();
    }
}

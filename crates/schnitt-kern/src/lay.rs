//! Laying pieces out on sheets of paper or on cloth, close together and without touching.
//!
//! Sheet and pieces are looked at as squares of [`CELL`]. The largest piece goes first; each goes
//! where it ends nearest to the sheet's start, in the best of the turns it may have; then other
//! orders are tried. What a piece
//! covers is always counted a little too large, never too small, so pieces never overlap.

use kurbo::{Affine, ParamCurve, ParamCurveArclen, Point, Rect, Shape, Vec2};

use crate::meet::{hits, inside};
use crate::shape::Line;

/// The side of a square (cm).
pub const CELL: f64 = 0.25;
/// The most pieces that are laid out together.
pub const MOST: usize = 500;

/// What the pieces are laid on. All lengths are in centimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub width: f64,
    /// None: as long as it must be, like cloth or paper from a roll.
    pub length: Option<f64>,
    /// The edge that stays free all around.
    pub margin: f64,
    /// How far the pieces stay apart at least.
    pub gap: f64,
}

/// How a piece may be turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turns {
    /// Not at all: the cloth has a nap or a pattern with a direction.
    Never,
    /// Upside down: the grain stays along the cloth.
    #[default]
    Half,
    /// By quarters, on paper.
    Quarter,
}

/// Where a piece lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its number in the list.
    pub piece: usize,
    pub sheet: usize,
    /// Moves the piece onto its sheet, whose corner is at zero.
    pub by: Affine,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub placed: Vec<Placed>,
    /// How long each sheet is: its given length, or on a roll what the pieces need.
    pub lengths: Vec<f64>,
    /// The pieces that fit on no sheet.
    pub too_large: Vec<usize>,
}

/// Why nothing can be laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayError {
    #[error("The sheet is too small, or a measure of it is not a length")]
    BadSheet,
    #[error("There are too many pieces to lay out together")]
    TooMany,
}

/// Rows of squares, 64 to a word.
#[derive(Clone, Debug, Default)]
struct Squares {
    width: usize,
    words: usize,
    rows: Vec<Vec<u64>>,
}

impl Squares {
    fn new(width: usize, height: usize) -> Self {
        let words = width.div_ceil(64) + 1;
        Self { width, words, rows: vec![vec![0; words]; height] }
    }

    fn set(&mut self, x: usize, y: usize) {
        if x < self.width
            && let Some(w) = self.rows.get_mut(y).and_then(|r| r.get_mut(x / 64))
        {
            *w |= 1 << (x % 64);
        }
    }

    fn has(&self, x: usize, y: usize) -> bool {
        self.rows.get(y).and_then(|r| r.get(x / 64)).is_some_and(|w| w >> (x % 64) & 1 == 1)
    }

    /// Bits `x..x + 64` of row `y`.
    fn word(&self, x: usize, y: usize) -> u64 {
        let Some(row) = self.rows.get(y) else { return 0 };
        let (i, by) = (x / 64, x % 64);
        let low = row.get(i).copied().unwrap_or(0) >> by;
        if by == 0 { low } else { low | row.get(i + 1).copied().unwrap_or(0) << (64 - by) }
    }

    /// When `piece` at (`x`, `y`) meets what is here, how far right it must go at least to clear
    /// the run it met.
    fn meets(&self, piece: &Self, x: usize, y: usize) -> Option<usize> {
        for (k, row) in piece.rows.iter().enumerate() {
            for (i, w) in row.iter().enumerate() {
                let hit = w & self.word(x + 64 * i, y + k);
                if hit != 0 {
                    // The piece's square at the hit must pass the end of the run it lies in.
                    let bit = 64 * i + hit.trailing_zeros() as usize;
                    let mut end = x + bit;
                    while self.has(end, y + k) {
                        end += 1;
                    }
                    let mut start = bit;
                    while start > 0 && piece.has(start - 1, k) {
                        start -= 1;
                    }
                    return Some((end - x - start).max(1));
                }
            }
        }
        None
    }

    fn add(&mut self, piece: &Self, x: usize, y: usize) {
        while self.rows.len() < y + piece.rows.len() {
            self.rows.push(vec![0; self.words]);
        }
        for (k, row) in piece.rows.iter().enumerate() {
            for (i, w) in row.iter().enumerate() {
                let at = x + 64 * i;
                if let Some(low) = self.rows.get_mut(y + k).and_then(|r| r.get_mut(at / 64)) {
                    *low |= w << (at % 64);
                }
                if !at.is_multiple_of(64)
                    && let Some(high) = self.rows.get_mut(y + k).and_then(|r| r.get_mut(at / 64 + 1))
                {
                    *high |= w >> (64 - at % 64);
                }
            }
        }
    }
}

/// A piece in one of its turns.
struct Shaped {
    /// Turns the piece and moves its corner to zero.
    by: Affine,
    /// The squares it covers, and those nearer to it than the gap; these start `around` earlier.
    own: Squares,
    wide: Squares,
    /// How large it is (cm).
    size: Vec2,
}

impl Shaped {
    /// The last square in which it can start on a stretch so wide and long, when it fits.
    fn last(&self, room: Vec2) -> Option<(usize, usize)> {
        let steps = |room: f64, size: f64| {
            let free = room - size + 1e-6;
            (free >= 0.0).then(|| (free / CELL).floor().min(1e9) as usize)
        };
        Some((steps(room.x, self.size.x)?, steps(room.y, self.size.y)?))
    }
}

fn cells(length: f64) -> usize {
    (length / CELL).ceil().max(0.0) as usize
}

fn shaped(line: &Line, turn: f64, gap: f64) -> Shaped {
    let turned = line.turned(Affine::rotate(turn.to_radians()));
    let bounds: Rect = turned.to_path().bounding_box();
    let by = Affine::translate(-bounds.origin().to_vec2()) * Affine::rotate(turn.to_radians());
    let line = line.turned(by);
    let (w, h) = (cells(bounds.width()) + 1, cells(bounds.height()) + 1);
    let mut own = Squares::new(w, h);
    let at = |v: f64| (v / CELL).max(0.0) as usize;
    // The edge, in steps shorter than a square, with the squares around each place that is near a
    // square's side: nothing the edge touches is left out.
    let near = 0.2 * CELL;
    for s in line.iter_segments() {
        let steps = (s.arclen(0.01) / (0.25 * CELL)).ceil().max(1.0) as usize;
        for p in (0..=steps).map(|k| s.eval(k as f64 / steps as f64)) {
            for q in [(-near, -near), (near, -near), (-near, near), (near, near)].map(|d| p + d) {
                own.set(at(q.x), at(q.y));
            }
        }
    }
    // What the edge surrounds, row by row.
    let path = line.to_path();
    for y in 0..h {
        let level = (y as f64 + 0.5) * CELL;
        let across = kurbo::Line::new((-1.0, level), (bounds.width() + 1.0, level));
        let mut xs: Vec<f64> = path.segments().flat_map(|s| hits(&s.to_cubic(), across)).map(|h| across.eval(h.on_line).x).collect();
        xs.sort_by(f64::total_cmp);
        for pair in xs.windows(2) {
            if let [a, b] = pair
                && inside(&path, Point::new(0.5 * (a + b), level))
            {
                (at(*a)..=at(*b)).for_each(|x| own.set(x, y));
            }
        }
    }
    let around = cells(gap).max(1);
    let mut wide = Squares::new(w + 2 * around, h + 2 * around);
    // A square within the gap of one covered: the disc is rounded up.
    let r = around as isize;
    let disc: Vec<(isize, isize)> = (-r..=r)
        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| {
            let near = |d: isize| (d.abs() - 1).max(0) as f64 * CELL;
            near(*dx).hypot(near(*dy)) < gap.max(CELL * 0.5)
        })
        .collect();
    for y in 0..h {
        for x in (0..w).filter(|x| own.has(*x, y)) {
            // Only the squares at the edge of what is covered reach farther.
            let inner = x > 0 && y > 0 && own.has(x - 1, y) && own.has(x + 1, y) && own.has(x, y - 1) && own.has(x, y + 1);
            if inner {
                wide.set(x + around, y + around);
                continue;
            }
            for (dx, dy) in &disc {
                let shift = |v: usize, d: isize| (v + around).saturating_add_signed(d);
                wide.set(shift(x, *dx), shift(y, *dy));
            }
        }
    }
    Shaped { by, own, wide, size: bounds.size().to_vec2() }
}

/// A sheet with the pieces laid on it so far. The squares around it are free, so that a piece's gap
/// may reach over the edge.
struct Laid {
    squares: Squares,
    /// How long it must be for what lies on it (cm).
    needs: f64,
}

/// Lay out pieces with these closed outlines on as many sheets as it takes.
pub fn lay_out(outlines: &[(Line, Turns)], sheet: &Sheet) -> Result<Layout, LayError> {
    let measures = [sheet.width, sheet.length.unwrap_or(1.0), sheet.margin, sheet.gap];
    let inner = Vec2::new(sheet.width - 2.0 * sheet.margin, sheet.length.map_or(f64::INFINITY, |l| l - 2.0 * sheet.margin));
    if !measures.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 10_000.0) || inner.x < 1.0 || inner.y < 1.0 {
        return Err(LayError::BadSheet);
    }
    if outlines.len() > MOST {
        return Err(LayError::TooMany);
    }
    let shapes: Vec<Vec<Shaped>> = outlines
        .iter()
        .map(|(line, turns)| {
            let turns: &[f64] = match turns {
                Turns::Never => &[0.0],
                Turns::Half => &[0.0, 180.0],
                Turns::Quarter => &[0.0, 90.0, 180.0, 270.0],
            };
            turns.iter().map(|t| shaped(line, *t, sheet.gap)).filter(|s| s.last(inner).is_some()).collect()
        })
        .collect();
    // Which piece goes first decides how well the others fit, so several orders are tried and the
    // one kept that takes the fewest sheets and the least of the last one.
    let mut tried: Option<(Layout, f64)> = None;
    for order in orders(outlines, &shapes) {
        for early in [false, true] {
            let new = in_order(&order, &shapes, sheet, inner, early);
            let better = |old: &(Layout, f64)| {
                let count = |l: &Layout| l.lengths.len();
                (count(&new.0), new.1).partial_cmp(&(count(&old.0), old.1)) == Some(std::cmp::Ordering::Less)
            };
            if tried.as_ref().is_none_or(better) {
                tried = Some(new);
            }
        }
    }
    Ok(tried.map(|t| t.0).unwrap_or_default())
}

/// Room on each sheet of `layout`, which holds `outlines`, for one more rectangle, such as a check
/// square: the first of `sizes` (cm) that fits, and where its corner goes. It keeps the gap to the
/// pieces and the margin. A sheet as long as it must be grows when there is no other room.
pub fn free_spots(outlines: &[(Line, Turns)], layout: &mut Layout, sheet: &Sheet, sizes: &[Vec2]) -> Vec<Option<(usize, Point)>> {
    let inner = Vec2::new(sheet.width - 2.0 * sheet.margin, sheet.length.map_or(f64::INFINITY, |l| l - 2.0 * sheet.margin));
    let width = (inner.x.max(0.0) / CELL + 1e-6).floor() as usize;
    let pad = cells(sheet.gap).max(1);
    let shapes: Vec<Vec<Shaped>> = sizes
        .iter()
        .map(|v| vec![shaped(&Line::polygon([(0.0, 0.0), (v.x, 0.0), (v.x, v.y), (0.0, v.y)]), 0.0, sheet.gap)])
        .map(|all| all.into_iter().filter(|s| s.last(inner).is_some()).collect())
        .collect();
    let mut out = vec![];
    for (k, length) in layout.lengths.iter_mut().enumerate() {
        let mut laid = Laid { squares: Squares::new(width + 2 * pad + 4, 0), needs: 0.0 };
        for at in layout.placed.iter().filter(|p| p.sheet == k) {
            let Some((line, _)) = outlines.get(at.piece) else { continue };
            let line = line.turned(at.by);
            let corner = line.to_path().bounding_box().origin();
            // Pieces lie on whole squares.
            let square = |v: f64| ((v - sheet.margin) / CELL).round().max(0.0) as usize + pad;
            laid.squares.add(&shaped(&line, 0.0, sheet.gap).own, square(corner.x), square(corner.y));
        }
        let spot = shapes.iter().enumerate().find_map(|(i, shape)| best(&laid, shape, inner, false).map(|(_, x, y)| (i, x, y)));
        let spot = spot.map(|(i, x, y)| (i, Point::new(sheet.margin + x as f64 * CELL, sheet.margin + y as f64 * CELL)));
        if let (None, Some(size), Some((_, p))) = (sheet.length, spot.and_then(|(i, _)| sizes.get(i)), spot) {
            *length = length.max(p.y + size.y + sheet.margin);
        }
        out.push(spot);
    }
    out
}

/// How many orders are tried beyond the plain ones, when the pieces are few.
const MIXED: usize = 20;
const FEW: usize = 60;

/// The orders to try: the largest, longest and widest pieces first, and then mixtures of these.
fn orders(outlines: &[(Line, Turns)], shapes: &[Vec<Shaped>]) -> Vec<Vec<usize>> {
    let fit: Vec<usize> = (0..outlines.len()).filter(|i| shapes.get(*i).is_some_and(|s| !s.is_empty())).collect();
    let by = |key: &dyn Fn(usize) -> f64| {
        let mut order = fit.clone();
        order.sort_by(|a, b| key(*b).total_cmp(&key(*a)));
        order
    };
    let size = |i: usize| shapes.get(i).and_then(|s| s.first()).map_or(Vec2::ZERO, |s| s.size);
    let area = |i: usize| outlines.get(i).map_or(0.0, |(l, _)| crate::measure::area(l));
    let mut out = vec![by(&area), by(&|i| size(i).y), by(&|i| size(i).x), by(&|i| size(i).x + size(i).y)];
    if (3..=FEW).contains(&fit.len()) {
        // The same mixtures every time, so that the same pieces are laid out the same way.
        let mut seed = 0x9E37_79B9_u32;
        for k in 0..MIXED {
            let mut order = out.get(k % 4).cloned().unwrap_or_default();
            for _ in 0..=k / 4 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let a = (seed >> 16) as usize % order.len();
                let b = (a + 1 + (seed >> 8) as usize % 3) % order.len();
                order.swap(a, b);
            }
            out.push(order);
        }
    }
    out
}

/// Lay the pieces out one after another, each on the first sheet with room for it. Returns also how
/// much of the last sheet they take. With `early` a piece goes where it starts nearest to the
/// sheet's start, otherwise where it ends nearest to it.
fn in_order(order: &[usize], shapes: &[Vec<Shaped>], sheet: &Sheet, inner: Vec2, early: bool) -> (Layout, f64) {
    let width = (inner.x / CELL + 1e-6).floor() as usize;
    // The free squares around a sheet, as many as a piece's gap reaches out.
    let pad = cells(sheet.gap).max(1);
    let mut sheets: Vec<Laid> = vec![];
    let mut out = Layout { too_large: (0..shapes.len()).filter(|i| !order.contains(i)).collect(), ..Layout::default() };
    for i in order {
        let Some(shapes) = shapes.get(*i) else { continue };
        let found = sheets.iter().enumerate().find_map(|(k, laid)| best(laid, shapes, inner, early).map(|b| (k, b)));
        let (k, (shape, x, y)) = found.unwrap_or_else(|| {
            // A piece that is here at all fits on an empty sheet.
            sheets.push(Laid { squares: Squares::new(width + 2 * pad + 4, 0), needs: 0.0 });
            (sheets.len() - 1, (0, 0, 0))
        });
        if let (Some(laid), Some(s)) = (sheets.get_mut(k), shapes.get(shape)) {
            laid.squares.add(&s.own, x + pad, y + pad);
            laid.needs = laid.needs.max(y as f64 * CELL + s.size.y);
            let to = Vec2::new(sheet.margin + x as f64 * CELL, sheet.margin + y as f64 * CELL);
            out.placed.push(Placed { piece: *i, sheet: k, by: Affine::translate(to) * s.by });
        }
    }
    out.lengths = sheets.iter().map(|s| sheet.length.unwrap_or(s.needs + 2.0 * sheet.margin)).collect();
    (out, sheets.last().map_or(0.0, |s| s.needs))
}

/// The turn and place in which a piece ends nearest to the sheet's start (or starts, with `early`),
/// then farthest left.
fn best(laid: &Laid, shapes: &[Shaped], room: Vec2, early: bool) -> Option<(usize, usize, usize)> {
    let mut best: Option<(usize, usize, usize, usize)> = None;
    for (i, s) in shapes.iter().enumerate() {
        let Some((last_x, last_y)) = s.last(room) else { continue };
        let h = if early { 0 } else { s.own.rows.len() };
        // Below all that lies here there is room for certain.
        for y in 0..=last_y.min(laid.squares.rows.len()) {
            if best.is_some_and(|b| y + h >= b.0) {
                break;
            }
            // The wide squares start as far before the piece as the free squares around the sheet.
            let mut x = 0;
            while x <= last_x {
                match laid.squares.meets(&s.wide, x, y) {
                    Some(by) => x += by,
                    None => {
                        best = Some((y + h, i, x, y));
                        break;
                    }
                }
            }
        }
    }
    best.map(|(_, i, x, y)| (i, x, y))
}

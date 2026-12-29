//! Darts that are closed only for drawing, and opened again afterwards.
//!
//! A new neckline or a dividing seam is drawn on the piece as it is worn, with its darts closed. To
//! close a dart, the piece is cut from the dart's tip to another place of its edge and one part turns
//! around the tip; for as long as the piece is drawn on it is open there. [`Closed`] remembers which
//! part moved how. A changed outline and new lines go back the same way: a line across the closed dart
//! is divided there, each side keeps its shape, and what was not changed is exactly as before.
//!
//! [`joined`] does the same with several pieces that are laid together at a seam. [`several`] makes
//! more than one dart of one, and [`hidden`] puts darts into a seam that runs over their tip.

use kurbo::Point;

use crate::cut::{CutError, InnerPart};
use crate::shape::{Line, Piece};

mod carve;
mod edge;
mod hidden;
mod joined;
mod same;
mod several;
mod star;
mod step;

pub use edge::{cut_out, replaced};
pub use hidden::{Arm, Hidden, hidden};
pub use joined::{Join, Joined, Laid, Side, joined};
pub use several::{Several, SeveralDarts, several, unlike};
pub use star::{OpenDart, open_darts};
use step::Step;

/// Why darts can't be closed for drawing, or a drawing can't go back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ClosedError {
    #[error("There is no open dart here")]
    NoDart,
    #[error("The piece can't be opened anywhere to close this dart")]
    NoPlace,
    #[error("The dart's legs are not alike, so it can't be closed")]
    NotAlike,
    #[error("The temporary opening or the dart's tip was changed while the dart was closed")]
    OpeningChanged,
    #[error("The dart's tip was cut off: this part stays closed")]
    TipGone,
    #[error("The ends of the line must lie on the edge of the piece")]
    OffEdge,
    #[error("There is no such piece")]
    NoPiece,
    #[error("The pieces are not all sewn to each other, or in a circle")]
    NotSewn,
    #[error("This measure is not possible here")]
    Measure,
    #[error(transparent)]
    Cut(#[from] CutError),
}

/// A dart to close for drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shut {
    pub dart: OpenDart,
    /// Where the piece opens meanwhile: a place on its edge, or in another dart with the same tip.
    /// Without one it is another dart with the same tip that stays open, or else straight on beyond the tip.
    pub to: Option<Point>,
}

/// A piece with some of its darts closed.
#[derive(Clone, Debug)]
pub struct Closed {
    /// The piece to draw on. Its lines are those of [`Closed::inner`].
    pub piece: Piece,
    /// The lines on it: those the piece had, moved and divided, and the closed darts (`from` is `None`).
    pub inner: Vec<InnerPart>,
    old: Piece,
    steps: Vec<Step>,
    /// The old outline closed and opened again without a change.
    plain: Line,
    /// Ends of dart legs that were evened out.
    loose: Vec<Point>,
}

/// A line drawn on a closed piece, or a part of it, on the open one.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub line: Line,
    /// Which of the drawn lines it is.
    pub from: usize,
    /// It is only a part of that line.
    pub divided: bool,
}

/// A piece with its darts open again.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    /// The new outline, with the lines the piece had before it was closed.
    pub piece: Piece,
    pub drawn: Vec<Drawn>,
    /// The drawn lines that ran over the temporary opening, where there is no cloth. That part is left out.
    pub over_opening: Vec<usize>,
}

impl Closed {
    /// Close `darts` of `piece`, one after the other. The part that `hold` lies on stays where it is;
    /// without one, the larger part.
    pub fn plan(piece: &Piece, darts: &[Shut], hold: Option<Point>) -> Result<Self, ClosedError> {
        if darts.is_empty() {
            return Err(ClosedError::NoDart);
        }
        let mut steps: Vec<Step> = vec![];
        let mut now = piece.clone();
        let mut inner: Vec<InnerPart> =
            piece.inner.iter().enumerate().map(|(i, l)| InnerPart { line: l.clone(), from: Some(i), divided: false, moved: false }).collect();
        let mut loose = vec![];
        let place = |steps: &[Step], p: Point| steps.iter().fold(p, |p, s| s.close(p));
        let moved = |steps: &[Step], d: &OpenDart| OpenDart { tip: place(steps, d.tip), ends: d.ends.map(|p| place(steps, p)), ..*d };
        for (i, shut) in darts.iter().enumerate() {
            let others: Vec<OpenDart> = darts.iter().skip(i + 1).map(|s| moved(&steps, &s.dart)).collect();
            let here = Shut { dart: moved(&steps, &shut.dart), to: shut.to.map(|p| place(&steps, p)) };
            let (step, next, parts) = Step::plan(&now, &here, &others, hold.map(|p| place(&steps, p)))?;
            if step.evened {
                loose.extend(star::find(&piece.outline, &shut.dart).map(|(_, d)| d.ends).into_iter().flatten());
            }
            let from = |p: InnerPart| match p.from.and_then(|k| inner.get(k)) {
                Some(was) => InnerPart { from: was.from, divided: p.divided || was.divided, moved: p.moved || was.moved, ..p },
                None => p,
            };
            inner = parts.into_iter().map(from).collect();
            now = next;
            steps.push(step);
        }
        let mut closed = Self { piece: now, inner, old: piece.clone(), steps, plain: Line::default(), loose };
        closed.plain = closed.opened(&closed.piece.outline)?.0;
        Ok(closed)
    }

    fn opened(&self, outline: &Line) -> Result<(Line, Vec<Step>), ClosedError> {
        if !outline.closed || !carve::finite(outline) {
            return Err(ClosedError::OpeningChanged);
        }
        let mut line = outline.clone();
        // How each dart opened, the last one first.
        let mut steps = vec![];
        for step in self.steps.iter().rev() {
            let (next, changed) = step.open_outline(&line)?;
            line = next;
            steps.push(changed.unwrap_or_else(|| step.clone()));
        }
        Ok((line, steps))
    }

    /// Open the darts again. `outline` is the closed piece's outline, changed or not, or that of a part
    /// that was cut off it; `drawn` are new lines. The piece keeps its own lines as they were.
    pub fn open(&self, outline: &Line, drawn: &[Line]) -> Result<Opened, ClosedError> {
        let (outline, steps) = self.opened(outline)?;
        let outline = same::restored(outline, &self.plain, &self.old.outline, &self.loose);
        let mut over_opening = vec![];
        let mut lines = vec![];
        for (from, line) in drawn.iter().enumerate() {
            let mut parts = vec![line.clone()];
            let mut lost = false;
            for step in &steps {
                let opened: Vec<_> = parts.iter().map(|l| step.open_line(l)).collect();
                lost |= opened.iter().any(|o| o.1);
                parts = opened.into_iter().flat_map(|o| o.0).collect();
            }
            if lost {
                over_opening.push(from);
            }
            let divided = lost || parts.len() > 1;
            lines.extend(parts.into_iter().map(|line| Drawn { line, from, divided }));
        }
        Ok(Opened { piece: Piece { outline, inner: self.old.inner.clone() }, drawn: lines, over_opening })
    }

    /// Open only the last `count` of the darts again. For a part of the piece that the tips of the others
    /// were cut off: they stay closed on it.
    pub fn open_last(&self, outline: &Line, count: usize) -> Result<Line, ClosedError> {
        let mut last = self.steps.iter().rev().take(count);
        last.try_fold(outline.clone(), |line, step| Ok(step.open_outline(&line)?.0))
    }

    /// Where place `p` of the open piece is on the closed one.
    pub fn to_closed(&self, p: Point) -> Point {
        self.steps.iter().fold(p, |p, s| s.close(p))
    }

    /// Where place `p` of the closed piece is on the open one. None over the temporary opening.
    pub fn to_open(&self, p: Point) -> Option<Point> {
        self.steps.iter().rev().try_fold(p, |p, s| s.open(p))
    }
}

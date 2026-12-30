//! What is made: the finished pieces, their notches, and which of their seams are sewn together.

use kurbo::{Affine, Point, Vec2};

use super::parts::Draft;
use super::run::long;
use crate::marks::notch;
use crate::shape::{Line, Piece};

/// Which piece it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Front,
    Back,
    FrontSleeve,
    BackSleeve,
    /// Front and back of the sleeve in one.
    Sleeve,
    FrontYoke,
    BackYoke,
    FrontPanel,
    BackPanel,
    Gusset,
    FrontCuff,
    BackCuff,
    /// Front and back in one, down to the waist.
    Whole,
}

impl Role {
    pub fn key(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Back => "back",
            Self::FrontSleeve => "front_sleeve",
            Self::BackSleeve => "back_sleeve",
            Self::Sleeve => "sleeve",
            Self::FrontYoke => "front_yoke",
            Self::BackYoke => "back_yoke",
            Self::FrontPanel => "front_panel",
            Self::BackPanel => "back_panel",
            Self::Gusset => "gusset",
            Self::FrontCuff => "front_cuff",
            Self::BackCuff => "back_cuff",
            Self::Whole => "whole",
        }
    }

    /// What it is called, in English.
    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Back => "Back",
            Self::FrontSleeve => "Front sleeve",
            Self::BackSleeve => "Back sleeve",
            Self::Sleeve => "Sleeve",
            Self::FrontYoke => "Front yoke",
            Self::BackYoke => "Back yoke",
            Self::FrontPanel => "Front side panel",
            Self::BackPanel => "Back side panel",
            Self::Gusset => "Gusset",
            Self::FrontCuff => "Front cuff",
            Self::BackCuff => "Back cuff",
            Self::Whole => "Front and back",
        }
    }
}

/// Which seam two pieces have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Joint {
    /// The seam between the sleeve and the front, or the back: a raglan seam, an armhole.
    FrontArmhole,
    BackArmhole,
    /// Shoulder and upper arm.
    UpperArm,
    /// The shoulder that stays on the piece.
    Shoulder,
    /// The seam under the arm, and the one at the side.
    UnderArm,
    Side,
    /// The gusset's edges along the front and the back, and along the sleeve.
    FrontGusset,
    BackGusset,
    FrontGussetSleeve,
    BackGussetSleeve,
    FrontPanel,
    BackPanel,
    /// The yoke's lower edge and the piece below it, and the sleeve below it.
    FrontYoke,
    BackYoke,
    FrontYokeSleeve,
    BackYokeSleeve,
    /// The cuff's lower edge and the hem of the sleeve.
    FrontCuff,
    BackCuff,
    /// The armhole below the notch, where that is a seam of its own.
    FrontLow,
    BackLow,
    /// From the corner that a gusset would have to the side.
    FrontCorner,
    BackCorner,
}

/// A finished piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub role: Role,
    pub piece: Piece,
    /// Where its notches are on its edge, and the strokes themselves, which point into the piece.
    pub marks: Vec<Point>,
    pub notches: Vec<Line>,
    /// The folds of its pleats.
    pub folds: Vec<Line>,
    /// Its grain, where that isn't as on the piece it comes from.
    pub way: Option<Vec2>,
}

/// Two seams that are sewn together. Both lie on the edges of their pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Sewn {
    pub joint: Joint,
    /// Which of the pieces it is, and its seam.
    pub first: (usize, Line),
    pub second: (usize, Line),
}

impl Sewn {
    pub fn lengths(&self) -> (f64, f64) {
        (long(&self.first.1), long(&self.second.1))
    }

    /// What the second seam is longer (cm): it is eased in.
    pub fn ease(&self) -> f64 {
        let (a, b) = self.lengths();
        b - a
    }
}

/// Something the maker of the pattern should know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// The armhole was not opened, because no dart was given to open it at.
    NotOpened,
    /// Between the gusset's end or the panel's seam and the sleeve there is only so much (cm): two seam
    /// allowances don't fit.
    Narrow(f64),
    /// The piece ends at the waist, where it needs a seam.
    WaistSeam,
    /// The back of the sleeve reaches the centre: it needs a seam or a fold there.
    AtCentre,
    /// The free edges of a loose yoke and the armhole below it need facings.
    Facings,
    /// The sleeve ends at the notches: the armhole below them needs a facing.
    Armhole,
    /// A length worth knowing (cm), and what it is.
    Length(&'static str, f64),
}

impl Note {
    /// What it says, in English; `{cm}` stands for the measure.
    pub fn text(&self) -> &'static str {
        match self {
            Self::NotOpened => "The armhole was not opened: choose the tip of the dart, too",
            Self::Narrow(_) => "Only {cm} cm are left between the seams: too little for two seam allowances",
            Self::WaistSeam => "This piece ends at the waist and needs a seam there",
            Self::AtCentre => "The back of the sleeve reaches the centre: cut it with a seam or a fold there",
            Self::Facings => "The free edges of the yoke and the armhole below it need facings",
            Self::Armhole => "The sleeve ends at the notches: the armhole below them needs a facing",
            Self::Length(what, _) => what,
        }
    }
}

/// The sleeve and what belongs to it. The pieces lie where they were drawn: front and sleeve on the
/// front, the others on the back.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub parts: Vec<Part>,
    pub sewn: Vec<Sewn>,
    pub notes: Vec<Note>,
}

impl Made {
    pub(super) fn of(drafts: Vec<Draft>, mut notes: Vec<Note>) -> Self {
        let mut sewn: Vec<Sewn> = vec![];
        let mut open: Vec<(Joint, usize, Line)> = vec![];
        for (i, draft) in drafts.iter().enumerate() {
            for (joint, line) in &draft.seams {
                match open.iter().position(|(j, _, _)| j == joint) {
                    Some(k) => {
                        let (_, first, own) = open.remove(k);
                        sewn.push(Sewn { joint: *joint, first: (first, own), second: (i, line.clone()) });
                    }
                    None => open.push((*joint, i, line.clone())),
                }
            }
        }
        let part = |d: Draft| {
            let notches = d.marks.iter().filter_map(|p| notch(&d.outline, None, *p)).collect();
            Part { role: d.role, piece: Piece { outline: d.outline, inner: d.inner }, marks: d.marks, notches, folds: d.folds, way: d.way }
        };
        notes.dedup();
        Self { parts: drafts.into_iter().map(part).collect(), sewn, notes }
    }

    pub fn part(&self, role: Role) -> Option<&Part> {
        self.parts.iter().find(|p| p.role == role)
    }

    /// The same with its pieces side by side, `gap` apart (cm), so that none lies on another.
    pub fn side_by_side(&self, gap: f64) -> Self {
        let mut made = self.clone();
        let mut x = None;
        for (i, part) in made.parts.iter_mut().enumerate() {
            let bounds = kurbo::Shape::bounding_box(&part.piece.outline.to_path());
            let from = *x.get_or_insert(bounds.x0);
            let by = Affine::translate(Vec2::new(from - bounds.x0, 0.0));
            x = Some(from + bounds.width() + gap);
            part.piece = Piece { outline: part.piece.outline.turned(by), inner: part.piece.inner.iter().map(|l| l.turned(by)).collect() };
            part.folds.iter_mut().for_each(|l| *l = l.turned(by));
            part.marks.iter_mut().for_each(|p| *p = by * *p);
            part.notches.iter_mut().for_each(|l| *l = l.turned(by));
            for (of, line) in made.sewn.iter_mut().flat_map(|s| [&mut s.first, &mut s.second]) {
                if *of == i {
                    *line = line.turned(by);
                }
            }
        }
        made
    }
}

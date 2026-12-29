//! Collars and hoods for the necks of a front and a back. The seam that takes a collar is as long as
//! the necks it is sewn to, whatever its shape. Some are drawn from the lengths alone; the others are
//! drawn on the front, with the back laid on at the shoulder where the collar goes on behind.
//!
//! Every kind has its measures in [`Kind::fields`], so that one window serves them all.

use kurbo::{Affine, Point, Vec2};

use crate::facing::FacingError;
use crate::lapel::LapelError;
use crate::shape::{Line, Piece};

pub(crate) mod curve;
mod cut_on;
mod flat;
mod hood;
mod kind;
pub(crate) mod laid;
pub(crate) mod neck;
pub(crate) mod shawl;
pub(crate) mod shirt;
pub(crate) mod stand;
mod wide;

pub use kind::{Entry, Field, Kind, Settings, Tick};

/// Why there is no collar.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum CollarError {
    #[error("The piece has no closed outline, or no neck between its centre and its shoulder")]
    NoOutline,
    #[error("Click the neck of half a piece: this collar cannot be drawn on a whole one")]
    WholePiece,
    #[error("The neck must rise from the centre to the shoulder")]
    Lies,
    #[error("The front edge must be straight")]
    NotStraight,
    #[error("The shoulder is too short for a neck this wide")]
    ShortShoulder,
    #[error("A dart lies in the shoulder. Move it to another place first")]
    DartInShoulder,
    #[error("The collar has no room with these measures")]
    NoRoom,
    #[error("The neck is too short for a collar raised this much")]
    NoLength,
    #[error("The back does not fit to the collar here: change its stand or its width")]
    NoBack,
    #[error("The seam between collar and lapel must leave the neckline where that is straight: begin it lower")]
    HighGorge,
    #[error("There is no dart that the collar could be opened to")]
    NoDart,
    #[error("The facing does not fit on the piece")]
    NoFacing,
    #[error(transparent)]
    Facing(#[from] FacingError),
    #[error(transparent)]
    Lapel(#[from] LapelError),
}

/// A piece and its neck, by the number of the seam ([`crate::measure::seams`]). The shoulder is the end
/// of the neck farther up on the page (y points down).
#[derive(Clone, Copy, Debug)]
pub struct Half<'a> {
    pub piece: &'a Piece,
    pub neck: usize,
}

/// What a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// One layer that both sides are cut from.
    Collar,
    UnderCollar,
    /// Its outer edges are larger, so that they roll over the lower ones.
    UpperCollar,
    Stand,
    FrontFacing,
    BackFacing,
    Hood,
    /// A side of a hood in three parts, and half of the strip between them.
    HoodSide,
    HoodStrip,
}

/// What a notch marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Shoulder,
    CentreFront,
    CentreBack,
    /// Places that come together on two parts of a hood.
    Match,
}

/// A piece to cut. It is half of a collar, from its centre back to its front end, unless it has no
/// centre.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub what: What,
    pub outline: Line,
    /// The seam that is sewn to the neck, or to the stand, from the centre back to the front end.
    pub sewn: Line,
    /// Where it folds over.
    pub roll: Option<Line>,
    /// The seam to another part: of a stand to its collar, of a hood's side to the strip or to the other side.
    pub joins: Option<Line>,
    /// Its edge at the centre back. A collar that opens behind has the one at the centre front.
    pub centre: Option<Line>,
    /// It is cut on the fold there, else with a seam.
    pub fold: bool,
    pub notches: Vec<(Mark, Point)>,
    /// The way of the grain.
    pub grain: Vec2,
}

impl Part {
    pub(crate) fn new(what: What, outline: Line, sewn: Line) -> Self {
        Self { what, outline, sewn, roll: None, joins: None, centre: None, fold: false, notches: vec![], grain: Vec2::new(0.0, 1.0) }
    }

    /// With its centre from `a` to `b`: upper layers and stands lie on the fold and with the grain
    /// there, the under collar on the bias with a seam.
    pub(crate) fn centred(mut self, a: Point, b: Point) -> Self {
        self.centre = Some(Line::polyline([a, b]));
        self.fold = self.what != What::UnderCollar;
        let along = (b - a).normalize();
        self.grain = if self.fold { along } else { curve::turned(along, 45.0) };
        self.notches.push((Mark::CentreBack, a));
        self
    }

    pub(crate) fn turned(mut self, by: Affine) -> Self {
        (self.outline, self.sewn) = (self.outline.turned(by), self.sewn.turned(by));
        self.roll = self.roll.map(|l| l.turned(by));
        self.joins = self.joins.map(|l| l.turned(by));
        self.centre = self.centre.map(|l| l.turned(by));
        self.notches.iter_mut().for_each(|(_, p)| *p = by * *p);
        self.grain = curve::way(by, self.grain);
        self
    }
}

/// A front or back as it is with the collar.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    /// The lines drawn on the piece stay as they are, unless it is made shorter.
    pub piece: Piece,
    /// The line of the piece that each of its lines comes from.
    pub from: Vec<usize>,
    /// For each segment of the outline, the piece's own it lies on or takes the place of.
    pub segments: Vec<Option<usize>>,
    /// Its seam that takes the collar, from the centre or the lapel to the shoulder. Of a collar cut in one
    /// with the front it is the collar's seam that the back's neck is sewn to, from the shoulder on, and of
    /// one cut in one with both the shoulder seam, from the collar's upper edge on.
    pub sewn: Line,
    /// Where the front folds over.
    pub roll: Option<Line>,
}

/// A collar. The parts of one that is drawn on the front ([`Kind::is_on_front`]) lie there; the others
/// have the neck's end at the centre back near the origin and lie to the left of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    pub parts: Vec<Part>,
    /// The pieces that change; none for one that stays.
    pub front: Option<Changed>,
    pub back: Option<Changed>,
    /// How long half of the neck is, on the front and on the back, once the pieces are changed.
    pub necks: [f64; 2],
}

/// The collar `set` for the necks of `front` and `back`.
pub fn collar(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let made = match set.kind {
        Kind::StandClose | Kind::StandStraight | Kind::Chalice => stand::stand(front, back, set),
        Kind::Shirt | Kind::ShirtStand => shirt::shirt(front, back, set),
        Kind::Convertible | Kind::Round | Kind::OneSided => flat::flat(front, back, set),
        Kind::LayDown | Kind::RoundLaid | Kind::Trim | Kind::LongPoint | Kind::Sailor | Kind::Roof => laid::laid(front, back, set),
        Kind::Lapel | Kind::LapelStand => wide::classic(front, back, set),
        Kind::WideLapel | Kind::HollowLapel => wide::wide(front, back, set),
        Kind::Shawl | Kind::Cascade => shawl::shawl(front, back, set),
        Kind::CutOnFront => shawl::standing(front, back, set),
        Kind::CutOn | Kind::Bolero => cut_on::cut_on(front, back, set),
        Kind::HoodTwo | Kind::HoodThree => hood::hood(front, back, set),
    }?;
    if made.parts.iter().any(|p| crate::shape::crosses_itself(&p.outline)) { Err(CollarError::NoRoom) } else { Ok(made) }
}

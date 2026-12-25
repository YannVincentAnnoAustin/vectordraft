//! The kinds of pockets, what belongs to each and the measures it has. The command, the tool and the
//! panel all read it from here.

use Field as F;
use Tick as T;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Two narrow welts around a cut.
    #[default]
    Welt,
    /// One broad welt that stands up over the opening.
    SingleWelt,
    Flap,
    /// A straight opening from the waist to the side seam.
    Slant,
    /// The same on trousers, with a bag up to the centre front.
    Trousers,
    Round,
    Square,
    /// A round opening with cloth behind it and a coin pocket.
    Jeans,
    /// Sewn on top, as on the seat of jeans.
    Patch,
    /// In the side seam.
    InSeam,
}

impl Kind {
    pub const ALL: [Self; 10] =
        [Self::Welt, Self::SingleWelt, Self::Flap, Self::Slant, Self::Trousers, Self::Round, Self::Square, Self::Jeans, Self::Patch, Self::InSeam];

    pub fn key(self) -> &'static str {
        match self {
            Self::Welt => "welt",
            Self::SingleWelt => "singleWelt",
            Self::Flap => "flap",
            Self::Slant => "slant",
            Self::Trousers => "trousers",
            Self::Round => "round",
            Self::Square => "square",
            Self::Jeans => "jeans",
            Self::Patch => "patch",
            Self::InSeam => "inSeam",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Does it take the corner between waist and side off the piece?
    pub fn is_front(self) -> bool {
        matches!(self, Self::Slant | Self::Trousers | Self::Round | Self::Square | Self::Jeans)
    }

    /// Is its opening drawn on the piece?
    pub fn is_drawn(self) -> bool {
        matches!(self, Self::Welt | Self::SingleWelt | Self::Flap | Self::Patch)
    }

    /// The measures (cm) with what is usual, and the part each belongs to: without that part it does
    /// not matter.
    pub fn fields(self) -> &'static [(Field, f64, Option<Tick>)] {
        match self {
            Self::Welt => &[
                (F::Length, 14.0, None),
                (F::Welt, 0.5, None),
                (F::Depth, 16.0, Some(T::Bag)),
                (F::Beyond, 2.0, None),
                (F::Strip, 5.0, Some(T::Strips)),
                (F::FlapHeight, 4.5, Some(T::Flap)),
                (F::Point, 1.5, Some(T::Flap)),
                (F::Rounding, 0.0, Some(T::Flap)),
            ],
            Self::SingleWelt => &[(F::Length, 14.0, None), (F::Welt, 3.5, None), (F::Depth, 17.0, Some(T::Bag)), (F::Beyond, 0.0, Some(T::Bag))],
            Self::Flap => &[
                (F::Length, 14.0, None),
                (F::FlapHeight, 4.5, Some(T::Flap)),
                (F::Point, 1.5, Some(T::Flap)),
                (F::Rounding, 0.0, Some(T::Flap)),
                (F::Depth, 18.0, Some(T::Bag)),
                (F::Beyond, 0.0, Some(T::Bag)),
            ],
            Self::Slant => &[
                (F::Waist, 5.0, None),
                (F::Side, 15.0, None),
                (F::TurnInWidth, 2.5, Some(T::TurnIn)),
                (F::FacingWidth, 3.0, Some(T::Facing)),
                (F::Depth, 24.0, None),
                (F::Past, 3.0, None),
                (F::Below, 2.5, None),
                (F::ClothWidth, 4.0, Some(T::Cloth)),
            ],
            Self::Trousers => &[
                (F::Waist, 4.5, None),
                (F::Side, 16.0, None),
                (F::TurnInWidth, 3.0, Some(T::TurnIn)),
                (F::FacingWidth, 3.0, Some(T::Facing)),
                (F::Depth, 26.0, None),
                (F::Centre, 12.0, None),
                (F::FromCentre, 5.0, Some(T::SmallBag)),
                (F::Below, 4.0, None),
                (F::ClothWidth, 5.0, Some(T::Cloth)),
            ],
            Self::Round => &[
                (F::Waist, 10.0, None),
                (F::Side, 14.0, None),
                (F::Curve, 55.0, None),
                (F::FacingWidth, 3.5, Some(T::Facing)),
                (F::Depth, 24.0, None),
                (F::Past, 2.5, None),
                (F::Below, 3.5, None),
                (F::ClothWidth, 4.0, Some(T::Cloth)),
            ],
            Self::Square => &[
                (F::Waist, 12.5, None),
                (F::Side, 10.0, None),
                (F::Drop, 10.0, None),
                (F::FacingWidth, 3.5, Some(T::Facing)),
                (F::Depth, 27.0, None),
                (F::Past, 2.0, None),
                (F::Below, 3.5, None),
                (F::ClothWidth, 4.0, Some(T::Cloth)),
            ],
            Self::Jeans => &[
                (F::Waist, 10.0, None),
                (F::Side, 7.5, None),
                (F::Curve, 55.0, None),
                (F::FacingWidth, 3.0, Some(T::Facing)),
                (F::Depth, 24.0, None),
                (F::Past, 2.5, None),
                (F::Below, 3.5, None),
                (F::ClothWidth, 5.0, Some(T::Cloth)),
                (F::CoinWidth, 7.0, Some(T::Coin)),
                (F::CoinHeight, 8.5, Some(T::Coin)),
                (F::CoinDown, 3.5, Some(T::Coin)),
                (F::CoinSide, 2.5, Some(T::Coin)),
            ],
            Self::Patch => &[
                (F::Length, 15.0, None),
                (F::Bottom, 13.5, None),
                (F::Height, 15.0, None),
                (F::Point, 2.0, None),
                (F::Rounding, 0.0, None),
                (F::TurnInWidth, 3.0, Some(T::TurnIn)),
            ],
            Self::InSeam => {
                &[(F::Top, 4.0, None), (F::Length, 15.0, None), (F::Wide, 15.0, None), (F::Depth, 22.0, None), (F::FacingWidth, 3.5, Some(T::Facing))]
            }
        }
    }

    /// An error when `key` names a measure or a part that this kind doesn't have.
    pub fn takes(self, key: &str) -> Result<(), String> {
        let measure = Field::from_key(key).is_some_and(|f| !self.fields().iter().any(|(own, _, _)| *own == f));
        let part = Tick::from_key(key).is_some_and(|t| !self.ticks().iter().any(|(own, _)| *own == t));
        if measure || part { Err(format!("`{key}` does not belong to a pocket of the kind \"{}\"", self.key())) } else { Ok(()) }
    }

    /// What can belong to it, and whether that is usual.
    pub fn ticks(self) -> &'static [(Tick, bool)] {
        match self {
            Self::Welt => &[(T::Bag, true), (T::Strips, true), (T::Flap, false), (T::Flip, false), (T::Pieces, true)],
            Self::SingleWelt => &[(T::Bag, true), (T::WeltPiece, true), (T::Doubled, true), (T::Upright, true), (T::Flip, false), (T::Pieces, true)],
            Self::Flap => &[(T::Bag, true), (T::Flap, true), (T::Upright, true), (T::Flip, false), (T::Pieces, true)],
            Self::Slant => &[(T::SmallBag, true), (T::LargeBag, true), (T::TurnIn, true), (T::Facing, false), (T::Cloth, false), (T::Pieces, true)],
            Self::Trousers => &[(T::SmallBag, true), (T::LargeBag, true), (T::TurnIn, true), (T::Facing, false), (T::Cloth, true), (T::Pieces, true)],
            Self::Round | Self::Square => &[(T::SmallBag, true), (T::LargeBag, true), (T::Facing, true), (T::Cloth, false), (T::Pieces, true)],
            Self::Jeans => &[(T::SmallBag, true), (T::LargeBag, true), (T::Facing, true), (T::Cloth, true), (T::Coin, true), (T::Pieces, true)],
            Self::Patch => &[(T::TurnIn, true), (T::Pieces, true)],
            Self::InSeam => &[(T::Bag, true), (T::Facing, true), (T::Pieces, true)],
        }
    }
}

/// A measure of a pocket (cm; the rounding of a curved opening in percent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// How long the opening is.
    Length,
    /// How wide a welt shows.
    Welt,
    /// How deep the bag is: from the opening, at the front from the waist.
    Depth,
    /// How far the bag reaches beyond the opening at each end, and the strip of a welt.
    Beyond,
    /// How wide the strip for a welt is cut.
    Strip,
    /// How high a flap is at its sides.
    FlapHeight,
    /// How far a flap or a patch pocket comes down farther in its middle; 0 for a straight edge.
    Point,
    /// How far from a lower corner its curve begins; 0 for a corner.
    Rounding,
    /// How far from the corner the opening begins at the waist, and ends at the side seam.
    Waist,
    Side,
    /// How round the opening is: 0 is straight, 55 a quarter of an ellipse.
    Curve,
    /// How far a square opening goes down before it turns to the side seam.
    Drop,
    /// How far the bag goes past the opening at the waist, and below it at the side seam.
    Past,
    Below,
    /// How far the bag goes down the centre front, and how far the small one stays off it.
    Centre,
    FromCentre,
    TurnInWidth,
    FacingWidth,
    /// How far the cloth on the large bag reaches in behind the opening.
    ClothWidth,
    CoinWidth,
    CoinHeight,
    /// How far the coin pocket is below the waist, and off the side seam.
    CoinDown,
    CoinSide,
    /// The width of a patch pocket at its lower corners, and its height in the middle.
    Bottom,
    Height,
    /// How far below the seam's upper end the opening begins.
    Top,
    /// How far the bag reaches into the piece.
    Wide,
}

impl Field {
    pub const ALL: [Self; 27] = [
        F::Length,
        F::Welt,
        F::Depth,
        F::Beyond,
        F::Strip,
        F::FlapHeight,
        F::Point,
        F::Rounding,
        F::Waist,
        F::Side,
        F::Curve,
        F::Drop,
        F::Past,
        F::Below,
        F::Centre,
        F::FromCentre,
        F::TurnInWidth,
        F::FacingWidth,
        F::ClothWidth,
        F::CoinWidth,
        F::CoinHeight,
        F::CoinDown,
        F::CoinSide,
        F::Bottom,
        F::Height,
        F::Top,
        F::Wide,
    ];

    pub fn key(self) -> &'static str {
        match self {
            F::Length => "length",
            F::Welt => "welt",
            F::Depth => "depth",
            F::Beyond => "beyond",
            F::Strip => "strip",
            F::FlapHeight => "flapHeight",
            F::Point => "point",
            F::Rounding => "rounding",
            F::Waist => "waist",
            F::Side => "side",
            F::Curve => "curve",
            F::Drop => "drop",
            F::Past => "past",
            F::Below => "below",
            F::Centre => "centre",
            F::FromCentre => "fromCentre",
            F::TurnInWidth => "turnInWidth",
            F::FacingWidth => "facingWidth",
            F::ClothWidth => "clothWidth",
            F::CoinWidth => "coinWidth",
            F::CoinHeight => "coinHeight",
            F::CoinDown => "coinDown",
            F::CoinSide => "coinSide",
            F::Bottom => "bottom",
            F::Height => "height",
            F::Top => "top",
            F::Wide => "wide",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }

    /// The least and the most it can be.
    pub fn range(self) -> (f64, f64) {
        match self {
            F::Length | F::Depth | F::Strip | F::Height | F::Bottom | F::Wide => (1.0, 100.0),
            F::Beyond | F::Point | F::Rounding | F::Below | F::CoinSide => (0.0, 20.0),
            F::Top => (0.0, 100.0),
            F::Curve => (0.0, 95.0),
            F::Waist | F::Side | F::Drop | F::Centre => (1.0, 60.0),
            F::Past => (0.5, 40.0),
            F::FromCentre | F::CoinDown => (0.0, 40.0),
            F::Welt | F::FlapHeight | F::TurnInWidth | F::FacingWidth | F::ClothWidth => (0.1, 20.0),
            F::CoinWidth | F::CoinHeight => (1.0, 30.0),
        }
    }
}

/// What belongs to a pocket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Bag,
    Strips,
    WeltPiece,
    /// The welt is cut double, with a fold along its upper edge.
    Doubled,
    Flap,
    /// The ends of a slanted welt or flap run with the grain, not square to the opening.
    Upright,
    /// The bag hangs on the other side.
    Flip,
    SmallBag,
    LargeBag,
    TurnIn,
    Facing,
    Cloth,
    Coin,
    /// What is to be cut lies beside the piece, too.
    Pieces,
}

impl Tick {
    pub const ALL: [Self; 14] = [
        T::Bag,
        T::Strips,
        T::WeltPiece,
        T::Doubled,
        T::Flap,
        T::Upright,
        T::Flip,
        T::SmallBag,
        T::LargeBag,
        T::TurnIn,
        T::Facing,
        T::Cloth,
        T::Coin,
        T::Pieces,
    ];

    pub fn key(self) -> &'static str {
        match self {
            T::Bag => "bag",
            T::Strips => "strips",
            T::WeltPiece => "weltPiece",
            T::Doubled => "doubled",
            T::Flap => "flap",
            T::Upright => "upright",
            T::Flip => "flip",
            T::SmallBag => "smallBag",
            T::LargeBag => "largeBag",
            T::TurnIn => "turnIn",
            T::Facing => "facing",
            T::Cloth => "cloth",
            T::Coin => "coin",
            T::Pieces => "pieces",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// A kind of pocket with its measures and what belongs to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub kind: Kind,
    fields: Vec<(Field, f64)>,
    ticks: Vec<(Tick, bool)>,
}

impl Settings {
    /// As is usual for `kind`.
    pub fn of(kind: Kind) -> Self {
        Self { kind, fields: kind.fields().iter().map(|(f, v, _)| (*f, *v)).collect(), ticks: kind.ticks().to_vec() }
    }

    /// A measure; 0 for one this kind doesn't have.
    pub fn get(&self, field: Field) -> f64 {
        self.fields.iter().find(|(f, _)| *f == field).map_or(0.0, |(_, v)| *v)
    }

    pub fn has(&self, tick: Tick) -> bool {
        self.ticks.iter().any(|(t, on)| *t == tick && *on)
    }

    /// Set a measure, within its range. One this kind doesn't have stays out.
    pub fn set(&mut self, field: Field, v: f64) {
        let (least, most) = field.range();
        if v.is_finite() {
            self.fields.iter_mut().filter(|(f, _)| *f == field).for_each(|(_, old)| *old = v.clamp(least, most));
        }
    }

    pub fn tick(&mut self, tick: Tick, on: bool) {
        self.ticks.iter_mut().filter(|(t, _)| *t == tick).for_each(|(_, old)| *old = on);
    }

    /// The measures that matter with what is ticked.
    pub fn fields(&self) -> impl Iterator<Item = (Field, f64)> {
        let shown = self.kind.fields().iter().filter(|(_, _, part)| part.is_none_or(|t| self.has(t)));
        shown.map(|(f, _, _)| (*f, self.get(*f)))
    }

    pub fn ticks(&self) -> impl Iterator<Item = (Tick, bool)> {
        self.ticks.iter().copied()
    }
}

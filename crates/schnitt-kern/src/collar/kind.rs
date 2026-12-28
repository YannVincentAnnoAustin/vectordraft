//! The kinds of collars and hoods, the measures each one has with what is usual, and what can belong
//! to it. One window serves all of them from here.

use Field as F;
use Tick as T;

mod fields;
mod table;

pub use fields::{Field, Tick};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Stands and leans to the neck.
    #[default]
    StandClose,
    /// Stands nearly straight up.
    StandStraight,
    /// Stands and leans away from the neck.
    Chalice,
    /// Stand and collar in one piece.
    Shirt,
    /// Collar on a stand of its own.
    ShirtStand,
    /// Falls over; closed or worn open at the neck.
    Convertible,
    /// Round and lying flat, drawn from the neck's length.
    Round,
    /// Closed at one shoulder, drawn as a whole.
    OneSided,
    /// Falls over, drawn on the front with the back laid on.
    LayDown,
    /// Round and lying flat, drawn on the front with the back laid on.
    RoundLaid,
    /// Lies flat like a yoke, square in front and behind.
    Trim,
    /// Narrow, along a deep neckline to long corners.
    LongPoint,
    /// A square plate behind, open in a deep point in front.
    Sailor,
    /// Far from the neck, over the shoulder.
    Roof,
    /// Collar and lapel.
    Lapel,
    /// A lapel in front, standing behind.
    LapelStand,
    /// A broad collar and lapel, drawn with the back laid on.
    WideLapel,
    /// The same, folding along a curve.
    HollowLapel,
    /// One piece with the front, falling over from the button to the back.
    Shawl,
    /// The same, so wide that it hangs in folds.
    Cascade,
    /// Standing, cut in one with front and back.
    CutOn,
    /// Standing, cut in one with the front and sewn to the back.
    CutOnFront,
    /// A short open jacket with a standing collar cut in one with it.
    Bolero,
    HoodTwo,
    HoodThree,
}

/// A measure as a kind of collar has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub field: Field,
    /// What it begins with.
    pub value: f64,
    /// From where to where it usually is. Allowed is [`Field::range`].
    pub usual: (f64, f64),
    /// Without this part it does not matter.
    pub part: Option<Tick>,
}

const TWO_LAYERS: &[(Tick, bool)] = &[(T::Upper, true)];
const FACED: &[(Tick, bool)] = &[(T::Upper, true), (T::Facing, true)];

impl Kind {
    pub const ALL: [Self; 25] = [
        Self::StandClose,
        Self::StandStraight,
        Self::Chalice,
        Self::Shirt,
        Self::ShirtStand,
        Self::Convertible,
        Self::Round,
        Self::OneSided,
        Self::LayDown,
        Self::RoundLaid,
        Self::Trim,
        Self::LongPoint,
        Self::Sailor,
        Self::Roof,
        Self::Lapel,
        Self::LapelStand,
        Self::WideLapel,
        Self::HollowLapel,
        Self::Shawl,
        Self::Cascade,
        Self::CutOn,
        Self::CutOnFront,
        Self::Bolero,
        Self::HoodTwo,
        Self::HoodThree,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::StandClose => "standClose",
            Self::StandStraight => "standStraight",
            Self::Chalice => "chalice",
            Self::Shirt => "shirt",
            Self::ShirtStand => "shirtStand",
            Self::Convertible => "convertible",
            Self::Round => "round",
            Self::OneSided => "oneSided",
            Self::LayDown => "layDown",
            Self::RoundLaid => "roundLaid",
            Self::Trim => "trim",
            Self::LongPoint => "longPoint",
            Self::Sailor => "sailor",
            Self::Roof => "roof",
            Self::Lapel => "lapel",
            Self::LapelStand => "lapelStand",
            Self::WideLapel => "wideLapel",
            Self::HollowLapel => "hollowLapel",
            Self::Shawl => "shawl",
            Self::Cascade => "cascade",
            Self::CutOn => "cutOn",
            Self::CutOnFront => "cutOnFront",
            Self::Bolero => "bolero",
            Self::HoodTwo => "hoodTwo",
            Self::HoodThree => "hoodThree",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Its measures (cm), in the order they are asked for.
    pub fn fields(self) -> &'static [Entry] {
        table::fields(self)
    }

    /// What can belong to it, and whether that is usual.
    pub fn ticks(self) -> &'static [(Tick, bool)] {
        match self {
            Self::StandClose | Self::StandStraight | Self::Chalice | Self::HoodTwo | Self::HoodThree => &[],
            Self::Shirt
            | Self::ShirtStand
            | Self::Convertible
            | Self::Round
            | Self::OneSided
            | Self::LayDown
            | Self::RoundLaid
            | Self::Trim
            | Self::Roof => TWO_LAYERS,
            Self::LongPoint | Self::Sailor | Self::WideLapel | Self::HollowLapel => FACED,
            Self::Lapel | Self::LapelStand => &[(T::Upper, true), (T::Facing, true), (T::Peaked, false)],
            Self::Shawl => &[(T::Upper, true), (T::Facing, true), (T::Corner, false)],
            Self::Cascade => &[(T::Upper, true), (T::Facing, true), (T::Corner, true)],
            Self::CutOn | Self::CutOnFront | Self::Bolero => &[(T::Facing, true)],
        }
    }

    /// Is it drawn on the front? Its parts lie there then. The others are drawn beside it, from the
    /// lengths of the necks alone.
    pub fn is_on_front(self) -> bool {
        !matches!(
            self,
            Self::StandClose
                | Self::StandStraight
                | Self::Chalice
                | Self::Shirt
                | Self::ShirtStand
                | Self::Convertible
                | Self::Round
                | Self::OneSided
                | Self::HoodTwo
                | Self::HoodThree
        )
    }
}

/// A kind of collar with its measures and what belongs to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub kind: Kind,
    fields: Vec<(Field, f64)>,
    ticks: Vec<(Tick, bool)>,
}

impl Settings {
    /// As is usual for `kind`.
    pub fn of(kind: Kind) -> Self {
        Self { kind, fields: kind.fields().iter().map(|e| (e.field, e.value)).collect(), ticks: kind.ticks().to_vec() }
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
    pub fn fields(&self) -> impl Iterator<Item = (Entry, f64)> {
        let shown = self.kind.fields().iter().filter(|e| e.part.is_none_or(|t| self.has(t)));
        shown.map(|e| (*e, self.get(e.field)))
    }

    pub fn ticks(&self) -> impl Iterator<Item = (Tick, bool)> {
        self.ticks.iter().copied()
    }

    /// The upper layer's extra width, 0 for the lower one.
    pub(super) fn layers(&self) -> Vec<(super::What, f64)> {
        use super::What;
        if self.has(T::Upper) { vec![(What::UnderCollar, 0.0), (What::UpperCollar, self.get(F::Roll))] } else { vec![(What::Collar, 0.0)] }
    }
}

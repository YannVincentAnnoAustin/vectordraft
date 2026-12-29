//! The forms of a sleeve that is drawn from pieces laid together, and the measures each of them has.

mod keys;
mod starts;

pub use keys::{Key, Unit};
pub use starts::Measure;
use starts::{
    BAT, BAT_RAGLAN, BUST_BAT, CROSS_SEAM, CUFF, DEEP_BAT, DRAWN_BAT, FLOATING_YOKE, FOLD_BAT, HALF_KIMONO, HALF_RAGLAN, KITE, LOOSE_INSIDE,
    LOOSE_OUTSIDE, LOOSE_RAGLAN, LOOSE_YOKE, LOOSE_YOKES, PLEAT_RAGLAN, POINTED_YOKE, PRINCESS, RAGLAN, RAGLAN_TO_CENTRE, ROUND_YOKE, SEAM_TO_CORNER,
    SIDE_PANEL, SQUARE, SQUARE_BAT, SQUARE_KIMONO, TULIP, UNDERARM, WIDE_BAT, YOKE_SLEEVE,
};

/// A form of sleeve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The seam runs from the neck to the notch of the armhole.
    #[default]
    Raglan,
    /// The same, with a deeper and looser armhole and a higher shoulder over a pad.
    LooseRaglan,
    /// The seam runs from the shoulder to the notch.
    HalfRaglan,
    /// A raglan sleeve whose seam at the back ends at the centre.
    RaglanToCentre,
    /// A short raglan sleeve in one piece, with a deep pleat from the neck over the shoulder.
    PleatRaglan,
    /// A yoke across the shoulder is cut in one with the sleeve.
    YokeSleeve,
    /// The sleeve is cut in one with the middle of the piece; a side panel is cut off.
    Princess,
    /// The top of the sleeve is cut in one with the piece; the seam runs across the arm.
    CrossSeam,
    /// A yoke that comes to a point at the centre, with sleeve and piece sewn on below it.
    PointedYoke,
    /// The same with a round yoke.
    RoundYoke,
    /// The sleeve is set in as usual below the notches; above them it goes on as a loose yoke.
    FloatingYoke,
    /// Sleeve and piece in one, with a kite-shaped gusset under the arm.
    Kite,
    /// The same, with a gusset that goes on as the underside of the sleeve.
    Underarm,
    /// The same, with a gusset that goes on as a side panel.
    SidePanel,
    /// No gusset: a seam runs to its corner instead.
    SeamToCorner,
    /// No gusset: a seam runs down inside its corner and square across to it.
    SquareKimono,
    /// Only one half of the sleeve is in one with the piece, with half a gusset; the other half is set in.
    HalfKimono,
    /// A loose sleeve with a seam like a yoke's, which runs into the deeper armhole.
    LooseYoke,
    /// A loose sleeve with its seam inside the armhole.
    LooseInside,
    /// A loose sleeve with its seam outside the armhole.
    LooseOutside,
    /// A loose sleeve set into a square armhole.
    Square,
    /// A loose sleeve below a pointed or a round yoke, or in one with a yoke.
    LooseYokes,
    /// Sleeve and piece in one, with a round seam under the arm.
    Bat,
    /// The same with a wider side.
    WideBat,
    /// The same with a curve that begins at the hip.
    DeepBat,
    /// A bat sleeve with a raglan seam.
    BatRaglan,
    /// A bat sleeve that is divided by a seam with a corner.
    SquareBat,
    /// A bat sleeve drawn on at the back piece, for a front that is the same but for its neck.
    DrawnBat,
    /// A bat sleeve drawn on at the back, with a longer front and a bust dart.
    BustBat,
    /// A bat sleeve drawn on like that, with a fold under the arm: front and back are one piece down to the waist.
    FoldBat,
    /// A short sleeve of two parts that lie over each other in the middle.
    Tulip,
    /// A short sleeve with a cuff that is open in the middle.
    Cuff,
}

impl Kind {
    pub const ALL: [Self; 32] = [
        Self::Raglan,
        Self::LooseRaglan,
        Self::HalfRaglan,
        Self::RaglanToCentre,
        Self::PleatRaglan,
        Self::YokeSleeve,
        Self::Princess,
        Self::CrossSeam,
        Self::PointedYoke,
        Self::RoundYoke,
        Self::FloatingYoke,
        Self::Kite,
        Self::Underarm,
        Self::SidePanel,
        Self::SeamToCorner,
        Self::SquareKimono,
        Self::HalfKimono,
        Self::LooseYoke,
        Self::LooseInside,
        Self::LooseOutside,
        Self::Square,
        Self::LooseYokes,
        Self::Bat,
        Self::WideBat,
        Self::DeepBat,
        Self::BatRaglan,
        Self::SquareBat,
        Self::DrawnBat,
        Self::BustBat,
        Self::FoldBat,
        Self::Tulip,
        Self::Cuff,
    ];

    /// The key, the name in English, and the measures with their starts and what is allowed.
    fn facts(self) -> (&'static str, &'static str, &'static [Measure]) {
        match self {
            Self::Raglan => ("raglan", "Raglan sleeve", &RAGLAN),
            Self::LooseRaglan => ("loose_raglan", "Loose raglan sleeve for a pad", &LOOSE_RAGLAN),
            Self::HalfRaglan => ("half_raglan", "Half raglan sleeve", &HALF_RAGLAN),
            Self::RaglanToCentre => ("raglan_to_centre", "Raglan sleeve, to the centre at the back", &RAGLAN_TO_CENTRE),
            Self::PleatRaglan => ("pleat_raglan", "Short raglan sleeve with a deep pleat", &PLEAT_RAGLAN),
            Self::YokeSleeve => ("yoke_sleeve", "Sleeve with a yoke in one", &YOKE_SLEEVE),
            Self::Princess => ("princess", "Sleeve in one, with a side panel", &PRINCESS),
            Self::CrossSeam => ("cross_seam", "Sleeve with a seam across the arm", &CROSS_SEAM),
            Self::PointedYoke => ("pointed_yoke", "Pointed yoke over the shoulders", &POINTED_YOKE),
            Self::RoundYoke => ("round_yoke", "Round yoke over the shoulders", &ROUND_YOKE),
            Self::FloatingYoke => ("floating_yoke", "Loose yoke in one with the sleeve", &FLOATING_YOKE),
            Self::Kite => ("kite", "Kimono with a kite gusset", &KITE),
            Self::Underarm => ("underarm", "Kimono with an underarm gusset", &UNDERARM),
            Self::SidePanel => ("side_panel", "Kimono with a gusset in the side panel", &SIDE_PANEL),
            Self::SeamToCorner => ("seam_to_corner", "Kimono with a seam instead of a gusset", &SEAM_TO_CORNER),
            Self::SquareKimono => ("square_kimono", "Kimono with a square seam", &SQUARE_KIMONO),
            Self::HalfKimono => ("half_kimono", "Half kimono", &HALF_KIMONO),
            Self::LooseYoke => ("loose_yoke", "Loose sleeve with a seam like a yoke", &LOOSE_YOKE),
            Self::LooseInside => ("loose_inside", "Loose sleeve, seam inside the armhole", &LOOSE_INSIDE),
            Self::LooseOutside => ("loose_outside", "Loose sleeve, seam outside the armhole", &LOOSE_OUTSIDE),
            Self::Square => ("square", "Square-set sleeve", &SQUARE),
            Self::LooseYokes => ("loose_yokes", "Loose sleeve with a yoke", &LOOSE_YOKES),
            Self::Bat => ("bat", "Bat sleeve", &BAT),
            Self::WideBat => ("wide_bat", "Wide bat sleeve", &WIDE_BAT),
            Self::DeepBat => ("deep_bat", "Bat sleeve with a deep curve", &DEEP_BAT),
            Self::BatRaglan => ("bat_raglan", "Bat sleeve with a raglan seam", &BAT_RAGLAN),
            Self::SquareBat => ("square_bat", "Bat sleeve with a square seam", &SQUARE_BAT),
            Self::DrawnBat => ("drawn_bat", "Bat sleeve drawn on the back", &DRAWN_BAT),
            Self::BustBat => ("bust_bat", "Bat sleeve for a fuller bust", &BUST_BAT),
            Self::FoldBat => ("fold_bat", "Bat sleeve with a fold under the arm", &FOLD_BAT),
            Self::Tulip => ("tulip", "Tulip sleeve", &TULIP),
            Self::Cuff => ("cuff", "Sleeve with an open cuff", &CUFF),
        }
    }

    pub fn key(self) -> &'static str {
        self.facts().0
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// What it is called, in English.
    pub fn name(self) -> &'static str {
        self.facts().1
    }

    /// Its measures in the order they are asked for.
    pub fn measures(self) -> &'static [Measure] {
        self.facts().2
    }

    /// Is it drawn from a sleeve? The others are drawn on at the piece.
    pub fn needs_sleeve(self) -> bool {
        !matches!(self, Self::DrawnBat | Self::BustBat | Self::FoldBat)
    }

    /// Is it drawn from front and back? The others need the sleeve only, see [`alone`](super::alone).
    pub fn needs_body(self) -> bool {
        !matches!(self, Self::Tulip | Self::Cuff)
    }
}

/// The measures of one form; each starts as the form says.
#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    pub kind: Kind,
    values: Vec<f64>,
}

impl Default for Measures {
    fn default() -> Self {
        Self::new(Kind::default())
    }
}

impl Measures {
    pub fn new(kind: Kind) -> Self {
        Self { kind, values: kind.measures().iter().map(|m| m.start).collect() }
    }

    /// What the measure is; 0 for one that this form doesn't have.
    pub fn get(&self, key: Key) -> f64 {
        let at = self.kind.measures().iter().position(|m| m.key == key);
        at.and_then(|i| self.values.get(i)).copied().unwrap_or(0.0)
    }

    /// The same for the back piece, whose armhole may be opened less.
    pub(super) fn at_back(&self) -> Self {
        let mut back = self.clone();
        back.set(Key::Loosen, (self.get(Key::Loosen) - self.get(Key::LessBack)).max(0.0));
        back
    }

    /// Change a measure. False for one that this form doesn't have or that is beyond what is allowed.
    pub fn set(&mut self, key: Key, value: f64) -> bool {
        let Some(i) = self.kind.measures().iter().position(|m| m.key == key) else { return false };
        let allowed = self.kind.measures().get(i).is_some_and(|m| value >= m.range.0 && value <= m.range.1);
        if allowed {
            self.values.iter_mut().skip(i).take(1).for_each(|v| *v = value);
        }
        allowed
    }

    /// The same with one measure changed. None where [`set`](Self::set) says no.
    pub fn with(mut self, key: Key, value: f64) -> Option<Self> {
        self.set(key, value).then_some(self)
    }
}

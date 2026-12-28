//! The forms of a sleeve that is drawn from pieces laid together, and the measures each of them has.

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
    /// Sleeve and piece in one, with a kite-shaped gusset under the arm.
    Kite,
    /// The same, with a gusset that goes on as the underside of the sleeve.
    Underarm,
    /// The same, with a gusset that goes on as a side panel.
    SidePanel,
    /// No gusset: a seam runs to its corner instead.
    SeamToCorner,
    /// A loose sleeve with a seam like a yoke's, which runs into the deeper armhole.
    LooseYoke,
    /// A loose sleeve with its seam inside the armhole.
    LooseInside,
    /// A loose sleeve with its seam outside the armhole.
    LooseOutside,
    /// A loose sleeve set into a square armhole.
    Square,
    /// Sleeve and piece in one, with a round seam under the arm.
    Bat,
    /// The same with a wider side.
    WideBat,
    /// The same with a curve that begins at the hip.
    DeepBat,
    /// A bat sleeve with a raglan seam.
    BatRaglan,
    /// A bat sleeve drawn on at the back piece, for a front that is the same but for its neck.
    DrawnBat,
    /// The same with a fold under the arm: front and back are one piece down to the waist.
    FoldBat,
    /// A short sleeve of two parts that lie over each other in the middle.
    Tulip,
    /// A short sleeve with a cuff that is open in the middle.
    Cuff,
}

/// What a measure is given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Cm,
    /// A share of another measure, from 0 to 1.
    Share,
    /// 1 for yes, 0 for no.
    Yes,
}

macro_rules! keys {
    ($($(#[$doc:meta])* $name:ident $key:literal $unit:ident $label:literal,)*) => {
        /// What a measure says.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Key { $($(#[$doc])* $name,)* }

        impl Key {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            pub fn key(self) -> &'static str {
                match self { $(Self::$name => $key,)* }
            }

            /// What it is called, in English.
            pub fn name(self) -> &'static str {
                match self { $(Self::$name => $label,)* }
            }

            pub fn unit(self) -> Unit {
                match self { $(Self::$name => Unit::$unit,)* }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|k| k.key() == key)
            }
        }
    };
}

keys! {
    /// How far the sleeve stays away from the end of the shoulder; less than 0 pushes it in.
    Gap "gap" Cm "Space at the shoulder",
    /// How far the sleeve is pushed in at the end of the shoulder.
    Short "short" Cm "Push in at the shoulder",
    /// How far the sleeve stays away from the notch of the armhole or from the side.
    Apart "apart" Cm "Space at the armhole",
    /// How far along the neckline from the shoulder the seam begins.
    Neck "neck" Cm "Width at the neck",
    /// How far along the shoulder from the neck the seam begins.
    Along "along" Cm "Start on the shoulder, from the neck",
    /// Which part of the shoulder stays on the piece.
    Shoulder "shoulder" Share "Part of the shoulder on the piece",
    /// How far inside the end of the shoulder the seam begins; outside for one beyond it.
    From "from" Cm "Seam from the end of the shoulder",
    /// How far the seam bows.
    Bow "bow" Cm "Bow of the seam",
    /// The yoke's height along the armhole or along the centre.
    Yoke "yoke" Cm "Height of the yoke",
    YokeBack "yoke_back" Cm "Height of the yoke at the back",
    /// How far above the notch the seam leaves the armhole.
    Above "above" Cm "Seam above the notch",
    /// How far inside the armhole the seam lies there; less than 0 for outside.
    Inset "inset" Cm "Seam inside the armhole",
    /// How far below the notch sleeve and piece part.
    Lower "lower" Cm "Turning point below the notch",
    /// How far in from the side the panel's seam lies at the underarm, and at the hem.
    Panel "panel" Cm "Width of the side panel",
    PanelHem "panel_hem" Cm "Width of the side panel at the hem",
    /// How far the armhole is opened at the dart.
    Loosen "loosen" Cm "Open the armhole",
    /// How far the armhole goes down.
    Deepen "deepen" Cm "Deepen the armhole",
    /// What the side goes out there, as a part of that.
    Widen "widen" Share "Widen the side, part of the deepening",
    /// What the side goes out at the hem.
    WidenHem "widen_hem" Cm "Widen the hem",
    /// How far the sleeve goes down, as a part of the armhole's deepening.
    Share "share" Share "Deepen the sleeve, part of the deepening",
    /// How far the end of the shoulder goes up for a pad.
    Raise "raise" Cm "Raise the shoulder",
    /// How far the sleeve is opened at its cap.
    Spread "spread" Cm "Open the sleeve",
    /// How far the sleeve is opened under the arm so that the arm can be raised.
    Lift "lift" Cm "Open the sleeve under the arm",
    /// The gusset's length along the side, and along the seam of the sleeve.
    Side "side" Cm "Length of the gusset at the side",
    Under "under" Cm "Length of the gusset at the sleeve",
    /// How far the corner at the back lies outside the notch.
    Corner "corner" Cm "Corner at the back outside the notch",
    /// What the gusset loses in width towards the hem of the sleeve.
    Narrow "narrow" Cm "Narrower towards the hem",
    /// How far the middle of the gusset leans to the front on 20 cm.
    Lean "lean" Cm "Lean to the front on 20 cm",
    /// How far down the side from the underarm the curve begins.
    Start "start" Cm "Start of the curve below the underarm",
    /// How far around the corner under the arm the curve reaches.
    Round "round" Cm "Rounding under the arm",
    /// How far up the seam from its end sleeve and piece part, and how far they overlap there.
    Turn "turn" Cm "Turning point above the end of the seam",
    Over "over" Cm "Overlap for raising the arm",
    /// The length of the sleeve from the neck, and half its width at the hem.
    Length "length" Cm "Length from the neck",
    Hem "hem" Cm "Half the width at the hem",
    /// How much deeper the front neck is than half its width.
    FrontNeck "front_neck" Cm "Front neck deeper than its width",
    /// The sleeve has a seam along the upper arm.
    Seam "seam" Yes "Seam along the upper arm",
    /// A pleat in place of that seam: its depth at the top, and at the hem.
    Pleat "pleat" Cm "Pleat at the top",
    PleatHem "pleat_hem" Cm "Pleat at the hem",
    /// What front and back get for gathers below the yoke.
    Gather "gather" Cm "Gathers below the yoke",
    /// How far above the hem the two parts cross in the middle.
    Cross "cross" Cm "Crossing above the hem",
    /// Both parts are cut in one, without a seam under the arm.
    Join "join" Yes "In one piece, without the seam under the arm",
    /// The cuff's height in the middle and at the seam, and how far its halves lie over each other.
    Middle "middle" Cm "Height in the middle",
    Ends "ends" Cm "Height at the seam",
    Lap "lap" Cm "Overlap beyond the middle",
}

/// A measure of a form: where it starts, and what is allowed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub key: Key,
    pub start: f64,
    pub range: (f64, f64),
}

const fn m(key: Key, start: f64, from: f64, to: f64) -> Measure {
    Measure { key, start, range: (from, to) }
}

const PAD: [Measure; 6] = [
    m(Key::Loosen, 0.0, 0.0, 3.0),
    m(Key::Deepen, 0.0, 0.0, 4.0),
    m(Key::Widen, 0.33, 0.25, 0.5),
    m(Key::Share, 0.6, 0.5, 0.67),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 0.0, 0.0, 3.0),
];

const fn joined<const N: usize, const K: usize, const M: usize>(own: [Measure; N], shared: [Measure; K]) -> [Measure; M] {
    let mut out = [PAD[0]; M];
    let mut i = 0;
    while i < M {
        out[i] = if i < N { own[i] } else { shared[i - N] };
        i += 1;
    }
    out
}

/// `own` measures and then those of the armhole; `loosened` starts it deeper, looser and with a pad.
const fn with_pad<const N: usize, const M: usize>(own: [Measure; N], loosened: bool) -> [Measure; M] {
    let mut pad = PAD;
    let starts = [1.0, 2.0, 0.33, 0.6, 1.0, 0.5];
    let mut k = 0;
    while loosened && k < PAD.len() {
        pad[k].start = starts[k];
        k += 1;
    }
    joined(own, pad)
}

const GAP: Measure = m(Key::Gap, 0.75, 0.0, 4.0);
const SEAM: Measure = m(Key::Seam, 1.0, 0.0, 1.0);
const INSET: Measure = m(Key::Inset, 0.75, 0.0, 2.0);

const RAGLAN: [Measure; 10] = with_pad([GAP, m(Key::Neck, 3.0, 1.0, 8.0), m(Key::Bow, 1.25, 0.0, 3.0), SEAM], false);
const LOOSE_RAGLAN: [Measure; 10] = with_pad([m(Key::Gap, 1.0, 0.0, 4.0), m(Key::Neck, 3.0, 1.0, 8.0), m(Key::Bow, 1.25, 0.0, 3.0), SEAM], true);
const HALF_RAGLAN: [Measure; 10] = with_pad([GAP, m(Key::Shoulder, 0.5, 0.1, 0.9), m(Key::Bow, 0.75, 0.0, 3.0), SEAM], false);
const YOKE_SLEEVE: [Measure; 9] = with_pad([GAP, m(Key::Yoke, 5.0, 2.0, 10.0), INSET], false);
const PRINCESS: [Measure; 11] =
    with_pad([GAP, m(Key::Above, 6.0, 0.0, 12.0), INSET, m(Key::Panel, 13.0, 4.0, 20.0), m(Key::PanelHem, 11.0, 2.0, 20.0)], false);
const CROSS_SEAM: [Measure; 14] = with_pad(
    [
        GAP,
        m(Key::From, 8.5, 2.0, 20.0),
        m(Key::Bow, 0.75, 0.0, 2.0),
        m(Key::Above, 4.0, 0.0, 10.0),
        INSET,
        SEAM,
        m(Key::Pleat, 0.0, 0.0, 14.0),
        m(Key::PleatHem, 0.0, 0.0, 14.0),
    ],
    false,
);
const fn yokes(front: f64) -> [Measure; 14] {
    with_pad(
        [
            GAP,
            m(Key::Yoke, front, 4.0, 24.0),
            m(Key::YokeBack, 10.0, 4.0, 24.0),
            m(Key::From, 1.0, 0.0, 6.0),
            SEAM,
            m(Key::Pleat, 0.0, 0.0, 14.0),
            m(Key::PleatHem, 0.0, 0.0, 14.0),
            m(Key::Gather, 0.0, 0.0, 8.0),
        ],
        false,
    )
}
const POINTED_YOKE: [Measure; 14] = yokes(18.5);
const ROUND_YOKE: [Measure; 14] = yokes(13.0);

const fn kimono<const N: usize, const M: usize>(own: [Measure; N]) -> [Measure; M] {
    let shared = [
        m(Key::Gap, -1.0, -2.0, 3.0),
        m(Key::Corner, 1.0, 0.0, 2.0),
        m(Key::Lean, 2.0, 0.0, 4.0),
        m(Key::Loosen, 1.0, 0.0, 3.0),
        m(Key::Deepen, 2.0, 0.0, 4.0),
        m(Key::Widen, 0.33, 0.25, 0.5),
        m(Key::Share, 0.6, 0.5, 0.67),
        m(Key::Raise, 0.0, 0.0, 2.0),
        m(Key::Spread, 0.0, 0.0, 3.0),
    ];
    joined(own, shared)
}

const KITE: [Measure; 11] = kimono([m(Key::Side, 12.0, 8.0, 14.0), m(Key::Under, 16.0, 12.0, 20.0)]);
const UNDERARM: [Measure; 11] = kimono([m(Key::Side, 10.0, 8.0, 14.0), m(Key::Narrow, 0.5, 0.0, 1.5)]);
const SIDE_PANEL: [Measure; 10] = kimono([m(Key::Under, 10.0, 6.0, 18.0)]);
const SEAM_TO_CORNER: [Measure; 12] = kimono([m(Key::Along, 4.0, 0.5, 10.0), m(Key::Bow, 0.0, 0.0, 2.0), SEAM]);

const fn loose<const N: usize, const M: usize>(own: [Measure; N], short: f64, apart: f64, loosen: f64, deepen: f64) -> [Measure; M] {
    let shared = [
        m(Key::Short, short, 0.0, 2.5),
        m(Key::Apart, apart, 0.5, 3.0),
        SEAM,
        m(Key::Loosen, loosen, 0.0, 3.0),
        m(Key::Deepen, deepen, 2.0, 9.0),
        m(Key::Widen, 0.4, 0.25, 0.5),
        m(Key::Share, 0.6, 0.5, 0.67),
        m(Key::Raise, 0.0, 0.0, 2.0),
        m(Key::Spread, loosen, 0.0, 3.0),
    ];
    joined(own, shared)
}

const LOOSE_YOKE: [Measure; 12] =
    loose([m(Key::Neck, 4.0, 1.0, 8.0), m(Key::Inset, 0.0, -1.5, 3.0), m(Key::Lower, 0.0, 0.0, 6.0)], 1.0, 1.0, 1.0, 3.0);
const LOOSE_INSIDE: [Measure; 12] =
    loose([m(Key::From, 2.0, 0.0, 5.0), m(Key::Inset, 1.5, 0.0, 5.0), m(Key::Lower, 0.0, 0.0, 6.0)], 1.5, 1.5, 2.0, 6.0);
const LOOSE_OUTSIDE: [Measure; 12] =
    loose([m(Key::From, 3.5, 0.0, 6.0), m(Key::Inset, -1.25, -2.0, 0.0), m(Key::Lower, 3.0, 0.0, 8.0)], 2.0, 2.5, 2.5, 8.0);
const SQUARE: [Measure; 11] = [
    m(Key::Short, 0.5, -1.5, 1.0),
    m(Key::From, 1.0, 0.0, 2.0),
    m(Key::Inset, 1.0, 0.0, 2.5),
    m(Key::Lift, 4.0, 0.0, 8.0),
    SEAM,
    m(Key::Loosen, 1.5, 0.0, 2.5),
    m(Key::Deepen, 6.0, 3.0, 8.0),
    m(Key::Widen, 0.25, 0.25, 0.5),
    m(Key::Share, 0.67, 0.67, 1.0),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 0.0, 0.0, 3.0),
];

const fn bat<const N: usize, const M: usize>(own: [Measure; N], [short, apart, loosen, deepen]: [f64; 4], start: f64, round: f64) -> [Measure; M] {
    let shared = [
        m(Key::Short, short, 0.0, 2.0),
        m(Key::Apart, apart, 3.0, 5.0),
        m(Key::Start, start, 8.0, 45.0),
        m(Key::Round, round, 3.0, 40.0),
        m(Key::Loosen, loosen, 0.0, 3.0),
        m(Key::Deepen, deepen, 3.0, 25.0),
        m(Key::Widen, 0.25, 0.0, 0.5),
        m(Key::WidenHem, 0.0, 0.0, 6.0),
        m(Key::Raise, 0.0, 0.0, 2.0),
    ];
    joined(own, shared)
}

const BAT: [Measure; 9] = bat([], [1.0, 3.0, 1.0, 8.0], 16.0, 10.0);
const WIDE_BAT: [Measure; 9] = {
    let mut all = bat([], [1.0, 4.0, 2.0, 8.0], 16.0, 14.0);
    all[6].start = 0.5;
    all[7].start = 2.0;
    all
};
const DEEP_BAT: [Measure; 9] = {
    let mut all = bat([], [2.0, 4.5, 3.0, 12.0], 34.0, 30.0);
    all[6].start = 0.1;
    all
};
const BAT_RAGLAN: [Measure; 15] = bat(
    [
        m(Key::Neck, 3.0, 1.0, 8.0),
        m(Key::Bow, 1.0, 0.0, 3.0),
        m(Key::Above, 9.0, 2.0, 20.0),
        m(Key::Turn, 10.0, 4.0, 16.0),
        m(Key::Over, 2.5, 0.0, 4.0),
        SEAM,
    ],
    [1.0, 3.0, 1.0, 8.0],
    16.0,
    10.0,
);
const DRAWN_BAT: [Measure; 8] = [
    m(Key::Length, 70.0, 20.0, 90.0),
    m(Key::Hem, 12.0, 6.0, 22.0),
    m(Key::Raise, 0.5, 0.0, 1.0),
    m(Key::Deepen, 8.0, 3.0, 25.0),
    m(Key::Widen, 0.33, 0.0, 0.5),
    m(Key::Start, 16.0, 8.0, 45.0),
    m(Key::Round, 14.0, 3.0, 40.0),
    m(Key::FrontNeck, 0.25, 0.0, 1.5),
];
const FOLD_BAT: [Measure; 6] = [
    m(Key::Length, 68.0, 40.0, 90.0),
    m(Key::Hem, 9.5, 7.0, 16.0),
    m(Key::Raise, 0.5, 0.0, 1.0),
    m(Key::Start, 16.0, 8.0, 30.0),
    m(Key::WidenHem, 0.0, 0.0, 6.0),
    m(Key::FrontNeck, 0.25, 0.0, 1.5),
];
const TULIP: [Measure; 3] = [m(Key::Above, 7.0, 0.0, 12.0), m(Key::Cross, 6.0, 1.0, 15.0), m(Key::Join, 0.0, 0.0, 1.0)];
const CUFF: [Measure; 3] = [m(Key::Middle, 7.5, 2.0, 15.0), m(Key::Ends, 4.0, 2.0, 12.0), m(Key::Lap, 1.5, 0.0, 4.0)];

impl Kind {
    pub const ALL: [Self; 24] = [
        Self::Raglan,
        Self::LooseRaglan,
        Self::HalfRaglan,
        Self::YokeSleeve,
        Self::Princess,
        Self::CrossSeam,
        Self::PointedYoke,
        Self::RoundYoke,
        Self::Kite,
        Self::Underarm,
        Self::SidePanel,
        Self::SeamToCorner,
        Self::LooseYoke,
        Self::LooseInside,
        Self::LooseOutside,
        Self::Square,
        Self::Bat,
        Self::WideBat,
        Self::DeepBat,
        Self::BatRaglan,
        Self::DrawnBat,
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
            Self::YokeSleeve => ("yoke_sleeve", "Sleeve with a yoke in one", &YOKE_SLEEVE),
            Self::Princess => ("princess", "Sleeve in one, with a side panel", &PRINCESS),
            Self::CrossSeam => ("cross_seam", "Sleeve with a seam across the arm", &CROSS_SEAM),
            Self::PointedYoke => ("pointed_yoke", "Pointed yoke over the shoulders", &POINTED_YOKE),
            Self::RoundYoke => ("round_yoke", "Round yoke over the shoulders", &ROUND_YOKE),
            Self::Kite => ("kite", "Kimono with a kite gusset", &KITE),
            Self::Underarm => ("underarm", "Kimono with an underarm gusset", &UNDERARM),
            Self::SidePanel => ("side_panel", "Kimono with a gusset in the side panel", &SIDE_PANEL),
            Self::SeamToCorner => ("seam_to_corner", "Kimono with a seam instead of a gusset", &SEAM_TO_CORNER),
            Self::LooseYoke => ("loose_yoke", "Loose sleeve with a seam like a yoke", &LOOSE_YOKE),
            Self::LooseInside => ("loose_inside", "Loose sleeve, seam inside the armhole", &LOOSE_INSIDE),
            Self::LooseOutside => ("loose_outside", "Loose sleeve, seam outside the armhole", &LOOSE_OUTSIDE),
            Self::Square => ("square", "Square-set sleeve", &SQUARE),
            Self::Bat => ("bat", "Bat sleeve", &BAT),
            Self::WideBat => ("wide_bat", "Wide bat sleeve", &WIDE_BAT),
            Self::DeepBat => ("deep_bat", "Bat sleeve with a deep curve", &DEEP_BAT),
            Self::BatRaglan => ("bat_raglan", "Bat sleeve with a raglan seam", &BAT_RAGLAN),
            Self::DrawnBat => ("drawn_bat", "Bat sleeve drawn on the back", &DRAWN_BAT),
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
        !matches!(self, Self::DrawnBat | Self::FoldBat)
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

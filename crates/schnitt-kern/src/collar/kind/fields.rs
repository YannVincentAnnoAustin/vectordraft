//! What a collar's measures and parts are called.

use Field as F;

macro_rules! keyed {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $var:ident = $key:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$note])* $var,)*
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$var,)*];

            pub fn key(self) -> &'static str {
                match self {
                    $(Self::$var => $key,)*
                }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|f| f.key() == key)
            }
        }
    };
}

keyed! {
    /// A measure (cm; the angle in degrees).
    Field {
        /// The height of a standing collar at the centre back.
        Height = "height",
        /// How far the seam is raised at the centre back: more makes the outer edge longer, so that the
        /// collar lies flatter.
        Raise = "raise",
        /// How far the seam is raised at the front end.
        FrontRaise = "frontRaise",
        /// The stand's height: at the centre back, on a collar drawn on the front at the shoulder. There
        /// it is half a centimetre more at the centre back.
        Stand = "stand",
        /// From the roll line to the outer edge at the centre back.
        Fall = "fall",
        /// How long the collar's front edge is.
        Front = "front",
        /// How far its corner is moved to the front.
        Point = "point",
        /// How far collar or front go on past the centre front.
        Overlap = "overlap",
        /// How far from the collar's corner its rounding begins; 0 for a corner.
        Round = "round",
        /// The same at the stand's front corner.
        StandRound = "standRound",
        /// How far the seam bows off the straight line, in front and behind.
        Bow = "bow",
        BackBow = "backBow",
        /// From the roll line to the outer edge at the shoulder.
        Wide = "wide",
        /// How far the collar's front corner is below the end of the neck, and off the centre front.
        Drop = "drop",
        Across = "across",
        /// The stand's height at the centre front.
        FrontStand = "frontStand",
        /// How far the back laid on goes under the shoulder at the collar's edge: more makes the outer
        /// edge shorter.
        Lap = "lap",
        /// How far it is off the shoulder there: more makes the outer edge longer.
        Gap = "gap",
        /// How much of the shoulder stays beside the neck.
        Keep = "keep",
        /// What is cut off the corner at the centre front.
        Chamfer = "chamfer",
        /// Half the width of the plate behind.
        BackWidth = "backWidth",
        /// How far below the neck the neckline, the lapel or the edge begins on the front edge.
        Begin = "begin",
        /// How far the neckline runs beside the straight line to the neck's end.
        Hollow = "hollow",
        /// How far below the shoulder the seam between collar and lapel leaves the neckline.
        Gorge = "gorge",
        /// The width square to the roll line, of the lapel or of a collar cut in one with the front.
        Width = "width",
        /// How far down the roll line that is measured: from the gorge, or from the shoulder.
        Down = "down",
        /// How long the lapel's upper edge is beside the collar.
        Notch = "notch",
        /// The angle between lapel and collar there.
        Angle = "angle",
        /// How far the back part is swung out: more makes the outer edge longer.
        Spring = "spring",
        /// How much higher a standing collar cut in one with the back is at the centre back.
        Higher = "higher",
        /// How far its upper edge goes on to the front before it bends down.
        Top = "top",
        /// How far its upper edge is opened, which takes from the dart.
        Open = "open",
        /// How much is taken off the length, and how far from the corner the hem's curve begins.
        Shorter = "shorter",
        HemRound = "hemRound",
        /// From the neck at the shoulder to the top of the head, with ease.
        HoodHeight = "hoodHeight",
        /// Around the hood from temple to temple.
        Girth = "girth",
        /// How far above the middle of the back edge the hood's head begins to round, and how far the
        /// curve stays off the corner.
        Up = "up",
        Corner = "corner",
        /// Half the width of the strip between the two sides, and what it is narrower at the neck.
        Strip = "strip",
        StripIn = "stripIn",
        /// How much wider the neck gets at the shoulder, and lower at the centre front and back.
        Wider = "wider",
        LowerFront = "lowerFront",
        LowerBack = "lowerBack",
        /// How much of the front's neck lies past its centre front already.
        Past = "past",
        /// What the upper layer is larger at its outer edges.
        Roll = "roll",
        FacingWidth = "facingWidth",
        /// What the facing takes of the shoulder.
        FacingShoulder = "facingShoulder",
        BackFacing = "backFacing",
    }
}

keyed! {
    /// What can belong to a collar.
    Tick {
        /// An upper layer of its own, a little larger.
        Upper = "upper",
        Facing = "facing",
        /// The lapel's corner points up.
        Peaked = "peaked",
        /// The collar has a corner where it is widest.
        Corner = "corner",
    }
}

impl Field {
    /// The least and the most it can be.
    pub fn range(self) -> (f64, f64) {
        match self {
            F::Height | F::Fall | F::Girth | F::HoodHeight => (0.5, 100.0),
            F::Front | F::FacingWidth | F::BackFacing | F::BackWidth | F::Width | F::Wide | F::Strip => (0.5, 60.0),
            F::Raise => (0.0, 14.0),
            F::FrontRaise => (0.0, 6.0),
            F::Stand => (0.0, 8.0),
            F::Point | F::Drop | F::Down => (-20.0, 40.0),
            F::Lap | F::Gap => (-5.0, 5.0),
            F::Spring => (-5.0, 20.0),
            F::Overlap | F::Past => (0.0, 20.0),
            F::Begin | F::Shorter | F::HemRound | F::Across => (0.0, 60.0),
            F::Wider | F::LowerFront | F::LowerBack | F::Hollow | F::Bow | F::BackBow | F::Chamfer | F::Higher => (0.0, 20.0),
            F::Gorge => (1.0, 60.0),
            F::Angle => (5.0, 170.0),
            F::Roll => (0.0, 2.0),
            F::FrontStand | F::Open | F::StripIn => (0.0, 4.0),
            F::Keep => (0.5, 20.0),
            F::Round | F::StandRound | F::Notch | F::Top | F::Up | F::Corner | F::FacingShoulder => (0.0, 20.0),
        }
    }
}

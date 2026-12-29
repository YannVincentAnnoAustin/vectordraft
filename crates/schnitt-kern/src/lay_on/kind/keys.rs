//! The measures a sleeve can have, by what they are called and given in.

/// What a measure is given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Cm,
    /// A share of another measure, from 0 to 1.
    Share,
    /// 1 for yes, 0 for no.
    Yes,
    /// One of several ways, counted from 0.
    Choice,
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
    /// How far down the centre from the neck the seam at the back begins.
    Centre "centre" Cm "Seam at the centre back below the neck",
    /// How far a corner of the seam lies in from that of the gusset or the side, in front and at the back.
    Reach "reach" Cm "Corner of the seam inwards at the front",
    ReachBack "reach_back" Cm "Corner of the seam inwards at the back",
    /// Whether the sleeve is cut in one with the front (0) or the back (1).
    On "on" Choice "Cut in one with",
    /// A yoke that comes to a point (0), a round one (1), or one in one with the sleeve (2).
    Form "form" Choice "Form of the yoke",
    /// How far along the yoke's edge from the arm the seam into the armhole begins.
    Meets "meets" Cm "Seam on the yoke from the upper arm",
    /// Pleats that begin at the corners of the yoke and run out at the hem.
    Folds "folds" Cm "Pleats at the corners of the yoke",
    /// How far from the centre front the free edge of a yoke begins on the neckline.
    Edge "edge" Cm "Free edge beside the centre front",
    /// How much farther from the shoulder than in front the seam begins at the back; less than 0 for nearer.
    BackMore "back_more" Cm "Width at the neck, more at the back",
    /// How far the hem goes on over the upper arm for a pleat, how far above it the pleat's tip lies, and by how
    /// much the front is opened below that.
    Extend "extend" Cm "More hem over the upper arm",
    Tip "tip" Cm "Tip of the pleat above the hem",
    Open "open" Cm "Open the front below the pleat",
    /// How far above the hem the back opens to meet the front.
    OpenAbove "open_above" Cm "Open the back above the hem",
    /// How much less than in front the armhole is opened at the back.
    LessBack "less_back" Cm "Open the armhole at the back less",
    /// How the seam runs where a form has several ways.
    Line "line" Choice "Course of the seam",
    /// Where the seam begins on the neckline from the shoulder, as a part of the neckline.
    PartFront "part_front" Share "Start on the front neckline",
    PartBack "part_back" Share "Start on the back neckline",
    /// How far below the end of the shoulder the sleeve is divided across at the notch; 0 for not at all.
    Divide "divide" Cm "Divide the sleeve below the shoulder",
    /// What the seam of a panel takes in at the waist, and what the panel gains there.
    Waist "waist" Cm "Take in at the waist",
    Wider "wider" Cm "Wider at the waist",
    /// The sleeve is opened from the underarm up to the seam beside the notch.
    High "high" Yes "Open the sleeve up to the notch",
    /// The centre is made straight from the neck to the hem.
    Straight "straight" Yes "Straighten the centre",
    /// How far behind the middle of the hem the seam from a yoke ends.
    Behind "behind" Cm "Seam behind the middle of the hem",
    /// By how much the sleeve is made narrower along the upper arm.
    Slim "slim" Cm "Narrower along the upper arm",
    /// Where the bust point lies below the neck and beside the centre, and what the front gets there.
    Bust "bust" Cm "Bust point below the neck",
    BustOut "bust_out" Cm "Bust point beside the centre",
    Fuller "fuller" Cm "More length at the bust",
}

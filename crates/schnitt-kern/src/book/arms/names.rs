//! What the sleeves that are laid on, their measures, pieces and seams are called.

use crate::lay_on::{Joint, Key, Kind, Role};

/// Key, name, chapter, and what it does.
pub fn kind(k: Kind) -> (&'static str, &'static str, &'static str, &'static str) {
    use Kind as K;
    let (raglan, yoke, drop, kimono, bat, short) =
        ("Raglan Sleeves", "Yokes over the Shoulders", "Dropped Shoulders", "Kimono Sleeves", "Bat Sleeves", "Short Sleeves");
    match k {
        K::Raglan => ("raglan", "Raglan Sleeve", raglan, "The seam runs from the neck to the notch in the armhole."),
        K::LooseRaglan => ("looseRaglan", "Loose Raglan Sleeve", raglan, "A raglan sleeve with a deeper armhole and room for a shoulder pad."),
        K::HalfRaglan => ("halfRaglan", "Half Raglan Sleeve", raglan, "The seam runs from the shoulder to the notch in the armhole."),
        K::RaglanToCentre => (
            "raglanToCentre",
            "Raglan Sleeve to the Centre Back",
            raglan,
            "A raglan sleeve whose seam at the back runs across to the centre.",
        ),
        K::PleatRaglan => (
            "pleatRaglan",
            "Short Raglan Sleeve with a Deep Pleat",
            raglan,
            "A short raglan sleeve in one piece, with a deep pleat from the neck over the shoulder.",
        ),
        K::Princess => ("princess", "Sleeve in One with the Middle", raglan, "The sleeve is cut in one with the middle; a side panel is cut off."),
        K::CrossSeam => ("crossSeam", "Sleeve with a Seam across the Arm", raglan, "The top of the sleeve is cut in one with front and back."),
        K::YokeSleeve => ("yokeSleeve", "Sleeve in One with a Yoke", yoke, "A yoke across the shoulder is cut in one with the sleeve."),
        K::PointedYoke => ("pointedYoke", "Pointed Yoke", yoke, "A yoke that comes to a point at the centre, with body and sleeve below it."),
        K::RoundYoke => ("roundYoke", "Round Yoke", yoke, "A round yoke over the shoulders, with body and sleeve below it."),
        K::FloatingYoke => (
            "floatingYoke",
            "Loose Yoke with a Sleeve in One",
            yoke,
            "The sleeve is set in below the notches and goes on above them as a yoke that lies loose on the body.",
        ),
        K::LooseYoke => (
            "looseYoke",
            "Loose Sleeve with a Seam like a Yoke",
            drop,
            "A loose sleeve whose seam comes from the neck and runs into a deeper armhole.",
        ),
        K::LooseInside => {
            ("looseInside", "Loose Sleeve, Seam Inside the Armhole", drop, "A loose sleeve that is sewn on further in than the armhole.")
        }
        K::LooseOutside => (
            "looseOutside",
            "Dropped Shoulder, Seam Outside the Armhole",
            drop,
            "The shoulder falls over the arm, and the loose sleeve is sewn on there.",
        ),
        K::Square => ("square", "Square Armhole", drop, "A loose sleeve is set into an armhole with a corner."),
        K::LooseYokes => (
            "looseYokes",
            "Loose Sleeve with a Pointed, Round or Joined Yoke",
            drop,
            "A loose sleeve in a deeper armhole, with a yoke over the shoulder.",
        ),
        K::SquareKimono => (
            "squareKimono",
            "Kimono with a Square Seam",
            kimono,
            "A seam runs from the shoulder down to a corner and across to the side, in place of a gusset.",
        ),
        K::HalfKimono => (
            "halfKimono",
            "Half Kimono",
            kimono,
            "The sleeve is in one with the front or the back only, with half a gusset; the other half is set in.",
        ),
        K::Kite => ("kite", "Kimono with a Kite Gusset", kimono, "Sleeve and body in one, with a gusset under the arm."),
        K::Underarm => ("underarm", "Kimono with a Gusset along the Sleeve", kimono, "The gusset goes on as the underside of the sleeve."),
        K::SidePanel => ("sidePanel", "Kimono with a Gusset in the Side Panel", kimono, "The gusset goes on as a panel at the side."),
        K::SeamToCorner => {
            ("seamToCorner", "Kimono with a Seam instead of a Gusset", kimono, "A seam from the shoulder runs to the corner under the arm.")
        }
        K::Bat => ("bat", "Bat Sleeve", bat, "Sleeve and body in one, with a round seam under the arm."),
        K::WideBat => ("wideBat", "Wide Bat Sleeve", bat, "A bat sleeve with more width at the side."),
        K::DeepBat => ("deepBat", "Bat Sleeve with a Deep Curve", bat, "The curve under the arm begins at the hip."),
        K::BatRaglan => ("batRaglan", "Bat Sleeve with a Raglan Seam", bat, "A bat sleeve that is divided by a raglan seam."),
        K::SquareBat => ("squareBat", "Bat Sleeve with a Square Seam", bat, "A bat sleeve that is divided by a seam with a corner."),
        K::BustBat => (
            "bustBat",
            "Bat Sleeve for a Fuller Bust",
            bat,
            "The sleeve is drawn on at the body, and the front gets more length and a bust dart in the shoulder.",
        ),
        K::DrawnBat => ("drawnBat", "Bat Sleeve without a Sleeve Pattern", bat, "The sleeve is drawn on at the body, short or long."),
        K::FoldBat => ("foldBat", "Bat Sleeve with a Fold under the Arm", bat, "Front and back are one piece down to the waist."),
        K::Tulip => ("tulip", "Tulip Sleeve", short, "Two parts lie over each other like petals."),
        K::Cuff => ("openCuff", "Short Sleeve with an Open Cuff", short, "A cuff that stands off a little and is open in the middle."),
    }
}

/// The key and the name of a measure.
pub fn measure(k: Key) -> (&'static str, &'static str) {
    match k {
        Key::Gap => ("gap", "Space between Shoulder and Sleeve"),
        Key::Short => ("short", "Push the Sleeve In at the Shoulder by"),
        Key::Apart => ("apart", "Space between Armhole and Sleeve"),
        Key::Neck => ("neck", "Width at the Neck"),
        Key::Along => ("along", "Seam on the Shoulder, from the Neck"),
        Key::Shoulder => ("shoulder", "Part of the Shoulder on the Body"),
        Key::From => ("from", "Seam from the End of the Shoulder"),
        Key::Bow => ("bow", "Curve of the Seam"),
        Key::Yoke => ("yoke", "Height of the Yoke"),
        Key::YokeBack => ("yokeBack", "Height of the Yoke at the Back"),
        Key::Above => ("above", "Seam Above the Notch"),
        Key::Inset => ("inset", "Seam Inside the Armhole"),
        Key::Lower => ("lower", "Turning Point Below the Notch"),
        Key::Panel => ("panel", "Width of the Side Panel"),
        Key::PanelHem => ("panelHem", "Width of the Side Panel at the Hem"),
        Key::Loosen => ("loosen", "Open the Armhole at the Dart by"),
        Key::Deepen => ("deepen", "Lower the Armhole by"),
        Key::Widen => ("widen", "Widen the Side, Part of the Lowering"),
        Key::WidenHem => ("widenHem", "Widen the Hem by"),
        Key::Share => ("share", "Lower the Sleeve, Part of the Lowering"),
        Key::Raise => ("raise", "Raise the Shoulder by"),
        Key::Spread => ("spread", "Open the Sleeve at the Cap by"),
        Key::Lift => ("lift", "Open the Sleeve under the Arm by"),
        Key::Side => ("side", "Length of the Gusset at the Side"),
        Key::Under => ("under", "Length of the Gusset at the Sleeve"),
        Key::Corner => ("corner", "Back Corner Outside the Notch"),
        Key::Narrow => ("narrow", "Gusset Narrower towards the Hem by"),
        Key::Lean => ("lean", "Gusset Leans to the Front by"),
        Key::Start => ("start", "Curve Begins Below the Underarm"),
        Key::Round => ("round", "Rounding under the Arm"),
        Key::Turn => ("turn", "Turning Point Above the End of the Seam"),
        Key::Over => ("over", "Overlap for Raising the Arm"),
        Key::Length => ("length", "Length from the Neck"),
        Key::Hem => ("hem", "Half the Width at the Hem"),
        Key::FrontNeck => ("frontNeck", "Front Neck Deeper by"),
        Key::Seam => ("seam", "Seam along the Upper Arm"),
        Key::Pleat => ("pleat", "Pleat at the Top"),
        Key::PleatHem => ("pleatHem", "Pleat at the Hem"),
        Key::Gather => ("gather", "Gathers Below the Yoke"),
        Key::Cross => ("cross", "Parts Cross Above the Hem"),
        Key::Join => ("join", "In One Piece, without a Seam under the Arm"),
        Key::Middle => ("middle", "Cuff Height in the Middle"),
        Key::Ends => ("ends", "Cuff Height at the Seam"),
        Key::Lap => ("lap", "Overlap beyond the Middle"),
        Key::Centre => ("centre", "Seam at the Centre Back, Below the Neck"),
        Key::Reach => ("reach", "Corner of the Seam Inwards, Front"),
        Key::ReachBack => ("reachBack", "Corner of the Seam Inwards, Back"),
        Key::On => ("on", "Sleeve in One with"),
        Key::Form => ("form", "Yoke"),
        Key::Meets => ("meets", "Sleeve Seam on the Yoke, from the Shoulder"),
        Key::Folds => ("folds", "Pleats at the Corners of the Yoke"),
        Key::Edge => ("edge", "Free Edge beside the Centre Front"),
        Key::BackMore => ("backMore", "At the Neck, Wider at the Back by"),
        Key::Extend => ("extend", "Lengthen the Hem over the Upper Arm by"),
        Key::Tip => ("tip", "Tip of the Pleat Above the Hem"),
        Key::Open => ("open", "Open the Front below the Pleat by"),
        Key::OpenAbove => ("openAbove", "Open the Back Above the Hem at"),
        Key::LessBack => ("lessBack", "Open the Armhole at the Back Less by"),
        Key::Line => ("line", "Seam"),
        Key::PartFront => ("partFront", "Seam on the Front Neckline, from the Shoulder"),
        Key::PartBack => ("partBack", "Seam on the Back Neckline, from the Shoulder"),
        Key::Divide => ("divide", "Divide the Sleeve across, Below the Shoulder by"),
        Key::Waist => ("waist", "Take In at the Waist by"),
        Key::Wider => ("wider", "Side Panel Wider at the Waist by"),
        Key::High => ("high", "Open the Sleeve up to the Notch"),
        Key::Straight => ("straight", "Straighten the Centre"),
        Key::Behind => ("behind", "Seam at the Hem, Behind the Middle by"),
        Key::Slim => ("slim", "Make the Sleeve Narrower by"),
        Key::Bust => ("bust", "Bust Point Below the Neck"),
        Key::BustOut => ("bustOut", "Bust Point beside the Centre"),
        Key::Fuller => ("fuller", "Make the Front Longer by"),
    }
}

/// The ways there are for a measure that is a choice.
pub fn ways(kind: Kind, k: Key) -> &'static [(&'static str, &'static str)] {
    match (kind, k) {
        (Kind::Raglan, Key::Line) => &[("curve", "Curved"), ("parts", "By Parts, Straight then Round"), ("bowed", "By Parts, Curved in Front")],
        (Kind::YokeSleeve, Key::Line) => &[("shoulder", "Along the Shoulder"), ("behind", "Whole Back Yoke, Seam down the Sleeve")],
        (_, Key::Line) => &[("yoke", "Like a Yoke"), ("raglan", "Like a Raglan Sleeve")],
        (_, Key::On) => &[("front", "The Front"), ("back", "The Back")],
        _ => &[("pointed", "Pointed"), ("round", "Round"), ("joined", "In One with the Sleeve")],
    }
}

/// What a piece is called in the document.
pub fn role(r: Role) -> &'static str {
    match r {
        Role::Front => "Vorderteil",
        Role::Back => "Rückenteil",
        Role::FrontSleeve => "Ärmel vorne",
        Role::BackSleeve => "Ärmel hinten",
        Role::Sleeve => "Ärmel",
        Role::FrontYoke => "Passe vorne",
        Role::BackYoke => "Passe hinten",
        Role::FrontPanel => "Seitenteil vorne",
        Role::BackPanel => "Seitenteil hinten",
        Role::Gusset => "Keil",
        Role::FrontCuff => "Aufschlag vorne",
        Role::BackCuff => "Aufschlag hinten",
        Role::Whole => "Vorder- und Rückenteil",
    }
}

/// What a seam is called, and how much longer its second side is.
pub fn joint(j: Joint) -> (&'static str, &'static str) {
    match j {
        Joint::FrontArmhole => ("Sleeve seam, front", "Sleeve seam, front: longer on the sleeve by"),
        Joint::BackArmhole => ("Sleeve seam, back", "Sleeve seam, back: longer on the sleeve by"),
        Joint::UpperArm => ("Seam along the upper arm", "Seam along the upper arm: longer at the back by"),
        Joint::Shoulder => ("Shoulder seam", "Shoulder seam: longer at the back by"),
        Joint::UnderArm => ("Seam under the arm", "Seam under the arm: longer at the back by"),
        Joint::Side => ("Side seam", "Side seam: longer at the back by"),
        Joint::FrontGusset => ("Gusset at the front", "Gusset at the front: difference"),
        Joint::BackGusset => ("Gusset at the back", "Gusset at the back: difference"),
        Joint::FrontGussetSleeve => ("Gusset at the front of the sleeve", "Gusset at the front of the sleeve: difference"),
        Joint::BackGussetSleeve => ("Gusset at the back of the sleeve", "Gusset at the back of the sleeve: difference"),
        Joint::FrontPanel => ("Side panel, front", "Side panel, front: difference"),
        Joint::BackPanel => ("Side panel, back", "Side panel, back: difference"),
        Joint::FrontYoke => ("Yoke on the front", "Yoke on the front: difference"),
        Joint::BackYoke => ("Yoke on the back", "Yoke on the back: difference"),
        Joint::FrontYokeSleeve => ("Yoke on the sleeve, front", "Yoke on the sleeve, front: difference"),
        Joint::BackYokeSleeve => ("Yoke on the sleeve, back", "Yoke on the sleeve, back: difference"),
        Joint::FrontLow => ("Armhole below the notch, front", "Armhole below the notch, front: longer on the sleeve by"),
        Joint::BackLow => ("Armhole below the notch, back", "Armhole below the notch, back: longer on the sleeve by"),
        Joint::FrontCorner => ("From the corner under the arm to the side, front", "From the corner under the arm to the side, front: difference"),
        Joint::BackCorner => ("From the corner under the arm to the side, back", "From the corner under the arm to the side, back: difference"),
        Joint::FrontCuff => ("Cuff on the hem, front", "Cuff on the hem, front: difference"),
        Joint::BackCuff => ("Cuff on the hem, back", "Cuff on the hem, back: difference"),
    }
}

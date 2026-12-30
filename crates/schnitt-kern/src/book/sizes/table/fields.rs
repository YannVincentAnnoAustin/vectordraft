//! The steps of the tables as values of the window. They are for one size; what is meant for larger sizes and for
//! smaller ones apart stands on two pages. All are rounded to a millimetre, so that they still add up around the body.

use crate::book::{Field, Work};
use crate::grade::table::Jumps;

const GARMENT: Field = Field::choice(
    "garment",
    "Garment",
    &[
        ("shirt", "Shirt, Men"),
        ("waistcoat", "Waistcoat, Men"),
        ("straight", "Waistcoat with a Straight Edge, Men"),
        ("jacket", "Jacket, Men"),
        ("blouse", "Blouse or Dress, Women"),
    ],
);
const JACKET: usize = 3;

const PAGE: Field = Field::choice(
    "page",
    "Show the Steps For",
    &[
        ("front", "Front, Larger Sizes"),
        ("frontLess", "Front, Smaller Sizes"),
        ("back", "Back"),
        ("lengths", "Lengths of All Pieces"),
        ("sleeve", "Sleeve, Collar and Cuff"),
    ],
);
const LARGER: usize = 0;
const SMALLER: usize = 1;
const BACK: usize = 2;
const LENGTHS: usize = 3;
const SLEEVE: usize = 4;

type Starts = &'static [f64; 5];

/// A step on one of the pages, with what it starts with for each garment.
const fn step(page: usize, key: &'static str, label: &'static str, starts: Starts) -> Field {
    Field::cm(key, label, starts[0], -4.0, 4.0).with("page", page).starting("garment", starts)
}

/// A side panel lies between front and back of this garment.
pub(super) fn has_panel(w: &Work<'_>) -> bool {
    w.count("garment") == JACKET
}

pub(super) fn all() -> Vec<Field> {
    vec![
        GARMENT,
        Field::count("first", "Size of the Pieces", 40.0, 0.0, 400.0).starting("garment", &[40.0, 50.0, 50.0, 50.0, 38.0]),
        Field::count("each", "From One Size to the Next", 1.0, 1.0, 20.0).starting("garment", &[1.0, 2.0, 2.0, 2.0, 2.0]),
        Field::count("smaller", "Sizes Smaller", 1.0, 0.0, 6.0),
        Field::count("larger", "Sizes Larger", 2.0, 0.0, 6.0),
        Field::choice(
            "show",
            "What Is Drawn",
            &[("each", "Each Size by Itself"), ("nested", "All Sizes in One Another"), ("both", "Pieces and Lines")],
        ),
        PAGE,
        step(LARGER, "neckAhead", "Neck Point Forwards", &[-0.2, 0.4, 0.4, 0.4, -0.1]),
        step(LARGER, "neckUp", "Neck Point Up", &[0.7, 0.7, 0.7, 0.7, 0.4]),
        step(LARGER, "centreAhead", "Lower End of the Neck Forwards", &[0.0, 0.6, 0.6, 0.6, 0.0]),
        step(LARGER, "centreUp", "Lower End of the Neck Up", &[0.5, 0.5, 0.5, 0.5, 0.2]),
        step(LARGER, "tipUp", "Shoulder End Higher than at the Back", &[0.1, 0.1, 0.1, 0.0, 0.0]),
        step(LARGER, "holeOut", "Front Armhole Outwards", &[0.8, 0.0, 0.0, 0.0, 0.5]),
        step(LARGER, "edgeChest", "Front Edge Forwards at the Chest", &[0.0, 0.9, 0.9, 0.9, 0.0]),
        step(LARGER, "edgeWaist", "Front Edge Forwards at the Waist", &[0.0, 1.2, 0.9, 1.2, 0.0]),
        step(LARGER, "edgeHem", "Front Edge Forwards at the Hem", &[0.0, 1.2, 0.9, 1.2, 0.0]),
        step(LARGER, "edgeDown", "Lower End of the Front Edge Down", &[0.5, 0.2, 0.2, 0.4, -0.2]),
        step(LARGER, "sideChest", "Front Side Outwards at the Underarm", &[1.0, 0.3, 0.3, 0.0, 1.0]),
        step(LARGER, "sideWaist", "Front Side Outwards at the Waist", &[1.2, 0.3, 0.6, 0.0, 1.0]),
        step(LARGER, "sideHem", "Front Side Outwards at the Hem", &[1.0, 0.3, 0.6, 0.0, 0.8]),
        step(LARGER, "dartAhead", "Front Dart, Pocket or Dividing Seam Forwards", &[-0.3, 0.3, 0.3, 0.3, -0.3]),
        step(LARGER, "dartUp", "Tip of the Front Dart and Chest Pocket Up", &[0.0, 0.2, 0.2, 0.2, 0.0]),
        step(LARGER, "pocketUp", "Pocket Cut in from the Side Up", &[0.0, 0.0, 0.0, 0.1, 0.0]),
        step(SMALLER, "lessNeckAhead", "Smaller: Neck Point Back", &[-0.2, 0.4, 0.4, 0.4, -0.1]),
        step(SMALLER, "lessNeckUp", "Smaller: Neck Point Down", &[0.5, 0.5, 0.5, 0.5, 0.4]),
        step(SMALLER, "lessCentreAhead", "Smaller: Lower End of the Neck Back", &[0.0, 0.6, 0.6, 0.6, 0.0]),
        step(SMALLER, "lessCentreUp", "Smaller: Lower End of the Neck Down", &[0.3, 0.3, 0.3, 0.3, 0.2]),
        step(SMALLER, "lessTipUp", "Smaller: Shoulder End Lower than at the Back", &[0.0; 5]),
        step(SMALLER, "lessHoleOut", "Smaller: Front Armhole Inwards", &[0.8, 0.0, 0.0, 0.0, 0.5]),
        step(SMALLER, "lessEdgeChest", "Smaller: Front Edge Back at the Chest", &[0.0, 0.9, 0.9, 0.9, 0.0]),
        step(SMALLER, "lessEdgeWaist", "Smaller: Front Edge Back at the Waist", &[0.0, 0.9, 0.9, 0.9, 0.0]),
        step(SMALLER, "lessEdgeHem", "Smaller: Front Edge Back at the Hem", &[0.0, 0.9, 0.9, 0.9, 0.0]),
        step(SMALLER, "lessEdgeDown", "Smaller: Lower End of the Front Edge Up", &[0.5, 0.0, 0.0, 0.3, -0.2]),
        step(SMALLER, "lessSideChest", "Smaller: Front Side Inwards at the Underarm", &[1.0, 0.3, 0.3, 0.0, 1.0]),
        step(SMALLER, "lessSideWaist", "Smaller: Front Side Inwards at the Waist", &[1.0, 0.3, 0.3, 0.0, 1.0]),
        step(SMALLER, "lessSideHem", "Smaller: Front Side Inwards at the Hem", &[1.0, 0.3, 0.3, 0.0, 0.8]),
        step(SMALLER, "lessDartAhead", "Smaller: Front Dart, Pocket or Dividing Seam Back", &[-0.3, 0.2, 0.2, 0.2, -0.3]),
        step(SMALLER, "lessDartUp", "Smaller: Tip of the Front Dart and Chest Pocket Down", &[0.0, 0.2, 0.2, 0.2, 0.0]),
        step(SMALLER, "lessPocketUp", "Smaller: Pocket Cut in from the Side Down", &[0.0; 5]),
        step(BACK, "backNeckOut", "Back Neck Point Outwards", &[0.2, 0.2, 0.2, 0.2, 0.1]),
        step(BACK, "backNeckUp", "Back Neck Up", &[0.5, 0.5, 0.5, 0.5, 0.4]),
        step(BACK, "backHoleOut", "Back Armhole Outwards", &[0.6, 0.5, 0.5, 0.5, 0.5]),
        step(BACK, "backHoleUp", "Back Armhole Up", &[0.0, 0.1, 0.1, 0.1, 0.0]),
        step(BACK, "yokeUp", "Yoke Seam Up", &[0.2, 0.2, 0.2, 0.2, 0.2]),
        step(BACK, "backSideChest", "Back Side Outwards at the Underarm", &[1.0, 0.8, 0.8, 0.5, 1.0]),
        step(BACK, "backSideWaist", "Back Side Outwards at the Waist", &[1.2, 0.8, 0.8, 0.5, 1.0]),
        step(BACK, "lessBackSideWaist", "Smaller: Back Side Inwards at the Waist", &[1.0, 0.8, 0.8, 0.5, 1.0]),
        step(BACK, "backSideHem", "Back Side Outwards at the Hem", &[1.0, 0.8, 0.8, 0.5, 0.8]),
        step(BACK, "backDartOut", "Back Dart or Dividing Seam Outwards", &[0.3, 0.5, 0.5, 0.5, 0.3]),
        step(BACK, "backDartUp", "Tip of the Back Dart Up", &[0.2, 0.2, 0.2, 0.2, 0.2]),
        step(BACK, "panelWide", "Side Panel Wider", &[0.0, 0.0, 0.0, 0.6, 0.0]),
        step(LENGTHS, "tipLong", "Shoulder Longer", &[0.4, 0.3, 0.3, 0.3, 0.2]),
        step(LENGTHS, "waistUp", "Waist Up", &[0.2, 0.2, 0.2, 0.2, 0.2]),
        step(LENGTHS, "hemDown", "Hem Down, Less than 0 for Up", &[0.5, -0.2, -0.2, 0.3, -0.2]),
        Field::cm("waistAt", "Underarm down to the Waist, 0 to Find It", 0.0, 0.0, 40.0).with("page", LENGTHS),
        step(SLEEVE, "capUp", "Top of the Sleeve Up", &[0.3, 0.3, 0.3, 0.3, 0.2]),
        step(SLEEVE, "armOut", "Each Side of the Sleeve Outwards at the Underarm", &[0.6, 0.6, 0.6, 0.6, 0.5]),
        step(SLEEVE, "cuffOut", "Each Side of the Sleeve Outwards at the Hem", &[0.2; 5]),
        step(SLEEVE, "sleeveDown", "Hem of the Sleeve Down", &[0.2, 0.2, 0.2, 0.2, 0.1]),
        step(SLEEVE, "collarBack", "Collar Longer at the Centre of the Back", &[0.2, 0.2, 0.2, 0.2, 0.1]),
        step(SLEEVE, "cuffLong", "Cuff Longer", &[0.5; 5]),
    ]
}

/// The steps for larger sizes, or those for smaller ones.
pub(super) fn jumps(w: &Work<'_>, less: bool) -> Jumps {
    let v = |larger: &str, smaller: &str| w.get(if less { smaller } else { larger });
    let one = |key: &str| w.get(key);
    Jumps {
        neck: [v("neckAhead", "lessNeckAhead"), v("neckUp", "lessNeckUp")],
        centre: [v("centreAhead", "lessCentreAhead"), v("centreUp", "lessCentreUp")],
        shoulder_up: v("tipUp", "lessTipUp"),
        edge: [v("edgeChest", "lessEdgeChest"), v("edgeWaist", "lessEdgeWaist"), v("edgeHem", "lessEdgeHem")],
        edge_down: v("edgeDown", "lessEdgeDown"),
        notch: v("holeOut", "lessHoleOut"),
        side: [v("sideChest", "lessSideChest"), v("sideWaist", "lessSideWaist"), v("sideHem", "lessSideHem")],
        dart: [v("dartAhead", "lessDartAhead"), v("dartUp", "lessDartUp")],
        pocket_up: v("pocketUp", "lessPocketUp"),
        back_neck: [one("backNeckOut"), one("backNeckUp")],
        back_notch: [one("backHoleOut"), one("backHoleUp")],
        back_side: [one("backSideChest"), v("backSideWaist", "lessBackSideWaist"), one("backSideHem")],
        back_dart: [one("backDartOut"), one("backDartUp")],
        yoke_up: one("yokeUp"),
        panel: one("panelWide"),
        shoulder: one("tipLong"),
        waist_up: one("waistUp"),
        hem_down: one("hemDown"),
        cap_up: one("capUp"),
        arm: one("armOut"),
        cuff: one("cuffOut"),
        sleeve_down: one("sleeveDown"),
        collar_back: one("collarBack"),
        cuff_long: one("cuffLong"),
    }
}

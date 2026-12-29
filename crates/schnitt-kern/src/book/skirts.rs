//! Skirts, from [`crate::skirts`]: the block from measures, and what is made of the front and the back of a
//! skirt. The waist is clicked; centre, side seam and hem are found from there.

use super::{Ask, Field, Group, Kind, Outcome, Pick, Unit, Work};

mod culottes;
mod draw;
mod dress;
mod edges;
mod more;
mod panels;
mod shape;

const FRONT: Ask = Ask::one(Pick::Seam, "Waist of the front skirt");
const BACK: Ask = Ask::one(Pick::Seam, "Waist of the back skirt");
const BACK_TOO: Ask = Ask::maybe(Pick::Seam, "Waist of the back skirt");

/// From the waist down to the hip.
const HIP: Field = Field::cm("hipDepth", "Hip Below the Waist", 21.0, 12.0, 35.0);

pub(super) fn group() -> Group {
    let (block, shape, panels, wrap, vent, fit) =
        ("Skirt Block", "Skirts from the Block", "Panels, Yokes and High Waists", "Wrap Skirts and Kilt", "Vent and Lining", "Fitting the Figure");
    let mut kinds = vec![];
    let mut add = |chapter, key, label, about, asks: &[Ask], fields: Vec<Field>| {
        kinds.push(Kind { key, label, chapter, about, asks: asks.to_vec(), fields });
    };
    add(block, "block", "Skirt Block", "Front and back of a straight skirt, drawn from waist, hip and length.", &[], block_fields());
    add(
        shape,
        "flare",
        "Flared by Closing the Darts",
        "The skirt is cut open from the hem and the darts are closed, so that it swings out below.",
        &[FRONT, BACK_TOO],
        vec![
            Field::choice("how", "How Wide", &[("measure", "By a Measure"), ("close", "Close the Front Darts Fully")]),
            Field::cm("open", "Each Cut Opens at the Hem by", 5.0, 0.5, 40.0).with("how", 0),
            Field::cm("above", "Cuts End Above the Hip", 3.0, 0.0, 10.0).with("how", 1),
            Field::choice("cuts", "Cuts in Each Piece", &[("one", "One"), ("two", "Two")]),
            HIP,
        ],
    );
    add(
        shape,
        "gathered",
        "Gathered Skirt",
        "The skirt is opened from waist to hem, and the waist is gathered with its darts.",
        &[FRONT, BACK_TOO],
        vec![
            Field::choice("cuts", "Cuts in Each Piece", &[("one", "One"), ("two", "Two")]),
            Field::cm("top", "Each Cut Opens at the Waist by", 7.0, 0.5, 40.0),
            Field::cm("open", "Each Cut Opens at the Hem by", 3.5, 0.0, 40.0),
            HIP,
        ],
    );
    add(
        shape,
        "tulip",
        "Tulip Skirt",
        "Two slanting folds at the waist run out at the side seam, and the hem is narrower.",
        &[FRONT, BACK_TOO],
        vec![
            Field::cm("fold", "Depth of the First Fold", 4.0, 0.5, 10.0),
            Field::cm("second", "Depth of the Second Fold", 3.0, 0.5, 10.0),
            Field::cm("apart", "Between the Folds", 6.0, 3.0, 10.0),
            Field::cm("narrower", "Hem Narrower at Each Side Seam by", 1.0, 0.0, 4.0),
            HIP,
        ],
    );
    add(
        shape,
        "length",
        "Length and Side Seams",
        "The skirt gets shorter or longer, and its side seams run in or out to the hem.",
        &[FRONT, BACK_TOO],
        vec![Field::cm("longer", "Longer by", -10.0, -60.0, 80.0), Field::cm("out", "Hem Wider at Each Side Seam by", -1.0, -5.0, 15.0), HIP],
    );
    add(
        shape,
        "hem",
        "Uneven Hem",
        "The hem runs longer behind, in points at the sides, or slanting from one side to the other.",
        &[FRONT, BACK_TOO],
        vec![
            Field::choice("form", "Hem", &[("behind", "Longer Behind"), ("points", "Points at the Sides"), ("slant", "Slanting")]),
            Field::cm("front", "Longer at the Centre Front by", -8.0, -60.0, 60.0).with("form", 0),
            Field::cm("back", "Longer at the Centre Back by", 10.0, -60.0, 60.0).with("form", 0),
            Field::cm("points", "Longer at the Sides by", 15.0, 1.0, 60.0).with("form", 1),
            Field::cm("slant", "Longer at One Side, Shorter at the Other by", 10.0, 1.0, 60.0).with("form", 2),
        ],
    );
    add(
        panels,
        "gores",
        "Panel Skirt",
        "Front and back are divided into panels that take in the darts and get wider to the hem.",
        &[FRONT, BACK_TOO],
        gore_fields(),
    );
    add(
        panels,
        "corselet",
        "Panel Skirt with Corselet",
        "A close-fitting yoke with seams goes on above the waist, over flared panels.",
        &[FRONT, BACK_TOO],
        vec![
            Field::cm("high", "Above the Waist", 6.0, 2.0, 14.0),
            Field::cm("point", "Point at the Centre Front", 3.0, 0.0, 8.0),
            Field::cm("yoke", "Yoke Below the Waist", 13.0, 5.0, 20.0),
            Field::cm("flare", "Wider at Each Seam Edge by", 5.0, 0.0, 20.0),
            Field::cm("side", "Wider at Each Side Seam by", 3.5, 0.0, 20.0),
            HIP,
        ],
    );
    add(
        panels,
        "yoke",
        "Skirt with Yoke",
        "The upper part is cut off as a yoke with its darts closed.",
        &[FRONT, BACK_TOO],
        vec![
            Field::cm("front", "Yoke at the Centre Front", 17.0, 3.0, 35.0),
            Field::cm("side", "Yoke at the Side Seam", 8.0, 2.0, 30.0),
            Field::cm("back", "Yoke at the Centre Back", 7.5, 3.0, 35.0),
            Field::choice(
                "below",
                "Skirt Below the Yoke",
                &[("darts", "With the Rest of the Darts"), ("plain", "Without Darts"), ("gathers", "Gathered"), ("bells", "Swinging Out")],
            ),
            Field::cm("gather", "Each Cut Opens at the Top by", 4.0, 0.5, 30.0).with("below", 2),
            Field::cm("bell", "Each Cut Opens at the Hem by", 12.0, 0.5, 40.0).with("below", 3),
        ],
    );
    add(
        panels,
        "highWaist",
        "High Waist Cut in One",
        "The skirt goes on above the waist as its own band, with a facing.",
        &[FRONT, BACK_TOO],
        vec![
            Field::cm("high", "Above the Waist", 5.0, 1.0, 14.0),
            Field::choice("top", "Upper Edge", &[("straight", "Straight"), ("curved", "Higher in Front"), ("point", "Point in Front")]),
            Field::cm("more", "Higher at the Centre Front by", 2.5, 0.5, 8.0).with("top", 1),
            Field::cm("point", "Height of the Point", 3.0, 0.5, 8.0).with("top", 2),
            Field::cm("less", "Darts Narrower at the Top on Each Side by", 0.25, 0.0, 1.0),
            Field::cm("out", "Side Seam Wider at the Top by", 0.25, 0.0, 1.5),
            Field::cm("facing", "Facing Below the Waist", 3.0, 1.0, 10.0),
        ],
    );
    add(
        panels,
        "faced",
        "Skirt with Facing, Without Waistband",
        "The waist is finished with a facing in which the darts are closed.",
        &[FRONT, BACK_TOO],
        vec![Field::cm("width", "Width of the Facing", 6.0, 2.0, 15.0), Field::cm("lower", "Lower the Waist by", 0.0, 0.0, 12.0)],
    );
    add(
        wrap,
        "wrap",
        "Wrap Skirt",
        "The front goes on past its centre; the part on top may have a rounded edge.",
        &[FRONT],
        vec![
            Field::cm("over", "Overlap Past the Centre", 11.0, 2.0, 30.0),
            Field::tick("round", "Rounded Edge", true),
            Field::cm("up", "Rounding Begins Above the Hem", 28.0, 2.0, 80.0).with("round", 1),
            Field::cm("along", "Rounding Along the Hem", 24.0, 2.0, 60.0).with("round", 1),
        ],
    );
    add(
        wrap,
        "wrapLook",
        "Skirt with Wrap Look",
        "A second front lies over the whole one, with an edge from the waist to a corner near the hem.",
        &[FRONT],
        vec![
            Field::cm("fromSide", "Edge Begins Before the Side Seam", 1.5, 0.5, 20.0),
            Field::cm("past", "Corner Past the Centre", 9.0, 1.0, 20.0),
            Field::cm("up", "Corner Above the Hem", 14.0, 2.0, 40.0),
        ],
    );
    add(
        wrap,
        "drape",
        "Draped Wrap Skirt",
        "Two fronts cross in a curve, and the one on top falls in folds from the waist.",
        &[FRONT],
        vec![
            Field::cm("fromSide", "Edge Begins Before the Side Seam", 5.0, 1.0, 15.0),
            Field::cm("up", "Edges Cross Above the Hem", 10.0, 3.0, 40.0),
            Field::count("count", "Folds", 3.0, 1.0, 3.0),
            Field::cm("deep", "Depth of Each Fold", 4.5, 1.0, 9.0),
        ],
    );
    add(wrap, "kilt", "Kilt", "Plain parts that wrap in front and pleats all round between them, from measures.", &[], kilt_fields());
    add(
        vent,
        "vent",
        "Vent at the Centre Back",
        "The centre back gets the cloth for a vent, to be turned in on one side and lapped on the other.",
        &[BACK],
        vec![
            Field::cm("high", "Height of the Vent", 16.0, 5.0, 60.0),
            Field::cm("wide", "Width of the Vent", 5.0, 2.0, 12.0),
            Field::cm("slope", "Upper Edge Rises by", 1.5, 0.0, 4.0),
            Field::cm("zip", "Length of the Zip", 19.0, 5.0, 40.0),
        ],
    );
    add(
        vent,
        "lining",
        "Skirt Lining",
        "The lining of a skirt; with a vent, its right and left back differ.",
        &[BACK, Ask::maybe(Pick::Seam, "Waist of the front skirt")],
        vec![
            Field::cm("shorter", "Shorter Than the Skirt by", 2.0, 0.0, 8.0),
            Field::cm("ease", "Wider at the Centre Back by", 0.5, 0.0, 3.0),
            Field::cm("raise", "Higher at the Centre Back by", 1.0, 0.0, 2.0),
            Field::tick("vent", "The Skirt Has a Vent", true),
            Field::cm("high", "Height of the Vent", 16.0, 5.0, 60.0).with("vent", 1),
            Field::cm("wide", "Width of the Vent", 5.0, 2.0, 12.0).with("vent", 1),
            Field::cm("slope", "Upper Edge Rises by", 1.5, 0.0, 4.0).with("vent", 1),
            Field::cm("zip", "Length of the Zip", 19.0, 5.0, 40.0),
        ],
    );
    add(
        fit,
        "figure",
        "Fit to the Figure",
        "Length and darts change where the figure needs it; the waist stays as long as it is.",
        &[FRONT, BACK],
        vec![
            Field::choice(
                "figure",
                "Figure",
                &[
                    ("belly", "Full Belly"),
                    ("seat", "Full Seat"),
                    ("fullHips", "Full Hips"),
                    ("flatHips", "Flat Hips"),
                    ("hollow", "Hollow Back"),
                    ("lowFront", "Waist Lower in Front"),
                    ("highHip", "One Hip Higher"),
                ],
            ),
            Field::cm("by", "Change by", 1.0, 0.1, 4.0),
        ],
    );
    kinds.extend(culottes::kinds());
    kinds.extend(more::kinds());
    kinds.extend(dress::kinds());
    Group { key: "skirts", label: "Skirts", kinds, run }
}

fn block_fields() -> Vec<Field> {
    vec![
        Field::cm("waist", "Waist", 76.0, 40.0, 200.0),
        Field::cm("hip", "Hip", 100.0, 50.0, 220.0),
        HIP,
        Field::cm("long", "Length of the Skirt", 61.5, 25.0, 130.0),
        Field::choice("pieces", "Pieces", &[("two", "Front and Back"), ("one", "One Pattern for Both")]),
        Field::cm("hipEase", "Ease on Half the Hip", 1.0, 0.0, 6.0),
        Field::cm("waistEase", "Ease on Half the Waist", 1.0, 0.0, 4.0),
        Field::cm("front", "Dart in Front", 2.0, 0.0, 4.0),
        Field::choice("darts", "Darts in Each Half of the Back", &[("auto", "As Needed"), ("one", "One"), ("two", "Two")]),
        Field::cm("side", "Side Seams Take More Than Half by", 1.0, -3.0, 4.0),
        Field::cm("raise", "Waist Higher at the Side by", 1.25, 0.0, 3.0),
        Field::cm("out", "Hem Wider at Each Side Seam by", 0.0, -3.0, 10.0),
        Field::tick("shaped", "Curved and Slanting Darts", false),
    ]
}

fn gore_fields() -> Vec<Field> {
    vec![
        Field::choice("gores", "Skirt Panels", &[("6", "Six"), ("4", "Four"), ("8", "Eight"), ("10", "Ten"), ("12", "Twelve")]),
        Field::number("middle", "Middle Panel, Share of the Width", Unit::Percent, 33.0, 15.0, 70.0).with("gores", 0),
        Field::choice("form", "Shape of the Panels", &[("flared", "Flared from the Hip"), ("on", "Godets Cut On"), ("in", "Godets Set In")]),
        Field::cm("flare", "Wider at Each Seam Edge by", 3.0, -1.5, 25.0).with("form", 0),
        Field::cm("begin", "Godets Begin Below the Hip", 20.0, 0.0, 60.0).with("form", 1),
        Field::cm("godet", "Godet at Each Seam Edge", 12.0, 1.0, 30.0).with("form", 1),
        Field::cm("high", "Height of the Godets", 25.0, 5.0, 80.0).with("form", 2),
        Field::cm("half", "Godet on Each Side of Its Middle", 15.0, 2.0, 40.0).with("form", 2),
        HIP,
    ]
}

fn kilt_fields() -> Vec<Field> {
    vec![
        Field::cm("waist", "Waist", 76.0, 40.0, 200.0),
        Field::cm("hip", "Hip", 100.0, 50.0, 220.0),
        HIP,
        Field::cm("long", "Length of the Skirt", 61.5, 25.0, 130.0),
        Field::cm("hipEase", "Ease on the Hip", 5.0, 0.0, 12.0),
        Field::cm("waistEase", "Ease on the Waist", 3.0, 0.0, 8.0),
        Field::cm("plain", "Plain Part in Front", 30.0, 22.0, 50.0),
        Field::count("count", "Pleats", 22.0, 4.0, 60.0),
        Field::cm("dart", "Each Dart in the Plain Part", 2.0, 0.0, 4.0),
        Field::cm("cloth", "Width of the Cloth", 140.0, 60.0, 320.0),
        Field::count("panels", "Lengths of Cloth", 2.0, 1.0, 6.0),
        Field::cm("fringe", "Fringe at the Edge", 5.0, 0.0, 10.0),
    ]
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let mut out = made(w)?;
    out.notes.dedup();
    if !matches!(w.kind.key, "vent" | "lining") && draw::both(w)?.iter().flatten().any(|(_, r)| r.beyond) {
        out.notes.push("The cloth beyond the centre, such as a vent, is left out: add it again at the end");
    }
    Ok(out)
}

fn made(w: &Work<'_>) -> Result<Outcome, String> {
    match w.kind.key {
        "block" => shape::block(w),
        "flare" => shape::flare(w),
        "gathered" => shape::gathered(w),
        "tulip" => shape::tulip(w),
        "length" => shape::length(w),
        "hem" => shape::hem(w),
        "figure" => shape::figure(w),
        "gores" => panels::gores(w),
        "corselet" => panels::corselet(w),
        "yoke" => panels::yoke(w),
        "highWaist" => panels::high_waist(w),
        "faced" => panels::faced(w),
        "wrap" | "wrapLook" => panels::wrap(w),
        "drape" => panels::drape(w),
        "kilt" => panels::kilt(w),
        "vent" => panels::vent(w),
        "lining" => panels::lining(w),
        "dress" => dress::run(w),
        k if k.starts_with("culottes") => culottes::run(w),
        _ => more::run(w),
    }
}

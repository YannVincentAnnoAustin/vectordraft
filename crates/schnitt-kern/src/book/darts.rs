//! Darts that are closed to draw over them, that end in seams, that are divided or lie across the
//! centre, and pieces laid together at a seam. The calculations are those of [`crate::closed`].

use super::{Ask, Field, Group, Kind, NO_ROOM, Outcome, Pick, Unit, Work};

mod cross;
mod draw;
mod help;
mod moves;
mod pieces;
mod raise;
mod reshape;
mod seam;
pub(super) mod shared;
mod shoulder;
mod strip;
pub(super) mod turning;
mod without;
pub(super) mod yoke;

const DRAW: &str = "Drawing with Closed Darts";

const SEAMS: &str = "Seams through Darts";

const MOVES: &str = "One Dart Elsewhere or as Several";

const YOKES: &str = "Yokes";

const PIECES: &str = "Pieces Laid Together";

const MAKE: &[(&str, &str)] = &[("several", "Several Darts"), ("short", "One Shorter Dart"), ("moved", "The Same Dart Farther to the Side")];

const USE: &[(&str, &str)] = &[("cut", "Divide the Piece There"), ("edge", "New Edge of the Piece"), ("draw", "Only Draw It")];

pub(super) fn group() -> Group {
    Group { key: "darts", label: "Darts and Seams through Them", kinds: kinds().into_iter().chain(reshape::kinds()).collect(), run }
}

fn kind(key: &'static str, (label, chapter): (&'static str, &'static str), about: &'static str, asks: Vec<Ask>, fields: Vec<Field>) -> Kind {
    Kind { key, label, chapter, about, asks, fields }
}

/// What becomes of a drawn line.
fn drawn() -> Vec<Field> {
    vec![
        Field::choice("use", "The Line Is", USE),
        Field::tick("open", "Cut Out Drawn Darts at the Seam", true).with("use", 0),
        Field::tick("other", "Keep the Smaller Part", false).with("use", 1),
        Field::tick("fresh", "As a New Piece; the Old One Stays", false).with("use", 1),
    ]
}

fn kinds() -> Vec<Kind> {
    let piece = |label| Ask::one(Pick::Piece, label);
    let two = |a, b| vec![Ask::one(Pick::Seam, a), Ask::one(Pick::Seam, b)];
    let with = |mut fields: Vec<Field>, more: Field| {
        fields.push(more);
        fields
    };
    vec![
        without::kind(),
        kind(
            "close",
            ("Close Darts to Draw", DRAW),
            "A help piece with closed darts is laid beside the piece, to draw necklines, yokes and seams on it.",
            vec![
                piece("Piece with open darts"),
                Ask { what: Pick::Edge, label: "Darts to close (none: all)", least: 0, most: 8 },
                Ask::maybe(Pick::Edge, "Where it opens meanwhile"),
            ],
            vec![],
        ),
        kind(
            "open",
            ("Open the Darts Again", DRAW),
            "What was drawn or changed on the help piece goes back to the piece, with its darts open again.",
            vec![piece("Piece with open darts"), piece("Its help piece"), Ask::some(Pick::Line, "Lines drawn on the help piece", 0)],
            drawn(),
        ),
        kind(
            "across",
            ("Line across Open Darts", DRAW),
            "A line drawn over an open dart is led on as if the dart were closed: for yokes, saddles and necklines.",
            vec![piece("Piece"), Ask::some(Pick::Line, "Lines drawn over it", 1)],
            with(drawn(), Field::tick("round", "Even Out the Line at the Dart", true)),
        ),
        kind(
            "princess",
            ("Princess Seam over the Bust", SEAMS),
            "A seam from the armhole, the shoulder or the neck over the bust point and through the waist dart; the darts disappear in it.",
            vec![
                Ask::one(Pick::Edge, "Bust dart"),
                Ask::one(Pick::Edge, "Where the seam begins"),
                Ask::maybe(Pick::Edge, "Where it ends, if not at the waist dart"),
            ],
            vec![
                Field::number("curve", "Curve above the Bust", Unit::Percent, 80.0, 0.0, 150.0),
                Field::cm("beside", "Beside the Bust Point by", 0.0, 0.0, 7.0),
                Field::cm("round", "Round the Seam over the Bust by", 2.0, 0.0, 8.0),
                Field::cm("wide", "Wider at the Hem at Each Edge by", 0.0, 0.0, 15.0),
            ],
        ),
        kind(
            "hide",
            ("Darts Hidden in a Drawn Seam", SEAMS),
            "A drawn line that runs over the tip of a dart becomes a seam, and the darts at that tip disappear in it.",
            vec![piece("Piece with open darts"), Ask::one(Pick::Line, "Line over the dart's tip")],
            vec![
                Field::cm("near", "Goes through a Tip Nearer than", 1.0, 0.1, 4.0),
                Field::cm("round", "Round the Seam over the Tip by", 0.0, 0.0, 8.0),
            ],
        ),
        kind(
            "waistYoke",
            ("Waist Yoke with the Darts Closed", YOKES),
            "The yoke between two lines is laid together without the darts drawn through it; the parts above and below keep theirs.",
            vec![piece("Piece with darts drawn at the waist"), Ask { what: Pick::Line, label: "Lines of the yoke", least: 1, most: 2 }],
            vec![Field::tick("round", "Even Out the Edges at the Darts", true)],
        ),
        kind(
            "shoulderYoke",
            ("Shoulder Yoke of Front and Back", YOKES),
            "The front and the back are cut off below the shoulder and laid together there as one yoke; shoulder darts disappear in its seam.",
            vec![Ask::one(Pick::Seam, "Shoulder of the front"), Ask::one(Pick::Seam, "Shoulder of the back")],
            vec![
                Field::cm("front", "Depth in Front", 4.5, 0.5, 20.0),
                Field::cm("back", "Depth at the Centre Back", 10.0, 1.0, 30.0),
                Field::cm("drop", "Take Off the Back at the Armhole", 0.7, 0.0, 2.0),
                Field::tick("round", "Even Out the Armhole", true),
            ],
        ),
        kind(
            "several",
            ("One Dart as Several", MOVES),
            "A dart becomes two or more equal darts side by side, or only a shorter one; the edge keeps its length.",
            vec![Ask::one(Pick::Edge, "Dart")],
            vec![
                Field::choice("make", "Make of It", MAKE),
                Field::count("count", "Number of Darts", 2.0, 2.0, 6.0).with("make", 0),
                Field::cm("tips", "Between the Tips", 5.0, 1.0, 8.0).with("make", 0),
                Field::cm("mouths", "Between the Darts at the Edge", 0.0, 0.0, 8.0).with("make", 0),
                Field::cm("short", "Shorter than the Old One by", 0.5, 0.0, 5.0).with("make", 0),
                Field::cm("shorter", "Shorter by", 1.5, 0.1, 5.0).with("make", 1),
                Field::cm("outer", "The Dart at the Side Only This Wide; 0 for Equal Darts", 0.0, 0.0, 8.0).with("make", 0),
                Field::cm("aside", "Farther to the Side by", 3.0, -12.0, 12.0).with("make", 2),
                Field::tick("along", "Move It at the Edge Too", false).with("make", 2),
            ],
        ),
        kind(
            "places",
            ("Spread a Dart over Several Places", MOVES),
            "Equal shares of a dart open at the places you click, for example at the armhole, the shoulder and the hem.",
            vec![Ask::one(Pick::Edge, "Dart"), Ask { what: Pick::Edge, label: "New places on the edge", least: 1, most: 6 }],
            vec![
                Field::number("keep", "Stays at the Old Place", Unit::Percent, 0.0, 0.0, 90.0),
                Field::cm("short", "New Darts End before the Tip by", 1.5, 0.0, 6.0),
            ],
        ),
        kind(
            "intoLine",
            ("Turn a Dart into a Drawn Line", MOVES),
            "The dart opens along a straight or curved line, for example at a pocket, under the lapel or curved over the front.",
            vec![Ask::one(Pick::Edge, "Dart"), Ask::one(Pick::Line, "Line from the edge to the dart's tip")],
            vec![
                Field::number("share", "How Much of the Dart", Unit::Percent, 100.0, 5.0, 100.0),
                Field::cm("short", "New Dart Ends before the Tip by", 1.5, 0.0, 6.0),
            ],
        ),
        kind(
            "cross",
            ("Curved Darts across the Whole Front", MOVES),
            "All darts of an unfolded front close, and it opens along two curves instead, from any places on the edge to the bust points.",
            vec![
                Ask::one(Pick::Edge, "Dart at the first bust point"),
                Ask::one(Pick::Edge, "Dart at the second bust point"),
                Ask::one(Pick::Edge, "Where the first new dart begins"),
                Ask::maybe(Pick::Edge, "Where the second one begins (none: on the first)"),
            ],
            vec![
                Field::number("curve", "Curve", Unit::Percent, 40.0, -100.0, 100.0),
                Field::cm("short", "Darts End before the Bust Point by", 1.5, 0.0, 6.0),
                Field::number("at", "Begins on the First Dart at (without a Click)", Unit::Percent, 50.0, 10.0, 80.0),
            ],
        ),
        kind(
            "wedge",
            ("Take a Wedge Off an Edge", MOVES),
            "A narrow wedge is folded away where a neckline or an armhole would gape; it runs out at a dart's tip or at another edge.",
            vec![Ask::one(Pick::Edge, "Where the edge gapes"), Ask::maybe(Pick::Edge, "Where the wedge ends, if not at the dart's tip")],
            vec![Field::cm("amount", "Wedge at the Edge", 0.7, 0.1, 3.0), Field::tick("round", "Even Out the Edge", true)],
        ),
        kind(
            "together",
            ("Lay Two Pieces Together", PIECES),
            "Two pieces are laid together at a seam and make one piece: to go on with, or as a help piece to draw across the seam.",
            two("Seam", "Seam that lies on it"),
            vec![
                Field::tick("other", "The Other Ends Meet", false),
                Field::cm("slide", "Move the Second Piece along the Seam", 0.0, -10.0, 10.0),
                Field::tick("line", "Draw the Seam", true),
            ],
        ),
        kind(
            "linesBack",
            ("Lines Back to Both Pieces", PIECES),
            "Lines drawn on two pieces laid together go back to each of the two pieces.",
            [two("Seam", "Seam that lies on it"), vec![piece("The piece laid together"), Ask::some(Pick::Line, "Lines drawn on it", 1)]].concat(),
            vec![Field::tick("other", "The Other Ends Meet", false), Field::cm("slide", "Move the Second Piece along the Seam", 0.0, -10.0, 10.0)],
        ),
        kind(
            "sideSeam",
            ("Move a Seam", PIECES),
            "One piece gives the other a strip along their seam, for example to move the side seam to the back; both new seams stay equal.",
            two("Seam of the piece that gets wider", "Seam of the other piece"),
            vec![
                Field::cm("by", "Move by", 1.0, -8.0, 8.0),
                Field::tick("slanted", "Not as Much at the Lower End", false),
                Field::cm("low", "At the Lower End by", 6.0, -12.0, 12.0).with("slanted", 1),
                Field::cm("even", "Even above the Lower End over", 0.0, 0.0, 80.0).with("slanted", 1),
            ],
        ),
        kind(
            "raise",
            ("Raise and Widen the Shoulder", PIECES),
            "The shoulders of front and back turn up at the neck for shoulder pads, with the darts in them closed meanwhile.",
            vec![Ask::one(Pick::Seam, "Shoulder of the front"), Ask::maybe(Pick::Seam, "Shoulder of the back")],
            vec![
                Field::cm("front", "Raise the Front by", 0.75, 0.0, 5.0),
                Field::cm("back", "Raise the Back by", 1.5, 0.0, 5.0),
                Field::cm("wide", "Widen by", 0.5, 0.0, 6.0),
                Field::number("from", "Begins on the Shoulder at", Unit::Percent, 0.0, 0.0, 80.0),
            ],
        ),
        kind(
            "shift",
            ("Move the Outer Part Up", PIECES),
            "The outer part of a piece with a cut-on sleeve is cut off along a straight line and moved up along it, for high shoulders.",
            vec![piece("Piece"), Ask::one(Pick::Line, "Straight line from the shoulder down")],
            vec![Field::cm("by", "Move Up by", 1.5, -5.0, 5.0), Field::tick("round", "Even Out Both Edges", true)],
        ),
    ]
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = reshape::run(w) {
        return made;
    }
    match w.kind.key {
        "close" => draw::close(w),
        "open" => draw::open(w),
        "across" => draw::across(w),
        "princess" => seam::princess(w),
        "hide" => seam::hide(w),
        "waistYoke" => yoke::waist(w),
        "shoulderYoke" => shoulder::over_shoulder(w),
        "several" => moves::several(w),
        "places" => moves::places(w),
        "intoLine" => moves::into_line(w),
        "cross" => cross::cross(w),
        "wedge" => moves::wedge(w),
        "together" => pieces::together(w),
        "linesBack" => pieces::lines_back(w),
        "sideSeam" => pieces::side_seam(w),
        "raise" => raise::raise(w),
        "shift" => pieces::shift(w),
        without::KEY => without::run(w),
        _ => Err(NO_ROOM.into()),
    }
}

//! Lining, interfacing and facings from finished pieces, from [`crate::made::lining`] and [`crate::facing`].

use kurbo::{ParamCurve, Point};

use super::{Ask, Drawn, Field, Group, Kind, Look, NO_ROOM, Outcome, Part, Pick, Taken, Unit, Work};
use crate::made::{Made, Role};
use crate::measure::{Seam, seams, segment_length};
use crate::shape::{Line, Piece};

mod facings;
mod linings;
mod strip;

const HEM: &str = "Hem";

pub(super) fn group() -> Group {
    let pleat = Field::cm("pleat", "Pleat for Movement at the Centre", 2.0, 0.0, 5.0);
    let shorter = Field::cm("shorter", "Lining Shorter at the Hem by", 2.0, 0.0, 6.0);
    let ease = Field::cm("ease", "Extra at the Other Seams", 0.0, -2.0, 3.0);
    let width = |start| Field::cm("width", "Width", start, 0.5, 30.0);
    let kind = |key, label, chapter, about, asks, fields| Kind { key, label, chapter, about, asks, fields };
    let kinds = vec![
        kind(
            "lining",
            "Lining of a Piece",
            "Lining",
            "A lining with a pleat for movement and a shorter hem, without what a facing covers.",
            vec![
                Ask::one(Pick::Piece, "Piece to line"),
                Ask::maybe(Pick::Seam, "Centre seam with the pleat"),
                Ask::maybe(Pick::Seam, HEM),
                Ask::some(Pick::Seam, "Seams that have a facing", 0),
            ],
            vec![pleat, shorter, ease, Field::cm("facing", "Width of the Facing", 5.0, 0.5, 30.0)],
        ),
        kind(
            "skirt",
            "Skirt Lining",
            "Lining",
            "The lining of a skirt piece: shorter at the hem, and at the back wider at the centre and higher at the waist.",
            vec![Ask::one(Pick::Seam, "Hem of the skirt piece"), Ask::maybe(Pick::Seam, "Centre back seam, only for the back")],
            vec![
                shorter,
                Field::cm("centre", "Extra at the Centre Back", 0.5, 0.0, 2.0),
                Field::cm("raise", "Waist Higher at the Centre Back by", 1.0, 0.0, 3.0),
                Field::cm("zip", "End of the Zip below the Waist (0 for None)", 18.0, 0.0, 40.0),
            ],
        ),
        kind(
            "linings",
            "Linings of Several Pieces",
            "Lining",
            "A lining for every piece clicked, all with the same measures.",
            vec![
                Ask::some(Pick::Piece, "Pieces to line", 1),
                Ask::some(Pick::Seam, "Hems", 0),
                Ask::some(Pick::Seam, "Centre seams with a pleat", 0),
            ],
            vec![pleat, shorter, ease],
        ),
        kind(
            "interfacing",
            "Interfacing of a Piece",
            "Interfacing",
            "Interfacing for a whole piece, a little smaller all round, except at the fold.",
            vec![
                Ask::one(Pick::Piece, "Piece to interface"),
                Ask::maybe(Pick::Seam, "Seam on the fold"),
                Ask::maybe(Pick::Edge, "Collar's point that the grain leads to"),
            ],
            vec![Field::cm("inset", "Smaller All Round by", 0.3, 0.0, 5.0)],
        ),
        kind(
            "strip",
            "Interfacing Strip along Seams",
            "Interfacing",
            "A strip of interfacing along a hem, a slit or an edge.",
            vec![Ask::some(Pick::Seam, "Seams the strip runs along", 1)],
            vec![width(4.0), Field::cm("inset", "Smaller All Round by", 0.0, 0.0, 1.0)],
        ),
        kind(
            "facing",
            "Facing along Seams",
            "Facings",
            "One facing along seams that follow each other, such as neck and front edge.",
            vec![Ask::some(Pick::Seam, "Seams the facing runs along", 1), Ask::maybe(Pick::Seam, "Seam on the fold")],
            vec![
                width(5.0),
                Field::tick("pocket", "Wider Part for an Inner Pocket", false),
                Field::choice(
                    "shape",
                    "Its Shape",
                    &[
                        ("square", "Straight"),
                        ("point", "Pointed"),
                        ("round", "Rounded"),
                        ("across", "Up to the Armhole or the Side"),
                        ("stepped", "Straight, with a Step"),
                    ],
                )
                .with("pocket", 1),
                Field::cm("begin", "Begins from the Upper End of the Longest Seam", 18.0, 0.5, 150.0).with("pocket", 1),
                Field::cm("high", "Its Height", 9.0, 2.0, 60.0).with("pocket", 1),
                Field::cm("reach", "Reaches beyond the Facing by", 10.0, 0.5, 40.0).with("shape", Field::but(3)),
                Field::cm("curve", "Curve below It", 5.0, 0.0, 20.0).with("shape", 3),
                Field::cm("stepHigh", "Height of the Step", 5.0, 1.0, 30.0).with("shape", 4),
                Field::cm("stepReach", "The Step Reaches by", 5.0, 0.5, 40.0).with("shape", 4),
            ],
        ),
        kind(
            "allInOne",
            "All-in-One Facing for Neck and Armhole",
            "Facings",
            "One facing for neck, shoulder and armhole, ending in a curve from the centre to the side.",
            vec![Ask::one(Pick::Seam, "Neck"), Ask::one(Pick::Seam, "Armhole")],
            vec![
                Field::cm("centreDepth", "Depth Below the Neck at the Centre", 9.0, 1.0, 40.0).with("form", 0),
                Field::cm("sideDepth", "Depth Below the Armhole at the Side", 5.0, 1.0, 30.0).with("form", 0),
                Field::choice("form", "Lower Edge", &[("curve", "A Curve from the Centre to the Side"), ("even", "As Wide All Along")]),
                Field::cm("even", "Width along Neck and Armhole", 2.5, 1.0, 20.0).with("form", 1),
                Field::cm("round", "Rounded Where They Meet by", 3.0, 0.0, 15.0).with("form", 1),
            ],
        ),
        kind(
            "shoulder",
            "Neck Facing Joined at the Shoulder",
            "Facings",
            "Front and back are laid together at the shoulder, and the neck gets one facing without a shoulder seam.",
            vec![Ask::one(Pick::Seam, "Neck of the front"), Ask::one(Pick::Seam, "Neck of the back")],
            vec![width(5.0)],
        ),
        kind(
            "hem",
            "Hem Turn-Up or Hem Facing",
            "Hems and Edges",
            "A turn-up mirrored at the hem so that it fits the side seams, or a facing cut on its own.",
            vec![Ask::one(Pick::Seam, HEM)],
            vec![
                Field::choice("how", "Made as", &[("turnUp", "Turn-Up Cut with the Piece"), ("facing", "Facing Cut on Its Own")]),
                Field::cm("depth", "Depth", 4.0, 0.5, 30.0),
            ],
        ),
        kind(
            "bias",
            "Bias Binding for Edges",
            "Hems and Edges",
            "Tells how long the edges are and draws a bias strip to bind them.",
            vec![Ask::some(Pick::Seam, "Edges to bind", 1)],
            vec![
                Field::cm("finished", "Width of the Finished Binding", 1.0, 0.2, 10.0),
                Field::number("times", "Strip Is This Many Times as Wide", Unit::Factor, 4.0, 2.0, 6.0),
                Field::number("stretch", "Cut Shorter to Be Stretched On", Unit::Percent, 0.0, 0.0, 15.0),
                Field::cm("join", "Extra to Join the Ends", 4.0, 0.0, 20.0),
            ],
        ),
    ];
    Group { key: "lining", label: "Lining, Interfacing and Facings", kinds, run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    match w.kind.key {
        "lining" => linings::one(w),
        "skirt" => linings::skirt(w),
        "linings" => linings::several(w),
        "interfacing" => strip::interfacing(w),
        "strip" => strip::along(w),
        "facing" => facings::along(w),
        "allInOne" => facings::all_in_one(w),
        "shoulder" => facings::shoulder(w),
        "hem" => strip::hem(w),
        "bias" => strip::bias(w),
        _ => Err(NO_ROOM.into()),
    }
}

fn piece_of<'a>(w: &Work<'a>, piece: usize) -> Result<&'a super::Given, String> {
    w.input.pieces.get(piece).ok_or_else(|| NO_ROOM.into())
}

/// The seams clicked for the ask `i`, which must all be on piece `piece`.
fn on_piece(w: &Work<'_>, i: usize, piece: usize) -> Result<Vec<usize>, String> {
    if w.all(i).iter().any(|t| t.piece != piece) {
        return Err("All these seams must be on the same piece".into());
    }
    Ok(w.all(i).iter().map(|t| t.seam).collect())
}

/// The first seam clicked for the ask `i` on piece `piece`.
fn first_on(w: &Work<'_>, i: usize, piece: usize) -> Option<usize> {
    w.all(i).iter().find(|t| t.piece == piece).map(|t: &Taken| t.seam)
}

fn seam_at(piece: &Piece, i: usize) -> Result<Seam, String> {
    seams(&piece.outline).get(i).copied().ok_or_else(|| NO_ROOM.into())
}

/// The segments of seam `s` of `outline`.
fn segments_of(outline: &Line, s: &Seam) -> Vec<usize> {
    crate::seam::Stretch { from: s.from, to: s.to }.segments(outline).collect()
}

/// How long the parts of `new` are that come from the segments `of` the old outline.
fn length_from(new: &Line, segments: &[Option<usize>], of: &[usize]) -> f64 {
    let own = segments.iter().enumerate().filter(|(_, s)| s.is_some_and(|s| of.contains(&s)));
    own.map(|(i, _)| segment_length(new, i)).sum()
}

/// The notches of a piece that lie on `outline`.
fn notches_on(notches: &[Point], outline: &Line) -> Vec<Point> {
    notches.iter().copied().filter(|p| outline.nearest(*p).is_some_and(|n| n.distance < 0.01)).collect()
}

/// A finished piece of [`crate::made`] as a new part, made from piece `from`.
fn part(name: &str, made: Made, from: (usize, Vec<Option<usize>>)) -> Part {
    let mut out = Part::new(name, made.outline);
    out.lines = made
        .lines
        .into_iter()
        .map(|(line, role)| {
            let (name, look) = if role == Role::Fold { ("Umbruch", Look::Fold) } else { ("Hilfslinie", Look::Plain) };
            Drawn { line, name, look }
        })
        .collect();
    out.count = made.cutting.count;
    out.fold = made.cutting.fold.is_some();
    out.from = Some(from);
    out.upright()
}

/// For each segment of `new` the segment of `old` it lies beside; none for those on one of the `edges`.
fn beside(new: &Line, old: &Line, edges: &[Line]) -> Vec<Option<usize>> {
    new.iter_segments()
        .map(|c| {
            let p = c.eval(0.5);
            if edges.iter().any(|e| e.nearest(p).is_some_and(|n| n.distance < 0.05)) {
                return None;
            }
            old.nearest(p).filter(|n| n.distance < 6.5).map(|n| n.seg)
        })
        .collect()
}

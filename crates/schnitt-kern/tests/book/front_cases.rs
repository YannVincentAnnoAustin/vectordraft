//! What the front edges and the variants of the closures and details are tried with. The pieces are invented.

use super::*;

/// The front of a jacket: seams as in [`front`], a hem that drops to the centre, a drawn waist dart and two
/// level lines.
pub fn jacket() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 9.0), (0.0, 9.0), (5.0, 9.0)),
                Node::new((8.0, 0.0), (7.5, 5.0), (8.0, 0.0)),
                Node::new((23.0, 5.0), (23.0, 5.0), (19.0, 14.0)),
                Node::new((26.0, 25.0), (20.0, 24.0), (25.0, 40.0)),
                Node::new((26.5, 76.0), (25.0, 55.0), (26.5, 76.0)),
                Node::corner((0.0, 77.0)),
            ],
            closed: true,
        },
        inner: vec![
            Line::polyline([(13.0, 56.0), (12.2, 45.0), (13.4, 29.0), (14.4, 45.0), (14.8, 56.0)]),
            Line::polyline([(0.0, 45.0), (12.2, 45.0)]),
            Line::polyline([(0.0, 68.0), (25.8, 68.0)]),
        ],
    }
}

/// A front with a pointed neck.
pub fn vee_neck() -> Piece {
    let mut p = front();
    p.outline.nodes[0] = Node::new((0.0, 17.0), (0.0, 17.0), (4.0, 11.0));
    p
}

/// The front of a bib with a narrow strap.
pub fn bib() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 14.0), (0.0, 14.0), (6.0, 14.0)),
                Node::new((11.0, 0.0), (9.0, 9.0), (11.0, 0.0)),
                Node::new((15.0, 1.5), (15.0, 1.5), (14.0, 11.0)),
                Node::new((23.0, 21.0), (16.0, 20.0), (23.0, 21.0)),
                Node::corner((21.0, 43.0)),
                Node::corner((0.0, 43.0)),
            ],
            closed: true,
        },
        inner: vec![],
    }
}

/// The middle of a back between an arched seam and a shaped centre.
pub fn shaped() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 1.0), (1.6, 20.0), (0.0, 1.0)),
                Node::corner((6.0, 0.0)),
                Node::corner((11.0, 3.0)),
                Node::new((13.0, 21.0), (12.0, 12.0), (12.0, 30.0)),
                Node::new((14.0, 60.0), (13.0, 45.0), (14.0, 60.0)),
                Node::new((0.0, 60.0), (0.0, 60.0), (1.6, 40.0)),
            ],
            closed: true,
        },
        inner: vec![],
    }
}

pub struct Case {
    pub group: &'static str,
    pub kind: &'static str,
    pub set: &'static [(&'static str, f64)],
    pub pieces: Vec<Piece>,
    pub clicks: Clicks,
    /// The number of the line of the first piece that is clicked for the ask with this number.
    pub line: Option<(usize, usize)>,
}

pub fn case(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Case {
    let at = |all: &&[(usize, usize, f64)]| all.iter().map(|(p, s, share)| (*p, on(&pieces[*p], *s, *share))).collect();
    Case { group: "details", kind, set, clicks: clicks.iter().map(at).collect(), pieces, line: None }
}

/// One of the pieces that are made from measures.
pub fn measured(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Case {
    Case { group: "parts", ..case(kind, set, pieces, clicks) }
}

/// A facing along seams of one piece.
pub fn lined(kind: &'static str, set: &'static [(&'static str, f64)], piece: Piece, clicks: &[(usize, usize, f64)]) -> Case {
    Case { group: "lining", ..case(kind, set, vec![piece], &[clicks, &[]]) }
}

/// A pocket where it is put down on the front of the jacket.
pub fn spot(kind: &'static str, set: &'static [(&'static str, f64)], at: (f64, f64)) -> Case {
    Case { clicks: vec![vec![(0, Point::from(at))], vec![], vec![]], ..case(kind, set, vec![jacket()], &[]) }
}

/// A pocket that lies across the side seam of two skirt pieces, the second one turned over.
pub fn across(kind: &'static str, set: &'static [(&'static str, f64)]) -> Case {
    let c = case(kind, set, vec![skirt(), skirt()], &[&[], &[(0, 4, 0.4)], &[(1, 4, 0.4)]]);
    let at = on(&c.pieces[0], 4, 0.6) + kurbo::Vec2::new(-6.5, 0.0);
    Case { clicks: vec![vec![(0, at)], c.clicks[1].clone(), c.clicks[2].clone()], ..c }
}

pub fn cases() -> Vec<Case> {
    let coat = || vec![jacket()];
    let belt: &[&[(usize, usize, f64)]] = &[&[(0, SIDE, 0.6)], &[(0, CENTRE, 0.5)]];
    let halves = || vec![skirt(), skirt()];
    let mid: &[&[(usize, usize, f64)]] = &[&[(0, CENTRE, 0.4)]];
    let both: &[&[(usize, usize, f64)]] = &[&[(0, 4, 0.6)], &[(1, 4, 0.6)]];
    vec![
        case("frontEdge", &[], coat(), mid),
        case("frontEdge", &[("shape", 1.0), ("over", 0.0)], coat(), mid),
        case("frontEdge", &[("shape", 2.0), ("over", 1.8)], coat(), mid),
        case("frontEdge", &[("begin", 8.0), ("over", 2.0), ("step", 4.0), ("runs", 8.0)], coat(), mid),
        case("frontEdge", &[("begin", 12.0), ("runs", 4.0), ("over", 6.0)], vec![front()], mid),
        Case { line: Some((1, 0)), ..case("doubleBreasted", &[], coat(), &[mid[0], &[]]) },
        case("doubleBreasted", &[("low", 6.0), ("fasten", 2.0), ("lean", 2.0)], vec![front()], &[mid[0], &[]]),
        case("zipEdge", &[], coat(), mid),
        case("zipEdge", &[("whole", 0.0), ("collar", 7.0), ("slope", 1.0)], coat(), mid),
        case("zipEdge", &[("teeth", 1.0), ("guard", 0.0)], coat(), mid),
        case("buttons", &[("centre", 7.5), ("beside", 1.3), ("count", 2.0), ("first", 30.0), ("last", 26.0)], coat(), mid),
        case("hiddenPlacket", &[("way", 2.0), ("width", 3.5), ("less", 0.0), ("first", 6.0), ("spacing", 9.0)], coat(), mid),
        case("hiddenPlacket", &[("way", 1.0), ("width", 4.0), ("less", 0.0), ("buttons", 4.0), ("spacing", 10.0), ("stop", 24.0)], coat(), mid),
        case("hiddenPlacket", &[("width", 2.0), ("less", 0.2), ("buttons", 4.0), ("apart", 1.0)], coat(), mid),
        case("sleeveSlit", &[("whole", 1.0), ("length", 12.0), ("cap", 2.5), ("point", 1.5)], vec![sleeve()], &[&[(0, 2, 0.8)]]),
        case("sleeveSlit", &[("length", 21.0), ("cap", 4.0), ("share", 50.0), ("buttons", 2.0)], vec![sleeve()], &[&[(0, 2, 0.8)]]),
        case(
            "neckSlit",
            &[("length", 36.0), ("width", 6.0), ("pointed", 0.0), ("shut", 0.0), ("edge", 1.0), ("pleat", 6.0), ("first", 5.0), ("last", 12.0)],
            coat(),
            mid,
        ),
        case(
            "frontBand",
            &[("way", 1.0), ("width", 7.0), ("collar", 7.0), ("closed", 1.0), ("round", 1.5), ("first", 1.5), ("last", 2.0)],
            coat(),
            mid,
        ),
        case(
            "frontBand",
            &[("way", 1.0), ("width", 7.0), ("collar", 8.0), ("closed", 1.0), ("buttons", 4.0), ("first", 14.0), ("last", 2.0)],
            coat(),
            mid,
        ),
        case("vent", &[("length", 23.0), ("width", 4.0), ("flare", 0.6), ("flareOther", 0.8), ("more", 1.0)], halves(), both),
        case("vent", &[("length", 24.0), ("facing", 1.0), ("flare", 0.6), ("flareOther", 0.8), ("more", 1.0)], halves(), both),
        case("vent", &[("length", 22.0), ("width", 3.0), ("slant", 2.0), ("under", 1.0), ("mitre", 0.0)], halves(), both),
        case("vent", &[("length", 22.0), ("width", 3.0), ("slant", 2.0), ("under", 1.0), ("closed", 1.0)], halves(), both),
        case(
            "vent",
            &[
                ("length", 24.0),
                ("width", 3.0),
                ("slant", 1.4),
                ("mitre", 0.0),
                ("corner", 8.0),
                ("flare", -1.0),
                ("closed", 1.0),
                ("buttons", 2.0),
                ("beside", 1.5),
            ],
            halves(),
            both,
        ),
        spot("cargo", &[("sides", 3.0), ("width", 14.5), ("depth", 16.5), ("gusset", 1.0), ("hem", 0.0), ("flap", 0.0)], (16.0, 30.0)),
        spot("cargo", &[("sides", 3.0), ("width", 12.0), ("depth", 14.0), ("pleat", 3.0), ("tilt", -6.0), ("shape", 3.0)], (15.0, 30.0)),
        spot(
            "pleatPocket",
            &[
                ("pleats", 1.0),
                ("fold", 1.0),
                ("pleat", 4.0),
                ("width", 14.0),
                ("depth", 14.0),
                ("point", 0.0),
                ("left", 2.0),
                ("shape", 3.0),
                ("flapDepth", 6.5),
                ("flapWider", 1.0),
                ("buttons", 0.0),
            ],
            (14.0, 28.0),
        ),
        case("backBelt", &[("way", 1.0), ("width", 4.0), ("beyond", 5.0), ("less", 1.0), ("end", 1.0), ("buttons", 1.0)], vec![back()], belt),
        case("backBelt", &[("way", 1.0), ("less", 2.0), ("beyond", 3.0)], vec![back()], belt),
        case("backBelt", &[("width", 6.0)], vec![shaped()], belt),
        measured("cuff", &[("folded", 0.0), ("lap", 1.0), ("width", 7.5), ("corner", 2.0), ("buttons", 2.0)], vec![sleeve()], &[&[(0, 2, 0.5)]]),
        measured("cuff", &[("lap", 1.0), ("width", 9.0), ("corner", 1.5), ("buttons", 2.0)], vec![sleeve()], &[&[(0, 2, 0.5)]]),
        measured("cuffTurned", &[("lap", 1.0), ("width", 6.0), ("back", 7.0), ("links", 1.0)], vec![sleeve()], &[&[(0, 2, 0.5)]]),
        measured(
            "band",
            &[("width", 4.3), ("lap", 7.0), ("elastic", 1.0), ("over", 18.0)],
            halves(),
            &[&[(0, 0, 0.5), (0, 3, 0.5), (1, 3, 0.5), (1, 0, 0.5)]],
        ),
        lined("facing", &[("pocket", 1.0), ("width", 8.0)], jacket(), &[(0, CENTRE, 0.4)]),
        lined("facing", &[("pocket", 1.0), ("width", 8.0), ("shape", 1.0)], jacket(), &[(0, CENTRE, 0.4), (0, 0, 0.5)]),
        lined("facing", &[("pocket", 1.0), ("width", 8.0), ("shape", 2.0), ("reach", 7.0)], jacket(), &[(0, CENTRE, 0.4)]),
        lined("facing", &[("pocket", 1.0), ("width", 8.0), ("shape", 3.0)], jacket(), &[(0, CENTRE, 0.4)]),
        lined("facing", &[("pocket", 1.0), ("width", 8.0), ("shape", 4.0)], jacket(), &[(0, CENTRE, 0.4)]),
        Case { group: "lining", ..case("allInOne", &[("form", 1.0)], vec![bib()], &[&[(0, 0, 0.5)], &[(0, 2, 0.5)]]) },
        case("ribbing", &[("shorten", 1.0), ("corner", 5.0)], vec![front(), back()], &[&[(0, 4, 0.8), (1, 4, 0.8)]]),
        case("ribbing", &[("share", 88.0), ("height", 1.5), ("ends", 1.0)], vec![vee_neck(), back()], &[&[(0, 0, 0.5), (1, 0, 0.5)]]),
        case("ribbing", &[("share", 92.0), ("height", 4.5), ("ends", 2.0), ("twice", 0.0)], vec![front(), back()], &[&[(0, 0, 0.5), (1, 0, 0.5)]]),
        case("ribbing", &[("ends", 2.0), ("doubled", 0.0), ("height", 4.0)], vec![front(), back()], &[&[(0, 0, 0.5), (1, 0, 0.5)]]),
        case(
            "vent",
            &[("length", 15.0), ("width", 3.0), ("slant", 0.0), ("under", 1.0), ("mitre", 0.0), ("closed", 1.0), ("other", 1.0)],
            halves(),
            both,
        ),
        case("tab", &[("length", 4.0), ("width", 2.4), ("closing", 2.0), ("move", 6.0)], coat(), mid),
        case("loops", &[("width", 2.5), ("length", 9.0), ("centre", 0.0)], halves(), &[&[(0, 0, 0.3)], &[(1, 0, 0.3)]]),
        case("loops", &[("width", 1.5), ("centreForm", 1.0), ("eye", 3.0)], halves(), &[&[(0, 0, 0.3)], &[(1, 0, 0.3)]]),
        case("drill", &[("before", 3.0), ("within", 0.5)], vec![skirt()], &[&[(0, 4, 0.5)], &[]]),
        across(
            "pleatPocket",
            &[
                ("pleats", 1.0),
                ("fold", 2.0),
                ("pleat", 4.0),
                ("between", 4.0),
                ("width", 19.0),
                ("depth", 21.0),
                ("point", 0.0),
                ("shape", 3.0),
                ("flapDepth", 6.0),
                ("flapWider", 1.0),
            ],
        ),
    ]
}

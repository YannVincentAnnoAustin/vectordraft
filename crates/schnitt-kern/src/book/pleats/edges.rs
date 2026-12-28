//! Pleats at a fold or in a seam, the scissor pleat, and strips that are folded in at an edge.

use kurbo::{Affine, Point};

use super::super::clicks::seam_of;
use super::super::{Change, Drawn, Inner, Look, Part};
use super::common::{REACH, change, drawn, laid_length, say_cloth};
use super::{Ask, Field, Kind, NO_ROOM, Outcome, PLEATS, Pick, TUCKS, Unit, Work, depth, depth_end, stitched};
use crate::measure::{Seam, length, seam_line, seams};
use crate::pleats::{Mark, SeamPleatMeasures, Taper, at_fold, cross, edge_folds, seam_pleat};
use crate::shape::{Line, Piece};
use crate::split::split;

const UNDER: &[(&str, &str)] = &[("underlay", "Inverted Pleat with Underlay"), ("oneWay", "Pleat Laid to One Side")];

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |key, label, chapter, about, asks, fields| Kind { key, label, chapter, about, asks, fields };
    let cm = Field::cm;
    vec![
        kind(
            "centre",
            "Pleat on the Fold",
            PLEATS,
            "Half a pleat at the centre of a half piece that is cut on the fold.",
            vec![Ask::one(Pick::Seam, "Centre seam on the fold")],
            vec![
                Field::choice("way", "Kind of Pleat", &[("inverted", "Inverted Pleat"), ("box", "Box Pleat")]),
                depth(16.0),
                depth_end(16.0),
                stitched(0.0),
            ],
        ),
        kind(
            "seamPleat",
            "Walking or Slit Pleat in a Seam",
            PLEATS,
            "An extension in a seam from the hem up, with a piece behind for an inverted pleat.",
            vec![Ask { what: Pick::Seam, label: "Seam with the pleat, clicked near the hem", least: 1, most: 2 }],
            vec![
                Field::choice("way", "Kind of Pleat", UNDER),
                cm("opening", "Open Up From the Hem", 35.0, 5.0, 150.0),
                cm("top", "Extension at the Top", 7.0, 0.5, 20.0),
                cm("hem", "Extension at the Hem", 7.0, 0.5, 20.0),
                cm("slant", "Extension Runs Out Above the Opening", 6.0, 0.0, 30.0),
                cm("longer", "Underlay Longer at the Top", 1.0, 0.0, 5.0).with("way", 0),
            ],
        ),
        kind(
            "scissor",
            "Scissor Pleat",
            PLEATS,
            "Two pleat lines that cross, so that the folds cross over each other.",
            vec![
                Ask::one(Pick::Edge, "First line: start at the top"),
                Ask::one(Pick::Edge, "First line: end below"),
                Ask::one(Pick::Edge, "Second line: start at the top"),
                Ask::one(Pick::Edge, "Second line: end below"),
            ],
            vec![cm("depth", "Depth at the Top", 9.0, 0.5, 30.0), cm("depthEnd", "Depth at the Bottom", 0.0, 0.0, 30.0)],
        ),
        kind(
            "folds",
            "Folded Strips at an Edge",
            TUCKS,
            "Strips beyond a straight edge that are folded over and over, as for a hidden button band.",
            vec![Ask::one(Pick::Seam, "Straight edge")],
            vec![
                Field::count("count", "Number of Strips", 4.0, 1.0, 8.0),
                cm("width", "Width of the Outer Strips", 3.0, 0.5, 15.0),
                cm("less", "Inner Strips Narrower by", 0.3, 0.0, 2.0),
                Field::choice("first", "First and Last Strip", &[("same", "Both the Outer Width"), ("alike", "All Strips Alike")]),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Result<Outcome, String> {
    match w.kind.key {
        "centre" => centre(w),
        "seamPleat" => in_seam(w),
        "scissor" => scissor(w),
        _ => folds(w),
    }
}

fn centre(w: &Work<'_>) -> Result<Outcome, String> {
    let (t, given, seam) = w.seam(0).ok_or(NO_ROOM)?;
    let on_top = w.on("way");
    let depth = [w.get("depth"), w.get("depthEnd")];
    if depth == [0.0; 2] {
        return Err("Give the pleat a depth".into());
    }
    let mut made = at_fold(&given.piece, t.seam, on_top, depth, [Taper::default(); 2]).map_err(|e| e.to_string())?;
    let cm = w.get("stitched");
    if cm > 0.0 {
        // Along the pleat's own line, which is seen of an inverted pleat and hidden in a box pleat.
        let own = if on_top { Mark::Hidden } else { Mark::Fold };
        for l in &mut made.pleats {
            let stitched: Vec<_> = l.marks.iter().filter(|(m, _)| *m == own).filter_map(|(_, l)| Some((Mark::Stitch, up_to(l, cm)?))).collect();
            l.marks.extend(stitched);
        }
    }
    let mut out = Outcome { changes: vec![change(t.piece, &made)], ..Outcome::default() };
    let outline = &given.piece.outline;
    let all = seams(outline);
    let beside = |end: Point| all.iter().find(|s| s.from != seam.from && (s.start.distance(end) < 1e-6 || s.end.distance(end) < 1e-6)).copied();
    let labels = [["Edge at the top, before", "Edge at the top, pleat laid"], ["Edge at the bottom, before", "Edge at the bottom, pleat laid"]];
    let mut ends = [seam.start, seam.end];
    ends.sort_by(|a, b| a.y.total_cmp(&b.y));
    for (end, [before, after]) in ends.into_iter().zip(labels) {
        if let Some(s) = beside(end) {
            out.say(before, s.length, Unit::Cm);
            out.say(after, laid_length(outline, &s, &made.outline, &made.from, &made.pleats), Unit::Cm);
        }
    }
    say_cloth(&mut out, &made.pleats);
    out.notes.push("The new centre edge lies on the fold of the cloth");
    Ok(out)
}

/// The first `cm` of a line of straight stretches.
fn up_to(line: &Line, cm: f64) -> Option<Line> {
    let mut left = cm;
    let mut out = vec![line.nodes.first()?.p];
    for pair in line.nodes.windows(2) {
        let &[a, b] = pair else { continue };
        let long = a.p.distance(b.p);
        if left <= long {
            out.push(a.p.lerp(b.p, left / long.max(1e-9)));
            break;
        }
        out.push(b.p);
        left -= long;
    }
    Some(Line::polyline(out))
}

/// Is the hem at the end of `seam`? It is at the end that was clicked; in the middle, at the lower one.
fn hem_at_end(seam: &Seam, at: Point) -> bool {
    let (a, b) = (at.distance(seam.start), at.distance(seam.end));
    if (a - b).abs() < 0.2 * seam.length { seam.end.y >= seam.start.y } else { b < a }
}

fn in_seam(w: &Work<'_>) -> Result<Outcome, String> {
    let measures =
        SeamPleatMeasures { opening: w.get("opening"), top: w.get("top"), hem: w.get("hem"), slant: w.get("slant"), longer: w.get("longer") };
    let underlay = !w.on("way");
    let mut out = Outcome::default();
    let mut behind: Option<Line> = None;
    let taken = w.all(0);
    if let [a, b] = taken
        && a.piece == b.piece
    {
        return Err("Click the seam once on each of the two pieces".into());
    }
    for (k, t) in taken.iter().enumerate() {
        let given = w.input.pieces.get(t.piece).ok_or(NO_ROOM)?;
        let seam = seam_of(t, given).ok_or(NO_ROOM)?;
        let made = seam_pleat(&given.piece, t.seam, hem_at_end(&seam, t.at), &measures).map_err(|e| e.to_string())?;
        let lines = vec![
            Drawn { line: made.fold.clone(), name: "Faltenbruch", look: Look::Fold },
            Drawn { line: made.stitch.clone(), name: "Steppnaht", look: Look::Plain },
        ];
        let notches = made.fold.nodes.first().map(|n| n.p).into_iter().collect();
        let segments = made.from.iter().map(|s| Some(*s)).collect();
        out.changes.push(Change { piece: t.piece, outline: Some(made.outline), segments, lines, notches, ..Change::default() });
        let label = if k == 0 { "Seam of the first piece" } else { "Seam of the second piece" };
        out.say(label, seam.length, Unit::Cm);
        out.say("Outer edge of the extension", made.side, Unit::Cm);
        behind.get_or_insert(made.underlay);
    }
    if underlay {
        if let Some(line) = behind {
            // Above the piece, where it can be seen.
            let part = Part::new("Faltendeckblatt", line).upright();
            out.parts.push(part);
        }
        out.notes.push("Sew the underlay to the outer edges of both extensions");
    } else {
        out.notes.push("Sew the two extensions together and press them to one side");
    }
    let long: Vec<f64> = w.lengths(0);
    if let [a, b] = long.as_slice()
        && (a - b).abs() > 0.1
    {
        out.notes.push("The two seams are not equally long");
    }
    Ok(out)
}

fn scissor(w: &Work<'_>) -> Result<Outcome, String> {
    let at = |i: usize| w.taken(i).map(|(t, g)| (t.piece, t.at, g)).ok_or(NO_ROOM);
    let (piece, a, given) = at(0)?;
    let rest = [at(1)?, at(2)?, at(3)?];
    if rest.iter().any(|(p, ..)| *p != piece) {
        return Err("All clicks must be on the same piece".into());
    }
    let [b, c, d] = rest.map(|(_, p, _)| p);
    let depth = [w.get("depth"), w.get("depthEnd")];
    let made = cross(&given.piece, [(a, b), (c, d)], depth, REACH).map_err(|e| e.to_string())?;
    let mut moved = vec![];
    // The part beyond each line, away from the other one.
    for (line, other, by) in [((c, d), a, made.moves[0]), ((a, b), c, made.moves[2])] {
        let cut = Line::polyline([line.0, line.1]);
        let whole = Piece { outline: given.piece.outline.clone(), inner: vec![] };
        let halves = split(&whole, &cut, REACH).ok();
        let away = halves.into_iter().flatten().find(|h| !crate::shape::inside(&h.piece.outline.to_path(), other));
        if let Some(half) = away.filter(|_| by != Affine::IDENTITY) {
            moved.push((half.piece.outline.turned(by), by));
        }
    }
    let inner = made.inner.iter().map(|i| Inner { line: i.line.clone(), from: i.from, divided: i.divided }).collect();
    let change = Change {
        piece,
        outline: Some(made.outline.clone()),
        segments: made.from.iter().map(|s| Some(*s)).collect(),
        inner: Some(inner),
        moved,
        lines: drawn(made.pleats.iter().flat_map(|l| &l.marks), made.pleats.iter().flat_map(|l| &l.arrows)),
        notches: made.pleats.iter().flat_map(|l| l.notches.iter().copied()).collect(),
    };
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("Edge of the piece before", length(&given.piece.outline), Unit::Cm);
    out.say("Cloth added at the top", made.width, Unit::Cm);
    out.say("Depth of each pleat at the top", made.pleats[0].width[0], Unit::Cm);
    out.say("From the top to where the lines cross", made.crossing.distance(a), Unit::Cm);
    out.notes.push("Lay the second pleat first and then the first one over it, and cut the edge folded");
    Ok(out)
}

fn folds(w: &Work<'_>) -> Result<Outcome, String> {
    let (t, given, seam) = w.seam(0).ok_or(NO_ROOM)?;
    let count = w.count("count");
    let width = w.get("width");
    let less = if w.on("first") { 0.0 } else { w.get("less") };
    let widths: Vec<f64> = (0..count).map(|i| if i == 0 || i + 1 == count { width } else { width - less }).collect();
    if widths.iter().any(|w| *w <= 0.0) {
        return Err("The inner strips have no width left".into());
    }
    let made = edge_folds(&given.piece, t.seam, &widths).map_err(|e| e.to_string())?;
    let lines = made.folds.iter().map(|l| Drawn { line: l.clone(), name: "Umbruch", look: Look::Fold }).collect();
    let notches = made.folds.iter().flat_map(|l| l.nodes.iter().map(|n| n.p)).collect();
    let segments = made.from.iter().map(|s| Some(*s)).collect();
    let change = Change { piece: t.piece, outline: Some(made.outline), segments, lines, notches, ..Change::default() };
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("Straight edge before", length(&seam_line(&given.piece.outline, &seam)), Unit::Cm);
    out.say("Width added at this edge", widths.iter().sum(), Unit::Cm);
    out.say("Finished width of the folded band", widths.iter().copied().fold(0.0, f64::max), Unit::Cm);
    out.notes.push("Fold the strips one after the other along the lines");
    Ok(out)
}

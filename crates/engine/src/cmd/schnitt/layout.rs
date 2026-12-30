//! Laying pieces out: copies of the pieces, close together on artboards of the paper's size, ready
//! to be printed or plotted at full size. The pieces themselves stay where they are. What lies on
//! the sheets is marked as [`Laid`], so that laying out again can take the place of it.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use craft_geom::{Affine, Anchor, PathData, Point, Rect, SubPath, Vec2};
use schnitt_kern::Line;
use schnitt_kern::allowance::crosses_itself;
use schnitt_kern::lay::{Layout, Sheet, Turns, free_spots, lay_out};
use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Artboard, Document, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::bridge::{self, Laid, PT_PER_CM};
use vectorcraft_tools::schnitt::steps;

use super::super::create::new_type_style;
use super::super::edit::copy_above;
use super::super::layer::remove_artboards;
use super::super::panelcmds::beside_artboards;
use super::super::typecmd::refresh_bounds;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, str_param, switch_or};
use super::parts::active_artboard;
use super::{HAIR, black, finished};
use crate::{EngineError, Result, Session};

const COMMAND: &str = "schnitt.layout";
/// How the names of the artboards made here begin.
const NAME: &str = "Auslegen";
/// The space between two artboards (pt).
const BESIDE: f64 = 20.0;
/// The mark to measure the print with: a square, or where that has no room a line with two ticks (cm).
const CHECKS: [Vec2; 2] = [Vec2::new(10.0, 10.0), Vec2::new(10.0, 1.2)];
const CHECK_NAME: &str = "Prüfmaß 10 cm";
/// What stands in the square, what at the line, and the size of the type (pt).
const CHECK_TEXTS: [&str; 2] = ["10 × 10 cm", "10 cm"];
const CHECK_TYPE: f64 = 18.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.layout",
            "Lay Out Pieces",
            [],
            None,
            "{sheet?: \"A0\" (default)|\"A1\"|\"A2\"|\"A3\", landscape?: false (that sheet on its long side), width?: cm (instead of a sheet), length?: cm (with width; without it the sheet is as long as the pieces need, as on a roll), margin?: cm=1, gap?: cm=0.5, turns?: \"quarter\" (default, on paper)|\"half\"|\"never\" (for cloth: each piece is turned so that its grain line runs along the length), check?: false (on each sheet a square of 10 × 10 cm to measure the print with, or a line of 10 cm where a square has no room), add?: false (true keeps the sheets laid out before; otherwise these take their place), step?: the index of a step's artboard (only its pieces, also when some are selected)} copies the selected pieces, or every piece of the active artboard (in a pattern kept in steps: the newest state of every piece, whatever step it is in; hidden steps do not count), onto new artboards of that size right of all others, close together and never on each other. On a sheet laid out before, its pieces are taken anew from where they were copied. A piece takes up its cutting line, or its outline when it has none. The pieces themselves stay where they are → {artboards: [{index, name, width, length: cm}], pieces: how many were laid out, tooLarge: [the outlines of those that fit on no sheet], tooLargeNames, elsewhere: [{name, artboard}] (finished pieces on other artboards that no sheet has a copy of; left out), without_allowance: [names] (chosen pieces that have no seam allowance; laid out anyway), warning?, elsewhere: [{name, artboard}] of finished pieces on other pages that are on no sheet, without_allowance: names of pieces laid out without seam allowance, crossed: names of pieces whose outline crosses itself, notices: all three in words}",
            has_doc,
            layout
        ),
        cmd!(
            query "schnitt.sheets",
            "Sheets Laid Out",
            [],
            None,
            "{step?: as schnitt.layout takes it (for elsewhere, without_allowance and crossed)} the artboards that schnitt.layout made and that still hold what it laid out → {artboards: [{index, name, width, length: cm}], range: their numbers as document.exportPdf and print.setup take them (\"3-4\"; empty without any), pieces: how many lie on them, elsewhere, without_allowance and crossed: as schnitt.layout gives them for the pieces now, before laying out}",
            has_doc,
            sheets
        ),
    ]
}

fn sheet(p: &Value) -> Result<(Sheet, String)> {
    let cm = |key: &str, default: f64| number_or(p, key, default, COMMAND);
    let (margin, gap) = (cm("margin", 1.0)?, cm("gap", 0.5)?);
    let landscape = switch_or(p, "landscape", false, COMMAND)?;
    if p.get("width").is_some_and(|v| !v.is_null()) {
        let length = if p.get("length").is_some_and(|v| !v.is_null()) { Some(cm("length", 0.0)?) } else { None };
        return Ok((Sheet { width: cm("width", 0.0)?, length, margin, gap }, String::new()));
    }
    let (width, length, name) = match str_param(p, "sheet").unwrap_or("A0") {
        "A0" => (84.1, 118.9, "A0"),
        "A1" => (59.4, 84.1, "A1"),
        "A2" => (42.0, 59.4, "A2"),
        "A3" => (29.7, 42.0, "A3"),
        _ => return Err(bad(COMMAND, "`sheet` must be \"A0\", \"A1\", \"A2\" or \"A3\"")),
    };
    Ok(if landscape {
        (Sheet { width: length, length: Some(width), margin, gap }, format!("{name} quer"))
    } else {
        (Sheet { width, length: Some(length), margin, gap }, name.to_owned())
    })
}

/// Add an artboard and return its index.
pub(super) fn add_artboard(d: &mut Document, name: String, rect: Rect) -> usize {
    let id = d.next_artboard_id();
    d.artboards.push(Artboard {
        id,
        name,
        rect,
        locked: false,
        show_center_mark: false,
        show_cross_hairs: false,
        show_video_safe_areas: false,
        video_ruler_pixel_aspect_ratio: 1.0,
        color: None,
        guide_label: None,
        role: Default::default(),
    });
    d.artboards.len() - 1
}

/// Let the artboard `index` be a sheet of paper, not a step of the pattern.
pub(super) fn sheet_of_paper(d: &mut Document, index: usize) {
    if let Some(board) = d.artboards.get_mut(index) {
        board.role = vectorcraft_doc::BoardRole::Sheet;
    }
}

/// What earlier layouts put on their sheets.
#[derive(Default)]
struct Earlier {
    /// The indices of the sheets' artboards, in order.
    boards: Vec<usize>,
    /// What lies on them, with what each was copied from.
    laid: Vec<(NodeId, Laid)>,
}

fn earlier(d: &Document) -> Earlier {
    let mut all = vec![];
    d.walk(|n| {
        if let (Some(laid), Some(b)) = (Laid::of(n), n.geometric_bounds()) {
            all.push((n.id, laid, b.center()));
        }
    });
    // A copy of a sheet, such as a new step, is the user's own: it lies elsewhere.
    let on = |a: &Artboard, p: Point| a.rect.contains(p);
    let is_sheet = |a: &Artboard| all.iter().any(|(_, laid, p)| laid.sheet == a.id && on(a, *p));
    let boards: Vec<usize> = d.artboards.iter().enumerate().filter(|(_, a)| is_sheet(a)).map(|(i, _)| i).collect();
    let rects: Vec<Rect> = boards.iter().filter_map(|i| d.artboards.get(*i)).map(|a| a.rect).collect();
    let laid = all.into_iter().filter(|(_, _, p)| rects.iter().any(|r| r.contains(*p))).map(|(id, laid, _)| (id, laid)).collect();
    Earlier { boards, laid }
}

/// The artboards that hold what was laid out, by their indices.
pub(super) fn sheet_boards(d: &Document) -> Vec<usize> {
    earlier(d).boards
}

/// A piece to lay out.
struct Piece {
    /// The group it is; or every path and object of it, when it is alone or shares its group.
    roots: Vec<NodeId>,
    outline: NodeId,
    name: Option<String>,
    /// What it takes up (cm), turned upright.
    edge: Line,
    /// The turn that lays its grain line along the sheet's length.
    upright: Affine,
}

/// The turn that brings the grain line of a piece upright, the shorter way round.
fn upright(d: &Document, found: &bridge::Found) -> Affine {
    let grain = found.others.iter().filter_map(|(id, _)| d.node(*id)).find(|n| bridge::is_grain(n));
    // Its two tips are the second and the fifth of its points.
    let tips = grain.and_then(|n| n.path_data()).and_then(|p| p.subpaths.first()).and_then(|sp| Some((sp.anchors.get(1)?.p, sp.anchors.get(4)?.p)));
    let Some(along) = tips.map(|(a, b)| b - a).filter(|v| v.hypot() > 1e-6) else { return Affine::IDENTITY };
    let turn = std::f64::consts::FRAC_PI_2 - along.atan2();
    Affine::rotate(turn - (turn / std::f64::consts::PI).round() * std::f64::consts::PI)
}

/// The outlines to lay out, and the artboard they were taken from when it is all of its pieces: the
/// selected ones, or those of the active artboard. In a pattern kept in steps: those of `step`, or the selected
/// ones, or the newest state of every piece. Sheets laid out before stand for the pieces that
/// were copied onto them. With `all`, what is selected does not count.
fn chosen(s: &Session, before: &Earlier, all: bool, step: Option<usize>) -> Result<(Vec<NodeId>, Option<u32>)> {
    let st = s.doc()?;
    let d = &st.doc;
    let laid: HashMap<NodeId, Laid> = before.laid.iter().copied().collect();
    let copy_of = |outline: NodeId| [Some(outline), Some(root_of(d, outline))].into_iter().flatten().find_map(|id| laid.get(&id));
    let (copies, own): (Vec<NodeId>, Vec<NodeId>) = bridge::outlines(d, st.isolation).into_iter().partition(|id| copy_of(*id).is_some());
    if let Some(index) = step {
        return Ok((finished::of_step(d, st.isolation, index), None));
    }
    let selected: Vec<NodeId> = own.iter().copied().filter(|id| [*id, root_of(d, *id)].iter().any(|id| st.selection.contains(*id))).collect();
    if !selected.is_empty() && !all {
        return Ok((selected, None));
    }
    if finished::in_steps(d) {
        // Once the pieces are gone, their copies are all there is.
        let gone = own.iter().all(|id| steps::is_aside(d, *id));
        return Ok((if gone { copies } else { finished::newest(d, st.isolation) }, None));
    }
    let centre = |outline: NodeId| d.node(outline).and_then(|n| n.geometric_bounds()).map(|b| b.center());
    let on = |board: &Artboard| own.iter().copied().filter(|id| centre(*id).is_none_or(|c| board.rect.contains(c))).collect::<Vec<_>>();
    let active = active_artboard(st);
    if !before.boards.contains(&active) {
        let board = d.artboards.get(active);
        return Ok(board.map_or((own.clone(), None), |b| (on(b), Some(b.id))));
    }
    let boards = d.artboards.iter().filter(|a| before.laid.iter().any(|(_, l)| l.from == Some(a.id)));
    if let Some((board, all)) = boards.map(|a| (a.id, on(a))).find(|(_, all)| !all.is_empty()) {
        return Ok((all, Some(board)));
    }
    let mut sources: Vec<NodeId> = before.laid.iter().filter_map(|(_, l)| l.piece).filter(|id| own.contains(id)).collect();
    sources.sort_unstable();
    sources.dedup();
    // The pieces are gone: their copies are all there is.
    Ok((if sources.is_empty() { copies } else { sources }, None))
}

fn pieces(d: &Document, chosen: &[NodeId], along_grain: bool) -> Vec<Piece> {
    let piece = |outline: &NodeId| {
        let outline = *outline;
        let found = bridge::piece_of(d, outline)?;
        let cutting = found.cutting.and_then(|id| d.node(id)).and_then(bridge::first_line);
        let upright = if along_grain { upright(d, &found) } else { Affine::IDENTITY };
        let edge = cutting.unwrap_or_else(|| found.piece.outline.clone()).turned(upright);
        let roots = bridge::group_of(d, outline).filter(|g| *g == root_of(d, outline)).map_or_else(
            || {
                let mut all: Vec<NodeId> =
                    found.lines.iter().map(|(id, _)| *id).chain(found.others.iter().map(|(id, _)| *id)).chain(found.cutting).collect();
                all.push(outline);
                all.sort_unstable();
                all.dedup();
                all
            },
            |group| vec![group],
        );
        let name = name_of_piece(d, outline, &found);
        Some(Piece { roots, outline, name, edge, upright })
    };
    chosen.iter().filter_map(piece).collect()
}

/// What the piece with outline `id` takes up (cm), its grain line along the length.
pub(super) fn upright_edge(d: &Document, id: NodeId) -> Option<Line> {
    pieces(d, &[id], true).pop().map(|p| p.edge)
}

/// The group that is the piece with outline `id`, or the path itself.
fn root_of(d: &Document, id: NodeId) -> NodeId {
    d.parent_of(id).filter(|p| d.node(*p).is_some_and(|n| matches!(n.kind, NodeKind::Group { clip: false, .. }))).unwrap_or(id)
}

/// The name of a piece: the one it was given, or else the text of its label. None when it has neither.
pub(super) fn name_of_piece(d: &Document, outline: NodeId, found: &bridge::Found) -> Option<String> {
    let label = || Some(vectorcraft_tools::schnitt::label::Label::of(d.node(bridge::label_of(d, found)?)?).name).filter(|n| !n.is_empty());
    bridge::name_of(d, outline).map(str::to_owned).or_else(label)
}

/// The name a piece has in a notice when it has none.
pub(super) const UNNAMED: &str = "Schnittteil";

/// What a layout would leave as it is or lay out without seam allowance. Only the names count: a
/// piece without a name never matches a copy, so it is always reported.
#[derive(Default)]
struct Notes {
    /// The finished pieces on other artboards that no sheet has a copy of, with the artboard they lie on.
    elsewhere: Vec<(String, String)>,
    /// The chosen pieces that have no seam allowance at all.
    without: Vec<String>,
    /// The chosen pieces whose outline crosses itself.
    crossed: Vec<String>,
    /// The pattern is kept in steps: `elsewhere` are the newest states that are not chosen, with their steps.
    by_step: bool,
}

/// The names of the pieces on the sheets, `laid` being what lies on them.
fn laid_names(d: &Document, laid: &[(NodeId, Laid)]) -> Vec<String> {
    laid.iter()
        .filter_map(|(copy, l)| match l.piece {
            Some(source) => bridge::piece_of(d, source).and_then(|f| name_of_piece(d, source, &f)),
            None => d.node(*copy).and_then(|n| n.name.as_deref()).map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned),
        })
        .collect()
}

/// The notes for laying out `chosen`, with `kept` the names of the pieces that will be on the
/// sheets besides them. A piece on a sheet is a copy, never a finished piece on another page.
fn notes(d: &Document, isolation: Option<NodeId>, before: &Earlier, chosen: &[NodeId], kept: &[String]) -> Notes {
    let page = |outline: NodeId| {
        let at = d.node(outline)?.geometric_bounds()?.center();
        d.artboards.iter().position(|a| a.rect.contains(at))
    };
    // The pages that the chosen pieces lie on: what is on them is chosen with them, or left on purpose.
    let taken: Vec<usize> = chosen.iter().filter_map(|c| page(*c)).collect();
    let mut elsewhere = vec![];
    let by_step = finished::in_steps(d);
    // With steps, an old state is no piece that is missing.
    let all = if by_step { finished::every_newest(d) } else { bridge::outlines(d, isolation) };
    for outline in all {
        let at = if by_step { steps::board_of_part(d, outline) } else { page(outline) };
        let Some(at) = at else { continue };
        if chosen.contains(&outline) || !by_step && (before.boards.contains(&at) || taken.contains(&at)) {
            continue;
        }
        let Some(found) = bridge::piece_of(d, outline) else { continue };
        let name = name_of_piece(d, outline, &found);
        if name.as_ref().is_some_and(|n| kept.contains(n)) {
            continue;
        }
        let board = d.artboards.get(at).map_or_else(String::new, |a| a.name.clone());
        elsewhere.push((name.unwrap_or_else(|| UNNAMED.into()), board));
    }
    let without = chosen
        .iter()
        .filter_map(|c| {
            let found = bridge::piece_of(d, *c)?;
            // Widths of 0 on every side are a choice of the user; only a piece that was never given any is listed.
            (found.given.is_none()).then(|| name_of_piece(d, *c, &found).unwrap_or_else(|| UNNAMED.into()))
        })
        .collect();
    let crosses = |c: &&NodeId| {
        let doubled = d.node(**c).is_some_and(|n| !bridge::doubled(n).is_empty());
        doubled || bridge::piece_of(d, **c).is_some_and(|f| crosses_itself(&f.piece.outline))
    };
    let crossed =
        chosen.iter().filter(crosses).filter_map(|c| Some(name_of_piece(d, *c, &bridge::piece_of(d, *c)?).unwrap_or_else(|| UNNAMED.into())));
    Notes { elsewhere, without, crossed: crossed.collect(), by_step }
}

/// The outlines of the pieces to export, chosen as for a layout, and those left out on other artboards,
/// as "name (artboard)". Of selected pieces or those of a chosen step nothing is left out.
pub(super) fn to_export(s: &Session, all: bool, step: Option<usize>) -> Result<(Vec<NodeId>, Vec<String>)> {
    let st = s.doc()?;
    let before = earlier(&st.doc);
    let (chosen, from) = chosen(s, &before, all, step)?;
    if from.is_none() {
        return Ok((chosen, vec![]));
    }
    let kept: Vec<String> = chosen.iter().filter_map(|c| name_of_piece(&st.doc, *c, &bridge::piece_of(&st.doc, *c)?)).collect();
    let left = notes(&st.doc, st.isolation, &before, &chosen, &kept).elsewhere;
    Ok((chosen, left.into_iter().map(|(name, board)| format!("{name} ({board})")).collect()))
}

/// The notes in words, English as a `warning` is. They are kept apart from it: nothing went wrong.
fn notice(n: &Notes) -> Vec<String> {
    let mut out = vec![];
    if !n.elsewhere.is_empty() {
        let names: Vec<String> = n.elsewhere.iter().map(|(name, board)| format!("{name} ({board})")).collect();
        let text = if n.by_step && names.len() == 1 {
            format!("1 other piece is not laid out: {}", names[0])
        } else if n.by_step {
            format!("{} other pieces are not laid out: {}", names.len(), names.join(", "))
        } else if names.len() == 1 {
            format!("1 piece on another page is not laid out: {}", names[0])
        } else {
            format!("{} pieces on other pages are not laid out: {}", names.len(), names.join(", "))
        };
        out.push(text);
    }
    if !n.without.is_empty() {
        out.push(format!("Without seam allowance: {}", n.without.join(", ")));
    }
    if !n.crossed.is_empty() {
        out.push(format!("The outline crosses itself, correct it before you cut: {}", n.crossed.join(", ")));
    }
    out
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    let (sheet, size) = sheet(p)?;
    let turns = match str_param(p, "turns").unwrap_or("quarter") {
        "quarter" => Turns::Quarter,
        "half" => Turns::Half,
        "never" => Turns::Never,
        _ => return Err(bad(COMMAND, "`turns` must be \"quarter\", \"half\" or \"never\"")),
    };
    let (check, add) = (switch_or(p, "check", false, COMMAND)?, switch_or(p, "add", false, COMMAND)?);
    let step = finished::chosen_step(&s.doc()?.doc, p, COMMAND)?;
    let mut before = earlier(&s.doc()?.doc);
    let (chosen, from) = chosen(s, &before, false, step)?;
    let pieces = pieces(&s.doc()?.doc, &chosen, turns != Turns::Quarter);
    if pieces.is_empty() {
        return Err(bad(COMMAND, "there is no pattern piece to lay out"));
    }
    // Without `add` the sheets laid out before go, and their copies with them.
    let mut kept = if add { laid_names(&s.doc()?.doc, &before.laid) } else { vec![] };
    kept.extend(pieces.iter().filter_map(|p| p.name.clone()));
    let isolation = s.doc()?.isolation;
    let notes = notes(&s.doc()?.doc, isolation, &before, &chosen, &kept);
    if add {
        before = Earlier::default();
    }
    let edges: Vec<(Line, Turns)> = pieces.iter().map(|p| (p.edge.clone(), turns)).collect();
    let mut laid = lay_out(&edges, &sheet).map_err(|e| bad(COMMAND, e.to_string()))?;
    let too_large: Vec<&Piece> = laid.too_large.iter().filter_map(|i| pieces.get(*i)).collect();
    if laid.placed.is_empty() {
        return Err(bad(COMMAND, "no piece fits on a sheet of this size"));
    }
    let spots = if check { free_spots(&edges, &mut laid, &sheet, &CHECKS) } else { vec![] };
    let checks: Vec<Vec<Node>> = spots
        .iter()
        .map(|spot| spot.map(|(kind, at)| check_mark(s, kind, at)).transpose())
        .map(|m| Ok(m?.unwrap_or_default()))
        .collect::<Result<_>>()?;
    let parent = s.doc()?.target_parent()?;
    let ids = s.edit("Lay Out Pieces", |d, sel| {
        // At least one artboard must stay while the old sheets go.
        let first = before.boards.len() < d.artboards.len();
        if first {
            remove_artboards(d, sel, &before.boards)?;
        }
        let boards = add_boards(d, &sheet, &laid, &size);
        boards.iter().for_each(|i| sheet_of_paper(d, *i));
        let ids: Vec<u32> = boards.iter().filter_map(|i| d.artboards.get(*i)).map(|a| a.id).collect();
        if !first {
            remove_artboards(d, sel, &before.boards)?;
        }
        place(d, &pieces, &laid, &ids, from)?;
        for (marks, id) in checks.into_iter().zip(&ids) {
            put_check(d, parent, marks, *id)?;
        }
        for (old, _) in &before.laid {
            // One may lie in another that went before it.
            if d.node(*old).is_some() {
                d.remove(*old)?;
            }
        }
        sel.clear();
        Ok(ids)
    })?;
    let d = &s.doc()?.doc;
    let boards = boards_json(d, |a| ids.contains(&a.id));
    if boards.is_empty() {
        return Err(EngineError::Other("no artboard was made".into()));
    }
    let names: Vec<&str> = too_large.iter().map(|p| p.name.as_deref().unwrap_or("Schnittteil")).collect();
    let outlines: Vec<u64> = too_large.iter().map(|p| p.outline.0).collect();
    let mut out = json!({ "artboards": boards, "pieces": laid.placed.len(), "tooLarge": outlines, "tooLargeNames": names });
    let mut warnings = vec![];
    if !names.is_empty() {
        warnings.push(format!("Too large for the sheet and left out: {}", names.join(", ")));
    } else if spots.iter().any(Option::is_none) {
        warnings.push("A sheet had no room for the check square".to_owned());
    }
    if !warnings.is_empty() {
        out["warning"] = json!(warnings.join(". "));
    }
    out["notices"] = json!(notice(&notes));
    out["elsewhere"] = elsewhere_json(&notes);
    out["without_allowance"] = json!(notes.without);
    out["crossed"] = json!(notes.crossed);
    out["byStep"] = json!(notes.by_step);
    Ok(out)
}

fn boards_json(d: &Document, on: impl Fn(&Artboard) -> bool) -> Vec<Value> {
    let one = |(i, a): (usize, &Artboard)| json!({ "index": i, "name": a.name, "width": a.rect.width() / PT_PER_CM, "length": a.rect.height() / PT_PER_CM });
    d.artboards.iter().enumerate().filter(|(_, a)| on(a)).map(one).collect()
}

/// Copy the pieces onto the sheets with these artboard ids.
fn place(d: &mut Document, pieces: &[Piece], laid: &Layout, boards: &[u32], from: Option<u32>) -> Result<()> {
    let mut by: HashMap<NodeId, (Affine, Laid)> = HashMap::new();
    let mut shared: BTreeMap<NodeId, (Option<String>, Laid)> = BTreeMap::new();
    let mut roots = vec![];
    for at in &laid.placed {
        let (Some(piece), Some(sheet)) = (pieces.get(at.piece), boards.get(at.sheet).copied()) else { continue };
        let Some(board) = d.artboards.iter().find(|a| a.id == sheet) else { continue };
        let on_sheet = Affine::scale(PT_PER_CM) * at.by * Affine::scale(1.0 / PT_PER_CM);
        let by_piece = Affine::translate(board.rect.origin().to_vec2()) * on_sheet * piece.upright;
        let note = Laid { sheet, from, piece: Some(piece.outline) };
        roots.extend(piece.roots.iter().copied());
        by.extend(piece.roots.iter().map(|id| (*id, (by_piece, note))));
        // The copy of a piece that shares its group gets one of its own.
        if piece.roots.len() > 1 {
            shared.insert(piece.outline, (piece.name.clone(), note));
        }
    }
    let grouped = |id: NodeId| shared.contains_key(&id);
    let mut copies: Vec<(NodeId, NodeId)> = vec![];
    copy_above(d, &roots, |_, n, copy| {
        if let Some((by, note)) = by.get(&n.id) {
            copy.transform(*by, Scaling::default());
            // A copy of a copy: what was noted on the first one is over.
            bridge::set_data(copy, bridge::LAID, None);
            apart(copy);
            if note.piece.is_some_and(grouped) { copies.push((note.piece.unwrap_or(n.id), copy.id)) } else { note.note(copy) }
        }
    })?;
    for (outline, (name, note)) in shared {
        let own: Vec<NodeId> = copies.iter().filter(|(o, _)| *o == outline).map(|(_, copy)| *copy).collect();
        group_copies(d, &own, name, note)?;
    }
    Ok(())
}

/// A copy on a sheet belongs to no step, has no newer state, and shows no former shape.
fn apart(copy: &mut Node) {
    finished::drop_former_shapes(copy);
    for key in [steps::STEP, steps::REPLACED] {
        if bridge::data(copy, key).is_some() {
            bridge::set_data(copy, key, None);
        }
    }
    if let NodeKind::Layer { children, .. } | NodeKind::Group { children, .. } = &mut copy.kind {
        children.iter_mut().for_each(|c| apart(Arc::make_mut(c)));
    }
}

/// Take the copies of one piece out of the group the pieces share, into one of their own.
fn group_copies(d: &mut Document, copies: &[NodeId], name: Option<String>, note: Laid) -> Result<()> {
    let mut order: Vec<(usize, NodeId)> = copies.iter().filter_map(|id| Some((d.position(*id)?.1, *id))).collect();
    order.sort_unstable();
    let Some((shared, _, _)) = copies.first().and_then(|id| d.position(*id)) else { return Ok(()) };
    let mut children = vec![];
    for (_, id) in order {
        children.push(d.remove(id)?);
    }
    let id = d.alloc_id();
    let mut group = Node::group(id, children);
    group.name = Some(name.unwrap_or_else(|| "Schnittteil".into()));
    note.note(&mut group);
    let is_group = shared.and_then(|p| d.node(p)).is_some_and(|n| matches!(n.kind, NodeKind::Group { .. }));
    let (parent, at) = match shared.filter(|_| is_group).and_then(|p| d.position(p)) {
        Some((parent, at, _)) => (parent, at + 1),
        None => (shared, usize::MAX),
    };
    d.insert(parent, at, group)?;
    Ok(())
}

/// The lines and the text of the check mark `kind` with its corner at `at` (cm) on a sheet. Their
/// numbers are given when they go in.
fn check_mark(s: &Session, kind: usize, at: Point) -> Result<Vec<Node>> {
    let size = CHECKS.get(kind).copied().unwrap_or(CHECKS[0]) * PT_PER_CM;
    let at = Point::new(at.x * PT_PER_CM, at.y * PT_PER_CM);
    let corner = |x: f64, y: f64| Anchor::corner(at + Vec2::new(x * size.x, y * size.y));
    let square = kind == 0;
    let path = if square {
        SubPath::new(vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], true)
    } else {
        let points = [(0.0, 0.5), (0.0, 1.0), (0.0, 0.75), (1.0, 0.75), (1.0, 0.5), (1.0, 1.0)];
        SubPath::new(points.map(|(x, y)| corner(x, y)).to_vec(), false)
    };
    let mut line = Node::path(NodeId(0), PathData::single(path), Appearance::basic(Paint::None, black(), HAIR));
    // A closed path would be taken for a piece.
    bridge::set_data(&mut line, bridge::INNER, Some("1".into()));
    line.name = Some(CHECK_NAME.into());
    let text = CHECK_TEXTS.get(kind).copied().unwrap_or_default();
    let mut object =
        TextObject::point(Point::ZERO, text, new_type_style(s, &json!({ "size": if square { CHECK_TYPE } else { 0.6 * CHECK_TYPE } }), COMMAND)?);
    object.system_layout = s.doc()?.doc.setup.system_layout;
    refresh_bounds(&mut object);
    let mut text = Node::new(NodeId(0), NodeKind::Text(Box::new(object)));
    text.appearance = Appearance::default().into();
    let middle = text.geometric_bounds().map_or(Point::ZERO, |b| b.center());
    let to = at + Vec2::new(0.5 * size.x, if square { 0.5 } else { 0.3 } * size.y);
    text.transform(Affine::translate(to - middle), Scaling::default());
    Ok(vec![line, text])
}

/// Put a check mark on the sheet whose artboard has this id.
fn put_check(d: &mut Document, parent: Option<NodeId>, marks: Vec<Node>, sheet: u32) -> Result<()> {
    let Some(origin) = d.artboards.iter().find(|a| a.id == sheet).map(|a| a.rect.origin()) else { return Ok(()) };
    if marks.is_empty() {
        return Ok(());
    }
    let children = marks.into_iter().map(|mut n| {
        n.id = d.alloc_id();
        Arc::new(n)
    });
    let children = children.collect();
    let mut group = Node::group(d.alloc_id(), children);
    group.name = Some(CHECK_NAME.into());
    group.transform(Affine::translate(origin.to_vec2()), Scaling::default());
    Laid { sheet, from: None, piece: None }.note(&mut group);
    d.insert(parent, usize::MAX, group)?;
    Ok(())
}

/// The finished pieces on other artboards, as `{name, artboard}`.
fn elsewhere_json(n: &Notes) -> Value {
    n.elsewhere.iter().map(|(name, artboard)| json!({ "name": name, "artboard": artboard })).collect()
}

fn sheets(s: &mut Session, p: &Value) -> Result<Value> {
    let step = finished::chosen_step(&s.doc()?.doc, p, "schnitt.sheets")?;
    let all = earlier(&s.doc()?.doc);
    // What a layout now would leave out: the pieces as they are, with the sheets laid out so far.
    let (chosen, _) = chosen(s, &all, false, step)?;
    let st = s.doc()?;
    let kept = laid_names(&st.doc, &all.laid);
    let notes = notes(&st.doc, st.isolation, &all, &chosen, &kept);
    let d = &st.doc;
    let ids: Vec<u32> = all.boards.iter().filter_map(|i| d.artboards.get(*i)).map(|a| a.id).collect();
    let mut range: Vec<(usize, usize)> = vec![];
    for i in all.boards.iter().map(|i| i + 1) {
        match range.last_mut() {
            Some((_, last)) if *last + 1 == i => *last = i,
            _ => range.push((i, i)),
        }
    }
    let written = |(a, b): &(usize, usize)| if a == b { a.to_string() } else { format!("{a}-{b}") };
    let range: Vec<String> = range.iter().map(written).collect();
    let pieces = all.laid.iter().filter(|(_, l)| l.piece.is_some()).count();
    Ok(json!({
        "artboards": boards_json(d, |a| ids.contains(&a.id)),
        "range": range.join(", "),
        "pieces": pieces,
        "elsewhere": elsewhere_json(&notes),
        "without_allowance": notes.without,
        "crossed": notes.crossed,
        "byStep": notes.by_step,
    }))
}

/// An artboard for each sheet, side by side right of all others.
fn add_boards(d: &mut Document, sheet: &Sheet, laid: &Layout, size: &str) -> Vec<usize> {
    let top = d.artboards.first().map_or(0.0, |a| a.rect.y0);
    let mut out = vec![];
    for length in &laid.lengths {
        // The name of a step reaches beyond it.
        let beside = if steps::steps(d).next().is_some() { super::steps::BETWEEN * PT_PER_CM } else { BESIDE };
        let right = beside_artboards(d, Rect::ZERO).x + if out.is_empty() { beside } else { 0.0 };
        let rect = Rect::from_origin_size((right, top), (sheet.width * PT_PER_CM, length * PT_PER_CM));
        let taken = |name: &str| d.artboards.iter().any(|a| a.name == name);
        let of = if size.is_empty() { String::new() } else { format!(" {size}") };
        let name = (1..).map(|n| format!("{NAME}{of} {n}")).find(|name| !taken(name)).unwrap_or_default();
        out.push(add_artboard(d, name, rect));
    }
    out
}

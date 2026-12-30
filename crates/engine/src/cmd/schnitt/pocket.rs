//! Building blocks: pockets.

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, PathData, Point};
use schnitt_kern::Line;
use schnitt_kern::pocket::{Made, Part, STANDS_OUT, Tick, What, pocket};
use serde_json::{Value, json};
use std::sync::Arc;
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Document, Node, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, subpath_of};

use super::super::{CommandSpec, bad, cmd, has_doc};
use super::room::{Room, settle, show, skin};
use super::{HAIR, add_node, allowance, black, marks, piece};
use crate::{Result, Session};

mod corner;
mod params;

const COMMAND: &str = "schnitt.pocket";
/// The space between the piece and what is drawn beside it (cm).
const GAP: f64 = 3.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.pocket",
        "Pocket",
        [],
        None,
        "{id: the outline of a pattern piece, kind?: \"welt\" (two narrow welts; the default)|\"singleWelt\" (one broad welt)|\"flap\"|\"slant\" (a straight opening at the front, from the waist to the side seam)|\"trousers\" (the same with a bag up to the centre front)|\"round\"|\"square\"|\"jeans\" (round, with a coin pocket)|\"patch\" (sewn on top)|\"inSeam\", start?: [x, y] pt (welt, singleWelt, flap and patch: where the opening begins; an opening at the front: where it begins on the waist), along?: [x, y] (welt, singleWelt, flap and patch: which way it runs), corner?: [x, y] pt (an opening at the front: the corner between waist and side seam, instead of start and end), end?: [x, y] pt (an opening at the front: where it ends on the side seam; the measures waist and side are then what start and end give, unless they are typed), seam?: its number in schnitt.measure's `seams` (from 0; inSeam only), length? (of the opening; this and the measures that follow in cm, each with what is usual for the kind), welt? (how wide a welt shows), depth? (of the bag; at the front from the waist), beyond? (how far bag and strip reach past the opening), strip? (the width a welt is cut), flapHeight? (at its sides), point? (how far flap or patch pocket come down farther in the middle, 0 for a straight edge), rounding? (of the lower corners of flap and patch pocket), waist? | side? (how far from the corner the opening begins and ends), curve? (percent: 0 is straight, 55 a quarter of an ellipse), drop? (how far a square opening goes down), past? (how far the bag goes past the opening at the waist), below? (and below it at the side seam), centre? (how far the bag goes down the centre front), fromCentre? (how far the small bag stays off it), turnInWidth?, facingWidth?, clothWidth? (how far the cloth on the large bag reaches in behind the opening), coinWidth?, coinHeight?, coinDown?, coinSide? (the coin pocket, and how far it is below the waist and off the side seam), bottom?, height? (of a patch pocket), top? (inSeam: from the seam's upper end to the opening), wide? (inSeam: how far the bag reaches into the piece), bag?: bool (this and the parts that follow: whether it is cut), strips?, weltPiece?, doubled? (the broad welt is cut double, with a fold), flap?, upright? (the ends of a slanted welt or flap run with the grain), flip? (the bag on the other side), smallBag?, largeBag?, turnIn?, facing?, cloth?, coin?, pieces?=true (what is cut lies beside the piece as well; a measure or part the kind doesn't have is an error)} draws a pocket. An opening at the front takes the corner off the piece; it lies on the large bag. A dart in the bag is closed there. All pieces are free afterwards → {ids: [the lines on the piece, then the groups of the pieces beside], pieces: [{id, outline, name}], opening?: cm (its edge at the front or in the seam), bounds?: [x0, y0, x1, y1] pt around all of them when there are new pieces or the piece had to move, warning?}",
        has_doc,
        run
    )]
}

/// A path through `lines` in the document's own black, `width` pt wide.
pub(super) fn drawn(d: &mut Document, lines: &[Line], name: &str, width: f64) -> Node {
    let id = d.alloc_id();
    let path = PathData::new(lines.iter().map(subpath_of).collect());
    let mut n = Node::path(id, path, Appearance::basic(Paint::None, black(), width));
    bridge::note_points(&mut n);
    n.name = Some(name.into());
    n
}

/// How a line or piece is called in the document.
fn name(what: What) -> &'static str {
    match what {
        What::Welts => "Paspeltasche",
        What::SingleWelt => "Leiste",
        What::Flap => "Klappe",
        What::Patch => "Aufgesetzte Tasche",
        What::Bag => "Taschenbeutel",
        What::SmallBag => "Kleiner Taschenbeutel",
        What::LargeBag => "Großer Taschenbeutel",
        What::FrontBag => "Taschenbeutel vorne",
        What::BackBag => "Taschenbeutel hinten",
        What::Strip => "Paspelstreifen",
        What::Facing => "Eingriffbeleg",
        What::Cloth => "Stoffbeleg",
        What::Coin => "Münztasche",
        What::Fold => "Umbruch",
        What::Opening => "Eingriff",
        What::SewnOn => "Ansatzlinie",
    }
}

/// `lines` as a path on a piece: a closed one is no piece of its own.
fn on_piece(d: &mut Document, lines: &[Line], what: What) -> Node {
    let mut n = drawn(d, lines, name(what), HAIR);
    if matches!(lines, [only] if only.closed) {
        bridge::set_data(&mut n, bridge::INNER, Some("1".into()));
    }
    n
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let (set, at, down) = params::read(&s.doc()?.doc, &found, p)?;
    let made = pocket(&found.piece, at, &set, down).map_err(|e| bad(COMMAND, e.to_string()))?;
    let parent = s.doc()?.target_parent()?;
    let stays = s.makes_steps();
    let (ids, pieces, moved) = s.edit("Pocket", |d, sel| {
        let gone = made.rest.as_ref().map(|rest| corner::take_off(d, &found, rest)).transpose()?.unwrap_or_default();
        let mut ids = vec![];
        for (what, lines) in &made.drawn {
            let n = on_piece(d, lines, *what);
            ids.push(add_node(d, found.outline, n)?);
        }
        let cutting = found.cutting.and_then(|id| marks::line_of(d, id));
        for at in &made.notches {
            marks::add_notch(d, found.outline, &found.piece.outline, cutting.as_ref(), *at)?;
        }
        let moved = made.rest.is_some() && settle(d, found.outline, &skin(&found.piece.outline, found.given.as_deref()), stays)?;
        let pieces = if set.has(Tick::Pieces) { beside(d, &found, &made, &gone, parent)? } else { vec![] };
        ids.extend(pieces.iter().map(|(group, ..)| *group));
        sel.clear();
        Ok((ids, pieces, moved))
    })?;
    let shown: Vec<NodeId> = pieces.iter().map(|(_, outline, _)| *outline).chain([found.outline]).collect();
    let pieces: Vec<Value> = pieces.iter().map(|(group, outline, name)| json!({ "id": group.0, "outline": outline.0, "name": name })).collect();
    let mut out = json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "pieces": pieces });
    if let Some(open) = &made.opening {
        out["opening"] = json!(schnitt_kern::measure::length(open));
    }
    if moved || shown.len() > 1 {
        show(&s.doc()?.doc, shown, &mut out);
    }
    if made.rest.is_some() {
        allowance::warn(s, found.outline, &mut out);
    }
    if made.stands_out && out.get("warning").is_none() {
        out["warning"] = json!(STANDS_OUT);
    }
    Ok(out)
}

/// A piece beside the draft: its group, its outline and its name.
type Beside = (NodeId, NodeId, &'static str);

/// Put what is cut for the pocket beside the piece, each as a group of its own. The large bag gets the notches that were at the `gone` places of the corner.
fn beside(d: &mut Document, found: &Found, made: &Made, gone: &[Point], parent: Option<NodeId>) -> Result<Vec<Beside>> {
    // The piece as it is now: without its corner, perhaps moved.
    let Some(now) = bridge::piece_of(d, found.outline) else { return Ok(vec![]) };
    let mut room = Room::beside(d, found.outline, &now.piece.outline);
    let own = skin(&now.piece.outline, now.given.as_deref());
    let mut around = own.to_path().bounding_box();
    room.add(&own);
    let mut out = vec![];
    for (i, part) in made.parts.iter().enumerate() {
        let mut sides = Room::sides(&part.outline, around, GAP);
        // The next one goes below the one before, if there is room.
        if i > 0 {
            sides.swap(0, 1);
        }
        let to = Affine::translate(room.place(&part.outline, &sides));
        let lines = part.lines.iter().map(|(what, l)| (*what, l.turned(to))).collect();
        let part = Part { outline: part.outline.turned(to), lines, ..*part };
        around = part.outline.to_path().bounding_box();
        room.add(&part.outline);
        room.grow(d, &part.outline);
        let outline = drawn(d, std::slice::from_ref(&part.outline), "Umriss", 1.0);
        let at = outline.id;
        let mut children = vec![Arc::new(outline)];
        for (what, line) in &part.lines {
            children.push(Arc::new(on_piece(d, std::slice::from_ref(line), *what)));
        }
        let id = d.alloc_id();
        let mut group = Node::group(id, children);
        group.name = Some(name(part.what).into());
        let group = d.insert(parent, usize::MAX, group)?;
        if let Some(middle) = part.grain_at() {
            marks::add_grain(d, at, &part.outline, middle, part.grain)?;
        }
        if part.what == What::LargeBag {
            for notch in gone {
                corner::on_bag(d, at, &part.outline, to * *notch)?;
            }
        }
        out.push((group, at, name(part.what)));
    }
    Ok(out)
}

//! The functions of the pattern books ([`schnitt_kern::book`]), all by one command: what they change on the
//! pieces clicked, and the new pieces beside them.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, PathData, Point, Size, Vec2};
use schnitt_kern::book::{Change, Drawn, Group, Kind, Look, Outcome, Part, Values};
use schnitt_kern::{InnerPart, Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::book::{Click, gather, read};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of, to_cm, to_pt};
use vectorcraft_tools::schnitt::label::Label;
use vectorcraft_tools::schnitt::profile::{self, Role};

use super::super::create::new_type_style;
use super::super::typecmd::refresh_bounds;
use super::super::{CommandSpec, bad, cmd, finite_numbers, has_doc, str_param};
use super::placket::given_for;
use super::pocket::drawn;
use super::room::{Room, settle, show, skin};
use super::{HAIR, add_node, allowance, marks, set_geometry, write_lines};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.book";
const LIST: &str = "schnitt.bookList";
/// The space between the pieces and what is drawn beside them (cm).
const GAP: f64 = 3.0;
/// So many new pieces get an artboard of their own.
const MANY: usize = 6;
/// From a new piece's grain line to its label (cm).
const GAP_AT_GRAIN: f64 = 0.4;
/// The heights a new piece's label can have, the first one that fits (cm).
const HEIGHTS: [f64; 4] = [0.8, 0.6, 0.4, 0.3];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.book",
            "Pattern Function",
            [],
            None,
            "{group, kind: a function as schnitt.bookList names it, clicks?: [for each of its `asks` in their order a list of what is clicked: {piece: the outline of a pattern piece, seam: the number of a seam in schnitt.measure's `seams`, from 0, at?: [x, y] pt}, {piece, at: [x, y] pt} for a place on a piece or its edge or the piece itself, or {line: the id of an open path, at?}], values?: {the function's fields by their keys; those left out are as they start}} changes the pieces clicked and draws the new ones beside them, each with its name, grain and notches. The pieces stay free → {changed: [the outlines changed], pieces: [{id, outline, name}], bounds?: [x0, y0, x1, y1] around both when there are new pieces or one had to move, says: [{label, value}], notes: [what to look out for], warning?}",
            has_doc,
            run
        ),
        cmd!(
            query "schnitt.bookList",
            "List Pattern Functions",
            [],
            None,
            "{group?: only this one} → {groups: [{group, label, kinds: [{kind, label, chapter, about, asks: [{what: \"seam\"|\"edge\"|\"place\"|\"piece\"|\"line\", label, least, most}], fields: [{key, label, start, starts?: {by: the key of a choice, all: [what it starts with for each of that choice]}, least?, most?, all?}]}]}]}",
            super::super::always,
            list
        ),
    ]
}

fn list(_: &mut Session, p: &Value) -> Result<Value> {
    use schnitt_kern::book::{Entry, Pick};
    let kind = |k: &Kind| {
        let what = |w: Pick| match w {
            Pick::Seam => "seam",
            Pick::Edge => "edge",
            Pick::Place => "place",
            Pick::Piece => "piece",
            Pick::Line => "line",
        };
        let asks: Vec<Value> = k.asks.iter().map(|a| json!({ "what": what(a.what), "label": a.label, "least": a.least, "most": a.most })).collect();
        let field = |f: &schnitt_kern::book::Field| {
            let mut out = json!({ "key": f.key, "label": f.label, "start": vectorcraft_tools::schnitt::book::shown(f, f.start()) });
            if let Some((by, all)) = f.starts {
                let all: Vec<Value> = all.iter().map(|v| vectorcraft_tools::schnitt::book::shown(f, f.clamped(*v))).collect();
                out["starts"] = json!({ "by": by, "all": all });
            }
            match f.entry {
                Entry::Number { least, most, .. } => (out["least"], out["most"]) = (json!(least), json!(most)),
                Entry::Choice(all) => out["all"] = all.iter().map(|(key, _)| *key).collect(),
                Entry::Tick(_) => {}
            }
            out
        };
        let fields: Vec<Value> = k.fields.iter().map(field).collect();
        json!({ "kind": k.key, "label": k.label, "chapter": k.chapter, "about": k.about, "asks": asks, "fields": fields })
    };
    let only = str_param(p, "group");
    if let Some(key) = only.filter(|key| Group::of(key).is_none()) {
        return Err(bad(LIST, format!("there is no group `{key}`")));
    }
    let all = schnitt_kern::book::groups().iter().filter(|g| only.is_none_or(|key| g.key == key));
    let all: Vec<Value> = all.map(|g| json!({ "group": g.key, "label": g.label, "kinds": g.kinds.iter().map(kind).collect::<Vec<_>>() })).collect();
    Ok(json!({ "groups": all }))
}

fn click(v: &Value) -> Option<Click> {
    let id = |key: &str| v.get(key).and_then(Value::as_u64).map(NodeId);
    let at = v.get("at").filter(|v| !v.is_null()).map(|v| finite_numbers::<2>(v).map(|[x, y]| to_cm(Point::new(x, y))));
    let place = at.unwrap_or(Some(Point::ZERO))?;
    if let Some(id) = id("line") {
        return Some(Click::Line { id, at: place });
    }
    let outline = id("piece")?;
    match v.get("seam").filter(|v| !v.is_null()) {
        Some(n) => Some(Click::Seam { outline, index: usize::try_from(n.as_u64()?).ok()?, at: place }),
        None => at.map(|_| Click::On { outline, at: place }),
    }
}

fn asked(p: &Value) -> Result<(&'static Group, &'static Kind, Values, Vec<Vec<Click>>)> {
    let group = str_param(p, "group").and_then(Group::of).ok_or_else(|| bad(COMMAND, "`group` must be a group of schnitt.bookList"))?;
    let kind = str_param(p, "kind").and_then(|k| group.kind(k)).ok_or_else(|| bad(COMMAND, "`kind` must be a function of this group"))?;
    let mut values = Values::default();
    for (key, v) in p.get("values").and_then(Value::as_object).into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        let field = kind.field(key).ok_or_else(|| bad(COMMAND, format!("this function has no value `{key}`")))?;
        values.set(field, read(field, v).map_err(|e| bad(COMMAND, e))?);
    }
    let mut clicks = vec![];
    for ask in p.get("clicks").and_then(Value::as_array).into_iter().flatten() {
        let all = ask.as_array().ok_or_else(|| bad(COMMAND, "`clicks` must hold a list for each thing asked for"))?;
        clicks.push(all.iter().map(|v| click(v).ok_or_else(|| bad(COMMAND, "a click must name a piece or a line"))).collect::<Result<Vec<_>>>()?);
    }
    clicks.resize_with(kind.asks.len().max(clicks.len()), Vec::new);
    Ok((group, kind, values, clicks))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let (group, kind, values, clicks) = asked(p)?;
    let doc = &s.doc()?.doc;
    let (found, input) = gather(doc, &clicks).ok_or_else(|| bad(COMMAND, "`clicks` must name pattern pieces and open lines"))?;
    if input.taken.iter().zip(&kind.asks).any(|(t, a)| {
        a.what == schnitt_kern::book::Pick::Seam
            && t.iter().any(|t| input.pieces.get(t.piece).is_none_or(|g| t.seam >= measure::seams(&g.piece.outline).len()))
    }) {
        return Err(bad(COMMAND, "`seam` is not the number of a seam of this piece"));
    }
    let mut made = group.work(kind, &values, &input).map_err(|e| bad(COMMAND, e))?;
    for part in &mut made.parts {
        let Some((after, from)) = part.after.as_ref().zip(part.from.as_ref()) else { continue };
        let named = found.get(from.0).and_then(|f| doc.node(bridge::label_of(doc, f)?)).map(|n| Label::of(n).name);
        if let Some(name) = named.filter(|n| !n.is_empty()) {
            part.name = format!("{name}{after}");
        }
    }
    if made.changes.iter().filter_map(|c| found.get(c.piece)).any(|f| !doc.is_editable(f.outline)) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let labels = made.parts.iter().map(|part| label(s, part)).collect::<Result<Vec<_>>>()?;
    let parent = s.doc()?.target_parent()?;
    let board = super::parts::active_artboard(s.doc()?);
    let stays = s.makes_steps();
    let pieces = s.edit(kind.label, |d, sel| {
        for c in &made.changes {
            let Some(f) = found.get(c.piece) else { continue };
            for id in change(d, f, c, stays)? {
                if sel.contains(id) {
                    sel.select_path_whole(id);
                }
            }
        }
        let made = beside(d, &found, &made, labels, (parent, board))?;
        sel.prune(d);
        Ok(made)
    })?;
    Ok(told(s, &found, &made, &pieces))
}

fn told(s: &Session, found: &[Found], made: &Outcome, pieces: &[(NodeId, NodeId)]) -> Value {
    let changed: Vec<NodeId> = made.changes.iter().filter_map(|c| found.get(c.piece)).map(|f| f.outline).collect();
    let names = pieces.iter().zip(&made.parts);
    let mut out = json!({
        "changed": changed.iter().map(|id| id.0).collect::<Vec<_>>(),
        "pieces": names.map(|((id, outline), p)| json!({ "id": id.0, "outline": outline.0, "name": p.name })).collect::<Vec<_>>(),
        "says": made.says.iter().map(|s| json!({ "label": s.label, "value": s.value })).collect::<Vec<_>>(),
        "notes": made.notes,
    });
    let doc = s.doc().map(|st| &st.doc);
    let new: Vec<_> = pieces.iter().map(|(_, outline)| *outline).collect();
    // A piece that grew may have moved off the others, out of what is in view.
    let begins = |id: NodeId| Some(bridge::piece_of(doc.as_ref().ok()?, id)?.piece.outline.nodes.first()?.p);
    let moved = |c: &Change| {
        let meant = c.outline.as_ref().and_then(|l| l.nodes.first()).map(|n| n.p);
        meant.zip(found.get(c.piece).and_then(|f| begins(f.outline))).is_some_and(|(a, b)| a.distance(b) > 1e-6)
    };
    let shows = !new.is_empty() || made.changes.iter().any(moved);
    if shows && let Ok(doc) = doc {
        show(doc, changed.iter().chain(&new).copied(), &mut out);
    }
    changed.iter().for_each(|id| allowance::warn(s, *id, &mut out));
    if let Some(note) = made.notes.first().filter(|_| out.get("warning").is_none()) {
        out["warning"] = json!(note);
    }
    out
}

/// A line as it is drawn on a piece: a closed one is no piece of its own.
fn line_node(d: &mut Document, l: &Drawn) -> Node {
    let mut n = drawn(d, std::slice::from_ref(&l.line), l.name, HAIR);
    if l.line.closed {
        bridge::set_data(&mut n, bridge::INNER, Some("1".into()));
    }
    if matches!(l.look, Look::Fold | Look::Help) {
        profile::note(&mut n, Some((Role::Construction, None)));
        super::take::dash(&mut n.appearance);
    }
    n
}

/// Write what becomes of the piece `found`. Returns the paths that changed.
fn change(d: &mut Document, found: &Found, c: &Change, stays: bool) -> Result<Vec<NodeId>> {
    let mut ids = vec![found.outline];
    let outline = c.outline.as_ref().unwrap_or(&found.piece.outline);
    if let Some(new) = &c.outline {
        set_geometry(d, found.outline, PathData::single(subpath_of(new)))?;
    }
    if let Some(inner) = &c.inner {
        let mut by_path: BTreeMap<NodeId, Vec<InnerPart>> = found.lines.iter().map(|(id, _)| (*id, vec![])).collect();
        for i in inner {
            if let Some(all) = found.lines.get(i.from).and_then(|(id, _)| by_path.get_mut(id)) {
                let divided = i.divided || inner.iter().filter(|o| o.from == i.from).count() > 1;
                all.push(InnerPart { line: i.line.clone(), from: Some(i.from), divided, moved: true });
            }
        }
        for (id, parts) in by_path {
            if parts.is_empty() {
                d.remove(id)?;
            } else {
                ids.extend(write_lines(d, id, parts)?);
            }
        }
    }
    for (id, centre) in &found.others {
        // What lay on a part before it moved.
        let on = |(line, by): &&(Line, Affine)| schnitt_kern::shape::inside(&line.turned(by.inverse()).to_path(), *centre);
        let by = c.moved.iter().find(on).map(|(_, by)| *by);
        if let Some(by) = by
            && let Some(n) = d.node_mut(*id)
        {
            n.transform(Affine::scale(PT_PER_CM) * by * Affine::scale(1.0 / PT_PER_CM), Scaling::default());
            ids.push(*id);
        }
        if let Some(new) = &c.outline {
            marks::keep_on(d, *id, (&found.piece.outline, new), &c.segments, by.unwrap_or(Affine::IDENTITY))?;
        }
    }
    for l in c.lines.iter().rev() {
        let n = line_node(d, l);
        ids.push(add_node(d, found.outline, n)?);
    }
    let mut cutting = found.cutting;
    if c.outline.is_some() {
        match given_for(found, outline, &c.segments) {
            Some(given) => cutting = allowance::renew(d, found.outline, found.cutting, outline, &given)?.map(|(id, _)| id),
            None => marks::renew(d, found.outline, outline, None)?,
        }
    }
    let cut = cutting.and_then(|id| marks::line_of(d, id));
    marks::add_notches(d, found.outline, outline, cut.as_ref(), &c.notches)?;
    if c.outline.is_some() {
        settle(d, found.outline, &skin(&found.piece.outline, found.given.as_deref()), stays)?;
    }
    Ok(ids)
}

/// The text on a new piece: its name and how it is cut, as large as it fits, at the origin.
fn label(s: &Session, part: &Part) -> Result<Node> {
    let mut label = Label::default();
    label.name.clone_from(&part.name);
    label.count = u32::try_from(part.count).unwrap_or(1);
    label.set(
        "cut",
        &json!(if part.fold {
            "fold"
        } else if part.count > 1 && part.count.is_multiple_of(2) {
            "mirrored"
        } else {
            "plain"
        }),
    );
    let path = part.outline.to_path();
    let middle = part.grain.map_or_else(|| schnitt_kern::shape::roomy(&part.outline, path.bounding_box().center()), |(p, _)| p);
    let mut texts = vec![];
    for height in HEIGHTS {
        label.height = height;
        let style = new_type_style(s, &json!({ "size": label.type_size() }), COMMAND)?;
        let mut text = TextObject::point(Point::ZERO, &label.text(), style);
        text.system_layout = s.doc()?.doc.setup.system_layout;
        refresh_bounds(&mut text);
        let mut n = Node::new(NodeId(0), NodeKind::Text(Box::new(text)));
        n.appearance = Appearance::default().into();
        let Some(b) = n.geometric_bounds() else { continue };
        bridge::set_data(&mut n, bridge::MARK, Some(bridge::LABEL.into()));
        label.note_on(&mut n);
        texts.push((n, b));
    }
    // Between its corners too: a dart that is open may reach in there.
    let whole = |b: craft_geom::Rect, by: Vec2| {
        let on = |x: f64, y: f64| Point::new(b.x0 + x * b.width(), b.y0 + y * b.height());
        let around = (0..=8).map(|k| f64::from(k) / 8.0).flat_map(|t| [on(t, 0.0), on(t, 1.0), on(0.0, t), on(1.0, t)]);
        around.into_iter().all(|p| schnitt_kern::shape::inside(&path, to_cm(p + by)))
    };
    // Beside the grain line, on either side of it, else over it.
    let beside = |b: craft_geom::Rect| {
        let along = part.grain.map_or(Vec2::new(0.0, 1.0), |(_, v)| v);
        let (w, h) = (0.5 * b.width(), 0.5 * b.height());
        let off = if along.y.abs() >= along.x.abs() {
            Vec2::new(w + GAP_AT_GRAIN * PT_PER_CM + h * (along.x / along.y).abs(), 0.0)
        } else {
            Vec2::new(0.0, h + GAP_AT_GRAIN * PT_PER_CM + w * (along.y / along.x).abs())
        };
        let by = to_pt(middle) - b.center();
        [by + off, by - off]
    };
    let over = |b: craft_geom::Rect| to_pt(middle) - b.center();
    let place = texts.iter().enumerate().find_map(|(i, (_, b))| beside(*b).into_iter().find(|by| whole(*b, *by)).map(|by| (i, by)));
    let place =
        place.or_else(|| texts.iter().enumerate().map(|(i, (_, b))| (i, over(*b), *b)).find(|(_, by, b)| whole(*b, *by)).map(|(i, by, _)| (i, by)));
    let place = place.or_else(|| texts.last().map(|(_, b)| (texts.len() - 1, over(*b))));
    let out = place.and_then(|(i, by)| {
        let (mut n, _) = texts.into_iter().nth(i)?;
        n.transform(Affine::translate(by), Scaling::default());
        Some(n)
    });
    out.ok_or_else(|| bad(COMMAND, "the new piece could not be labelled"))
}

/// An artboard of its own for new pieces with these outermost lines, right of all others, wide enough to set them in
/// rows: those of a size together, else about as wide as high. Returns its index.
fn own_board(d: &mut Document, parts: &[Part], skins: &[Line]) -> usize {
    let boxes: Vec<craft_geom::Rect> = skins.iter().map(|l| l.to_path().bounding_box()).collect();
    let high = boxes.iter().map(|b| b.height()).fold(0.0, f64::max);
    let together = |of: &Part| parts.iter().zip(&boxes).filter(|(p, _)| p.after == of.after).map(|(_, b)| b.width() + GAP).sum::<f64>();
    let (row, all) = (parts.iter().map(together).fold(0.0, f64::max), boxes.iter().map(|b| b.width() + GAP).sum::<f64>());
    let widest = boxes.iter().map(|b| b.width() + GAP).fold(0.0, f64::max);
    let wide = if row < all { row } else { (all * high).sqrt().max(widest) };
    let size = Size::new((wide + GAP) * PT_PER_CM, (high + 2.0 * GAP) * PT_PER_CM);
    let top = d.artboards.first().map_or(0.0, |a| a.rect.y0);
    let rect = craft_geom::Rect::from_origin_size(Point::new(0.0, top), size);
    let rect = rect + super::beside_artboards(d, rect);
    let name = super::parts::step_name(d);
    super::layout::add_artboard(d, name, rect)
}

/// Is there an artboard, as it is or grown, for all new pieces with these outermost lines beside the piece `near`?
fn has_room(d: &Document, near: &Found, skins: &[Line]) -> bool {
    let own = skin(&near.piece.outline, near.given.as_deref());
    let mut room = Room::beside(d, near.outline, &own);
    room.add(&own);
    skins.iter().all(|s| room.fits(s, &Room::sides(s, own.to_path().bounding_box(), GAP)))
}

/// Is there room on that artboard, as it is or grown, for new pieces that belong to no other one?
fn has_page(d: &Document, board: usize, skins: &[Line]) -> bool {
    let mut room = Room::on_page(d, board);
    skins.iter().all(|s| {
        let ways = room.corner(s, GAP);
        let fits = room.fits(s, &ways);
        room.add(&s.turned(Affine::translate(room.place(s, &ways))));
        fits
    })
}

/// Put the new pieces beside those they belong to, or many on an artboard of their own, in rows, each as a group of its own. Returns groups and outlines.
fn beside(
    d: &mut Document,
    found: &[Found],
    made: &Outcome,
    labels: Vec<Node>,
    (parent, board): (Option<NodeId>, usize),
) -> Result<Vec<(NodeId, NodeId)>> {
    let given_of = |part: &Part| {
        let (i, segments) = part.from.as_ref()?;
        given_for(found.get(*i)?, &part.outline, segments)
    };
    let givens: Vec<_> = made.parts.iter().map(given_of).collect();
    let skins: Vec<Line> = made.parts.iter().zip(&givens).map(|(part, given)| skin(&part.outline, given.as_deref())).collect();
    let near = found.first().and_then(|f| bridge::piece_of(d, f.outline));
    // Pieces wider than the artboard have no room beside those they belong to when another artboard is next to it.
    let many = skins.len() >= MANY || !near.map_or_else(|| has_page(d, board, &skins), |f| has_room(d, &f, &skins));
    let (many, board) = if many { (true, own_board(d, &made.parts, &skins)) } else { (false, board) };
    let first = found.first().filter(|_| !many).and_then(|f| bridge::piece_of(d, f.outline));
    let (mut room, mut around, mut fresh) = match &first {
        Some(f) => {
            let own = skin(&f.piece.outline, f.given.as_deref());
            let mut room = Room::beside(d, f.outline, &own);
            room.add(&own);
            (room, own.to_path().bounding_box(), false)
        }
        None => (Room::on_page(d, board), craft_geom::Rect::ZERO, true),
    };
    let mut out = vec![];
    let mut row: Option<craft_geom::Rect> = None;
    let mut size = None;
    for (((part, mut text), given), outer) in made.parts.iter().zip(labels).zip(givens).zip(skins) {
        let anew = many && size.replace(&part.after).is_some_and(|before| *before != part.after);
        let next = row.and_then(|r| room.after(&outer, r, GAP, anew));
        let by: Vec2 = next.map_or_else(
            || {
                let sides = if fresh { room.corner(&outer, GAP) } else { Room::sides(&outer, around, GAP).to_vec() };
                room.place(&outer, &sides)
            },
            |(by, _)| by,
        );
        fresh = false;
        let to = Affine::translate(by);
        let part = part.clone().turned(to);
        let outer = outer.turned(to);
        around = outer.to_path().bounding_box();
        row = Some(row.filter(|_| next.is_some_and(|(_, goes_on)| goes_on)).map_or(around, |r| r.union(around)));
        room.add(&outer);
        room.grow(d, &outer);
        let outline = drawn(d, std::slice::from_ref(&part.outline), "Umriss", 1.0);
        let at = outline.id;
        let mut children = vec![Arc::new(outline)];
        for l in &part.lines {
            children.push(Arc::new(line_node(d, l)));
        }
        text.id = d.alloc_id();
        text.transform(Affine::translate(by * PT_PER_CM), Scaling::default());
        children.push(Arc::new(text));
        let id = d.alloc_id();
        let mut group = Node::group(id, children);
        group.name = Some(part.name.clone());
        let group = d.insert(parent, usize::MAX, group)?;
        let cut = match &given {
            Some(given) => allowance::renew(d, at, None, &part.outline, given)?.and_then(|(id, _)| marks::line_of(d, id)),
            None => None,
        };
        if let Some((middle, along)) = part.grain {
            marks::add_grain(d, at, &part.outline, middle, along)?;
        }
        marks::add_notches(d, at, &part.outline, cut.as_ref(), &part.notches)?;
        out.push((group, at));
    }
    Ok(out)
}

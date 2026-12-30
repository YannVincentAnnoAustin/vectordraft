//! How much cloth the pieces need, each laid as often as its label says, and the list of the pieces
//! for the booklet: a page of its own that is written anew when it is asked for again.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, Anchor, PathData, Point, Rect, SubPath, Vec2};
use schnitt_kern::Line;
use schnitt_kern::lay::{Sheet, Turns, lay_out};
use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM};
use vectorcraft_tools::schnitt::label::Label;

use super::super::create::new_type_style;
use super::super::panelcmds::beside_artboards;
use super::super::typecmd::refresh_bounds;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, str_param, switch_or};
use super::{HAIR, black, dxf, finished, layout};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.cloth";
const LIST: &str = "schnitt.partsList";
/// The object data that marks the list.
const LISTED: &str = "schnitt-teileliste";
/// The name of the list's page.
pub(super) const NAME: &str = "Teileliste";
/// What a piece is cut from when its label says nothing.
const USUAL: &str = "Oberstoff";
/// How often one piece is cut at most.
const MOST: u32 = 40;
/// The list's page: its width and least length, its margin, and the space between two rows (cm).
const PAGE: Vec2 = Vec2::new(21.0, 29.7);
const MARGIN: f64 = 1.5;
const ROW: f64 = 0.65;
/// Where the columns begin (cm), and the most characters each one holds.
const COLUMNS: [(&str, f64, usize); 5] =
    [("Nr.", 1.5, 4), ("Teil", 2.7, 32), ("Zuschnitt", 9.3, 18), ("Material", 13.2, 16), ("Breite × Höhe", 16.6, 18)];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.cloth",
            "Cloth Needed",
            [],
            None,
            "{width?: cm of the cloth=140, margin?: cm=1, gap?: cm=0.5, nap?: false (true: no piece may lie upside down), step?: the index of a step's artboard (only its pieces)} works out how long a cloth of that width must be for the selected pieces, or every piece of the active artboard (in a pattern kept in steps: the newest state of every piece): each as often as its label says, mirrored ones in pairs, one on the fold opened up, all with their grain along the cloth, which lies in one layer. Draws nothing → {materials: [{material, width: cm, length: cm, pieces: how many are cut from it, tooLarge: [names of those wider than the cloth]}], pieces: [{name, count, cut: \"plain\"|\"fold\"|\"mirrored\", material, size, width, height: cm with allowance}], elsewhere: [finished pieces on other artboards], halves: [names of pieces on the fold whose fold is not clear], warning?}",
            has_doc,
            cloth
        ),
        cmd!(
            "schnitt.partsList",
            "Parts List",
            [],
            None,
            "{…as schnitt.cloth} writes the list of the pieces and the cloth they need on a page of its own, right of all others; a list that is there is written anew → {artboard: its index, pieces, materials: as schnitt.cloth}",
            has_doc,
            list
        ),
    ]
}

/// A piece as it is cut.
struct Row {
    name: String,
    label: Label,
    /// Its edge with the grain upright, opened up when it is on the fold (cm).
    edge: Line,
    halves: bool,
}

impl Row {
    fn material(&self) -> &str {
        Some(self.label.material.trim()).filter(|m| !m.is_empty()).unwrap_or(USUAL)
    }

    fn cut(&self) -> String {
        self.label.values()["cut"].as_str().unwrap_or("plain").to_owned()
    }

    fn count(&self) -> u32 {
        self.label.count.clamp(1, MOST)
    }

    /// Its width and height (cm).
    fn size(&self) -> (f64, f64) {
        let b = self.edge.to_path().bounding_box();
        (b.width(), b.height())
    }

    fn told(&self) -> Value {
        let (w, h) = self.size();
        json!({ "name": self.name, "count": self.count(), "cut": self.cut(), "material": self.material(), "size": self.label.size, "width": w, "height": h })
    }
}

/// The list that is there, and the artboard it was written for.
fn listed(d: &Document) -> Option<(NodeId, Option<u32>)> {
    let mut out = None;
    d.walk(|n| {
        if let Some(from) = bridge::data(n, LISTED) {
            out = Some((n.id, from.parse().ok()));
        }
    });
    out
}

fn rows(s: &Session, p: &Value) -> Result<(Vec<Row>, Vec<String>)> {
    let step = finished::chosen_step(&s.doc()?.doc, p, COMMAND)?;
    let (mut chosen, elsewhere) = layout::to_export(s, false, step)?;
    let d = &s.doc()?.doc;
    if chosen.is_empty() && step.is_some() {
        return Err(bad(COMMAND, "there is no pattern piece in this step"));
    }
    if chosen.is_empty() {
        // On the list's own page: those it was written for.
        let from = listed(d).and_then(|(_, from)| d.artboards.iter().find(|a| Some(a.id) == from));
        let on = |id: &NodeId| from.is_some_and(|a| d.node(*id).and_then(|n| n.geometric_bounds()).is_some_and(|b| a.rect.contains(b.center())));
        chosen = bridge::outlines(d, None).into_iter().filter(on).collect();
    }
    // What is on the fold is opened up in a copy.
    let mut copy = Document::clone(d);
    let mut out = vec![];
    for id in chosen {
        let Some(found) = bridge::piece_of(d, id) else { continue };
        let known = bridge::label_of(d, &found).and_then(|l| d.node(l)).map(Label::of);
        let name = layout::name_of_piece(d, id, &found).unwrap_or_else(|| layout::UNNAMED.into());
        let fold = dxf::on_fold(&found, known.as_ref());
        let opened = fold && dxf::opened_up(&mut copy, &found)?.is_some();
        let edge = layout::upright_edge(if opened { &copy } else { d }, id).ok_or_else(|| bad(COMMAND, "a piece has no outline"))?;
        let mut label = known.unwrap_or_default();
        if fold {
            label.set("cut", &json!("fold"));
        }
        out.push(Row { name, label, edge, halves: fold && !opened });
    }
    if out.is_empty() {
        return Err(bad(COMMAND, "there is no pattern piece on this artboard: click a piece, or the artboard they lie on"));
    }
    Ok((out, elsewhere))
}

fn cloth(s: &mut Session, p: &Value) -> Result<Value> {
    let (rows, elsewhere) = rows(s, p)?;
    needed(&rows, &elsewhere, p)
}

fn needed(rows: &[Row], elsewhere: &[String], p: &Value) -> Result<Value> {
    let of = |key, usual| number_or(p, key, usual, COMMAND);
    let sheet = Sheet { width: of("width", 140.0)?, length: None, margin: of("margin", 1.0)?, gap: of("gap", 0.5)? };
    let turns = if switch_or(p, "nap", false, COMMAND)? { Turns::Never } else { Turns::Half };
    let mut by: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    rows.iter().for_each(|r| by.entry(r.material()).or_default().push(r));
    let mut materials = vec![];
    let mut large = vec![];
    for (material, rows) in by {
        let mut edges = vec![];
        let mut of = vec![];
        for r in &rows {
            for i in 0..r.count() {
                let turned = if r.cut() == "mirrored" && i % 2 == 1 { r.edge.clone().turned(Affine::FLIP_X) } else { r.edge.clone() };
                edges.push((turned, turns));
                of.push(r.name.clone());
            }
        }
        let laid = lay_out(&edges, &sheet).map_err(|e| bad(COMMAND, e.to_string()))?;
        let mut names: Vec<String> = laid.too_large.iter().filter_map(|i| of.get(*i).cloned()).collect();
        names.dedup();
        large.extend(names.iter().cloned());
        materials.push(json!({ "material": material, "width": sheet.width, "length": laid.lengths.iter().sum::<f64>(), "pieces": edges.len(), "tooLarge": names }));
    }
    let halves: Vec<&str> = rows.iter().filter(|r| r.halves).map(|r| r.name.as_str()).collect();
    let mut out =
        json!({ "materials": materials, "pieces": rows.iter().map(Row::told).collect::<Vec<_>>(), "elsewhere": elsewhere, "halves": halves });
    if !large.is_empty() {
        out["warning"] = json!(format!("Too large for the sheet and left out: {}", large.join(", ")));
    }
    Ok(out)
}

fn comma(v: f64, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', ",")
}

/// A text that starts at `at` (cm), its first line's foot on it.
fn text(s: &Session, at: Point, size: f64, says: &str) -> Result<Node> {
    let mut object = TextObject::point(Point::ZERO, says, new_type_style(s, &json!({ "size": size }), LIST)?);
    object.system_layout = s.doc()?.doc.setup.system_layout;
    refresh_bounds(&mut object);
    let mut n = Node::new(NodeId(0), NodeKind::Text(Box::new(object)));
    n.appearance = Appearance::default().into();
    n.transform(Affine::translate(at.to_vec2() * PT_PER_CM), Scaling::default());
    Ok(n)
}

fn rule(y: f64) -> Node {
    let at = |x: f64| Anchor::corner(Point::new(x * PT_PER_CM, y * PT_PER_CM));
    let path = SubPath::new(vec![at(MARGIN), at(PAGE.x - MARGIN)], false);
    Node::path(NodeId(0), PathData::single(path), Appearance::basic(Paint::None, black(), HAIR))
}

/// Everything on the list's page, its corner at the origin, and how long the page must be (cm).
fn page(s: &Session, rows: &[Row], told: &Value) -> Result<(Vec<Node>, f64)> {
    let short = |t: &str, most: usize| if t.chars().count() > most { t.chars().take(most - 1).chain(['…']).collect() } else { t.to_owned() };
    let model = rows.iter().map(|r| r.label.model.trim()).find(|m| !m.is_empty()).unwrap_or_default();
    let mut out = vec![text(s, Point::new(MARGIN, 2.4), 18.0, NAME)?];
    if !model.is_empty() {
        out.push(text(s, Point::new(COLUMNS[2].1, 2.4), 12.0, &short(model, 40))?);
    }
    let mut y = 3.6;
    for (name, x, _) in COLUMNS {
        out.push(text(s, Point::new(x, y), 10.0, name)?);
    }
    out.push(rule(y + 0.2));
    for (i, r) in rows.iter().enumerate() {
        y += ROW;
        let (w, h) = r.size();
        let how = match r.cut().as_str() {
            "fold" => " im Stoffbruch",
            "mirrored" => " gegengleich",
            _ => "",
        };
        let size = r.label.size.trim();
        let name = if size.is_empty() || r.name.contains(size) { r.name.clone() } else { format!("{}, {size}", r.name) };
        let cells =
            [(i + 1).to_string(), name, format!("{}x{how}", r.count()), r.material().to_owned(), format!("{} × {} cm", comma(w, 1), comma(h, 1))];
        for ((_, x, most), cell) in COLUMNS.into_iter().zip(cells) {
            out.push(text(s, Point::new(x, y), 10.0, &short(&cell, most))?);
        }
    }
    out.push(rule(y + 0.25));
    y += 1.4;
    out.push(text(s, Point::new(MARGIN, y), 12.0, "Stoffverbrauch")?);
    for m in told["materials"].as_array().into_iter().flatten() {
        y += ROW;
        let of = |key: &str| m[key].as_f64().unwrap_or_default();
        // Cloth is bought in steps of 5 cm.
        let metres = (of("length") / 5.0 - 1e-6).ceil() * 0.05;
        let line =
            format!("{}: {} m bei {} cm Breite, einfach gelegt", m["material"].as_str().unwrap_or_default(), comma(metres, 2), comma(of("width"), 0));
        out.push(text(s, Point::new(MARGIN, y), 10.0, &line)?);
    }
    y += ROW;
    out.push(text(s, Point::new(MARGIN, y), 8.0, "Ohne Zugabe für Einlaufen, Muster und Rapport.")?);
    Ok((out, (y + MARGIN).max(PAGE.y)))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    if str_param(p, "path").is_some() {
        return Err(bad(LIST, "this command writes no file"));
    }
    let (rows, elsewhere) = rows(s, p)?;
    let told = needed(&rows, &elsewhere, p)?;
    let (nodes, long) = page(s, &rows, &told)?;
    let parent = s.doc()?.target_parent()?;
    let mut active = s.doc()?.doc.artboards.get(super::parts::active_artboard(s.doc()?)).map(|a| a.id);
    let index = s.edit("Parts List", |d, sel| {
        let old = listed(d);
        let was = old.and_then(|(id, _)| {
            let at = d.node(id)?.geometric_bounds()?.center();
            Some((id, d.artboards.iter().position(|a| a.name.starts_with(NAME) && a.rect.contains(at))?))
        });
        if active.is_some() && active == was.and_then(|(_, i)| Some(d.artboards.get(i)?.id)) {
            active = old.and_then(|(_, from)| from);
        }
        if let Some((id, _)) = was {
            d.remove(id)?;
        }
        let size = (PAGE.x * PT_PER_CM, long * PT_PER_CM);
        let index = match was {
            Some((_, i)) => i,
            None => {
                let top = d.artboards.first().map_or(0.0, |a| a.rect.y0);
                let at = Point::new(beside_artboards(d, Rect::ZERO).x + 20.0, top);
                let name = (1..).map(|n| if n == 1 { NAME.to_owned() } else { format!("{NAME} {n}") });
                let name = name.into_iter().find(|n| d.artboards.iter().all(|a| a.name != *n)).unwrap_or_default();
                layout::add_artboard(d, name, Rect::from_origin_size(at, size))
            }
        };
        layout::sheet_of_paper(d, index);
        let Some(board) = d.artboards.get_mut(index) else { return Ok(index) };
        board.rect = Rect::from_origin_size(board.rect.origin(), size);
        let to = Affine::translate(board.rect.origin().to_vec2());
        let mut children = vec![];
        for mut n in nodes {
            n.id = d.alloc_id();
            children.push(Arc::new(n));
        }
        let mut group = Node::group(d.alloc_id(), children);
        group.name = Some(NAME.into());
        bridge::set_data(&mut group, LISTED, active.map(|id| id.to_string()).or_else(|| Some(String::new())));
        group.transform(to, Scaling::default());
        d.insert(parent, usize::MAX, group)?;
        sel.prune(d);
        Ok(index)
    })?;
    let mut out = json!({ "artboard": index, "pieces": told["pieces"], "materials": told["materials"] });
    if let Some(warning) = told.get("warning") {
        out["warning"] = warning.clone();
    }
    Ok(out)
}

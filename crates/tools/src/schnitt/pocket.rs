//! The Welt Pocket tool: a drag on a piece gives where the opening begins and which way it runs; its
//! length and the other measures are typed. Everything is free once it is drawn.

use craft_geom::kurbo::{Affine, BezPath};
use craft_geom::{Point, Vec2};
use schnitt_kern::pocket::{Measures, welt_pocket};
use schnitt_kern::shape;
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{PT_PER_CM, to_cm};
use super::marks::NO_PIECE;
use super::pick::pieces_at;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittPocket";
pub const COMMAND: &str = "schnitt.pocket";

const COLOR: [u8; 3] = [0, 120, 215];
/// A press that moves farther gives the opening's direction (screen pixels).
const DRAG: f64 = 12.0;

struct Drawing {
    piece: NodeId,
    start: Point,
    along: Vec2,
}

pub struct PocketTool {
    drawing: Option<Drawing>,
    measures: Measures,
    /// The bag hangs on the other side.
    flip: bool,
    /// The bag and the strip are drawn beside the piece, too.
    pieces: bool,
}

impl Default for PocketTool {
    fn default() -> Self {
        Self { drawing: None, measures: Measures::default(), flip: false, pieces: true }
    }
}

/// The direction from `a` to `b`: with Shift in steps of 45 degrees.
fn direction(a: Point, b: Point, shift: bool) -> Vec2 {
    let v = b - a;
    if !shift {
        return v;
    }
    let step = std::f64::consts::FRAC_PI_4;
    Vec2::from_angle((v.atan2() / step).round() * step)
}

impl Tool for PocketTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn busy(&self) -> bool {
        self.drawing.is_some()
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Down => {
                let on = |f: &super::bridge::Found| shape::inside(&f.piece.outline.to_path(), to_cm(ev.pos));
                self.drawing = pieces_at(cx, ev.pos).find(on).map(|f| Drawing { piece: f.outline, start: ev.pos, along: Vec2::new(1.0, 0.0) });
                if self.drawing.is_none() { vec![Action::Status(NO_PIECE.into())] } else { vec![] }
            }
            PointerKind::Drag | PointerKind::Up => {
                if let Some(d) = self.drawing.as_mut().filter(|d| d.start.distance(ev.pos) >= cx.tol(DRAG)) {
                    d.along = direction(d.start, ev.pos, ev.mods.shift);
                }
                let done = (ev.kind == PointerKind::Up).then(|| self.drawing.take()).flatten();
                done.map(|d| {
                    let m = &self.measures;
                    let p = json!({
                        "id": d.piece.0, "start": [d.start.x, d.start.y], "along": [d.along.x, d.along.y], "flip": self.flip, "pieces": self.pieces,
                        "length": m.length, "welt": m.welt, "depth": m.depth, "beyond": m.beyond, "strip": m.strip,
                    });
                    Action::Exec(COMMAND.into(), p)
                })
                .into_iter()
                .collect()
            }
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape {
            self.drawing = None;
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let made = self.drawing.as_ref().and_then(|d| welt_pocket(to_cm(d.start), d.along, self.flip, &self.measures).ok());
        let Some(made) = made else { return vec![] };
        let on_page = |path: BezPath| Affine::scale(PT_PER_CM) * path;
        let mut out = vec![Overlay::Path { path: on_page(made.welts.to_path()), color: COLOR, width: 2.0, dashed: false }];
        out.push(Overlay::Path { path: on_page(made.bag.to_path()), color: COLOR, width: 1.5, dashed: true });
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `length`, `welt`, `depth`, `beyond`, `strip`: the measures (cm); `flip`; `pieces`.
    fn options(&self) -> Value {
        let m = &self.measures;
        json!({
            "length": m.length, "welt": m.welt, "depth": m.depth, "beyond": m.beyond, "strip": m.strip, "flip": self.flip, "pieces": self.pieces,
        })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "length" | "depth" | "strip" => crate::option_check::number(key, value, 1.0, 100.0),
            "welt" => crate::option_check::number(key, value, 0.1, 10.0),
            "beyond" => crate::option_check::number(key, value, 0.0, 20.0),
            "flip" | "pieces" if value.is_boolean() => Ok(()),
            "flip" | "pieces" => Err(format!("`{key}` must be true or false")),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let m = &mut self.measures;
        match (key, value.as_f64(), value.as_bool()) {
            ("length", Some(v), _) => m.length = v.clamp(1.0, 100.0),
            ("welt", Some(v), _) => m.welt = v.clamp(0.1, 10.0),
            ("depth", Some(v), _) => m.depth = v.clamp(1.0, 100.0),
            ("beyond", Some(v), _) => m.beyond = v.clamp(0.0, 20.0),
            ("strip", Some(v), _) => m.strip = v.clamp(1.0, 100.0),
            ("flip", _, Some(on)) => self.flip = on,
            ("pieces", _, Some(on)) => self.pieces = on,
            _ => {}
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.drawing = None;
        vec![]
    }

    fn history_moved(&mut self) {
        self.drawing = None;
    }
}

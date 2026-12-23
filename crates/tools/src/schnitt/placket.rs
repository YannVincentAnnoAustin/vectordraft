//! The Button Stand tool: a click on the centre front gives the piece its overlap, the facing and the
//! buttons, with the measures typed.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::Line;
use schnitt_kern::placket::{Measures, PlacketError, placket};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{PT_PER_CM, to_pt};
use super::pick::seam_at;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};

pub const ID: &str = "schnittPlacket";
pub const COMMAND: &str = "schnitt.placket";
pub const NO_CENTRE: &str = "Click the straight centre front of a piece";

const COLOR: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];

/// What a click would do: the new outline, and the lines and buttons on it.
struct Would {
    outline: NodeId,
    seam: usize,
    made: Result<(BezPath, BezPath), PlacketError>,
}

#[derive(Default)]
pub struct PlacketTool {
    would: Option<Would>,
    measures: Measures,
}

impl PlacketTool {
    fn look(&self, cx: &ToolContext, p: Point) -> Option<Would> {
        let at = seam_at(cx, p)?;
        let made = placket(&at.found.piece, at.index, &self.measures).map(|m| {
            let facing = m.facing.iter().map(|f| &f.piece.outline);
            let lines = [&m.centre].into_iter().chain(&m.fold).chain(facing).chain(&m.crosses).chain(&m.holes);
            let lines: BezPath = lines.flat_map(|l: &Line| l.to_path()).collect();
            (Affine::scale(PT_PER_CM) * m.outline.to_path(), Affine::scale(PT_PER_CM) * lines)
        });
        Some(Would { outline: at.found.outline, seam: at.index, made })
    }
}

impl Tool for PlacketTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => self.would = self.look(cx, ev.pos),
            PointerKind::Down => {
                let would = self.look(cx, ev.pos);
                // Refused, the place where the edge bends stays marked.
                self.would = would.filter(|w| w.made.is_err());
                return vec![match self.look(cx, ev.pos) {
                    Some(Would { outline, seam, made: Ok(_) }) => {
                        let mut p = self.options();
                        p["id"] = json!(outline.0);
                        p["seam"] = json!(seam);
                        Action::Exec(COMMAND.into(), p)
                    }
                    Some(Would { made: Err(e), .. }) => Action::Status(e.to_string()),
                    None => Action::Status(NO_CENTRE.into()),
                }];
            }
            _ => {}
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let Some(would) = &self.would else { return vec![] };
        let (outline, lines) = match &would.made {
            Ok(made) => made,
            Err(PlacketError::Bends(b)) => return vec![Overlay::Anchor { p: to_pt(b.at), color: BAD, filled: true, size: 9.0 }],
            Err(_) => return vec![],
        };
        let path = |path: &BezPath, width, dashed| Overlay::Path { path: path.clone(), color: COLOR, width, dashed };
        vec![path(outline, 2.0, false), path(lines, 1.5, false)]
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.would.as_ref().is_some_and(|w| w.made.is_ok()) { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `overlap`, `facing`, `shoulder`, `first`, `spacing`, `hole`: the measures (cm); `buttons`: how
    /// many; `attached`: the facing is cut in one with the piece.
    fn options(&self) -> Value {
        let m = &self.measures;
        json!({
            "overlap": m.overlap, "facing": m.facing, "shoulder": m.shoulder, "attached": m.attached,
            "buttons": m.buttons, "first": m.first, "spacing": m.spacing, "hole": m.hole,
        })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "overlap" | "facing" | "shoulder" | "first" | "hole" => crate::option_check::number(key, value, 0.0, 100.0),
            "spacing" => crate::option_check::number(key, value, 0.5, 100.0),
            "buttons" if value.as_f64().is_some_and(|v| (0.0..=100.0).contains(&v)) => Ok(()),
            "buttons" => Err("`buttons` must be a number from 0 to 100".into()),
            "attached" if value.is_boolean() => Ok(()),
            "attached" => Err("`attached` must be true or false".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let m = &mut self.measures;
        match (key, value.as_f64(), value.as_bool()) {
            ("overlap", Some(v), _) => m.overlap = v.clamp(0.0, 100.0),
            ("facing", Some(v), _) => m.facing = v.clamp(0.0, 100.0),
            ("shoulder", Some(v), _) => m.shoulder = v.clamp(0.0, 100.0),
            ("first", Some(v), _) => m.first = v.clamp(0.0, 100.0),
            ("spacing", Some(v), _) => m.spacing = v.clamp(0.5, 100.0),
            ("hole", Some(v), _) => m.hole = v.clamp(0.0, 100.0),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            ("buttons", Some(v), _) => m.buttons = v.round().clamp(0.0, 100.0) as usize,
            ("attached", _, Some(on)) => m.attached = on,
            _ => {}
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.would = None;
        vec![]
    }

    fn history_moved(&mut self) {
        self.would = None;
    }
}

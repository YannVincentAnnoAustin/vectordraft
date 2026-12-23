//! The Facing tool: a click on a seam copies the strip along it as a piece of its own.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::facing::{FacingError, facing};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::PT_PER_CM;
use super::pick::seam_at;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};

pub const ID: &str = "schnittFacing";
pub const COMMAND: &str = "schnitt.facing";
pub const NO_SEAM: &str = "Click the seam that gets a facing";

const COLOR: [u8; 3] = [0, 120, 215];

/// What a click would do.
struct Would {
    outline: NodeId,
    seam: usize,
    made: Result<BezPath, FacingError>,
}

pub struct FacingTool {
    would: Option<Would>,
    /// Where a click got no facing: another width may do there.
    refused: Option<Point>,
    /// The facing's width (cm).
    width: f64,
}

impl Default for FacingTool {
    fn default() -> Self {
        Self { would: None, refused: None, width: 4.0 }
    }
}

impl FacingTool {
    fn look(&self, cx: &ToolContext, p: Point) -> Option<Would> {
        let at = seam_at(cx, p)?;
        let made = facing(&at.found.piece, at.index, self.width).map(|f| Affine::scale(PT_PER_CM) * f.piece.outline.to_path());
        Some(Would { outline: at.found.outline, seam: at.index, made })
    }
}

impl Tool for FacingTool {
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
                self.would = None;
                let would = self.look(cx, ev.pos);
                self.refused = would.as_ref().is_some_and(|w| w.made.is_err()).then_some(ev.pos);
                return vec![match would {
                    Some(Would { outline, seam, made: Ok(_) }) => {
                        Action::Exec(COMMAND.into(), json!({ "id": outline.0, "seam": seam, "width": self.width }))
                    }
                    Some(Would { made: Err(e), .. }) => Action::Status(e.to_string()),
                    None => Action::Status(NO_SEAM.into()),
                }];
            }
            _ => {}
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let path = self.would.as_ref().and_then(|w| w.made.as_ref().ok());
        path.map(|p| Overlay::Path { path: p.clone(), color: COLOR, width: 2.0, dashed: false }).into_iter().collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.would.as_ref().is_some_and(|w| w.made.is_ok()) { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `width`: the facing's (cm).
    fn options(&self) -> Value {
        json!({ "width": self.width })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "width" => crate::option_check::number(key, value, 0.1, 100.0),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if let ("width", Some(v)) = (key, value.as_f64()) {
            self.width = v.clamp(0.1, 100.0);
        }
    }

    /// Where a click got no facing the new width is tried at once, so that the message goes when it works.
    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        let Some(p) = self.refused else { return vec![] };
        self.would = self.look(cx, p);
        let refused = self.would.as_ref().and_then(|w| w.made.as_ref().err());
        let said = refused.map(ToString::to_string).unwrap_or_default();
        if said.is_empty() {
            self.refused = None;
        }
        vec![Action::Status(said)]
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.would = None;
        self.refused = None;
        vec![]
    }

    fn history_moved(&mut self) {
        self.would = None;
    }
}

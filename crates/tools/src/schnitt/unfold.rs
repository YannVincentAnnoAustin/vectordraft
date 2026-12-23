//! The Unfold tool: a click on a straight edge that lies on the fold makes the whole piece.

use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::unfold::{UnfoldError, unfold};
use serde_json::json;
use vectorcraft_doc::NodeId;

use super::bridge::{PT_PER_CM, to_pt};
use super::pick::seam_at;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};
use craft_geom::Point;

pub const ID: &str = "schnittUnfold";
pub const COMMAND: &str = "schnitt.unfold";
pub const NO_FOLD: &str = "Click the straight edge that lies on the fold";

const COLOR: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];

/// What a click would do.
struct Would {
    outline: NodeId,
    seam: usize,
    made: Result<BezPath, UnfoldError>,
}

#[derive(Default)]
pub struct UnfoldTool {
    would: Option<Would>,
}

fn look(cx: &ToolContext, p: Point) -> Option<Would> {
    let at = seam_at(cx, p)?;
    let made = unfold(&at.found.piece, at.index).map(|u| Affine::scale(PT_PER_CM) * u.piece.outline.to_path());
    Some(Would { outline: at.found.outline, seam: at.index, made })
}

impl Tool for UnfoldTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => self.would = look(cx, ev.pos),
            PointerKind::Down => {
                // Refused, the place where the edge bends stays marked.
                self.would = look(cx, ev.pos).filter(|w| w.made.is_err());
                return match look(cx, ev.pos) {
                    Some(Would { outline, seam, made: Ok(_) }) => vec![Action::Exec(COMMAND.into(), json!({ "id": outline.0, "seam": seam }))],
                    Some(Would { made: Err(e), .. }) => vec![Action::Status(e.to_string())],
                    None => vec![Action::Status(NO_FOLD.into())],
                };
            }
            _ => {}
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        if let Some(Would { made: Err(UnfoldError::Bends(b)), .. }) = &self.would {
            return vec![Overlay::Anchor { p: to_pt(b.at), color: BAD, filled: true, size: 9.0 }];
        }
        let path = self.would.as_ref().and_then(|w| w.made.as_ref().ok());
        path.map(|p| Overlay::Path { path: p.clone(), color: COLOR, width: 2.0, dashed: false }).into_iter().collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.would.as_ref().is_some_and(|w| w.made.is_ok()) { Cursor::Hand } else { Cursor::Crosshair }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.would = None;
        vec![]
    }

    fn history_moved(&mut self) {
        self.would = None;
    }
}

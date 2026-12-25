//! The Unfold tool: a click on a straight edge that lies on the fold makes the whole piece. Of an edge
//! that bends it takes the straight stretch under the pointer.

use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::unfold::{UnfoldError, stretch_at, unfold_at};
use serde_json::json;
use vectorcraft_doc::NodeId;

use super::bridge::PT_PER_CM;
use super::pick::{path_of, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};
use craft_geom::Point;

pub const ID: &str = "schnittUnfold";
pub const COMMAND: &str = "schnitt.unfold";
pub const NO_FOLD: &str = "Click the straight edge that lies on the fold";

const COLOR: [u8; 3] = [0, 120, 215];

/// What a click would do.
struct Would {
    outline: NodeId,
    seam: usize,
    /// The stretch that is the fold, and the whole piece (pt).
    made: Result<(BezPath, BezPath), UnfoldError>,
}

#[derive(Default)]
pub struct UnfoldTool {
    would: Option<Would>,
}

fn look(cx: &ToolContext, p: Point) -> Option<Would> {
    let at = seam_at(cx, p)?;
    let outline = &at.found.piece.outline;
    let made = stretch_at(outline, at.seg).and_then(|fold| {
        let whole = unfold_at(&at.found.piece, &fold)?.piece.outline.to_path();
        Ok((path_of(outline, &fold), Affine::scale(PT_PER_CM) * whole))
    });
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
                self.would = None;
                return vec![match look(cx, ev.pos) {
                    Some(Would { outline, seam, made: Ok(_) }) => {
                        Action::Exec(COMMAND.into(), json!({ "id": outline.0, "seam": seam, "at": [ev.pos.x, ev.pos.y] }))
                    }
                    Some(Would { made: Err(e), .. }) => Action::Status(e.to_string()),
                    None => Action::Status(NO_FOLD.into()),
                }];
            }
            _ => {}
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let Some((fold, whole)) = self.would.as_ref().and_then(|w| w.made.as_ref().ok()) else { return vec![] };
        let path = |path: &BezPath, width| Overlay::Path { path: path.clone(), color: COLOR, width, dashed: false };
        vec![path(whole, 1.5), path(fold, 4.0)]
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

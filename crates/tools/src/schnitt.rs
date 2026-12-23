//! The pattern-cutting tools: pattern pieces in the document ([`bridge`]) and the tools that work
//! on them. The calculations are the `schnitt-kern` crate's.

pub mod allowance;
pub mod bridge;
pub mod copy;
pub mod marks;
pub mod pick;
pub mod seams;
pub mod split;
pub mod turn;

use crate::{Tool, ToolInfo};

/// The pattern-cutting tools, in the order the Schnitt panel shows them.
pub const TOOLS: &[ToolInfo] = &[
    ToolInfo { id: copy::ID, label: "Copy Out Tool", shortcut: None, icon: "dc-schnitt-copy" },
    ToolInfo { id: turn::ID, label: "Cut and Turn Tool", shortcut: None, icon: "dc-schnitt-turn" },
    ToolInfo { id: split::ID, label: "Divide Piece Tool", shortcut: None, icon: "dc-schnitt-split" },
    ToolInfo { id: seams::ID, label: "Match Seams Tool", shortcut: None, icon: "dc-schnitt-seams" },
    ToolInfo { id: allowance::ID, label: "Seam Allowance Tool", shortcut: None, icon: "dc-schnitt-allowance" },
    ToolInfo { id: marks::ID, label: "Marks Tool", shortcut: None, icon: "dc-schnitt-marks" },
];

/// Create a pattern-cutting tool by id (None = not one of them).
pub fn create(id: &str) -> Option<Box<dyn Tool>> {
    Some(match id {
        allowance::ID => Box::new(allowance::AllowanceTool::default()),
        copy::ID => Box::new(copy::CopyTool::default()),
        marks::ID => Box::new(marks::MarkTool::default()),
        seams::ID => Box::new(seams::SeamTool::default()),
        split::ID => Box::new(split::SplitTool::default()),
        turn::ID => Box::new(turn::TurnTool::default()),
        _ => return None,
    })
}

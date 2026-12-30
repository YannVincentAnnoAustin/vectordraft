//! The pattern-cutting tools: pattern pieces in the document ([`bridge`]) and the tools that work
//! on them. The calculations are the `schnitt-kern` crate's.

pub mod allowance;
pub mod arrow;
pub mod book;
pub mod bridge;
pub mod copy;
pub mod curve;
pub mod draft;
pub mod facing;
pub mod hover;
pub mod label;
pub mod lapel;
pub mod marks;
pub mod pick;
pub mod placket;
pub mod pocket;
pub mod point;
pub mod points;
pub mod profile;
pub mod seams;
pub mod sleeve;
pub mod smooth;
pub mod split;
pub mod spread;
pub mod step;
pub mod steps;
pub mod turn;
pub mod unfold;

use crate::{Tool, ToolInfo};

/// The pattern-cutting tools, in the order the Schnitt panel shows them.
pub const TOOLS: &[ToolInfo] = &[
    ToolInfo { id: copy::ID, label: "Copy Out Tool", shortcut: None, icon: "dc-schnitt-copy" },
    ToolInfo { id: step::ID, label: "Steps Tool", shortcut: None, icon: "dc-schnitt-steps" },
    ToolInfo { id: point::ID, label: "Set Point Tool", shortcut: None, icon: "dc-schnitt-point" },
    ToolInfo { id: curve::ID, label: "Curve Tool", shortcut: None, icon: "dc-schnitt-curve" },
    ToolInfo { id: turn::ID, label: "Cut and Turn Tool", shortcut: None, icon: "dc-schnitt-turn" },
    ToolInfo { id: split::ID, label: "Divide Piece Tool", shortcut: None, icon: "dc-schnitt-split" },
    ToolInfo { id: spread::ID, label: "Spread Tool", shortcut: None, icon: "dc-schnitt-spread" },
    ToolInfo { id: unfold::ID, label: "Unfold Tool", shortcut: None, icon: "dc-schnitt-unfold" },
    ToolInfo { id: seams::ID, label: "Match Seams Tool", shortcut: None, icon: "dc-schnitt-seams" },
    ToolInfo { id: smooth::ID, label: "Round Out Lines Tool", shortcut: None, icon: "dc-schnitt-smooth" },
    ToolInfo { id: allowance::ID, label: "Seam Allowance Tool", shortcut: None, icon: "dc-schnitt-allowance" },
    ToolInfo { id: marks::ID, label: "Marks Tool", shortcut: None, icon: "dc-schnitt-marks" },
    ToolInfo { id: label::ID, label: "Label Tool", shortcut: None, icon: "dc-schnitt-label" },
    ToolInfo { id: facing::ID, label: "Facing Tool", shortcut: None, icon: "dc-schnitt-facing" },
    ToolInfo { id: placket::ID, label: "Button Stand Tool", shortcut: None, icon: "dc-schnitt-placket" },
    ToolInfo { id: sleeve::ID, label: "Sleeve Tool", shortcut: None, icon: "dc-schnitt-sleeve" },
    ToolInfo { id: lapel::ID, label: "Lapel Collar Tool", shortcut: None, icon: "dc-schnitt-lapel" },
    ToolInfo { id: "schnittCollar", label: "Collars and Hoods Tool", shortcut: None, icon: "dc-schnitt-collar" },
    ToolInfo { id: "schnittShape", label: "Shape and Length Tool", shortcut: None, icon: "dc-schnitt-shape" },
    ToolInfo { id: "schnittParts", label: "Pieces from Measures Tool", shortcut: None, icon: "dc-schnitt-parts" },
    ToolInfo { id: "schnittDarts", label: "Darts Tool", shortcut: None, icon: "dc-schnitt-darts" },
    ToolInfo { id: "schnittPleats", label: "Pleats and Gathers Tool", shortcut: None, icon: "dc-schnitt-pleats" },
    ToolInfo { id: "schnittArms", label: "Sleeve Shapes Tool", shortcut: None, icon: "dc-schnitt-arms" },
    ToolInfo { id: "schnittTops", label: "Blouses and Tops Tool", shortcut: None, icon: "dc-schnitt-tops" },
    ToolInfo { id: "schnittTailored", label: "Jackets, Waistcoats and Shirts Tool", shortcut: None, icon: "dc-schnitt-tailored" },
    ToolInfo { id: "schnittSkirts", label: "Skirts Tool", shortcut: None, icon: "dc-schnitt-skirts" },
    ToolInfo { id: "schnittTrousers", label: "Trousers Tool", shortcut: None, icon: "dc-schnitt-trousers" },
    ToolInfo { id: "schnittDetails", label: "Closures and Details Tool", shortcut: None, icon: "dc-schnitt-details" },
    ToolInfo { id: "schnittLining", label: "Lining and Facings Tool", shortcut: None, icon: "dc-schnitt-lining" },
    ToolInfo { id: "schnittCompare", label: "Compare Seams Tool", shortcut: None, icon: "dc-schnitt-compare" },
    ToolInfo { id: "schnittFit", label: "Fitting a Figure Tool", shortcut: None, icon: "dc-schnitt-fit" },
    ToolInfo { id: "schnittSizes", label: "Sizes Tool", shortcut: None, icon: "dc-schnitt-sizes" },
    ToolInfo { id: pocket::ID, label: "Pocket Tool", shortcut: None, icon: "dc-schnitt-pocket" },
];

/// Create a pattern-cutting tool by id (None = not one of them).
pub fn create(id: &str) -> Option<Box<dyn Tool>> {
    Some(match id {
        allowance::ID => Box::new(allowance::AllowanceTool::default()),
        copy::ID => Box::new(copy::CopyTool::default()),
        curve::ID => Box::new(curve::CurveTool::default()),
        facing::ID => Box::new(facing::FacingTool::default()),
        label::ID => Box::new(label::LabelTool::default()),
        lapel::ID => Box::new(lapel::LapelTool::default()),
        marks::ID => Box::new(marks::MarkTool::default()),
        placket::ID => Box::new(placket::PlacketTool::default()),
        pocket::ID => Box::new(pocket::PocketTool::default()),
        point::ID => Box::new(point::PointTool::default()),
        seams::ID => Box::new(seams::SeamTool::default()),
        sleeve::ID => Box::new(sleeve::SleeveTool::default()),
        smooth::ID => Box::new(smooth::SmoothTool::default()),
        split::ID => Box::new(split::SplitTool::default()),
        spread::ID => Box::new(spread::SpreadTool::default()),
        step::ID => Box::new(step::StepTool::default()),
        turn::ID => Box::new(turn::TurnTool::default()),
        unfold::ID => Box::new(unfold::UnfoldTool::default()),
        id => Box::new(book::BookTool::of(id)?),
    })
}

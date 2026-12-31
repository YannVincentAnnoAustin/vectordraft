//! The three areas a pattern goes through, chosen at the top right of the window: Drafting, Pattern
//! Pieces and Layout. Each is a built-in workspace ([`crate::workspaces`]) with the tools and panels
//! for its part of the work. Choosing one never changes the document.
//!
//! The buttons of an area's toolbar are tools and commands, each with an icon of its own. An id that
//! nothing answers to yet is left out, so a list may name a tool before the tool exists.

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::ui::primitives::IconSpec;
use craft::ui::rails::{RailTool, SlotId};
use serde::{Deserialize, Serialize};
use vectorcraft_tools::schnitt::{
    allowance, copy, curve, facing, label, lapel, marks, placket, pocket, point, seams, sleeve, smooth, split, spread, step, turn, unfold,
};
use vectorcraft_tools::tool_info;

use super::layout::{LAY_OUT, PRINT, SAVE_PDF};
use crate::VectorcraftApp;
use crate::state::UiState;

/// A part of the work on a pattern, with a toolbar of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Area {
    /// Drawing: basic blocks, lines, and everything that changes a piece's shape.
    Drafting,
    /// The steps of the pattern, and finishing the pieces: seam allowance, marks and labels.
    Pieces,
    /// Placing the pieces on paper and printing them.
    Layout,
}

/// Groups of buttons, each under its caption.
type Groups = &'static [(&'static str, &'static [&'static str])];

impl Area {
    /// The areas in the order the work goes, as the switch shows them.
    pub const ALL: [Area; 3] = [Area::Drafting, Area::Pieces, Area::Layout];

    /// The name of the area's workspace, in English.
    pub fn name(self) -> &'static str {
        match self {
            Area::Drafting => "Drafting",
            Area::Pieces => "Pattern Pieces",
            Area::Layout => "Layout",
        }
    }

    /// The columns of the area's toolbar: Drafting has more buttons than a 900 point high window holds
    /// one below the other.
    pub fn columns(self) -> u16 {
        match self {
            Area::Drafting => 2,
            Area::Pieces | Area::Layout => 1,
        }
    }

    /// The toolbar's tools and commands, in groups under their captions.
    pub(crate) fn groups(self) -> Groups {
        match self {
            // An even number in a group fills the rows of the two columns.
            Area::Drafting => &[
                ("Select", &["selection", "directSelection"]),
                ("Draw", &["pen", "curvature", "lineSegment", "rectangle", "ellipse", "scissors"]),
                ("Modify", &["rotate", "reflect"]),
                ("Type", &["measure", "type"]),
                ("Navigate", &["hand", "zoom"]),
                (
                    super::NAME,
                    &[
                        super::CHOOSE_BLOCK,
                        copy::ID,
                        point::ID,
                        curve::ID,
                        turn::ID,
                        split::ID,
                        spread::ID,
                        seams::ID,
                        smooth::ID,
                        sleeve::ID,
                        facing::ID,
                        placket::ID,
                        lapel::ID,
                        pocket::ID,
                        unfold::ID,
                    ],
                ),
                (
                    super::book::NAME,
                    &[
                        "schnittCollar",
                        "schnittShape",
                        "schnittDarts",
                        "schnittPleats",
                        "schnittArms",
                        "schnittTops",
                        "schnittTailored",
                        "schnittSkirts",
                        "schnittTrousers",
                        "schnittDetails",
                        "schnittParts",
                        "schnittLining",
                        "schnittCompare",
                        "schnittFit",
                        "schnittSizes",
                    ],
                ),
            ],
            Area::Pieces => &[
                ("Select", &["selection", "directSelection"]),
                (
                    super::NAME,
                    &[step::ID, STEP, allowance::ID, marks::ID, label::ID, unfold::ID, split::ID, "schnittLining", "schnittCompare", "schnittSizes"],
                ),
                ("Type", &["type", "measure"]),
                ("Navigate", &["hand", "zoom"]),
            ],
            Area::Layout => &[
                ("Select", &["selection", "rotate"]),
                ("Type", &["measure", "type"]),
                ("Navigate", &["hand", "zoom"]),
                ("Print", &[LAY_OUT, SAVE_PDF, PRINT]),
            ],
        }
    }

    /// The toolbar's slots as [`crate::toolbar::slots`] gives them: one button each, a group's caption
    /// on its first. A tool whose functions are all still missing gets none.
    pub(crate) fn slots(self) -> Vec<(Option<&'static str>, Vec<&'static str>)> {
        let of = |(caption, ids): &(&'static str, &'static [&'static str])| {
            let mut caption = Some(*caption);
            ids.iter()
                .filter(|id| super::book::has_functions(id))
                .filter_map(|id| button(id))
                .map(|id| (caption.take(), vec![id]))
                .collect::<Vec<_>>()
        };
        self.groups().iter().flat_map(of).collect()
    }
}

/// Whether the steps of a pattern are shown and arranged here: in Pattern Pieces, and in a workspace without an area.
/// A workspace of the user's own has the area it was saved from. They are made in every area.
pub(crate) fn has_steps(ui: &UiState) -> bool {
    steps_in(ui.toolbar_area)
}

/// [`has_steps`] for a workspace of `area`, or of none.
pub(crate) fn steps_in(area: Option<Area>) -> bool {
    area.is_none_or(|area| area == Area::Pieces)
}

/// Goes to Pattern Pieces unless the steps are here already ([`has_steps`]).
pub(crate) fn go_to_steps(app: &mut VectorcraftApp) -> Result<(), String> {
    if !has_steps(&app.ui) {
        crate::workspaces::switch(app, Area::Pieces.name())?;
    }
    Ok(())
}

/// `caption` if an area's toolbar has a group under it.
pub(crate) fn caption(name: &str) -> Option<&'static str> {
    Area::ALL.iter().flat_map(|a| a.groups()).map(|(caption, _)| *caption).find(|c| *c == name)
}

pub(crate) const STEP: &str = "schnitt.step";

/// The commands that have a button in an area's toolbar, each with its icon.
const COMMANDS: [(&str, &str); 5] = [
    (super::CHOOSE_BLOCK, "dc-schnitt-block"),
    (STEP, "dc-schnitt-step"),
    (LAY_OUT, "dc-schnitt-layout"),
    (SAVE_PDF, "dc-schnitt-pdf"),
    (PRINT, "printer"),
];

/// The id a toolbar button goes by: a tool's id, or the id of a command that has a button. `None` for
/// any other id.
pub(crate) fn button(id: &str) -> Option<&'static str> {
    tool_info(id).map(|t| t.id).or_else(|| COMMANDS.iter().map(|c| c.0).find(|c| *c == id))
}

/// The rail button that runs the command `id`; `None` when `id` is no command with a button.
pub(crate) fn command_button(id: &str) -> Option<RailTool<String>> {
    let (id, icon) = COMMANDS.iter().find(|c| c.0 == id)?;
    Some(RailTool::new((*id).to_owned(), CommandRef::new(*id)).icon(IconSpec::svg(IconId::new(icon))))
}

/// The slot number of the command `id`'s button, above every tool's and below `SlotId::MAX`, which
/// stands for no slot.
pub(crate) fn command_slot(id: &str) -> Option<SlotId> {
    let at = COMMANDS.iter().position(|c| c.0 == id)?;
    SlotId::try_from(at).ok().map(|at| SlotId::MAX - 1 - at)
}

#[cfg(test)]
mod tests;

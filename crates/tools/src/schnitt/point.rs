//! The Set Point tool: a point on a line, as far from the nearest corner as the pointer says or as is typed.
//! It divides the line and leaves its shape alone.

use craft_geom::Point;
use schnitt_kern::Line;
use schnitt_kern::measure::seams;
use schnitt_kern::points::{PointError, between, divided, place_from};
use schnitt_kern::shape::Place;
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::to_pt;
use super::pick::{middle_of, path_of};
use super::points::{change_kind, line_at, marks};
use crate::value_box::ValueCell;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittPoint";
pub const COMMAND: &str = "schnitt.point";
pub const NO_LINE: &str = "Point at a line first";

const MEASURED: [u8; 3] = [230, 90, 20];
const REST: [u8; 3] = [0, 120, 215];
/// The longest measure that can be typed, in characters and in centimetres.
const MAX_CHARS: usize = 8;
const LONGEST: f64 = 1000.0;

#[derive(Default)]
pub struct PointTool {
    hover: Option<Point>,
    /// The measure as it is typed (cm).
    typed: String,
}

/// Where a point would go.
struct Aim {
    id: NodeId,
    line: Line,
    /// The corner it is measured from (cm).
    corner: Point,
    place: Result<Place, PointError>,
}

impl PointTool {
    fn measure(&self) -> Option<f64> {
        self.typed.replace(',', ".").parse().ok().filter(|v: &f64| (0.0..=LONGEST).contains(v))
    }

    fn aim(&self, cx: &ToolContext) -> Option<Aim> {
        let (l, at) = line_at(cx, self.hover?)?;
        let b = between(&l.line, &at)?;
        let k = b.nearer();
        let from = *b.corners.get(k)?;
        let corner = l.line.nodes.get(from)?.p;
        let place = match self.measure() {
            Some(cm) => place_from(&l.line, from, k == 0, cm),
            None => Ok(at),
        };
        Some(Aim { id: l.id, line: l.line, corner, place })
    }

    fn set(&mut self, cx: &ToolContext) -> Vec<Action> {
        if !self.typed.is_empty() && self.measure().is_none() {
            return vec![Action::Status("Type a measure in cm".into())];
        }
        let Some(aim) = self.aim(cx) else { return vec![Action::Status(NO_LINE.into())] };
        let at = match aim.place {
            Ok(place) => to_pt(place.p),
            Err(e) => return vec![Action::Status(e.to_string())],
        };
        let mut p = json!({ "id": aim.id.0, "at": [at.x, at.y] });
        if let Some(cm) = self.measure() {
            let from = to_pt(aim.corner);
            (p["distance"], p["from"]) = (json!(cm), json!([from.x, from.y]));
        }
        self.typed.clear();
        vec![Action::Exec(COMMAND.into(), p), Action::Status(String::new())]
    }
}

impl Tool for PointTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                self.hover = Some(ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.hover = Some(ev.pos);
                self.set(cx)
            }
            _ => vec![],
        }
    }

    fn secondary(&mut self, cx: &ToolContext, at: Point, _mods: Mods) -> Option<Vec<Action>> {
        change_kind(cx, at)
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => return self.set(cx),
            ToolKey::Backspace | ToolKey::Delete => {
                self.typed.pop();
            }
            ToolKey::Escape => {
                self.typed.clear();
                return vec![Action::Status(String::new())];
            }
            ToolKey::Digit(d) => return self.text_input(cx, &d.to_string()),
            _ => {}
        }
        vec![]
    }

    fn value_box_open(&self) -> bool {
        self.hover.is_some()
    }

    fn value_box_takes(&self, text: &str) -> bool {
        self.value_box_open() && text.chars().any(|c| c.is_ascii_digit() || (matches!(c, ',' | '.') && !self.typed.is_empty()))
    }

    fn text_input(&mut self, _cx: &ToolContext, text: &str) -> Vec<Action> {
        if self.value_box_open() {
            let room = MAX_CHARS.saturating_sub(self.typed.len());
            self.typed.extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).take(room));
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        matches!(key, ToolKey::Escape | ToolKey::Enter | ToolKey::Backspace | ToolKey::Delete) && !self.typed.is_empty()
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !self.typed.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out = vec![];
        let aim = self.aim(cx);
        if let Some(aim) = &aim {
            if let Ok(place) = &aim.place
                && let Ok((line, i)) = divided(&aim.line, place)
            {
                let from = |s: &schnitt_kern::measure::Seam| if s.to == i { s.start } else { s.end };
                let mut beside: Vec<_> = seams(&line).into_iter().filter(|s| s.from == i || s.to == i).collect();
                beside.sort_by(|a, b| from(a).distance(aim.corner).total_cmp(&from(b).distance(aim.corner)));
                for (s, color, width) in beside.iter().zip([(MEASURED, 3.0), (REST, 1.5)]).map(|(s, (color, width))| (s, color, width)) {
                    out.push(Overlay::Path { path: path_of(&line, s), color, width, dashed: false });
                    out.push(Overlay::Label { p: middle_of(&line, s), text: format!("{:.2} cm", s.length), color });
                }
                out.extend(marks(&aim.line));
                out.push(Overlay::Anchor { p: to_pt(place.p), color: MEASURED, filled: true, size: 8.0 });
            } else {
                out.extend(marks(&aim.line));
            }
        }
        if let Some(p) = self.hover.filter(|_| !self.typed.is_empty()) {
            let invalid = self.measure().is_none() || aim.is_some_and(|a| a.place.is_err());
            let cell = ValueCell { name: "Distance (cm)", text: self.typed.replace(',', "."), typed: true, active: true, selected: false, invalid };
            out.push(Overlay::ValueBox { cells: vec![cell], from: p, to: p, room: None });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `distance`: the measure typed (cm), null for the pointer's own place.
    fn options(&self) -> Value {
        json!({ "distance": self.measure() })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "distance" if value.is_null() => Ok(()),
            "distance" => crate::option_check::number(key, value, 0.0, LONGEST),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if key == "distance" {
            self.typed = value.as_f64().map_or_else(String::new, |v| v.to_string());
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }
}

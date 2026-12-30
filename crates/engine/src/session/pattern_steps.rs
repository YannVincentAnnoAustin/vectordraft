//! Every change to a pattern piece makes a step of the pattern: this looks at what an undo step changed, once it is
//! recorded, and lets the state before stay beside it ([`follow`]).

use serde_json::{Value, json};

use super::{Arc, Document, Session};
use crate::cmd::pattern_steps::{Edit, Followed, NewStep, follow, how, open, text_of};

/// The active document before something that may edit it.
pub(super) struct Before {
    uid: u64,
    doc: Arc<Document>,
    step: (u64, u64),
}

impl Session {
    /// Does a change to a piece make a new step?
    pub fn makes_steps(&self) -> bool {
        self.prefs.pattern_steps.unwrap_or(self.steps_by_default)
    }

    /// Is a pattern kept in steps, also while a change goes into the piece itself?
    pub fn keeps_steps(&self) -> bool {
        self.steps_by_default || self.makes_steps()
    }

    /// A pattern from before there were steps has one for each of its pages.
    pub(super) fn open_pattern(&self, doc: &mut Document) {
        if self.steps_by_default {
            open(doc);
        }
    }

    /// The step that the last edit made or went into, once, with the document it is in.
    pub fn take_new_step(&mut self) -> Option<(u64, NewStep)> {
        self.new_step.take()
    }

    /// What [`Session::pattern_changed`] compares with. Nothing inside another command or an interaction, which ends
    /// with an edit of its own.
    pub(super) fn before_pattern(&self) -> Option<Before> {
        let st = self.active().filter(|st| self.depth == 0 && st.interaction.is_none())?;
        Some(Before { uid: st.uid, doc: st.doc.clone(), step: st.history.step() })
    }

    /// The document as it was when the open interaction began.
    pub(super) fn before_interaction(&self) -> Option<Before> {
        let st = self.active().filter(|_| self.depth == 0)?;
        Some(Before { uid: st.uid, doc: st.interaction.as_ref()?.doc.clone(), step: st.history.step() })
    }

    /// The command `id` made an undo step out of `before`: put what it changed of the pattern into the steps.
    pub(super) fn pattern_changed(&mut self, before: &Before, id: &str, params: &Value) -> Option<Value> {
        let by_hand = how(id, params)?;
        let (anew, kept) = (self.makes_steps(), self.keeps_steps());
        let words = self.words;
        let st = self.active().filter(|st| st.uid == before.uid && st.interaction.is_none() && st.history.step() != before.step)?;
        if Arc::ptr_eq(&st.doc, &before.doc) {
            return None;
        }
        let foreign = id == "file.place" || (id.starts_with("edit.paste") && self.clipboard.source_doc != Some(st.uid));
        let label = st.history.undo.last().map(|e| e.label.clone()).unwrap_or_default();
        let edit = Edit { by_hand, anew, kept, text: text_of(id, params, &label, by_hand, words), words, foreign, cut: id == "edit.cut" };
        let st = self.active_mut()?;
        let mut doc = Document::clone(&st.doc);
        // What cannot be put into steps stays as the command left it.
        let made = match follow(&before.doc, &mut doc, &edit).ok()? {
            Followed::Not => return None,
            Followed::Kept => None,
            Followed::Step(made) => Some(made),
        };
        if !super::doc_sane(&doc, &st.selection) {
            return None;
        }
        st.doc = Arc::new(doc);
        let now = st.doc.clone();
        st.history.recost_last(&now);
        st.selection.prune(&now);
        st.revision += 1;
        let made = made?;
        st.active_artboard = Some(made.board);
        // A piece that went on outside of the isolated group is there to be worked on.
        if let Some(isolated) = st.isolation
            && made.moved.iter().any(|(id, _)| !now.ancestry(*id).into_iter().flatten().any(|a| a == isolated))
        {
            st.end_edit_isolation();
        }
        let uid = st.uid;
        let (by, b) = (made.by.unwrap_or_default(), made.bounds);
        for (id, farther) in &made.moved {
            self.tool.pieces_moved(&[*id], by + *farther);
        }
        let told = json!({ "index": made.index, "by": [by.x, by.y], "bounds": [b.x0, b.y0, b.x1, b.y1] });
        self.new_step = Some((uid, made));
        Some(told)
    }
}

/// The result `r` of a command with the step that its change went into.
pub(super) fn told(mut r: Value, step: Option<Value>) -> Value {
    if let (Some(step), Some(out)) = (step, r.as_object_mut()) {
        // The pieces moved after the command said where they are.
        for (key, from) in [("bounds", "bounds"), ("index", "index")] {
            if out.contains_key(key) {
                out.insert(key.into(), step[from].clone());
            }
        }
        out.insert("step".into(), step);
    }
    r
}

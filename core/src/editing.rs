use std::ops::Range;

use crate::history::{Edit, EditKind, History};
use crate::text::{Document, Selection, Splice};

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub splices: Vec<Splice>,
    pub new_group: bool,
}

#[derive(Debug, Default)]
pub struct Text {
    pub document: Document,
    pub history: History,
}

impl Text {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            history: History::default(),
        }
    }

    fn edit(&mut self, range: Range<usize>, text: &str, kind: EditKind) -> (Outcome, usize) {
        let range = self.document.clamp_range(range);
        let after = self.document.typed(range.start, text);
        let before = self.document.slice(range.clone());
        let selection_before = self.document.selection;
        let splice = self.document.replace_fragment(range.clone(), &after);
        let end = range.start + after.utf16_len();
        self.document.selection = Selection::caret(end);
        let new_group = self.history.record(Edit {
            kind,
            at: range.start,
            before,
            after: &after,
            selection_before,
            selection_after: self.document.selection,
        });
        let outcome = Outcome {
            splices: vec![splice],
            new_group,
        };
        (outcome, range.start)
    }

    fn target(&self) -> Range<usize> {
        self.document
            .marked
            .clone()
            .unwrap_or_else(|| self.document.selection.range())
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str, kind: EditKind) -> Outcome {
        self.document.marked = None;
        let (outcome, _) = self.edit(range, text, kind);
        outcome
    }

    pub fn insert(&mut self, text: &str) -> Outcome {
        let composing = self.document.marked.is_some();
        let kind = if composing { EditKind::Compose } else { EditKind::Typing };
        let target = self.target();
        if !composing && self.document.starts_sentence(target.start) {
            self.history.close();
        }
        let (outcome, _) = self.edit(target, text, kind);
        self.document.marked = None;
        if composing {
            self.history.close();
        }
        outcome
    }

    pub fn delete_backward(&mut self) -> Outcome {
        let selection = self.document.selection.range();
        let range = match selection.is_empty() {
            true => self.document.grapheme_before(selection.start)..selection.start,
            false => selection,
        };
        if range.is_empty() {
            return Outcome::default();
        }
        let marked = self.document.marked.clone();
        let kind = if marked.is_some() { EditKind::Compose } else { EditKind::Typing };
        let removed = range.len();
        let (outcome, _) = self.edit(range, "", kind);
        self.document.marked = marked
            .map(|marked| marked.start..marked.end.saturating_sub(removed).max(marked.start))
            .filter(|marked| !marked.is_empty());
        outcome
    }

    pub fn set_marked(&mut self, text: &str, selected: Range<usize>) -> Outcome {
        let target = self.target();
        if text.is_empty() && target.is_empty() {
            self.document.marked = None;
            return Outcome::default();
        }
        let (outcome, start) = self.edit(target, text, EditKind::Compose);
        let length = text.encode_utf16().count();
        self.document.marked = (length > 0).then_some(start..start + length);
        let from = start + selected.start.min(length);
        let to = start + selected.end.min(length).max(selected.start.min(length));
        self.document.selection = Selection {
            anchor: from,
            focus: to,
            upstream: false,
        };
        outcome
    }

    pub fn unmark(&mut self) {
        self.document.marked = None;
        self.history.close();
    }

    pub fn select(&mut self, selection: Selection) {
        let anchor = self.document.clamp(selection.anchor);
        let focus = self.document.clamp(selection.focus);
        let moved = anchor != self.document.selection.anchor || focus != self.document.selection.focus;
        if moved && anchor == focus {
            self.history.close();
        }
        if moved {
            self.document.typing_bold = None;
        }
        self.document.selection = Selection {
            anchor,
            focus,
            upstream: selection.upstream,
        };
    }

    pub fn toggle_bold(&mut self) -> Outcome {
        let selection = self.document.selection;
        let range = self.document.clamp_range(selection.range());
        let bold = !self.document.is_bold(range.clone());
        if range.is_empty() {
            self.document.typing_bold = Some(bold);
            return Outcome::default();
        }
        let before = self.document.slice(range.clone());
        let after = before.clone().emboldened(bold);
        let splice = self.document.replace_fragment(range.clone(), &after);
        self.document.selection = selection;
        self.history.close();
        let new_group = self.history.record(Edit {
            kind: EditKind::Other,
            at: range.start,
            before,
            after: &after,
            selection_before: selection,
            selection_after: selection,
        });
        Outcome {
            splices: vec![splice],
            new_group,
        }
    }

    pub fn undo(&mut self) -> Option<Outcome> {
        let splices = self.history.undo(&mut self.document)?;
        Some(Outcome {
            splices,
            new_group: false,
        })
    }

    pub fn redo(&mut self) -> Option<Outcome> {
        let splices = self.history.redo(&mut self.document)?;
        Some(Outcome {
            splices,
            new_group: false,
        })
    }
}

#[cfg(test)]
mod tests;

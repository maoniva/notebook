use crate::text::{Document, Fragment, Selection, Splice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Typing,
    Compose,
    Replace,
    Other,
}

impl EditKind {
    pub fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Typing,
            1 => Self::Compose,
            2 => Self::Replace,
            _ => Self::Other,
        }
    }

    fn merges(self) -> bool {
        matches!(self, Self::Typing | Self::Compose)
    }
}

#[derive(Clone, Debug)]
struct Change {
    at: usize,
    before: Fragment,
    after: Fragment,
}

#[derive(Clone, Debug)]
struct Group {
    kind: EditKind,
    changes: Vec<Change>,
    selection_before: Selection,
    selection_after: Selection,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Group>,
    redo: Vec<Group>,
    open: bool,
}

pub struct Edit<'a> {
    pub kind: EditKind,
    pub at: usize,
    pub before: Fragment,
    pub after: &'a Fragment,
    pub selection_before: Selection,
    pub selection_after: Selection,
}

impl History {
    pub fn record(&mut self, edit: Edit) -> bool {
        self.redo.clear();
        let change = Change {
            at: edit.at,
            before: edit.before,
            after: edit.after.clone(),
        };
        if self.open
            && let Some(last) = self.undo.last_mut()
            && joins(last.kind, edit.kind)
        {
            last.changes.push(change);
            last.selection_after = edit.selection_after;
            return false;
        }
        self.undo.push(Group {
            kind: edit.kind,
            changes: vec![change],
            selection_before: edit.selection_before,
            selection_after: edit.selection_after,
        });
        self.open = edit.kind.merges();
        true
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, document: &mut Document) -> Option<Vec<Splice>> {
        self.open = false;
        let group = self.undo.pop()?;
        let splices = group
            .changes
            .iter()
            .rev()
            .map(|change| {
                let range = change.at..change.at + change.after.utf16_len();
                document.replace_fragment(range, &change.before)
            })
            .collect();
        document.selection = group.selection_before;
        document.marked = None;
        self.redo.push(group);
        Some(splices)
    }

    pub fn redo(&mut self, document: &mut Document) -> Option<Vec<Splice>> {
        self.open = false;
        let group = self.redo.pop()?;
        let splices = group
            .changes
            .iter()
            .map(|change| {
                let range = change.at..change.at + change.before.utf16_len();
                document.replace_fragment(range, &change.after)
            })
            .collect();
        document.selection = group.selection_after;
        document.marked = None;
        self.undo.push(group);
        Some(splices)
    }
}

fn joins(open: EditKind, next: EditKind) -> bool {
    matches!(
        (open, next),
        (EditKind::Typing, EditKind::Typing | EditKind::Replace) | (EditKind::Compose, EditKind::Typing | EditKind::Compose)
    )
}

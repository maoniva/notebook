use host_contract::{InputOffset, InputSelection};

use super::editing::{self, FieldEdit};
use super::{FieldClipboard, TextField, TextFieldResponse, changed_by_the_field, taken};

impl TextField {
    pub(super) fn apply(&mut self, edit: FieldEdit) -> TextFieldResponse {
        match edit {
            FieldEdit::Finish(end) => TextFieldResponse {
                taken: true,
                finished: Some(end),
                ..TextFieldResponse::default()
            },
            FieldEdit::Nothing => taken(),
            FieldEdit::SelectAll => {
                self.composing = None;
                self.selection = InputSelection {
                    anchor: InputOffset(0),
                    head: InputOffset(self.text.len()),
                };
                changed_by_the_field(false)
            }
            FieldEdit::Copy | FieldEdit::Cut => {
                let range = self.selection.range();
                if range.start == range.end {
                    return taken();
                }
                let copied = self.text[range.start.0..range.end.0].to_owned();
                let mut response = if edit == FieldEdit::Cut {
                    self.replace(range, "");
                    changed_by_the_field(true)
                } else {
                    taken()
                };
                response.clipboard = Some(FieldClipboard::Write(copied));
                response
            }
            FieldEdit::Paste => TextFieldResponse {
                taken: true,
                clipboard: Some(FieldClipboard::Read),
                ..TextFieldResponse::default()
            },
            FieldEdit::Move {
                direction,
                unit,
                extend,
            } => {
                self.composing = None;
                let selection =
                    editing::moved(&self.text, self.selection, (direction, unit), extend);
                self.selection = selection;
                changed_by_the_field(false)
            }
            FieldEdit::Delete { direction, unit } => {
                let range = editing::deleted_range(&self.text, self.selection, direction, unit);
                if range.start == range.end {
                    return taken();
                }
                self.replace(range, "");
                changed_by_the_field(true)
            }
        }
    }
}

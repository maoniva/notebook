use notebook_model::{Selection, TextSelection};

use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook, ReadFirst, TextInputChange, ToolbarShowing};
use crate::caret_movement::SelectionWithCaretGoal;

/// Whether the selection is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionShowing {
    /// It is drawn wherever a selection is, such as in a window with the keyboard's focus.
    Drawn,
    /// It ended with the text input and left a caret that is not drawn: the platform ended the text input, or the app
    /// stopped it on a host whose platform runs the selection gestures.
    Ended,
}

impl InterfaceModel {
    /// Whether the selection has ended with the text input, as [`SelectionShowing::Ended`] says, which leaves a caret
    /// that is not drawn until the selection is set again.
    #[must_use]
    pub const fn selection_ended(&self) -> bool {
        matches!(self.selection_showing, SelectionShowing::Ended)
    }

    pub(super) const fn set_selection(&mut self, selection: Selection) {
        self.set_selection_with_caret_goal(Some(SelectionWithCaretGoal::new(selection)));
    }

    pub(super) const fn set_selection_with_caret_goal(
        &mut self,
        selection: Option<SelectionWithCaretGoal>,
    ) {
        self.selection = selection;
        self.selection_showing = SelectionShowing::Drawn;
    }

    pub(super) fn end_selection(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.finish_composition(applying)?;
        self.toolbar = ToolbarShowing::Hidden;
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        if !selection.is_caret() {
            let caret = TextSelection::caret(selection.text().head);
            self.let_go_of_typing_format_unless(caret);
            self.set_text_selection(caret);
            applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        }
        self.selection_showing = SelectionShowing::Ended;
        Ok(true)
    }
}

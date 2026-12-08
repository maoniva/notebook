use super::wrapped::{FocusRequest, ViewsSeen};
use crate::{ControlId, FocusCause};

/// A wrapped control's own focus request, before and while the kit carries it out, with its keyboard raise.
///
/// The raise asks for the on-screen keyboard once the focus reaches the text control the wrapped control runs text
/// input for, and lives only as long as a request for that control. It serves the notebook's one wrapped screen and
/// goes with it, once the notebook view is a view (#528).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrappedFocusRequest {
    text_control: ControlId,
    state: AskedState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AskedState {
    NothingAsked,
    Asked {
        control: ControlId,
        cause: FocusCause,
        keyboard_rises: bool,
    },
    UnderWayToTextControl {
        keyboard_rises: bool,
    },
}

impl WrappedFocusRequest {
    /// Holds nothing yet, for a wrapped control whose text input runs while `text_control` has the focus.
    #[must_use]
    pub const fn for_text_control(text_control: ControlId) -> Self {
        Self {
            text_control,
            state: AskedState::NothingAsked,
        }
    }

    /// Asks for the focus to move to `control`, replacing what was asked before; asking for the control the focus is
    /// already on, `focused`, holds nothing. Only a new ask for the text control keeps a raise.
    pub fn ask(&mut self, control: ControlId, cause: FocusCause, focused: Option<ControlId>) {
        if focused == Some(control) {
            self.state = AskedState::NothingAsked;
            return;
        }
        let keyboard_rises = control == self.text_control && self.keyboard_rises();
        self.state = AskedState::Asked {
            control,
            cause,
            keyboard_rises,
        };
    }

    /// Asks for the keyboard to rise once the focus reaches the text control, while a request for it is asked or under
    /// way; with none, the raise is not held.
    pub fn raise_keyboard_on_arrival(&mut self) {
        match &mut self.state {
            AskedState::Asked {
                control,
                keyboard_rises,
                ..
            } if *control == self.text_control => *keyboard_rises = true,
            AskedState::UnderWayToTextControl { keyboard_rises } => *keyboard_rises = true,
            AskedState::NothingAsked | AskedState::Asked { .. } => {}
        }
    }

    /// Gives the kit the request asked, once.
    pub fn take(&mut self) -> Option<FocusRequest> {
        let AskedState::Asked {
            control,
            cause,
            keyboard_rises,
        } = self.state
        else {
            return None;
        };
        self.state = if control == self.text_control {
            AskedState::UnderWayToTextControl { keyboard_rises }
        } else {
            AskedState::NothingAsked
        };
        Some(FocusRequest::MoveTo { control, cause })
    }

    /// Settles a request under way by the first `views` that describe the text control, and says whether the keyboard
    /// rises: it does when they show the focus there and a raise was asked.
    pub fn keyboard_rises_as_views_settle(&mut self, views: &ViewsSeen) -> bool {
        let AskedState::UnderWayToTextControl { keyboard_rises } = self.state else {
            return false;
        };
        if !views.descriptions.describes(self.text_control) {
            return false;
        }
        self.state = AskedState::NothingAsked;
        keyboard_rises && views.focus.focused == self.text_control
    }

    const fn keyboard_rises(&self) -> bool {
        match self.state {
            AskedState::Asked { keyboard_rises, .. }
            | AskedState::UnderWayToTextControl { keyboard_rises } => keyboard_rises,
            AskedState::NothingAsked => false,
        }
    }
}

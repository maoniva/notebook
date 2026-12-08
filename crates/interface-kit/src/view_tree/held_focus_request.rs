use super::wrapped::{FocusRequest, ViewsSeen};
use crate::{ControlId, FocusCause};

/// A wrapped control's focus request, held until the kit's focus settles, with its keyboard raise.
///
/// The raise asks for the on-screen keyboard once the focus reaches the text control the wrapped control runs text
/// input for.
/// A raise lives only as long as the request for the text control it belongs to: a newer ask for another control
/// drops it, and so does a take after which the views, first describing the text control, show the focus elsewhere,
/// since the kit applies every request it took before it next tells the wrapped controls of the views. A raise asked
/// after the take and before the focus arrives is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldFocusRequest {
    text_control: ControlId,
    state: HeldState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeldState {
    NothingAsked,
    Asked {
        request: FocusRequest,
        keyboard_rises: bool,
    },
    TakenForTextControl {
        keyboard_rises: bool,
    },
}

impl HeldFocusRequest {
    /// Holds nothing yet, for a wrapped control whose text input runs while `text_control` has the focus.
    #[must_use]
    pub const fn raising_keyboard_for(text_control: ControlId) -> Self {
        Self {
            text_control,
            state: HeldState::NothingAsked,
        }
    }

    /// Asks for the focus to move to `control`, replacing what was asked before; asking for the control the focus is
    /// already on, `focused`, holds nothing. A raise held for the text control is kept only by a new ask for it.
    pub fn ask(&mut self, control: ControlId, cause: FocusCause, focused: Option<ControlId>) {
        if focused == Some(control) {
            self.state = HeldState::NothingAsked;
            return;
        }
        let keyboard_rises = control == self.text_control && self.keyboard_rises();
        self.state = HeldState::Asked {
            request: FocusRequest::MoveTo { control, cause },
            keyboard_rises,
        };
    }

    /// Asks for the keyboard to rise once the focus reaches the text control, while a request for it is held or under
    /// way; with none, the raise is not held.
    pub fn raise_keyboard_on_arrival(&mut self) {
        match &mut self.state {
            HeldState::Asked {
                request: FocusRequest::MoveTo { control, .. },
                keyboard_rises,
            } if *control == self.text_control => *keyboard_rises = true,
            HeldState::TakenForTextControl { keyboard_rises } => *keyboard_rises = true,
            HeldState::NothingAsked | HeldState::Asked { .. } => {}
        }
    }

    /// Gives the kit the request asked, once; a request for the text control stays under way, with its raise, until
    /// the views settle it.
    pub fn take(&mut self) -> Option<FocusRequest> {
        let HeldState::Asked {
            request,
            keyboard_rises,
        } = self.state
        else {
            return None;
        };
        self.state = match request {
            FocusRequest::MoveTo { control, .. } if control == self.text_control => {
                HeldState::TakenForTextControl { keyboard_rises }
            }
            FocusRequest::MoveTo { .. } | FocusRequest::BackToStart { .. } => {
                HeldState::NothingAsked
            }
        };
        Some(request)
    }

    /// Whether the keyboard rises now, as the kit tells of `views`: the first views after the take that describe the
    /// text control settle the request under way, raising the keyboard when they show the focus on the text control
    /// and dropping the raise otherwise. While the text control is not described, the request may still wait in the
    /// kit, and the raise is kept.
    pub fn raise_keyboard_now(&mut self, views: &ViewsSeen) -> bool {
        let HeldState::TakenForTextControl { keyboard_rises } = self.state else {
            return false;
        };
        if !views.descriptions.describes(self.text_control) {
            return false;
        }
        self.state = HeldState::NothingAsked;
        keyboard_rises && views.focus.focused == self.text_control
    }

    const fn keyboard_rises(&self) -> bool {
        match self.state {
            HeldState::Asked { keyboard_rises, .. }
            | HeldState::TakenForTextControl { keyboard_rises } => keyboard_rises,
            HeldState::NothingAsked => false,
        }
    }
}

use host_contract::{EditMenu, HostAbilities, PointerKind};
use interface_kit::{
    BarButtonContent, Letters, PASTE_CONTROL_VERSIONS, Theme, Version, paste_control_version_on,
};
use notebook_editor::{NamedAction, action_named};
use notebook_model::Kind;
use text_layout::Fonts;

use crate::controls::{
    ControlFace, ControlGroup, FINGER_CONTROLS, MOUSE_CONTROLS, NextList, ToolbarControl,
};
use crate::{SelectionHolds, ToolbarState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Run(NamedAction),
    List,
    More,
    PlatformPaste,
}

/// A control the bar can hold, and what a press on it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarControl {
    pub listed: ToolbarControl,
    pub press: Press,
}

/// The controls the bar can hold on a host with `abilities`, from the leading end.
pub fn controls_for(abilities: HostAbilities) -> Vec<BarControl> {
    let all = match abilities.primary_pointer {
        PointerKind::Finger => FINGER_CONTROLS,
        PointerKind::Mouse | PointerKind::Pen => MOUSE_CONTROLS,
    };
    let paste_control = paste_control_version_on(PASTE_CONTROL_VERSIONS, &abilities);
    all.iter()
        .filter(|control| {
            control.group != ControlGroup::More || abilities.edit_menu != EditMenu::None
        })
        .map(|control| BarControl {
            listed: *control,
            press: press_of(control, paste_control),
        })
        .collect()
}

fn press_of(control: &ToolbarControl, paste_control: Version) -> Press {
    match control.name {
        "list" => Press::List,
        "more" => Press::More,
        "paste" if paste_control == Version::Platform => Press::PlatformPaste,
        name => Press::Run(
            action_named(name)
                .unwrap_or_else(|| {
                    panic!("the toolbar control {name:?} names no action from the table")
                })
                .action,
        ),
    }
}

impl BarControl {
    /// What it shows while the toolbar shows `state`, in `theme`.
    pub fn content(
        self,
        fonts: &mut Fonts,
        theme: &Theme,
        state: ToolbarState,
    ) -> BarButtonContent {
        let label = self.listed.label;
        match (self.press, self.listed.face) {
            (Press::List, _) => {
                BarButtonContent::pictured(label, NextList::after(state.kind).picture())
            }
            (Press::PlatformPaste, ControlFace::Word(word)) => {
                BarButtonContent::worded_room(fonts, word, theme)
            }
            (_, ControlFace::Letters(text, style)) => {
                BarButtonContent::lettered(fonts, label, Letters { text, style }, theme)
            }
            (_, ControlFace::Word(word)) => BarButtonContent::worded(fonts, word, theme),
            (Press::More, ControlFace::Picture(picture)) => {
                BarButtonContent::pictured(label, picture).opening_menu()
            }
            (_, ControlFace::Picture(picture)) => BarButtonContent::pictured(label, picture),
            (_, ControlFace::Segment(text)) => BarButtonContent::segment(fonts, label, text, theme),
        }
    }

    /// Whether the bar holds it while the toolbar shows `state`. For a note date alone it holds Copy alone.
    pub const fn shows_in_row(self, state: ToolbarState) -> bool {
        if matches!(state.selection, SelectionHolds::NoteDate) {
            return matches!(self.listed.group, ControlGroup::Copy);
        }
        match self.listed.group {
            ControlGroup::Cut | ControlGroup::Copy => {
                !matches!(state.selection, SelectionHolds::Caret)
            }
            ControlGroup::Paste => state.clipboard_holds_paste,
            ControlGroup::SelectAll => matches!(state.selection, SelectionHolds::Characters),
            ControlGroup::Formats
            | ControlGroup::List
            | ControlGroup::Indents
            | ControlGroup::Headings
            | ControlGroup::UndoAndRedo
            | ControlGroup::More => true,
        }
    }

    /// How it stands while the toolbar shows `state`.
    pub fn standing(self, state: ToolbarState) -> ControlStanding {
        let (on, enabled) = match self.press {
            Press::Run(NamedAction::ToggleFormat(format)) => (state.formats.contains(format), true),
            Press::Run(NamedAction::SetKind(kind)) => (
                state.kind.map(Kind::unchecked) == Some(kind.unchecked()),
                true,
            ),
            Press::Run(NamedAction::Undo) => (false, state.can_undo),
            Press::Run(NamedAction::Redo) => (false, state.can_redo),
            Press::Run(_) | Press::List | Press::More | Press::PlatformPaste => (false, true),
        };
        ControlStanding { on, enabled }
    }
}

/// Whether a control is shown on, and whether it takes a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlStanding {
    /// It is shown on, such as a format that the selection has.
    pub on: bool,
    /// It takes a press.
    pub enabled: bool,
}

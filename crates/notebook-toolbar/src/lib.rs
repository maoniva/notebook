//! The toolbar, built from interface kit controls that name actions, and where it floats.
//!
//! [`FINGER_CONTROLS`] and [`MOUSE_CONTROLS`] list the toolbar's controls for each pointer, each naming an action
//! from the action table or being the list control or the more control. [`Toolbar`] says which of them its one row
//! holds for the selection's state, how each stands, which action a press names, and where the bar and its menu are.
//! Its views ([`toolbar_views`]) show it as the kit's bar, floating over the notebook view, whose row scrolls sideways
//! by the scroller [`TOOLBAR_ROW_SCROLLER`] when it is wider than the bar, and the more control's menu as another.
//! [`ToolbarPlacement`] decides where the toolbar floats beside the selection, and keeps it still while the person
//! formats. [`still_toolbar_bar`] is the bar's views mounted apart from the app's.
//!
//! [`NewNoteBar`] is the bar of one button that makes a new note, and [`NewNoteBarValues`] the values its views read.
//! [`spelling_menu_items`] are the choices for a misspelled word, [`SpellingBar`] the bar of them where a finger tapped
//! the word, and [`SpellingChoicesValues`] the values that the views of the bar and of the menu read.
//! [`ButtonsTakenAsPrimary`] gives that bar each button of a mouse as the primary one.

mod bar_controls;
mod controls;
mod mouse_buttons;
mod new_note_bar;
mod pictures;
mod placement;
mod spelling_bar;
mod spelling_choices;
mod toolbar;
mod toolbar_bar;
mod toolbar_items;
mod toolbar_views;

pub use bar_controls::ControlStanding;
pub use controls::{
    ControlFace, ControlGroup, FINGER_CONTROLS, MORE_MENU, MOUSE_CONTROLS, OPEN_EDIT_MENU,
    OWN_CONTROL_NAMES, ToolbarControl,
};
pub use mouse_buttons::ButtonsTakenAsPrimary;
pub use new_note_bar::{NEW_NOTE_BAR_BUTTON, NewNoteBar, NewNoteBarValues, new_note_bar_size};
pub use placement::{
    BarToPlace, PlacedBar, PlacementInput, SelectionOnScreen, ToolbarPlacement, ToolbarRoom,
    placement_input, selection_keeps_toolbar_place, toolbar_grows_from, toolbar_reach_below_caret,
    width_for_toolbar,
};
pub use spelling_bar::{SPELLING_BAR_SCROLLER, SpellingBar, SpellingBarKey, closes_spelling_bar};
pub use spelling_choices::{
    SpellingChoicesValues, SpellingMenuItem, leaves_spelling_choices_waited_for,
    spelling_menu_items,
};
pub use toolbar::{MoreMenu, SelectionHolds, Toolbar, ToolbarState};
pub use toolbar_bar::{
    PasteControlComing, TOOLBAR_ROW_SCROLLER, ToolbarBarValues, still_toolbar_bar,
};
pub use toolbar_views::{ToolbarComingAndGoing, ToolbarProps, toolbar_views};

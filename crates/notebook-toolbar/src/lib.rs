//! The toolbar, built from interface kit controls that name actions, and where it floats.
//!
//! [`FINGER_CONTROLS`] and [`MOUSE_CONTROLS`] list the toolbar's controls for each pointer, each naming an action
//! from the action table or being the list control or the more control. [`Toolbar`] lays them out in one row on a
//! bar floating over the notebook view, whose row scrolls sideways in a scroll view of the kit's, named
//! [`TOOLBAR_ROW_SCROLLER`], when it is wider than the bar, shows the
//! selection's state on them and which of them apply, follows the pointer over them and says which action a press
//! names. Its views ([`toolbar_views`]) show the more control's menu as a bar of the kit's. [`ToolbarPlacement`]
//! decides where the toolbar floats beside the selection, and keeps it still while the person formats.
//! [`toolbar_bar`] is the bar with one look, as the kit's bar views.

mod bar_controls;
mod controls;
mod pictures;
mod placement;
mod row_scrolling;
mod toolbar;
mod toolbar_bar;
mod toolbar_describing;
mod toolbar_drawing;
mod toolbar_views;

pub use controls::{
    ControlFace, ControlGroup, FINGER_CONTROLS, MORE_MENU, MOUSE_CONTROLS, OPEN_EDIT_MENU,
    OWN_CONTROL_NAMES, ToolbarControl,
};
pub use placement::{
    PlacementInput, SelectionOnScreen, ToolbarPlacement, ToolbarRoom, placement_input,
    selection_keeps_toolbar_place, toolbar_grows_from, toolbar_reach_below_caret,
    width_for_toolbar,
};
pub use row_scrolling::TOOLBAR_ROW_SCROLLER;
pub use toolbar::{MoreMenu, SelectionHolds, Toolbar, ToolbarResponse, ToolbarState};
pub use toolbar_bar::{ToolbarBarLook, toolbar_bar, toolbar_control_names};
pub use toolbar_views::{ToolbarComingAndGoing, ToolbarProps, toolbar_views};

//! The toolbar, built from interface kit controls that name actions, and where it floats.
//!
//! [`TOOLBAR_CONTROLS`] lists the toolbar's controls, each naming an action from the action table, and
//! [`Toolbar`] lays them out in rows of whole groups floating over the notebook view, shows the selection's state on
//! them, follows the pointer over them and says which action a press names. [`ToolbarPlacement`] decides where the
//! toolbar floats beside the selection, and keeps it still while the person formats.

mod placement;
mod toolbar;

pub use placement::{
    PlacementInput, SelectionOnScreen, ToolbarPlacement, ToolbarRoom, placement_input,
    selection_keeps_toolbar_place, toolbar_reach_below_caret,
};
pub use toolbar::{
    ControlGroup, TOOLBAR_CONTROLS, Toolbar, ToolbarControl, ToolbarResponse, ToolbarState,
};

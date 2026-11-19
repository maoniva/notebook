//! The toolbar, built from interface kit controls that name actions.
//!
//! [`TOOLBAR_CONTROLS`] lists the toolbar's controls, each naming an action from the action table, and
//! [`Toolbar`] lays them out as one row floating over the notebook view, follows the pointer over them and says
//! which action a press names.

mod toolbar;

pub use toolbar::{TOOLBAR_CONTROLS, Toolbar, ToolbarControl, ToolbarResponse};

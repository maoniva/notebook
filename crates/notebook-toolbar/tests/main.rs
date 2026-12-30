//! Tests of `notebook-toolbar` through its public interface.
//!
//! `selection_keeps_toolbar_place` is public so that its rule can be checked over many pairs of selections at once:
//! through `ToolbarPlacement::place` each pair would need a scene of its own in which keeping the place and placing
//! afresh put the toolbar in different places.

mod controls;
mod mouse_buttons;
mod placement;

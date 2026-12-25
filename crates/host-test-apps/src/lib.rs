//! Small apps that the hosts' tests run through each host's public interface.
//!
//! [`RecordingApp`] records every event its host sends it and answers with the requests a test gives;
//! [`DocumentApp`] holds one line of text as its text input document, for the hosts' text input; [`ControlsApp`] shows
//! one page of the interface kit's controls, for each control's own scripts; [`LayersApp`] draws a layer group whose
//! content number never changes, for the checks of layers.

mod animation_page;
mod bar_page;
mod calendar_page;
mod controls_app;
mod controls_page;
mod dialog_page;
mod document_app;
mod fade_page;
mod field_page;
mod form_page;
mod layers_app;
mod leaf_page;
mod list_page;
mod menu_page;
mod overlay_page;
mod page_parts;
mod panel_page;
mod recording_app;
mod spinner_page;
mod store_page;
mod views_page;

pub use animation_page::{AnimationAction, BOX_TRAVEL, EASED_MOVE_MILLIS, MoveKind};
pub use bar_page::{BAR_PAGE_BAR, BAR_PAGE_NARROW_BAR, BAR_PAGE_NARROW_BAR_WIDTH, BarPageButton};
pub use calendar_page::CALENDAR_BUTTON;
pub use controls_app::{ControlsAction, ControlsApp};
pub use controls_page::ControlsPage;
pub use dialog_page::{RENAME_BUTTON, THROW_AWAY_BUTTON};
pub use document_app::DocumentApp;
pub use fade_page::CARD_FADE_MILLIS;
pub use field_page::{FIELD_ORIGIN, FIELD_WIDTH};
pub use form_page::{FORM_FIELD_WIDTH, FORM_WIDE_VIEW_WIDTH};
pub use layers_app::{LayersApp, RowsChange};
pub use leaf_page::LeafPageButton;
pub use list_page::{LIST_PAGE_ROOM, LIST_PAGE_ROWS, LIST_PAGE_WIDTH};
pub use menu_page::{LOW_MENU_BUTTON_ABOVE_BOTTOM, MENU_BUTTON};
pub use overlay_page::{
    OPEN_OVERLAY_BUTTON, OPEN_WITH_FIELD_BUTTON, OPEN_WITH_MENU_BUTTON, OVERLAY_LINE_HEIGHT,
    OVERLAY_LINES, OVERLAY_MENU_BUTTON, OVERLAY_PANEL, OVERLAY_RENAME_BUTTON, OverlayAction,
    OverlayButton, OverlayPanelContents, PAGE_FIELD,
};
pub use panel_page::{OPEN_PANEL_BUTTON, PANEL_BODY_HEIGHT, PANEL_PAGE_LIST_TOP, PanelAction};
pub use recording_app::RecordingApp;
pub use spinner_page::SPINNER_ROUND_MILLIS;
pub use views_page::{PANE_MOVE, ViewsButton};

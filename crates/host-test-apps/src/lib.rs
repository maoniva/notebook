//! Small apps that the hosts' tests run through each host's public interface.
//!
//! [`RecordingApp`] records every event its host sends it and answers with the requests a test gives;
//! [`DocumentApp`] holds one line of text as its text input document, for the hosts' text input; [`ControlsApp`] shows
//! one page of the interface kit's controls, for each control's own scripts.

mod animation_page;
mod bar_page;
mod calendar_page;
mod controls_app;
mod controls_page;
mod dialog_page;
mod document_app;
mod field_page;
mod finger_tap;
mod form_page;
mod gestures_page;
mod list_page;
mod menu_page;
mod overlay_page;
mod panel_page;
mod paste_look;
mod recording_app;
mod sheet_page;
mod store_page;
mod views_page;

pub use animation_page::{AnimationAction, BOX_TRAVEL, EASED_MOVE_MILLIS, MoveKind};
pub use bar_page::{BAR_PAGE_BAR, BAR_PAGE_NARROW_BAR, BAR_PAGE_NARROW_BAR_WIDTH, BarPageButton};
pub use calendar_page::{CALENDAR_BUTTON, OUR_CALENDAR_BUTTON};
pub use controls_app::{
    ControlsAction, ControlsApp, LIST_PAGE_ROOM, LIST_PAGE_ROWS, LIST_PAGE_WIDTH,
};
pub use controls_page::ControlsPage;
pub use dialog_page::{OUR_RENAME_BUTTON, OUR_THROW_AWAY_BUTTON, RENAME_BUTTON, THROW_AWAY_BUTTON};
pub use document_app::DocumentApp;
pub use field_page::{FIELD_ORIGIN, FIELD_WIDTH};
pub use finger_tap::finger_tap;
pub use form_page::{FORM_FIELD_WIDTH, FORM_WIDE_VIEW_WIDTH};
pub use gestures_page::{
    GESTURE_BADGE, GESTURE_CARD, GESTURE_COVER_BUTTON, GESTURE_OLDER_BUTTON, GESTURE_PULL,
    GESTURE_TILE, GestureAction,
};
pub use menu_page::{LOW_MENU_BUTTON_ABOVE_BOTTOM, MENU_BUTTON, OUR_MENU_BUTTON};
pub use overlay_page::{
    OPEN_OVERLAY_BUTTON, OPEN_WITH_FIELD_BUTTON, OPEN_WITH_MENU_BUTTON, OVERLAY_LINE_HEIGHT,
    OVERLAY_LINES, OVERLAY_MENU_BUTTON, OVERLAY_PANEL, OVERLAY_RENAME_BUTTON, OverlayAction,
    OverlayButton, OverlayPanelContents, PAGE_FIELD,
};
pub use panel_page::{OPEN_PANEL_BUTTON, PANEL_BODY_HEIGHT, PANEL_PAGE_LIST_TOP, PanelAction};
pub use recording_app::RecordingApp;
pub use sheet_page::{
    OPEN_SHEET_BUTTON, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD, SHEET_CLOSE_BUTTON,
    SHEET_CONTENT_HEIGHT, SHEET_FIELD_ORIGIN, SHEET_FIELD_WIDTH, SHEET_FIRST_BUTTON, SHEET_HEIGHT,
    SHEET_PAGE_FIELD_ORIGIN, SHEET_PAGE_LIST_TOP, SHEET_SLIDER_ORIGIN, SHEET_SLIDER_WIDTH,
    SheetAction,
};
pub use views_page::{PANE_MOVE, ViewsButton};

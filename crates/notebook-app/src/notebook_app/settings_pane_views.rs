use interface_kit::{OverlayOfViews, PageBehindSheet, PlatformSheet, View};
use notebook_settings_pane::{
    SETTINGS_PANE_HEIGHT_IN_SHEET, SettingsPaneAction, settings_pane, settings_pane_in_sheet,
};
use reactive_values::{Derived, Readable, derived};

use super::RootValues;
use super::app_news::AppNews;

fn settings_pane_floats(values: &RootValues) -> Derived<bool> {
    let open = values.interface.settings_pane_open;
    let shows_sheets = values.host.shows_sheets;
    derived("settings pane floats", move || {
        open.get() && !shows_sheets.get()
    })
}

fn settings_pane_lies_in_a_sheet(values: &RootValues) -> Derived<bool> {
    let open = values.interface.settings_pane_open;
    let shows_sheets = values.host.shows_sheets;
    derived("settings pane lies in a sheet", move || {
        open.get() && shows_sheets.get()
    })
}

pub(super) fn settings_pane_over(views: View<AppNews>, values: &RootValues) -> View<AppNews> {
    let props = values
        .settings
        .settings_pane_props(values.interface.custom_note_date_format, values.host);
    let close = AppNews::SettingsPane(SettingsPaneAction::Close);
    views
        .overlay_of_views(
            settings_pane_floats(values),
            "settings pane overlay",
            props,
            OverlayOfViews {
                set_up: settings_pane,
                close: close.clone(),
            },
        )
        .platform_sheet(
            settings_pane_lies_in_a_sheet(values),
            "settings pane sheet",
            props,
            PlatformSheet {
                set_up: settings_pane_in_sheet,
                height: SETTINGS_PANE_HEIGHT_IN_SHEET,
                page_behind: PageBehindSheet::OnlyScrolls,
                close,
            },
        )
}

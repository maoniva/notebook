use interface_kit::View;
use notebook_settings_pane::settings_pane;

use super::RootValues;
use super::app_news::AppNews;

pub(super) fn settings_pane_over(views: View<AppNews>, values: &RootValues) -> View<AppNews> {
    let props = values
        .settings
        .settings_pane_props(values.interface.custom_note_date_format, values.host);
    views.sheet_wanting(
        values.settings.sheet_versions,
        values.interface.settings_pane_open,
        props,
        settings_pane(),
    )
}

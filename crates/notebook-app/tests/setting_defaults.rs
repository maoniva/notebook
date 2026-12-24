use notebook_drawing::{DEFAULT_TEXT_WIDTH, TypeSettings};
use notebook_model::StoredSettings;
use notebook_settings::{Settings, SettingsDeviceFacts, SettingsPlatform};

#[test]
fn the_drawings_defaults_are_the_settings_defaults() {
    let settings = Settings::from_stored(
        StoredSettings::default(),
        SettingsDeviceFacts {
            settings_platform: SettingsPlatform::new("linux"),
            body_text_size: 13,
        },
    )
    .defaults();

    assert_eq!(
        TypeSettings {
            text_size: settings.text_size,
            line_height: settings.line_height,
            weight: settings.font_weight,
            block_spacing: settings.block_spacing,
            list_item_spacing: settings.list_item_spacing,
            first_line_indent: settings.first_line_indent,
        },
        TypeSettings::at_text_size(13)
    );
    assert_eq!(settings.text_width, u32::from(DEFAULT_TEXT_WIDTH));
}

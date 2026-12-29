use notebook_drawing::{DEFAULT_SIDE_MARGIN, DEFAULT_TEXT_WIDTH, TypeSettings};
use notebook_model::StoredSettings;
use notebook_settings::{Font, NoteDateShown, Settings, SettingsDeviceFacts, SettingsPlatform};
use text_layout::FontFamily;

#[test]
fn the_drawings_defaults_and_the_settings_defaults_are_the_same_literal_values() {
    let settings = Settings::from_stored(
        StoredSettings::default(),
        SettingsDeviceFacts {
            settings_platform: SettingsPlatform::new("linux"),
            body_text_size: 13,
            replaces_misspelled_words: false,
            capitalizes_sentences: false,
        },
    )
    .defaults();

    let defaults = TypeSettings {
        family: FontFamily::System,
        text_size: 13,
        line_height: 15294,
        weight: 400,
        block_spacing: 3077,
        list_item_spacing: 3077,
        first_line_indent: 0,
        note_date: None,
    };
    assert_eq!(TypeSettings::at_text_size(13), defaults);
    assert_eq!(
        TypeSettings {
            family: FontFamily::System,
            text_size: settings.text_size,
            line_height: settings.line_height,
            weight: settings.font_weight,
            block_spacing: settings.block_spacing,
            list_item_spacing: settings.list_item_spacing,
            first_line_indent: settings.first_line_indent,
            note_date: None,
        },
        defaults
    );
    assert_eq!(settings.font, Font::System);
    assert_eq!(settings.note_date_shown, NoteDateShown::None);
    assert_eq!(DEFAULT_TEXT_WIDTH, 544);
    assert_eq!(settings.text_width, 544);
    assert_eq!(DEFAULT_SIDE_MARGIN, 24);
    assert_eq!(settings.side_margin, 24);
}

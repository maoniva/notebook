use notebook_model::{DatePattern, SettingValue};
use notebook_settings::{
    AppearanceMode, Font, NoteDateShown, OFFERED_NOTE_DATE_PATTERNS, Setting, SettingsHolder,
};

use crate::support::{device, notebook, notebook_holder, number, settings_of, synced, text};

#[test]
fn a_number_outside_its_range_reads_as_the_nearest_end() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "text_width", "", number(2000), 1),
            synced(SettingsHolder::Library, "line_height", "", number(-4), 1),
            synced(
                SettingsHolder::Library,
                "note_date_space_below",
                "",
                number(9),
                1,
            ),
        ],
        vec![device(
            SettingsHolder::Library,
            "text_size",
            SettingValue::Number(4),
        )],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.text_width, 1200);
    assert_eq!(in_effect.line_height, 10000);
    assert_eq!(in_effect.note_date_space_below, 3);
    assert_eq!(in_effect.text_size, 10);
}

#[test]
fn a_side_margin_reads_from_4_to_48_pixels() {
    for (stored, read) in [(-1, 4), (0, 4), (4, 4), (5, 5), (48, 48), (49, 48)] {
        let settings = settings_of(
            vec![],
            vec![device(
                SettingsHolder::Library,
                "side_margin",
                number(stored),
            )],
            &[],
        );
        assert_eq!(
            settings.in_effect(notebook(1)).side_margin,
            read,
            "stored {stored}"
        );
    }
}

#[test]
fn a_weight_not_offered_reads_as_the_nearest_offered_and_the_lower_of_two_as_near() {
    for (stored, read) in [(325, 300), (330, 350), (375, 350), (1000, 400), (0, 300)] {
        let settings = settings_of(
            vec![synced(
                SettingsHolder::Library,
                "font_weight",
                "macos",
                number(stored),
                1,
            )],
            vec![],
            &[],
        );
        assert_eq!(
            settings.in_effect(notebook(1)).font_weight,
            read,
            "stored {stored}"
        );
    }
}

#[test]
fn text_a_setting_does_not_know_or_a_value_of_the_wrong_kind_reads_as_the_default() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font", "", text("comic_sans"), 1),
            synced(SettingsHolder::Library, "note_date_shown", "", number(1), 1),
            synced(SettingsHolder::Library, "line_height", "", text("tall"), 1),
        ],
        vec![device(
            SettingsHolder::Library,
            "appearance_mode",
            SettingValue::Text("sepia".to_owned()),
        )],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.font, Font::System);
    assert_eq!(in_effect.note_date_shown, NoteDateShown::None);
    assert_eq!(in_effect.line_height, 15294);
    assert_eq!(in_effect.appearance_mode, AppearanceMode::System);
}

#[test]
fn inter_which_an_earlier_version_stored_reads_as_system_and_not_as_the_librarys_font() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font", "", text("eb_garamond"), 1),
            synced(notebook_holder(1), "font", "", text("inter"), 1),
        ],
        vec![],
        &[],
    );
    assert_eq!(settings.in_effect(notebook(1)).font, Font::System);
    assert_eq!(settings.in_effect(notebook(2)).font, Font::EbGaramond);
}

#[test]
fn each_named_choice_reads_as_itself() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font", "", text("system"), 1),
            synced(
                SettingsHolder::Library,
                "note_date_shown",
                "",
                text("modified"),
                1,
            ),
        ],
        vec![device(
            SettingsHolder::Library,
            "appearance_mode",
            SettingValue::Text("dark".to_owned()),
        )],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.font, Font::System);
    assert_eq!(in_effect.note_date_shown, NoteDateShown::Modified);
    assert_eq!(in_effect.appearance_mode, AppearanceMode::Dark);
}

fn format_read_from(stored: &str) -> String {
    settings_of(
        vec![synced(
            SettingsHolder::Library,
            "note_date_format",
            "",
            text(stored),
            1,
        )],
        vec![],
        &[],
    )
    .in_effect(notebook(1))
    .note_date_format
    .text()
    .to_owned()
}

#[test]
fn a_date_pattern_that_reads_is_kept_as_it_is() {
    for pattern in [
        "EEEE, MMMM d, yyyy",
        "yyyy-MM-dd",
        "M/d/yy",
        "'on' MMMM d",
        "EEE dd MMM ''yy",
        "d. MMMM — yyyy",
    ] {
        assert_eq!(format_read_from(pattern), pattern);
    }
}

#[test]
fn a_date_pattern_that_does_not_read_reads_as_the_default_pattern() {
    for pattern in [
        "",
        "MMMMM d",
        "EE d",
        "y",
        "yyy",
        "ddd",
        "h:mm",
        "'open",
        "d é",
        "d ".repeat(33).as_str(),
    ] {
        assert_eq!(
            format_read_from(pattern),
            "MMMM d, yyyy",
            "pattern {pattern:?}"
        );
    }
}

#[test]
fn every_note_date_pattern_offered_reads() {
    for pattern in OFFERED_NOTE_DATE_PATTERNS {
        assert_eq!(
            DatePattern::read(pattern).map(|read| read.text().to_owned()),
            Ok(pattern.to_owned())
        );
    }
}

#[test]
fn a_setting_of_any_text_reads_every_text_as_stored_and_only_the_librarys() {
    const TRANSCRIPTION_PROMPT: Setting =
        Setting::library_text_for_every_device("transcription_prompt", "Write what the page says.");
    for (stored, read) in [
        (text("Two\nlines, “quoted” "), "Two\nlines, “quoted” "),
        (text(""), ""),
        (number(5), "Write what the page says."),
    ] {
        let settings = settings_of(
            vec![
                synced(
                    SettingsHolder::Library,
                    "transcription_prompt",
                    "",
                    stored,
                    1,
                ),
                synced(
                    notebook_holder(1),
                    "transcription_prompt",
                    "",
                    text("A notebook's"),
                    2,
                ),
            ],
            vec![],
            &[],
        );
        assert_eq!(
            settings.value_in_effect(Some(notebook(1)), &TRANSCRIPTION_PROMPT),
            text(read)
        );
    }
}

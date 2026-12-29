use notebook_model::{DatePattern, SettingValue};
use notebook_settings::{
    APPEARANCE_SETTINGS, AppearanceMode, BLOCK_SPACING, CapitalsInEffect, FONT, Font,
    NoteDateShown, SettingChange, SettingsHolder, SettingsInEffect, SpellingInEffect, TEXT_SIZE,
};

use crate::support::{device, notebook, notebook_holder, number, settings_of, synced, text, time};

#[test]
fn with_no_stored_value_every_setting_is_its_default_and_the_text_size_the_hosts() {
    let settings = settings_of(vec![], vec![], &[]);
    assert_eq!(
        settings.in_effect(notebook(1)),
        SettingsInEffect {
            appearance_mode: AppearanceMode::System,
            font: Font::System,
            font_weight: 400,
            text_size: 13,
            line_height: 15294,
            text_width: 544,
            side_margin: 24,
            block_spacing: 3077,
            first_line_indent: 0,
            list_item_spacing: 3077,
            note_spacing: 10000,
            note_separator_opacity: 10000,
            note_separator_width: 10000,
            note_date_shown: NoteDateShown::None,
            note_date_format: DatePattern::read("MMMM d, yyyy").expect("the default pattern reads"),
            note_date_opacity: 6000,
            note_date_size: 0,
            note_date_space_below: 1,
        }
    );
}

#[test]
fn a_setting_of_every_device_reads_the_synced_value_under_no_platform() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "text_width", "", number(700), 1),
            synced(
                SettingsHolder::Library,
                "line_height",
                "macos",
                number(20000),
                1,
            ),
        ],
        vec![device(
            SettingsHolder::Library,
            "text_width",
            SettingValue::Number(900),
        )],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.text_width, 700);
    assert_eq!(in_effect.line_height, 15294);
}

#[test]
fn a_setting_of_each_platform_reads_the_synced_value_under_this_devices_platform() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font_weight", "", number(300), 1),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "ios",
                number(300),
                1,
            ),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "macos",
                number(350),
                1,
            ),
        ],
        vec![],
        &[],
    );
    assert_eq!(settings.in_effect(notebook(1)).font_weight, 350);
}

#[test]
fn a_setting_of_this_device_reads_the_device_value_and_never_a_synced_one() {
    let settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "appearance_mode",
            "",
            text("light"),
            1,
        )],
        vec![device(
            SettingsHolder::Library,
            "text_size",
            SettingValue::Number(20),
        )],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.text_size, 20);
    assert_eq!(in_effect.appearance_mode, AppearanceMode::System);
}

#[test]
fn a_notebooks_value_wins_over_the_librarys() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font", "", text("system"), 1),
            synced(notebook_holder(1), "font", "", text("eb_garamond"), 1),
        ],
        vec![
            device(
                SettingsHolder::Library,
                "text_size",
                SettingValue::Number(15),
            ),
            device(notebook_holder(1), "text_size", SettingValue::Number(22)),
        ],
        &[],
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.font, Font::EbGaramond);
    assert_eq!(in_effect.text_size, 22);
    let other_notebook = settings.in_effect(notebook(2));
    assert_eq!(other_notebook.font, Font::System);
    assert_eq!(other_notebook.text_size, 15);
}

#[test]
fn a_notebook_with_no_value_follows_the_librarys_as_it_changes_each_setting_by_itself() {
    let mut settings = settings_of(
        vec![synced(
            notebook_holder(1),
            "font",
            "",
            text("eb_garamond"),
            1,
        )],
        vec![],
        &[],
    );
    assert_eq!(settings.in_effect(notebook(1)).block_spacing, 3077);
    settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &BLOCK_SPACING,
            value: SettingValue::Number(5000),
            settled: true,
        },
        time(10),
    );
    settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &FONT,
            value: SettingValue::Text("system".to_owned()),
            settled: true,
        },
        time(11),
    );
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.block_spacing, 5000);
    assert_eq!(in_effect.font, Font::EbGaramond);
}

#[test]
fn a_notebooks_value_of_a_setting_it_may_not_hold_is_ignored() {
    let settings = settings_of(
        vec![],
        vec![
            device(
                SettingsHolder::Library,
                "appearance_mode",
                SettingValue::Text("dark".to_owned()),
            ),
            device(
                notebook_holder(1),
                "appearance_mode",
                SettingValue::Text("light".to_owned()),
            ),
        ],
        &[],
    );
    assert_eq!(
        settings.in_effect(notebook(1)).appearance_mode,
        AppearanceMode::Dark
    );
}

#[test]
fn a_cleared_value_is_no_value_and_the_librarys_shows_through() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "text_width", "", number(800), 1),
            synced(notebook_holder(1), "text_width", "", None, 2),
        ],
        vec![],
        &[],
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 800);
}

#[test]
fn a_change_not_settled_is_read_before_the_stored_value_of_its_holder() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(800),
            1,
        )],
        vec![device(
            SettingsHolder::Library,
            "text_size",
            SettingValue::Number(15),
        )],
        &[],
    );
    settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &TEXT_SIZE,
            value: SettingValue::Number(18),
            settled: false,
        },
        time(5),
    );
    assert_eq!(settings.in_effect(notebook(1)).text_size, 18);
    assert_eq!(
        settings.library_value(&TEXT_SIZE),
        Some(SettingValue::Number(18))
    );
}

#[test]
fn the_library_value_is_the_librarys_own_and_none_when_it_holds_none() {
    let settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "font", "", text("system"), 1),
            synced(notebook_holder(1), "text_width", "", number(900), 1),
        ],
        vec![],
        &[],
    );
    assert_eq!(settings.library_value(&FONT), Some(text("system")));
    assert_eq!(settings.library_value(&notebook_settings::TEXT_WIDTH), None);
}

#[test]
fn a_remote_change_replaces_its_holders_synced_values() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(800),
            1,
        )],
        vec![],
        &[],
    );
    settings.take_remote(
        SettingsHolder::Library,
        notebook_model::SyncedSettings::from_entries(vec![
            synced(SettingsHolder::Library, "text_width", "", number(1000), 9).entry,
        ]),
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 1000);
}

#[test]
fn a_change_not_settled_is_read_only_in_the_notebook_it_names() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(800),
            1,
        )],
        vec![],
        &[],
    );
    settings.change(
        SettingChange::Set {
            holder: notebook_holder(1),
            setting: &notebook_settings::TEXT_WIDTH,
            value: SettingValue::Number(1000),
            settled: false,
        },
        time(5),
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 1000);
    assert_eq!(settings.in_effect(notebook(2)).text_width, 800);
    assert_eq!(
        settings.library_value(&notebook_settings::TEXT_WIDTH),
        Some(number(800))
    );
}

#[test]
fn the_library_value_of_a_kept_setting_is_its_device_value() {
    let settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(1100),
            1,
        )],
        vec![device(
            SettingsHolder::Library,
            "text_width",
            SettingValue::Number(700),
        )],
        &["text_width"],
    );
    assert_eq!(
        settings.library_value(&notebook_settings::TEXT_WIDTH),
        Some(number(700))
    );
}

#[test]
fn where_no_notebook_is_open_the_librarys_value_is_in_effect() {
    let settings = settings_of(
        vec![synced(notebook_holder(1), "text_width", "", number(900), 1)],
        vec![device(
            SettingsHolder::Library,
            "text_size",
            SettingValue::Number(40),
        )],
        &[],
    );
    let in_effect = settings.in_effect_in(None);
    assert_eq!(in_effect.text_size, 32);
    assert_eq!(in_effect.text_width, 544);
}

#[test]
fn a_holder_holds_a_value_of_its_own_only_where_it_may_and_not_once_cleared() {
    let settings = settings_of(
        vec![
            synced(notebook_holder(1), "text_width", "", number(900), 1),
            synced(notebook_holder(2), "text_width", "", None, 2),
        ],
        vec![device(
            notebook_holder(1),
            "appearance_mode",
            SettingValue::Text("light".to_owned()),
        )],
        &[],
    );
    let text_width = &notebook_settings::TEXT_WIDTH;
    assert!(settings.holds_value(notebook_holder(1), text_width));
    assert!(!settings.holds_value(notebook_holder(2), text_width));
    assert!(!settings.holds_value(SettingsHolder::Library, text_width));
    assert!(!settings.holds_value(notebook_holder(1), &notebook_settings::APPEARANCE_MODE));
}

#[test]
fn a_setting_of_whole_numbers_between_two_ends_gives_its_range() {
    assert_eq!(TEXT_SIZE.number_range(), Some(10..=32));
    assert_eq!(FONT.number_range(), None);
    assert_eq!(notebook_settings::FONT_WEIGHT.number_range(), None);
}

#[test]
fn each_value_in_effect_is_found_by_its_setting_as_it_is_stored() {
    let settings = settings_of(vec![], vec![], &[]);
    let in_effect = settings.in_effect(notebook(1));

    let found: Vec<(&str, Option<SettingValue>)> = APPEARANCE_SETTINGS
        .iter()
        .map(|setting| (setting.name(), in_effect.value(setting)))
        .collect();

    assert_eq!(
        found,
        [
            ("appearance_mode", Some(text("system"))),
            ("font", Some(text("system"))),
            ("font_weight", Some(number(400))),
            ("text_size", Some(number(13))),
            ("line_height", Some(number(15294))),
            ("text_width", Some(number(544))),
            ("side_margin", Some(number(24))),
            ("block_spacing", Some(number(3077))),
            ("first_line_indent", Some(number(0))),
            ("list_item_spacing", Some(number(3077))),
            ("note_spacing", Some(number(10000))),
            ("note_separator_opacity", Some(number(10000))),
            ("note_separator_width", Some(number(10000))),
            ("note_date_shown", Some(text("none"))),
            ("note_date_format", Some(text("MMMM d, yyyy"))),
            ("note_date_opacity", Some(number(6000))),
            ("note_date_size", Some(number(0))),
            ("note_date_space_below", Some(number(1))),
        ]
    );
}

#[test]
fn correcting_spelling_follows_the_platforms_switch_until_the_library_holds_a_value() {
    let mut never_chosen = settings_of(vec![], vec![], &[]);
    let mut chosen = settings_of(
        vec![],
        vec![device(
            SettingsHolder::Library,
            "correct_spelling",
            number(0),
        )],
        &[],
    );
    let correcting = |correct_spelling| SpellingInEffect {
        check_spelling: true,
        correct_spelling,
    };
    assert_eq!(never_chosen.spelling_in_effect(), correcting(false));

    never_chosen.follow_platform_replacing_misspelled_words(true);
    chosen.follow_platform_replacing_misspelled_words(true);

    assert_eq!(never_chosen.spelling_in_effect(), correcting(true));
    assert_eq!(chosen.spelling_in_effect(), correcting(false));
}

#[test]
fn capitals_follow_the_platforms_switch_until_the_library_holds_a_value() {
    let mut never_chosen = settings_of(vec![], vec![], &[]);
    let mut chosen = settings_of(
        vec![],
        vec![device(
            SettingsHolder::Library,
            "capitalize_sentences",
            number(1),
        )],
        &[],
    );
    assert_eq!(
        never_chosen.capitals_in_effect(),
        CapitalsInEffect::PlatformsOwn { on: false }
    );
    assert_eq!(
        chosen.capitals_in_effect(),
        CapitalsInEffect::Chosen { on: true }
    );

    never_chosen.follow_platform_capitalizing_sentences(true);
    chosen.follow_platform_capitalizing_sentences(true);
    chosen.follow_platform_capitalizing_sentences(false);

    assert_eq!(
        never_chosen.capitals_in_effect(),
        CapitalsInEffect::PlatformsOwn { on: true }
    );
    assert_eq!(
        chosen.capitals_in_effect(),
        CapitalsInEffect::Chosen { on: true }
    );
}

#[test]
fn a_notebooks_value_of_a_spelling_switch_is_ignored_and_resetting_appearance_leaves_the_librarys()
{
    let mut settings = settings_of(
        vec![],
        vec![
            device(notebook_holder(1), "correct_spelling", number(1)),
            device(SettingsHolder::Library, "check_spelling", number(0)),
        ],
        &[],
    );

    let written = settings.change(SettingChange::ResetAppearance, time(1));

    assert!(written.is_empty());
    assert_eq!(
        settings.spelling_in_effect(),
        SpellingInEffect {
            check_spelling: false,
            correct_spelling: false,
        }
    );
    assert_eq!(
        settings.value_in_effect(Some(notebook(1)), &notebook_settings::CORRECT_SPELLING),
        number(0)
    );
}

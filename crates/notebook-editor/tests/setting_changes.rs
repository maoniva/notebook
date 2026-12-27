use notebook_editor::{Action, InterfaceModel, NamedAction, TextSizeChange};
use notebook_model::{Id, NotebookId, SettingValue, Time};
use notebook_settings::{
    CAPITALIZE_SENTENCES, CHECK_SPELLING, CORRECT_SPELLING, FONT, Setting, SettingChange, Settings,
    SettingsDeviceFacts, SettingsHolder, SettingsPlatform, StoredSettings, TEXT_SIZE,
};

use crate::interface_model::FixedNotebook;

const BODY_TEXT_13: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("any"),
    body_text_size: 13,
    replaces_misspelled_words: false,
    capitalizes_sentences: false,
};

const fn notebook(byte: u8) -> NotebookId {
    NotebookId::new(Id::from_bytes([byte; 16]))
}

fn settings_holding(values: &[(SettingsHolder, i64)]) -> Settings {
    let mut settings = Settings::from_stored(StoredSettings::default(), BODY_TEXT_13);
    for &(holder, text_size) in values {
        settings.change(
            SettingChange::Set {
                holder,
                setting: &TEXT_SIZE,
                value: SettingValue::Number(text_size),
                settled: true,
            },
            Time::from_unix_millis(1000),
        );
    }
    settings
}

fn setting_changes_of(action: Action, settings: Settings) -> Vec<SettingChange> {
    let mut model = InterfaceModel::new().with_current_notebook(notebook(1));
    let mut loaded = FixedNotebook::of(&[]).with_settings(settings);
    let applied = model
        .apply(action, &mut loaded)
        .expect("a setting reads nothing");
    assert!(applied.taken);
    assert_eq!(applied.changes, []);
    applied.setting_changes
}

fn text_size_changes_of(change: TextSizeChange, settings: Settings) -> Vec<SettingChange> {
    setting_changes_of(
        Action::NamedByKey(NamedAction::ChangeTextSize(change)),
        settings,
    )
}

const fn set_text_size(holder: SettingsHolder, text_size: i64) -> SettingChange {
    SettingChange::Set {
        holder,
        setting: &TEXT_SIZE,
        value: SettingValue::Number(text_size),
        settled: true,
    }
}

#[test]
fn a_larger_text_size_steps_the_librarys_value_one_pixel_when_the_notebook_holds_none() {
    let changes = text_size_changes_of(
        TextSizeChange::Larger,
        settings_holding(&[(SettingsHolder::Library, 20)]),
    );

    assert_eq!(changes, [set_text_size(SettingsHolder::Library, 21)]);
}

#[test]
fn a_smaller_text_size_steps_from_the_default_when_nothing_holds_one() {
    let changes = text_size_changes_of(TextSizeChange::Smaller, settings_holding(&[]));

    assert_eq!(changes, [set_text_size(SettingsHolder::Library, 12)]);
}

#[test]
fn a_text_size_change_is_a_change_to_the_current_notebooks_value_when_it_holds_one() {
    let notebook_holder = SettingsHolder::Notebook(notebook(1));
    let settings = settings_holding(&[(SettingsHolder::Library, 20), (notebook_holder, 15)]);

    let larger = text_size_changes_of(TextSizeChange::Larger, settings.clone());
    let default = text_size_changes_of(TextSizeChange::Default, settings);

    assert_eq!(larger, [set_text_size(notebook_holder, 16)]);
    assert_eq!(
        default,
        [SettingChange::Clear {
            holder: notebook_holder,
            setting: &TEXT_SIZE,
        }]
    );
}

#[test]
fn another_notebooks_text_size_leaves_the_change_to_the_library() {
    let settings = settings_holding(&[(SettingsHolder::Notebook(notebook(2)), 15)]);

    let changes = text_size_changes_of(TextSizeChange::Larger, settings);

    assert_eq!(changes, [set_text_size(SettingsHolder::Library, 14)]);
}

#[test]
fn the_text_size_stays_within_10_and_32() {
    let at_largest = text_size_changes_of(
        TextSizeChange::Larger,
        settings_holding(&[(SettingsHolder::Library, 32)]),
    );
    let at_smallest = text_size_changes_of(
        TextSizeChange::Smaller,
        settings_holding(&[(SettingsHolder::Library, 10)]),
    );

    assert_eq!(at_largest, []);
    assert_eq!(at_smallest, []);
}

#[test]
fn the_key_for_the_default_text_size_clears_the_librarys_value() {
    let changes = text_size_changes_of(
        TextSizeChange::Default,
        settings_holding(&[(SettingsHolder::Library, 20)]),
    );

    assert_eq!(
        changes,
        [SettingChange::Clear {
            holder: SettingsHolder::Library,
            setting: &TEXT_SIZE,
        }]
    );
}

#[test]
fn setting_a_setting_changes_the_librarys_value_as_given() {
    let set = SettingChange::Set {
        holder: SettingsHolder::Library,
        setting: &FONT,
        value: SettingValue::Text("eb_garamond".to_owned()),
        settled: false,
    };

    let changes = setting_changes_of(
        Action::SetSetting {
            setting: &FONT,
            value: SettingValue::Text("eb_garamond".to_owned()),
            settled: false,
        },
        settings_holding(&[]),
    );

    assert_eq!(changes, [set]);
}

#[test]
fn a_host_default_past_the_range_steps_smaller_from_the_nearest_end_and_no_larger() {
    let facts = SettingsDeviceFacts {
        body_text_size: 40,
        ..BODY_TEXT_13
    };
    let settings = Settings::from_stored(StoredSettings::default(), facts);

    let smaller = text_size_changes_of(TextSizeChange::Smaller, settings.clone());
    let larger = text_size_changes_of(TextSizeChange::Larger, settings);

    assert_eq!(smaller, [set_text_size(SettingsHolder::Library, 31)]);
    assert_eq!(larger, []);
}

#[test]
fn the_key_for_the_default_text_size_gives_no_change_where_nothing_holds_one() {
    let changes = text_size_changes_of(TextSizeChange::Default, settings_holding(&[]));

    assert_eq!(changes, []);
}

#[test]
fn the_switch_of_capitals_is_set_in_the_library_to_the_other_of_on_and_off() {
    let set = |value: i64| SettingChange::Set {
        holder: SettingsHolder::Library,
        setting: &CAPITALIZE_SENTENCES,
        value: SettingValue::Number(value),
        settled: true,
    };
    let capitals = Action::NamedByKey(NamedAction::ToggleCapitalizeSentences);
    let mut turned_on = settings_holding(&[]);
    turned_on.change(set(1), Time::from_unix_millis(1000));

    assert_eq!(
        setting_changes_of(capitals.clone(), settings_holding(&[])),
        [set(1)]
    );
    assert_eq!(setting_changes_of(capitals, turned_on), [set(0)]);
}

#[test]
fn a_switch_of_spelling_is_set_in_the_library_to_the_other_of_on_and_off() {
    let set = |setting: &'static Setting, value: i64| SettingChange::Set {
        holder: SettingsHolder::Library,
        setting,
        value: SettingValue::Number(value),
        settled: true,
    };
    let checking = Action::NamedByKey(NamedAction::ToggleCheckSpelling);
    let correcting = Action::NamedByKey(NamedAction::ToggleCorrectSpelling);
    let mut turned_over = settings_holding(&[]);
    for change in [set(&CHECK_SPELLING, 0), set(&CORRECT_SPELLING, 1)] {
        turned_over.change(change, Time::from_unix_millis(1000));
    }

    assert_eq!(
        setting_changes_of(checking.clone(), settings_holding(&[])),
        [set(&CHECK_SPELLING, 0)]
    );
    assert_eq!(
        setting_changes_of(correcting.clone(), settings_holding(&[])),
        [set(&CORRECT_SPELLING, 1)]
    );
    assert_eq!(
        setting_changes_of(checking, turned_over.clone()),
        [set(&CHECK_SPELLING, 1)]
    );
    assert_eq!(
        setting_changes_of(correcting, turned_over),
        [set(&CORRECT_SPELLING, 0)]
    );
}

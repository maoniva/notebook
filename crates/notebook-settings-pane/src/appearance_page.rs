use interface_kit::{
    ChoiceSegment, SliderAmounts, SliderChange, SliderEvents, View, choice, form, form_group,
    form_row, form_row_across, slider,
};
use notebook_model::SettingValue;
use notebook_settings::{
    APPEARANCE_MODE, APPEARANCE_MODE_CHOICES, AppearanceMode, Setting, SettingsInEffect, TEXT_SIZE,
};
use reactive_values::{Derived, Readable, ValueData, derived};

use crate::reset_appearance::reset_appearance;
use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

pub fn appearance_page<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    form((
        form_group(
            "Text",
            (
                form_row("Mode", mode_choice(props)),
                form_row_across(text_size_slider(props)),
            ),
        ),
        form_row_across(reset_appearance(props)),
    ))
}

fn library_value<T: Copy + PartialEq + ValueData + 'static>(
    props: SettingsPaneProps,
    name: &'static str,
    before_they_are_read: T,
    value: fn(&SettingsInEffect) -> T,
) -> Derived<T> {
    let settings = props.settings;
    derived(name, move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map_or(before_they_are_read, |settings| value(&settings.library))
        })
    })
}

fn mode_choice<A: Clone + From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let chosen = library_value(props, "settings pane mode", 0, |library| {
        APPEARANCE_MODE_CHOICES
            .iter()
            .position(|(_, mode)| *mode == library.appearance_mode)
            .unwrap_or(0)
    });
    let segments = APPEARANCE_MODE_CHOICES.map(|(stored_name, mode)| {
        let (name, words) = match mode {
            AppearanceMode::System => ("settings pane mode system", "System"),
            AppearanceMode::Light => ("settings pane mode light", "Light"),
            AppearanceMode::Dark => ("settings pane mode dark", "Dark"),
        };
        ChoiceSegment {
            name,
            words,
            action: SettingsPaneAction::Set {
                setting: &APPEARANCE_MODE,
                value: SettingValue::Text(stored_name.to_owned()),
                settled: true,
            }
            .into(),
        }
    });
    choice("settings pane mode", "Mode", chosen, segments.into())
}

fn text_size_slider<A: From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let text_size = library_value(props, "settings pane text size", 0, |library| {
        i64::from(library.text_size)
    });
    let default = props.settings.with(|settings| {
        settings
            .as_ref()
            .map_or(0, |settings| i64::from(settings.defaults.text_size))
    });
    slider(
        "settings pane text size",
        "Font size",
        text_size,
        whole_numbers_of(&TEXT_SIZE, default),
        SliderEvents {
            words: |text_size| text_size.to_string(),
            changed: |change| set_by_slider(&TEXT_SIZE, change),
        },
    )
}

fn whole_numbers_of(setting: &Setting, default: i64) -> SliderAmounts {
    let range = setting
        .number_range()
        .expect("a slider's setting is a number in a range");
    SliderAmounts {
        least: *range.start(),
        most: *range.end(),
        step: 1,
        default: default.clamp(*range.start(), *range.end()),
    }
}

fn set_by_slider<A: From<SettingsPaneAction>>(
    setting: &'static Setting,
    change: SliderChange,
) -> A {
    SettingsPaneAction::Set {
        setting,
        value: SettingValue::Number(change.value),
        settled: change.settled,
    }
    .into()
}

use host_contract::PointerKind;
use interface_kit::{
    ChoiceSegment, View, choice, form, form_group, form_row, form_row_across, shown_when,
};
use notebook_model::SettingValue;
use notebook_settings::{
    APPEARANCE_MODE, APPEARANCE_MODE_CHOICES, AppearanceMode, FONT_WEIGHT, SettingsInEffect,
};
use reactive_values::{Derived, Readable, ValueData, derived};

use crate::reset_appearance::reset_appearance;
use crate::setting_sliders::{
    block_spacing_slider, first_line_indent_slider, line_height_slider, list_item_spacing_slider,
    text_size_slider, text_width_slider,
};
use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

const WEIGHTS: [(u16, &str, &str); 3] = [
    (300, "settings pane weight light", "Light"),
    (350, "settings pane weight semilight", "Semilight"),
    (400, "settings pane weight regular", "Regular"),
];

pub fn appearance_page<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    form((
        form_group(
            "Text",
            (
                form_row("Mode", mode_choice(props)),
                form_row("Weight", weight_choice(props)),
                form_row_across(text_size_slider(props)),
                form_row_across(line_height_slider(props)),
                text_width_row(props),
            ),
        ),
        form_group(
            "Paragraphs and lists",
            (
                form_row_across(block_spacing_slider(props)),
                form_row_across(first_line_indent_slider(props)),
                form_row_across(list_item_spacing_slider(props)),
            ),
        ),
        form_row_across(reset_appearance(props)),
    ))
}

pub fn library_value<T: Copy + PartialEq + ValueData + 'static>(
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

fn weight_choice<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(props, "settings pane weight", 0, |library| {
        WEIGHTS
            .iter()
            .position(|(weight, _, _)| *weight == library.font_weight)
            .unwrap_or(0)
    });
    let segments = WEIGHTS.map(|(weight, name, words)| ChoiceSegment {
        name,
        words,
        action: SettingsPaneAction::Set {
            setting: &FONT_WEIGHT,
            value: SettingValue::Number(weight.into()),
            settled: true,
        }
        .into(),
    });
    choice("settings pane weight", "Weight", chosen, segments.into())
}

fn text_width_row<A: From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let pointer_is_no_finger = derived("settings pane shows the text width", move || {
        props
            .primary_pointer
            .with(|pointer| *pointer != PointerKind::Finger)
    });
    shown_when(
        pointer_is_no_finger,
        "settings pane text width row",
        props,
        |props| form_row_across(text_width_slider(props)),
    )
}

use interface_kit::{SliderAmounts, SliderChange, SliderEvents, View, slider};
use notebook_model::SettingValue;
use notebook_settings::{
    BLOCK_SPACING, FIRST_LINE_INDENT, LINE_HEIGHT, LIST_ITEM_SPACING, NOTE_DATE_OPACITY,
    NOTE_DATE_SIZE, NOTE_SEPARATOR_OPACITY, NOTE_SEPARATOR_WIDTH, NOTE_SPACING, SIDE_MARGIN,
    Setting, SettingsInEffect, TEXT_SIZE, TEXT_WIDTH,
};
use reactive_values::Readable;

use crate::library_value::library_value;
use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

struct SettingSlider<A> {
    setting: &'static Setting,
    name: &'static str,
    label: &'static str,
    step: i64,
    amount: fn(&SettingsInEffect) -> i64,
    words: fn(i64) -> String,
    changed: fn(SliderChange) -> A,
}

fn setting_slider<A: 'static>(props: SettingsPaneProps, row: &SettingSlider<A>) -> View<A> {
    let default = props.settings.with(|settings| {
        settings
            .as_ref()
            .map_or(0, |settings| (row.amount)(&settings.defaults))
    });
    slider(
        row.name,
        row.label,
        library_value(props, row.name, 0, row.amount),
        amounts_of(row.setting, row.step, default),
        SliderEvents {
            words: row.words,
            changed: row.changed,
        },
    )
}

pub fn text_size_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &TEXT_SIZE,
            name: "settings pane text size",
            label: "Font size",
            step: 1,
            amount: |settings| i64::from(settings.text_size),
            words: whole,
            changed: |change| set_by_slider(&TEXT_SIZE, change),
        },
    )
}

pub fn line_height_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &LINE_HEIGHT,
            name: "settings pane line height",
            label: "Line height",
            step: 100,
            amount: |settings| i64::from(settings.line_height),
            words: hundredths,
            changed: |change| set_by_slider(&LINE_HEIGHT, change),
        },
    )
}

pub fn text_width_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &TEXT_WIDTH,
            name: "settings pane text width",
            label: "Note width",
            step: 10,
            amount: |settings| i64::from(settings.text_width),
            words: whole,
            changed: |change| set_by_slider(&TEXT_WIDTH, change),
        },
    )
}

pub fn side_margin_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &SIDE_MARGIN,
            name: "settings pane side margin",
            label: "Margin",
            step: 1,
            amount: |settings| i64::from(settings.side_margin),
            words: whole,
            changed: |change| set_by_slider(&SIDE_MARGIN, change),
        },
    )
}

pub fn block_spacing_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &BLOCK_SPACING,
            name: "settings pane block spacing",
            label: "Paragraph spacing",
            step: 1000,
            amount: |settings| i64::from(settings.block_spacing),
            words: tenths,
            changed: |change| set_by_slider(&BLOCK_SPACING, change),
        },
    )
}

pub fn first_line_indent_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &FIRST_LINE_INDENT,
            name: "settings pane first line indent",
            label: "First line indent",
            step: 5000,
            amount: |settings| i64::from(settings.first_line_indent),
            words: tenths,
            changed: |change| set_by_slider(&FIRST_LINE_INDENT, change),
        },
    )
}

pub fn list_item_spacing_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &LIST_ITEM_SPACING,
            name: "settings pane list item spacing",
            label: "List item spacing",
            step: 1000,
            amount: |settings| i64::from(settings.list_item_spacing),
            words: tenths,
            changed: |change| set_by_slider(&LIST_ITEM_SPACING, change),
        },
    )
}

pub fn note_spacing_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &NOTE_SPACING,
            name: "settings pane note spacing",
            label: "Note spacing",
            step: 500,
            amount: |settings| i64::from(settings.note_spacing),
            words: percent,
            changed: |change| set_by_slider(&NOTE_SPACING, change),
        },
    )
}

pub fn note_separator_opacity_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &NOTE_SEPARATOR_OPACITY,
            name: "settings pane note separator opacity",
            label: "Divider opacity",
            step: 1000,
            amount: |settings| i64::from(settings.note_separator_opacity),
            words: tenths,
            changed: |change| set_by_slider(&NOTE_SEPARATOR_OPACITY, change),
        },
    )
}

pub fn note_separator_width_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &NOTE_SEPARATOR_WIDTH,
            name: "settings pane note separator width",
            label: "Divider width",
            step: 500,
            amount: |settings| i64::from(settings.note_separator_width),
            words: percent,
            changed: |change| set_by_slider(&NOTE_SEPARATOR_WIDTH, change),
        },
    )
}

pub fn note_date_opacity_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &NOTE_DATE_OPACITY,
            name: "settings pane note date opacity",
            label: "Opacity",
            step: 1000,
            amount: |settings| i64::from(settings.note_date_opacity),
            words: tenths,
            changed: |change| set_by_slider(&NOTE_DATE_OPACITY, change),
        },
    )
}

pub fn note_date_size_slider<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    setting_slider(
        props,
        &SettingSlider {
            setting: &NOTE_DATE_SIZE,
            name: "settings pane note date size",
            label: "Size",
            step: 100,
            amount: |settings| i64::from(settings.note_date_size),
            words: percent,
            changed: |change| set_by_slider(&NOTE_DATE_SIZE, change),
        },
    )
}

fn amounts_of(setting: &Setting, step: i64, default: i64) -> SliderAmounts {
    let range = setting
        .number_range()
        .expect("a slider's setting is a number in a range");
    SliderAmounts {
        least: *range.start(),
        most: *range.end(),
        step,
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

fn whole(amount: i64) -> String {
    amount.to_string()
}

fn hundredths(ten_thousandths: i64) -> String {
    let nearest = (ten_thousandths + 50) / 100;
    format!("{}.{:02}", nearest / 100, nearest % 100)
}

fn tenths(ten_thousandths: i64) -> String {
    let nearest = (ten_thousandths + 500) / 1000;
    format!("{}.{}", nearest / 10, nearest % 10)
}

fn percent(ten_thousandths: i64) -> String {
    format!("{}%", (ten_thousandths + 50) / 100)
}

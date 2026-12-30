use host_contract::PointerKind;
use interface_kit::{
    View, column, form, form_group, form_row, form_row_across, segmented_control, shown_when,
};
use notebook_model::SettingValue;
use notebook_settings::{
    APPEARANCE_MODE, APPEARANCE_MODE_CHOICES, AppearanceMode, FONT, FONT_CHOICES, FONT_WEIGHT, Font,
};
use reactive_values::{Readable, derived};

use crate::library_value::library_value;
use crate::note_date_rows::{note_date_rows_while_one_shows, note_date_shown_segmented_control};
use crate::reset_appearance::reset_appearance;
use crate::setting_segment::setting_segment;
use crate::setting_sliders::{
    block_spacing_slider, first_line_indent_slider, line_height_slider, list_item_spacing_slider,
    note_separator_opacity_slider, note_separator_width_slider, note_spacing_slider,
    side_margin_slider, text_size_slider, text_width_slider,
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
                form_row("Mode", mode_segmented_control(props)),
                form_row("Font", font_segmented_control(props)),
                weight_row(props),
                form_row_across(text_size_slider(props)),
                form_row_across(line_height_slider(props)),
                text_width_or_side_margin_row(props),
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
        form_group(
            "Between notes",
            (
                form_row_across(note_spacing_slider(props)),
                form_row_across(note_separator_opacity_slider(props)),
                form_row_across(note_separator_width_slider(props)),
            ),
        ),
        form_group(
            "Note date",
            (
                form_row("Show", note_date_shown_segmented_control(props)),
                note_date_rows_while_one_shows(props),
            ),
        ),
        form_row_across(reset_appearance(props)),
    ))
}

fn mode_segmented_control<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(props, "settings pane mode", Some(0), |library| {
        APPEARANCE_MODE_CHOICES
            .iter()
            .position(|(_, mode)| *mode == library.appearance_mode)
    });
    let segments = APPEARANCE_MODE_CHOICES.map(|(stored_name, mode)| {
        let (name, words) = match mode {
            AppearanceMode::System => ("settings pane mode system", "System"),
            AppearanceMode::Light => ("settings pane mode light", "Light"),
            AppearanceMode::Dark => ("settings pane mode dark", "Dark"),
        };
        setting_segment(
            name,
            words,
            &APPEARANCE_MODE,
            SettingValue::Text(stored_name.to_owned()),
        )
    });
    segmented_control("settings pane mode", "Mode", chosen, segments.into())
}

struct OfferedFont {
    font: Font,
    stored_name: &'static str,
    view_name: &'static str,
    words: &'static str,
}

fn offered_fonts() -> impl Iterator<Item = OfferedFont> {
    FONT_CHOICES.into_iter().map(|(stored_name, font)| {
        let (view_name, words) = match font {
            Font::EbGaramond => ("settings pane font eb garamond", "EB Garamond"),
            Font::System => ("settings pane font system", "System"),
        };
        OfferedFont {
            font,
            stored_name,
            view_name,
            words,
        }
    })
}

fn font_segmented_control<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(props, "settings pane font", Some(0), |library| {
        offered_fonts().position(|offered| offered.font == library.font)
    });
    let segments = offered_fonts()
        .map(|offered| {
            setting_segment(
                offered.view_name,
                offered.words,
                &FONT,
                SettingValue::Text(offered.stored_name.to_owned()),
            )
        })
        .collect();
    segmented_control("settings pane font", "Font", chosen, segments)
}

fn weight_row<A: Clone + From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let font_has_every_weight =
        library_value(props, "settings pane shows the weight", true, |library| {
            library.font.has_every_weight()
        });
    shown_when(
        font_has_every_weight,
        "settings pane weight row",
        props,
        |props| form_row("Weight", weight_segmented_control(props)),
    )
}

fn weight_segmented_control<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(props, "settings pane weight", Some(0), |library| {
        WEIGHTS
            .iter()
            .position(|(weight, _, _)| *weight == library.font_weight)
    });
    let segments = WEIGHTS.map(|(weight, name, words)| {
        setting_segment(
            name,
            words,
            &FONT_WEIGHT,
            SettingValue::Number(weight.into()),
        )
    });
    segmented_control("settings pane weight", "Weight", chosen, segments.into())
}

fn text_width_or_side_margin_row<A: From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    column((text_width_row(props), side_margin_row(props)))
}

fn text_width_row<A: From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let pointer_is_no_finger = derived("settings pane shows the text width", move || {
        !primary_pointer_is_a_finger(props)
    });
    shown_when(
        pointer_is_no_finger,
        "settings pane text width row",
        props,
        |props| form_row_across(text_width_slider(props)),
    )
}

fn side_margin_row<A: From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
    let pointer_is_a_finger = derived("settings pane shows the side margin", move || {
        primary_pointer_is_a_finger(props)
    });
    shown_when(
        pointer_is_a_finger,
        "settings pane side margin row",
        props,
        |props| form_row_across(side_margin_slider(props)),
    )
}

fn primary_pointer_is_a_finger(props: SettingsPaneProps) -> bool {
    props
        .primary_pointer
        .with(|pointer| *pointer == PointerKind::Finger)
}

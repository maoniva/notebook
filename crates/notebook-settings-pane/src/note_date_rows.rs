use interface_kit::{
    MenuRowValue, View, choice, column, form_row, form_row_across, menu_row, shown_when,
};
use notebook_model::{DatePattern, SettingValue};
use notebook_settings::{
    NOTE_DATE_FORMAT, NOTE_DATE_SHOWN, NOTE_DATE_SHOWN_CHOICES, NOTE_DATE_SPACE_BELOW,
    NoteDateShown,
};
use reactive_values::{Derived, Readable, derived};

use crate::library_value::library_value;
use crate::setting_segment::setting_segment;
use crate::setting_sliders::{note_date_opacity_slider, note_date_size_slider};
use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

const SPACES_BELOW: [(u8, &str, &str); 4] = [
    (0, "settings pane note date space below 0", "0"),
    (1, "settings pane note date space below 1", "1"),
    (2, "settings pane note date space below 2", "2"),
    (3, "settings pane note date space below 3", "3"),
];

const OFFERED_PATTERNS: [&str; 7] = [
    "MMMM d, yyyy",
    "EEEE, MMMM d, yyyy",
    "EEE, MMM d, yyyy",
    "MMM d, yyyy",
    "d MMMM yyyy",
    "M/d/yy",
    "yyyy-MM-dd",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteDateFormat {
    Offered(&'static str),
    Custom,
}

pub fn note_date_shown_choice<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(props, "settings pane note date shown", Some(0), |library| {
        NOTE_DATE_SHOWN_CHOICES
            .iter()
            .position(|(_, shown)| *shown == library.note_date_shown)
    });
    let segments = NOTE_DATE_SHOWN_CHOICES.map(|(stored_name, shown)| {
        let (name, words) = match shown {
            NoteDateShown::None => ("settings pane note date none", "None"),
            NoteDateShown::Written => ("settings pane note date written", "Written"),
            NoteDateShown::Modified => ("settings pane note date edited", "Edited"),
        };
        setting_segment(
            name,
            words,
            &NOTE_DATE_SHOWN,
            SettingValue::Text(stored_name.to_owned()),
        )
    });
    choice(
        "settings pane note date shown",
        "Show",
        chosen,
        segments.into(),
    )
}

pub fn note_date_rows_while_one_shows<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    shown_when(
        a_note_date_shows(props),
        "settings pane note date rows",
        props,
        note_date_rows,
    )
}

fn a_note_date_shows(props: SettingsPaneProps) -> Derived<bool> {
    let shown = library_value(
        props,
        "settings pane note date shown or none",
        NoteDateShown::None,
        |library| library.note_date_shown,
    );
    derived("settings pane shows the note date's look", move || {
        shown.with(|shown| *shown != NoteDateShown::None)
    })
}

fn note_date_rows<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    column((
        form_row_across(note_date_opacity_slider(props)),
        form_row_across(note_date_size_slider(props)),
        form_row("Format", format_menu_row(props)),
        form_row("Space below", space_below_choice(props)),
    ))
}

fn format_menu_row<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(
        props,
        "settings pane note date format",
        NoteDateFormat::Offered(OFFERED_PATTERNS[0]),
        |library| format_of(&library.note_date_format),
    );
    let values = derived("settings pane note date formats", move || {
        let today = props.today.get();
        let custom = (chosen.get() == NoteDateFormat::Custom).then(|| MenuRowValue {
            key: NoteDateFormat::Custom,
            words: "Custom".to_owned(),
        });
        OFFERED_PATTERNS
            .into_iter()
            .filter_map(|pattern| {
                Some(MenuRowValue {
                    key: NoteDateFormat::Offered(pattern),
                    words: DatePattern::read(pattern).ok()?.words(today),
                })
            })
            .chain(custom)
            .collect::<Vec<_>>()
    });
    menu_row(
        "settings pane note date format",
        "Format",
        chosen,
        values,
        |format| match format {
            NoteDateFormat::Offered(pattern) => Some(
                SettingsPaneAction::Set {
                    setting: &NOTE_DATE_FORMAT,
                    value: SettingValue::Text(pattern.to_owned()),
                    settled: true,
                }
                .into(),
            ),
            NoteDateFormat::Custom => None,
        },
    )
}

fn format_of(pattern: &DatePattern) -> NoteDateFormat {
    OFFERED_PATTERNS
        .into_iter()
        .find(|offered| *offered == pattern.text())
        .map_or(NoteDateFormat::Custom, NoteDateFormat::Offered)
}

fn space_below_choice<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let chosen = library_value(
        props,
        "settings pane note date space below",
        Some(1),
        |library| {
            SPACES_BELOW
                .iter()
                .position(|(lines, _, _)| *lines == library.note_date_space_below)
        },
    );
    let segments = SPACES_BELOW.map(|(lines, name, words)| {
        setting_segment(
            name,
            words,
            &NOTE_DATE_SPACE_BELOW,
            SettingValue::Number(lines.into()),
        )
    });
    choice(
        "settings pane note date space below",
        "Space below",
        chosen,
        segments.into(),
    )
}

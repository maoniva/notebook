use interface_kit::{
    FollowedTextWithProblem, FormWordsKind, Length, Style, TextFieldEvents, TextFieldLook,
    TextFieldShape, View, column, form_lines, form_row_across, form_words, row,
    text_field_following_marked,
};
use notebook_model::{DatePattern, DatePatternProblem};
use reactive_values::{Derived, Readable, derived};

use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

#[derive(Clone, Copy)]
pub struct CustomNoteDateFormatProps {
    pub pane: SettingsPaneProps,
    pub pattern_in_use: Derived<String>,
}

pub fn custom_note_date_format_rows<A: Clone + From<SettingsPaneAction> + 'static>(
    props: CustomNoteDateFormatProps,
) -> View<A> {
    let CustomNoteDateFormatProps {
        pane,
        pattern_in_use,
    } = props;
    let field_text = derived("settings pane custom format field text", move || {
        pane.custom_note_date_format
            .get()
            .unwrap_or_else(|| pattern_in_use.get())
    });
    let field = text_field_following_marked(
        "settings pane custom format",
        "Custom format",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |typed| SettingsPaneAction::TypeCustomNoteDateFormat(typed).into(),
            finished: |end| SettingsPaneAction::FinishCustomNoteDateFormat(end).into(),
        },
        FollowedTextWithProblem {
            text: field_text,
            problem: |text| DatePattern::read(text).err().map(problem_words),
        },
    );
    column((
        form_row_across(field),
        form_lines((
            example_or_problem(pane, field_text),
            row((
                code_column(pane, &NAMES_AND_YEAR_CODES),
                code_column(pane, &NUMBER_CODES),
            )),
            form_words(
                "settings pane custom format quotes",
                "Words go in single quotes, such as 'at'.",
                FormWordsKind::Remark,
            ),
        )),
    ))
}

fn problem_words(problem: DatePatternProblem) -> String {
    match problem {
        DatePatternProblem::Empty => "Type a format.".to_owned(),
        DatePatternProblem::TooLong => "The format is too long.".to_owned(),
        DatePatternProblem::NoSuchCode(letters) => format!("{letters} is not a code."),
        DatePatternProblem::QuoteLeftOpen => "A single quote is not closed.".to_owned(),
        DatePatternProblem::HoldsLineBreak => "A format holds no line break.".to_owned(),
    }
}

fn example_or_problem<A>(pane: SettingsPaneProps, field_text: Derived<String>) -> View<A> {
    let read = derived("settings pane custom format read", move || {
        field_text.with(|text| DatePattern::read(text))
    });
    let words = derived("settings pane custom format example", move || {
        let today = pane.today.get();
        match read.get() {
            Ok(pattern) => pattern.words(today),
            Err(problem) => problem_words(problem),
        }
    });
    let kind = derived("settings pane custom format example kind", move || {
        read.with(|read| match read {
            Ok(_) => FormWordsKind::Remark,
            Err(_) => FormWordsKind::Problem,
        })
    });
    form_words("settings pane custom format example", words, kind)
}

const NAMES_AND_YEAR_CODES: [(&str, &str); 5] = [
    ("settings pane code EEEE", "EEEE"),
    ("settings pane code EEE", "EEE"),
    ("settings pane code MMMM", "MMMM"),
    ("settings pane code MMM", "MMM"),
    ("settings pane code yyyy", "yyyy"),
];

const NUMBER_CODES: [(&str, &str); 5] = [
    ("settings pane code d", "d"),
    ("settings pane code dd", "dd"),
    ("settings pane code M", "M"),
    ("settings pane code MM", "MM"),
    ("settings pane code yy", "yy"),
];

fn code_column<A>(pane: SettingsPaneProps, codes: &[(&'static str, &'static str)]) -> View<A> {
    let lines: Vec<_> = codes
        .iter()
        .map(|&(name, code)| {
            let words = derived(name, move || {
                let pattern = DatePattern::read(code).expect("every code of the key reads");
                format!("{code} {}", pattern.words(pane.today.get()))
            });
            form_words(name, words, FormWordsKind::Remark)
        })
        .collect();
    column(lines).style(Style {
        width: Length::Fixed(0.0),
        grow: 1.0,
        ..Style::COLUMN
    })
}

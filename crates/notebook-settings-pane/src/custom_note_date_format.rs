use interface_kit::{
    FieldEnd, FollowedTextWithProblem, FormWordsKind, Length, StoreParts, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, column, form_lines, form_row_across, form_words, row,
    text_field_following_marked,
};
use notebook_model::{DatePattern, DatePatternProblem, SettingValue};
use notebook_settings::{NOTE_DATE_FORMAT, OFFERED_NOTE_DATE_PATTERNS};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteDateFormatChoice {
    Offered(&'static str),
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteDateFormatEvent {
    Chosen(NoteDateFormatChoice),
    Typed(String),
    FieldFinished(FieldEnd),
}

/// What a control of the Format row sent, with the pattern stored as it was sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteDateFormatAction {
    event: NoteDateFormatEvent,
    stored: String,
}

impl NoteDateFormatAction {
    pub const fn over_stored(event: NoteDateFormatEvent, stored: String) -> Self {
        Self { event, stored }
    }
}

/// The text in the custom format's field, which holds only while the stored pattern is `stored`: a pattern stored some
/// other way, as from another device, takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomFormatDraft {
    typed: String,
    stored: String,
}

pub fn custom_format_store<A: From<SettingsPaneAction>>() -> StoreParts<
    Option<CustomFormatDraft>,
    Reactive<Option<CustomFormatDraft>>,
    NoteDateFormatAction,
    A,
> {
    StoreParts {
        model: None,
        make_values: |draft| Reactive::new("custom note date format draft", draft.clone()),
        stamp_values: |draft, value| value.set(draft.clone()),
        apply: |draft, action| {
            let (draft, sent_up) = apply(draft, action);
            (draft, sent_up.map(A::from))
        },
    }
}

fn apply(
    draft: Option<CustomFormatDraft>,
    NoteDateFormatAction { event, stored }: NoteDateFormatAction,
) -> (Option<CustomFormatDraft>, Option<SettingsPaneAction>) {
    let pattern_in_use = CustomFormatDraft {
        typed: stored.clone(),
        stored: stored.clone(),
    };
    match event {
        NoteDateFormatEvent::Chosen(NoteDateFormatChoice::Offered(pattern)) => {
            (None, Some(store_pattern(pattern.to_owned())))
        }
        NoteDateFormatEvent::Chosen(NoteDateFormatChoice::Custom) => {
            let draft = draft.filter(|draft| draft.stored == stored);
            (draft.or(Some(pattern_in_use)), None)
        }
        NoteDateFormatEvent::Typed(typed) if DatePattern::read(&typed).is_ok() => {
            let draft = CustomFormatDraft {
                typed: typed.clone(),
                stored: typed.clone(),
            };
            (Some(draft), Some(store_pattern(typed)))
        }
        NoteDateFormatEvent::Typed(typed) => (Some(CustomFormatDraft { typed, stored }), None),
        NoteDateFormatEvent::FieldFinished(FieldEnd::Submitted) => (draft, None),
        NoteDateFormatEvent::FieldFinished(FieldEnd::Cancelled) => {
            let refused = draft.as_ref().is_some_and(|draft| {
                draft.stored == stored && DatePattern::read(&draft.typed).is_err()
            });
            if refused {
                (Some(pattern_in_use), None)
            } else {
                (draft, Some(SettingsPaneAction::Close))
            }
        }
    }
}

const fn store_pattern(pattern: String) -> SettingsPaneAction {
    SettingsPaneAction::Set {
        setting: &NOTE_DATE_FORMAT,
        value: SettingValue::Text(pattern),
        settled: true,
    }
}

/// The text the custom format's field shows, or none while the format is one of the menu's and Custom is not chosen.
pub fn custom_format_shown(
    stored: Derived<String>,
    draft: Reactive<Option<CustomFormatDraft>>,
) -> Derived<Option<String>> {
    derived("settings pane custom note date format", move || {
        let stored = stored.get();
        draft
            .with(|draft| {
                let draft = draft.as_ref().filter(|draft| draft.stored == stored)?;
                Some(draft.typed.clone())
            })
            .or_else(|| {
                let offered = OFFERED_NOTE_DATE_PATTERNS.contains(&stored.as_str());
                (!offered).then_some(stored)
            })
    })
}

#[derive(Clone, Copy)]
pub struct CustomFormatProps {
    pub pane: SettingsPaneProps,
    pub shown: Derived<Option<String>>,
}

pub fn custom_format_rows(props: CustomFormatProps) -> View<NoteDateFormatEvent> {
    let CustomFormatProps { pane, shown } = props;
    let typed = derived("settings pane custom format typed", move || {
        shown.get().unwrap_or_default()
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
            edited: NoteDateFormatEvent::Typed,
            finished: NoteDateFormatEvent::FieldFinished,
        },
        FollowedTextWithProblem {
            text: typed,
            problem: |typed| DatePattern::read(typed).err().map(problem_words),
        },
    );
    column((
        form_row_across(field),
        form_lines((
            example_or_problem(pane, typed),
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

fn example_or_problem(
    pane: SettingsPaneProps,
    typed: Derived<String>,
) -> View<NoteDateFormatEvent> {
    let read = derived("settings pane custom format read", move || {
        typed.with(|typed| DatePattern::read(typed))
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

fn code_column(
    pane: SettingsPaneProps,
    codes: &[(&'static str, &'static str)],
) -> View<NoteDateFormatEvent> {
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

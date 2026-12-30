use host_contract::{ScrollAxis, ScrollBar, ScrollerName};
use interface_kit::{
    Alignment, FollowedTextWithProblem, FormSegment, Length, MenuRowValue, Role,
    SEGMENTED_CONTROL_VERSIONS, ScrollViewOptions, SliderAmounts, SliderEvents, Style,
    TextFieldEvents, TextFieldLook, TextFieldShape, TextLook, Version, VersionOnEachPlatform, View,
    button, column, form, form_group, form_row, form_row_across, menu_row, scroll_view,
    segmented_control_wanting, shown_when, slider, text, text_field, text_field_following_marked,
    text_field_marked,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;

/// How wide the form page's text fields are.
pub const FORM_FIELD_WIDTH: f32 = 200.0;

/// How wide the form page's wide view is, which goes below its label in a narrow room.
pub const FORM_WIDE_VIEW_WIDTH: f32 = 300.0;

const FORM_WHEEL_LINE: f32 = 20.0;

const FORM_BUTTON_HEIGHT: f32 = 28.0;

const fn form_field_look() -> TextFieldLook {
    TextFieldLook {
        shape: TextFieldShape::Rounded,
        leading: None,
        placeholder: String::new(),
    }
}

const fn form_field_style(width: f32) -> Style {
    Style {
        width: Length::Fixed(width),
        ..Style::COLUMN
    }
}

fn form_field(name: &'static str, label: &'static str, width: f32) -> View<ControlsAction> {
    text_field(
        name,
        label,
        form_field_look(),
        TextFieldEvents {
            edited: ControlsAction::FieldEdited,
            finished: ControlsAction::FieldFinished,
        },
    )
    .style(form_field_style(width))
}

const REFUSED_NAME: &str = "Nobody";

fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        Some("A name is needed.".to_owned())
    } else if name.split_whitespace().any(|word| word == REFUSED_NAME) {
        Some(format!("{REFUSED_NAME} is not a name."))
    } else {
        None
    }
}

fn name_field(name: Reactive<String>) -> View<ControlsAction> {
    text_field_marked(
        "name field",
        "Name",
        form_field_look(),
        TextFieldEvents {
            edited: ControlsAction::NameEdited,
            finished: ControlsAction::FieldFinished,
        },
        derived("name problem", move || name.with(|name| name_problem(name))),
    )
    .style(form_field_style(FORM_FIELD_WIDTH))
}

fn form_button(label: impl interface_kit::Property<String>, width: Length) -> View<ControlsAction> {
    button(label).style(Style {
        width,
        height: Length::Fixed(FORM_BUTTON_HEIGHT),
        align_children: Alignment::Centre,
        justify_children: Alignment::Centre,
        ..Style::ROW
    })
}

fn nickname_row(field_width: f32) -> View<ControlsAction> {
    form_row(
        "Nickname",
        form_field("nickname field", "Nickname", field_width),
    )
}

const SIZE_WORDS: [&str; 3] = ["Small", "Medium", "Large"];

fn size_segmented_control(size_chosen: Reactive<usize>) -> View<ControlsAction> {
    let size_chosen = derived("size chosen in the segmented control", move || {
        Some(size_chosen.get())
    });
    form_row(
        "Size",
        segmented_control_wanting(
            VersionOnEachPlatform {
                ios: Version::Drawn,
                ..SEGMENTED_CONTROL_VERSIONS
            },
            "size segmented control",
            "Size",
            size_chosen,
            vec![
                size_segment("small segment", 0),
                size_segment("medium segment", 1),
                size_segment("large segment", 2),
            ],
        ),
    )
}

const COLOUR_WORDS: [&str; 6] = ["Red", "Orange", "Yellow", "Green", "Blue", "Purple"];

fn colour_menu_row(colour_chosen: Reactive<usize>) -> View<ControlsAction> {
    let values: Vec<_> = COLOUR_WORDS
        .iter()
        .enumerate()
        .map(|(key, words)| MenuRowValue {
            key,
            words: (*words).to_owned(),
        })
        .collect();
    form_row(
        "Colour",
        menu_row(
            "colour menu row",
            "Colour",
            colour_chosen,
            values,
            ControlsAction::ColourChosen,
        ),
    )
}

fn percent_words(amount: i64) -> String {
    format!("{amount}%")
}

fn amount_slider(amount: Reactive<i64>) -> View<ControlsAction> {
    slider(
        "amount slider",
        "Amount",
        amount,
        SliderAmounts {
            least: 0,
            most: 100,
            step: 1,
            default: 40,
        },
        SliderEvents {
            words: percent_words,
            changed: ControlsAction::AmountSet,
        },
    )
}

const USUAL_PATTERN: &str = "d MMMM";

const REFUSED_CODE: char = 'Q';

fn pattern_problem(pattern: &str) -> Option<String> {
    if pattern.is_empty() {
        Some("A pattern is needed.".to_owned())
    } else if pattern.contains(REFUSED_CODE) {
        Some(format!("{REFUSED_CODE} is not a code."))
    } else {
        None
    }
}

fn pattern_field(field_pattern: Reactive<String>) -> View<ControlsAction> {
    text_field_following_marked(
        "pattern field",
        "Pattern",
        form_field_look(),
        TextFieldEvents {
            edited: ControlsAction::PatternEdited,
            finished: ControlsAction::FieldFinished,
        },
        FollowedTextWithProblem {
            text: derived("pattern followed", move || field_pattern.get()),
            problem: pattern_problem,
        },
    )
    .style(form_field_style(FORM_FIELD_WIDTH))
}

fn pattern_button(
    name: &'static str,
    label: &'static str,
    pattern: &'static str,
) -> View<ControlsAction> {
    form_row_across(
        form_button(label, Length::Auto)
            .named(name)
            .describe(Role::Button, label)
            .on_press(ControlsAction::PatternPut(pattern)),
    )
}

fn pattern_group(field_pattern: Reactive<String>) -> View<ControlsAction> {
    form_group(
        "Date",
        (
            form_row("Pattern", pattern_field(field_pattern)),
            pattern_button("usual pattern button", "Usual Pattern", USUAL_PATTERN),
            pattern_button("no pattern button", "No Pattern", ""),
        ),
    )
}

fn read_back(name: &'static str, words: impl Fn() -> String + 'static) -> View<ControlsAction> {
    let words = derived(name, words);
    text(TextLook::WORDS, words)
        .named(name)
        .describe(Role::Text, words)
}

fn stored_pattern_words(pattern: Reactive<String>) -> View<ControlsAction> {
    read_back("stored pattern words", move || {
        format!("Stored {}", pattern.get())
    })
}

const fn size_segment(name: &'static str, index: usize) -> FormSegment<ControlsAction> {
    FormSegment {
        name,
        words: SIZE_WORDS[index],
        action: ControlsAction::SizeChosen(index),
    }
}

fn profile_group(name: Reactive<String>, nickname_shown: Reactive<bool>) -> View<ControlsAction> {
    let more_words = derived("more button words", move || {
        if nickname_shown.get() {
            "Hide Nickname".to_owned()
        } else {
            "Show Nickname".to_owned()
        }
    });
    form_group(
        "Profile",
        (
            form_row("Name", name_field(name)),
            form_row(
                "More",
                form_button(more_words, Length::Auto)
                    .named("more button")
                    .describe(Role::Button, more_words)
                    .on_press(ControlsAction::ToggleNickname),
            ),
            shown_when(
                nickname_shown,
                "nickname row",
                FORM_FIELD_WIDTH,
                nickname_row,
            ),
        ),
    )
}

/// The form page's model: the text of its field "Name", whether the row "Nickname" shows, the index of the size and
/// of the colour chosen, the slider's amount, the pattern stored, and the field's pattern, last typed or put, which can
/// have a problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormPageModel {
    pub name: String,
    pub nickname_shown: bool,
    pub size_chosen: usize,
    pub colour_chosen: usize,
    pub amount: i64,
    pub pattern: String,
    pub field_pattern: String,
}

impl FormPageModel {
    /// Keeps the text of the field "Pattern" after an edit, and stores it when it has no problem.
    pub fn edit_pattern(&mut self, typed: String) {
        if pattern_problem(&typed).is_none() {
            self.pattern.clone_from(&typed);
        }
        self.field_pattern = typed;
    }

    /// Stores `pattern` as a button gives it, whatever its problem.
    pub fn put_pattern(&mut self, pattern: &str) {
        pattern.clone_into(&mut self.pattern);
        pattern.clone_into(&mut self.field_pattern);
    }
}

impl Default for FormPageModel {
    fn default() -> Self {
        Self {
            name: String::new(),
            nickname_shown: false,
            size_chosen: 1,
            colour_chosen: 3,
            amount: 60,
            pattern: USUAL_PATTERN.to_owned(),
            field_pattern: USUAL_PATTERN.to_owned(),
        }
    }
}

/// The form page's values, one for each field of its model.
#[derive(Clone, Copy, Debug)]
pub struct FormPageValues {
    name: Reactive<String>,
    nickname_shown: Reactive<bool>,
    size_chosen: Reactive<usize>,
    colour_chosen: Reactive<usize>,
    amount: Reactive<i64>,
    pattern: Reactive<String>,
    field_pattern: Reactive<String>,
}

impl FormPageValues {
    pub fn new(model: &FormPageModel) -> Self {
        Self {
            name: Reactive::new("name", model.name.clone()),
            nickname_shown: Reactive::new("nickname shown", model.nickname_shown),
            size_chosen: Reactive::new("size chosen", model.size_chosen),
            colour_chosen: Reactive::new("colour chosen", model.colour_chosen),
            amount: Reactive::new("amount", model.amount),
            pattern: Reactive::new("pattern", model.pattern.clone()),
            field_pattern: Reactive::new("field pattern", model.field_pattern.clone()),
        }
    }

    pub fn stamp(self, model: &FormPageModel) {
        self.name.set(model.name.clone());
        self.nickname_shown.set(model.nickname_shown);
        self.size_chosen.set(model.size_chosen);
        self.colour_chosen.set(model.colour_chosen);
        self.amount.set(model.amount);
        self.pattern.set(model.pattern.clone());
        self.field_pattern.set(model.field_pattern.clone());
    }
}

fn choice_group(
    size_chosen: Reactive<usize>,
    colour_chosen: Reactive<usize>,
) -> View<ControlsAction> {
    form_group(
        "Choice",
        (
            size_segmented_control(size_chosen),
            colour_menu_row(colour_chosen),
        ),
    )
}

/// The form page: the kit's form of four groups. "Profile" holds a row "Name" with a text field, marked while it is
/// empty or holds the word "Nobody", and a row "More" with a button that shows or hides the row "Nickname", with a text
/// field, below it. "Layout" holds a row "Wide" with a button 300 wide, which goes below its label in a narrow room,
/// and a button "Across" across the whole width. "Choice" holds a row "Size" with a segmented control of "Small",
/// "Medium" and "Large", which is the kit's own on every platform, and a row "Colour" with a menu row of six colours. "Slider" holds a slider "Amount" from 0 to
/// 100 whose default is 40, at 60 to begin with. The page scrolls where the app area is lower than it. Below the form,
/// words read back the size chosen, as "Chosen Medium", and the colour, as "Colour Green". Below them, under the form,
/// a group "Date" holds a row "Pattern" with a text field that follows the pattern last typed or put, "d MMMM" to begin
/// with, marked while it is empty or holds a "Q", and the buttons "Usual Pattern" and "No Pattern", which store "d
/// MMMM" and an empty pattern. A pattern typed is stored only while it has no problem; words below the group read back
/// the pattern stored, as "Stored d MMMM".
pub fn form_page(values: FormPageValues) -> View<ControlsAction> {
    let FormPageValues {
        name,
        nickname_shown,
        size_chosen,
        colour_chosen,
        amount,
        pattern,
        field_pattern,
    } = values;
    let size_words = read_back("chosen size words", move || {
        format!(
            "Chosen {}",
            SIZE_WORDS.get(size_chosen.get()).unwrap_or(&"Nothing")
        )
    });
    let colour_words = read_back("chosen colour words", move || {
        format!(
            "Colour {}",
            COLOUR_WORDS.get(colour_chosen.get()).unwrap_or(&"Nothing")
        )
    });
    let groups = form((
        profile_group(name, nickname_shown),
        form_group(
            "Layout",
            (
                form_row(
                    "Wide",
                    form_button("Wide", Length::Fixed(FORM_WIDE_VIEW_WIDTH))
                        .named("wide button")
                        .describe(Role::Button, "Wide"),
                ),
                form_row_across(
                    form_button("Across", Length::Auto)
                        .named("across button")
                        .describe(Role::Button, "Across"),
                ),
            ),
        ),
        choice_group(size_chosen, colour_chosen),
        form_group("Slider", (form_row_across(amount_slider(amount)),)),
    ));
    scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("form page"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: FORM_WHEEL_LINE,
        },
        column((
            groups,
            size_words,
            colour_words,
            pattern_group(field_pattern),
            stored_pattern_words(pattern),
        )),
    )
}

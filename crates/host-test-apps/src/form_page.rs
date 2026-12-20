use interface_kit::{
    Alignment, ChoiceSegment, Length, MenuRowValue, Role, Style, TextFieldEvents, TextFieldLook,
    TextFieldShape, TextLook, View, button, choice, column, form, form_group, form_row,
    form_row_across, menu_row, shown_when, text, text_field,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;

/// How wide the form page's text fields are.
pub const FORM_FIELD_WIDTH: f32 = 200.0;

/// How wide the form page's wide view is, which goes below its label in a narrow room.
pub const FORM_WIDE_VIEW_WIDTH: f32 = 300.0;

const FORM_BUTTON_HEIGHT: f32 = 28.0;

fn form_field(name: &'static str, label: &'static str, width: f32) -> View<ControlsAction> {
    text_field(
        name,
        label,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: ControlsAction::FieldEdited,
            finished: ControlsAction::FieldFinished,
        },
    )
    .style(Style {
        width: Length::Fixed(width),
        ..Style::COLUMN
    })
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

fn size_choice(size_chosen: Reactive<usize>) -> View<ControlsAction> {
    form_row(
        "Size",
        choice(
            "size choice",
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
    let values = COLOUR_WORDS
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

fn read_back(name: &'static str, words: impl Fn() -> String + 'static) -> View<ControlsAction> {
    let words = derived(name, words);
    text(TextLook::WORDS, words)
        .named(name)
        .describe(Role::Text, words)
}

const fn size_segment(name: &'static str, index: usize) -> ChoiceSegment<ControlsAction> {
    ChoiceSegment {
        name,
        words: SIZE_WORDS[index],
        action: ControlsAction::SizeChosen(index),
    }
}

fn profile_group(nickname_shown: Reactive<bool>) -> View<ControlsAction> {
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
            form_row("Name", form_field("name field", "Name", FORM_FIELD_WIDTH)),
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

/// The form page's model: whether the row "Nickname" shows, and the index of the size and of the colour chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormPageModel {
    pub nickname_shown: bool,
    pub size_chosen: usize,
    pub colour_chosen: usize,
}

impl Default for FormPageModel {
    fn default() -> Self {
        Self {
            nickname_shown: false,
            size_chosen: 1,
            colour_chosen: 3,
        }
    }
}

/// The form page's values, one for each field of its model.
#[derive(Clone, Copy, Debug)]
pub struct FormPageValues {
    nickname_shown: Reactive<bool>,
    size_chosen: Reactive<usize>,
    colour_chosen: Reactive<usize>,
}

impl FormPageValues {
    pub fn new(model: FormPageModel) -> Self {
        Self {
            nickname_shown: Reactive::new("nickname shown", model.nickname_shown),
            size_chosen: Reactive::new("size chosen", model.size_chosen),
            colour_chosen: Reactive::new("colour chosen", model.colour_chosen),
        }
    }

    pub fn stamp(self, model: FormPageModel) {
        self.nickname_shown.set(model.nickname_shown);
        self.size_chosen.set(model.size_chosen);
        self.colour_chosen.set(model.colour_chosen);
    }
}

/// The form page: the kit's form of three groups. "Profile" holds a row "Name" with a text field, a row "More" with a
/// button that shows or hides the row "Nickname", with a text field, below it. "Layout" holds a row "Wide" with a
/// button 300 wide, which goes below its label in a narrow room, and a button "Across" across the whole width.
/// "Choice" holds a row "Size" with a choice of "Small", "Medium" and "Large", and a row "Colour" with a menu row of
/// six colours. Below the form, words read back the size chosen, as "Chosen Medium", and the colour, as "Colour Green".
pub fn form_page(values: FormPageValues) -> View<ControlsAction> {
    let FormPageValues {
        nickname_shown,
        size_chosen,
        colour_chosen,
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
        profile_group(nickname_shown),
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
        form_group(
            "Choice",
            (size_choice(size_chosen), colour_menu_row(colour_chosen)),
        ),
    ));
    column((groups, size_words, colour_words))
}

use interface_kit::{
    Alignment, Length, Role, Style, TextFieldEvents, TextFieldLook, TextFieldShape, View, button,
    form, form_group, form_row, form_row_across, shown_when, text_field,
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

/// The form page: the kit's form of two groups. "Profile" holds a row "Name" with a text field, a row "More" with a
/// button that shows or hides the row "Nickname", with a text field, below it. "Layout" holds a row "Wide" with a
/// button 300 wide, which goes below its label in a narrow room, and a button "Across" across the whole width.
pub fn form_page(nickname_shown: Reactive<bool>) -> View<ControlsAction> {
    let more_words = derived("more button words", move || {
        if nickname_shown.get() {
            "Hide Nickname".to_owned()
        } else {
            "Show Nickname".to_owned()
        }
    });
    form((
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
        ),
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
    ))
}

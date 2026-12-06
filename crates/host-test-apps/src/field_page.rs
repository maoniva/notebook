use geometry::{Insets, Point};
use interface_kit::{
    Alignment, FieldEnd, Length, Role, Style, TextFieldEvents, TextFieldLook, TextFieldShape,
    TextLook, View, column, text, text_field,
};
use reactive_values::Reactive;

use crate::controls_app::ControlsAction;

/// Where the field page's text field lies, as tall as the theme's text field.
pub const FIELD_ORIGIN: Point = Point::new(20.0, 20.0);

/// How wide the field page's text field is.
pub const FIELD_WIDTH: f32 = 240.0;

const FIELD_TO_FINISH_WORDS: f32 = 24.0;

/// The words the field page shows for how its field was last finished, with the field's text when it was submitted.
pub fn finish_words_for(end: FieldEnd, field_text: &str) -> String {
    match end {
        FieldEnd::Submitted => format!("Submitted {field_text}"),
        FieldEnd::Cancelled => "Cancelled".to_owned(),
    }
}

/// The field page: a rounded text field labelled "Name" with the placeholder "Untitled", which has the keyboard's
/// focus, and the words `finish_words`, which say what Return or Escape last did.
pub fn field_page(finish_words: Reactive<String>) -> View<ControlsAction> {
    column((
        text_field(
            "name field",
            "Name",
            TextFieldLook {
                shape: TextFieldShape::Rounded,
                leading: None,
                placeholder: "Untitled".to_owned(),
            },
            TextFieldEvents {
                edited: ControlsAction::FieldEdited,
                finished: ControlsAction::FieldFinished,
            },
        )
        .style(Style {
            width: Length::Fixed(FIELD_WIDTH),
            ..Style::COLUMN
        })
        .focused_at_start(),
        text(TextLook::WORDS, finish_words)
            .named("finish words")
            .describe(Role::Text, finish_words),
    ))
    .style(Style {
        padding: Insets::new(
            FIELD_ORIGIN.y,
            FIELD_ORIGIN.x,
            FIELD_ORIGIN.y,
            FIELD_ORIGIN.x,
        ),
        gap: FIELD_TO_FINISH_WORDS,
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

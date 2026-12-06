use geometry::Insets;
use interface_kit::{Alignment, Length, Role, Style, TextLook, View, button, column, row, text};
use reactive_values::{Reactive, Readable, derived};

/// A button of the page of views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewsButton {
    /// The button "First".
    First,
    /// The button "Second".
    Second,
}

/// What the page of views does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewsAction {
    /// A button was pressed.
    Pressed(ViewsButton),
}

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

fn pressed_words(pressed: Option<ViewsButton>) -> String {
    match pressed {
        None => "Nothing Pressed".to_owned(),
        Some(ViewsButton::First) => "Pressed First".to_owned(),
        Some(ViewsButton::Second) => "Pressed Second".to_owned(),
    }
}

/// The page of views: two buttons in a row, described as buttons, and the words that say which was pressed last.
pub fn views_page(pressed: Reactive<Option<ViewsButton>>) -> View<ViewsAction> {
    let shown_words = derived("pressed words", move || pressed_words(pressed.get()));
    column((
        row((
            button("First")
                .named("first button")
                .describe(Role::Button, "First")
                .style(BUTTON_STYLE)
                .on_press(ViewsAction::Pressed(ViewsButton::First)),
            button("Second")
                .named("second button")
                .describe(Role::Button, "Second")
                .style(BUTTON_STYLE)
                .on_press(ViewsAction::Pressed(ViewsButton::Second)),
        ))
        .style(Style {
            gap: 8.0,
            ..Style::ROW
        }),
        text(TextLook::WORDS, shown_words).named("pressed words"),
    ))
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        gap: 12.0,
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

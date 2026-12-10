use geometry::{Insets, Point};
use interface_kit::{
    BarSegment, Button, Letters, Role, Style, TextLook, Theme, View, bar, bar_button, bar_divider,
    bar_segmented_control, column, text, with_kit_fonts,
};
use reactive_values::{Reactive, Readable, derived};
use text_layout::TextStyle;

use crate::controls_app::ControlsAction;

/// A button of the bar page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPageButton {
    /// The button "Bold", which shows "B" and is shown on after an odd number of presses.
    Bold,
    /// The button "Italic", which shows "I".
    Italic,
    /// The worded button "Clear".
    Clear,
    /// The segment "Large Heading", which shows "T1" and is chosen by its press.
    LargeHeading,
    /// The segment "Small Heading", which shows "T2" and is chosen by its press.
    SmallHeading,
    /// The segment "Body", which shows "Aa" and is chosen by its press.
    Body,
}

impl BarPageButton {
    /// The word for the button, as the page shows it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::Clear => "Clear",
            Self::LargeHeading => "Large Heading",
            Self::SmallHeading => "Small Heading",
            Self::Body => "Body",
        }
    }

    /// The index of its segment in the page's segmented control, or `None` for a button that is none of its segments.
    #[must_use]
    pub const fn segment_index(self) -> Option<usize> {
        match self {
            Self::LargeHeading => Some(0),
            Self::SmallHeading => Some(1),
            Self::Body => Some(2),
            Self::Bold | Self::Italic | Self::Clear => None,
        }
    }
}

/// Where the bar page's bar has its top left corner.
pub const BAR_PAGE_BAR: Point = Point::new(20.0, 20.0);

/// What the bar page's views read: the button pressed last, whether "Bold" is shown on, and the segment chosen.
#[derive(Clone, Copy, Debug)]
pub struct BarPageValues {
    /// The button pressed last.
    pub pressed: Reactive<Option<BarPageButton>>,
    /// Whether "Bold" is shown on.
    pub bold_on: Reactive<bool>,
    /// The segment chosen, by its index.
    pub chosen_segment: Reactive<Option<usize>>,
}

fn lettered(label: &str, letters: &str) -> Button {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: letters,
            style: TextStyle::PLAIN,
        };
        Button::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

fn segment(name: &'static str, text: &str, button: BarPageButton) -> BarSegment<ControlsAction> {
    BarSegment {
        name,
        button: with_kit_fonts(|fonts| Button::segment(fonts, button.word(), text, &Theme::LIGHT)),
        action: ControlsAction::BarPressed(button),
    }
}

fn pressed_words(pressed: Option<BarPageButton>) -> String {
    pressed.map_or_else(
        || "Nothing Pressed".to_owned(),
        |button| format!("Pressed {}", button.word()),
    )
}

/// The bar page: a bar of the kit's views at [`BAR_PAGE_BAR`], named `bar`, holding "Bold", "Italic", a divider,
/// "Clear" and a segmented control of "Large Heading", "Small Heading" and "Body", and below it the words "Nothing
/// Pressed", or "Pressed" and the button pressed last, named `pressed words`.
pub fn bar_page(values: BarPageValues) -> View<ControlsAction> {
    let theme = Theme::LIGHT;
    let clear = with_kit_fonts(|fonts| Button::worded(fonts, "Clear", &theme));
    let shown_words = derived("bar pressed words", move || {
        pressed_words(values.pressed.get())
    });
    column((
        bar(
            theme,
            BAR_PAGE_BAR,
            vec![
                bar_button("bold button", theme, lettered("Bold", "B"), values.bold_on)
                    .on_release(ControlsAction::BarPressed(BarPageButton::Bold)),
                bar_button("italic button", theme, lettered("Italic", "I"), false)
                    .on_release(ControlsAction::BarPressed(BarPageButton::Italic)),
                bar_divider(theme),
                bar_button("clear button", theme, clear, false)
                    .on_release(ControlsAction::BarPressed(BarPageButton::Clear)),
                bar_segmented_control(
                    theme,
                    values.chosen_segment,
                    vec![
                        segment("large heading segment", "T1", BarPageButton::LargeHeading),
                        segment("small heading segment", "T2", BarPageButton::SmallHeading),
                        segment("body segment", "Aa", BarPageButton::Body),
                    ],
                ),
            ],
        ),
        text(TextLook::WORDS, shown_words)
            .named("pressed words")
            .describe(Role::Text, shown_words),
    ))
    .style(Style {
        padding: Insets::new(76.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

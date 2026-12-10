use geometry::{Insets, Point};
use interface_kit::{
    Alignment, Button, Length, Letters, Placing, Role, Style, TextLook, Theme, View, bar,
    bar_button, bar_divider, button, column, text, with_kit_fonts,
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
    /// The button "Undo", which shows "U" and is disabled until an odd number of presses of "Add".
    Undo,
    /// The button "Add", which shows a plus.
    Add,
    /// The button "Fade" below the bar, which fades the bar after an odd number of presses.
    Fade,
}

impl BarPageButton {
    /// The word for the button, as the page shows it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::Clear => "Clear",
            Self::Undo => "Undo",
            Self::Add => "Add",
            Self::Fade => "Fade",
        }
    }
}

/// Where the bar page's bar has its top left corner.
pub const BAR_PAGE_BAR: Point = Point::new(20.0, 20.0);

/// What the bar page keeps: the button pressed last, whether "Bold" is shown on, whether "Undo" is enabled and whether
/// the bar is faded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarPageModel {
    pressed: Option<BarPageButton>,
    bold_on: bool,
    undo_enabled: bool,
    faded: bool,
}

impl BarPageModel {
    /// The page after a press of `button`.
    pub fn apply(mut self, button: BarPageButton) -> Self {
        self.pressed = Some(button);
        self.bold_on ^= button == BarPageButton::Bold;
        self.undo_enabled ^= button == BarPageButton::Add;
        self.faded ^= button == BarPageButton::Fade;
        self
    }
}

/// What the bar page's views read, from the [`BarPageModel`].
#[derive(Clone, Copy, Debug)]
pub struct BarPageValues {
    pressed: Reactive<Option<BarPageButton>>,
    bold_on: Reactive<bool>,
    undo_enabled: Reactive<bool>,
    faded: Reactive<bool>,
}

impl BarPageValues {
    /// The values of `model`.
    pub fn new(model: BarPageModel) -> Self {
        Self {
            pressed: Reactive::new("bar pressed", model.pressed),
            bold_on: Reactive::new("bold on", model.bold_on),
            undo_enabled: Reactive::new("undo enabled", model.undo_enabled),
            faded: Reactive::new("bar faded", model.faded),
        }
    }

    /// Writes `model` into the values.
    pub fn stamp(&self, model: BarPageModel) {
        self.pressed.set(model.pressed);
        self.bold_on.set(model.bold_on);
        self.undo_enabled.set(model.undo_enabled);
        self.faded.set(model.faded);
    }
}

const FADED_OPACITY: u8 = 96;

fn lettered(label: &str, letters: &str) -> Button {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: letters,
            style: TextStyle::PLAIN,
        };
        Button::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

fn pressed_words(pressed: Option<BarPageButton>) -> String {
    pressed.map_or_else(
        || "Nothing Pressed".to_owned(),
        |button| format!("Pressed {}", button.word()),
    )
}

/// The bar page: a bar of the kit's views at [`BAR_PAGE_BAR`], named `bar`, holding "Bold", "Italic", a divider,
/// "Clear", "Undo" and "Add"; below it the words "Nothing Pressed", or "Pressed" and the button pressed last, named
/// `pressed words`; and below them the button "Fade", which fades the bar.
pub fn bar_page(values: BarPageValues) -> View<ControlsAction> {
    let shown_words = derived("bar pressed words", move || {
        pressed_words(values.pressed.get())
    });
    column((
        page_bar(values),
        text(TextLook::WORDS, shown_words)
            .named("pressed words")
            .describe(Role::Text, shown_words),
        button("Fade")
            .named("fade button")
            .describe(Role::Button, "Fade")
            .style(Style {
                placing: Placing::At(Point::new(20.0, 120.0)),
                width: Length::Fixed(100.0),
                height: Length::Fixed(28.0),
                align_children: Alignment::Centre,
                justify_children: Alignment::Centre,
                ..Style::ROW
            })
            .on_press(ControlsAction::BarPressed(BarPageButton::Fade)),
    ))
    .style(Style {
        padding: Insets::new(76.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

fn page_bar(values: BarPageValues) -> View<ControlsAction> {
    let theme = Theme::LIGHT;
    let bold = lettered("Bold", "B");
    let italic = lettered("Italic", "I");
    let clear = with_kit_fonts(|fonts| Button::worded(fonts, "Clear", &theme));
    let undo = lettered("Undo", "U");
    let add = Button::plus("Add");
    bar(
        theme,
        BAR_PAGE_BAR,
        values
            .faded
            .map(|faded| if *faded { FADED_OPACITY } else { u8::MAX }),
        vec![
            bar_button("bold button", theme, bold, values.bold_on, true)
                .on_release(ControlsAction::BarPressed(BarPageButton::Bold)),
            bar_button("italic button", theme, italic, false, true)
                .on_release(ControlsAction::BarPressed(BarPageButton::Italic)),
            bar_divider(theme),
            bar_button("clear button", theme, clear, false, true)
                .on_release(ControlsAction::BarPressed(BarPageButton::Clear)),
            bar_button("undo button", theme, undo, false, values.undo_enabled)
                .on_release(ControlsAction::BarPressed(BarPageButton::Undo)),
            bar_button("add button", theme, add, false, true)
                .on_release(ControlsAction::BarPressed(BarPageButton::Add)),
        ],
    )
}

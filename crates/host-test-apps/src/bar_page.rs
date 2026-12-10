use geometry::{Insets, Point};
use host_contract::ScrollerName;
use interface_kit::{
    Alignment, BarScroll, BarSegment, Button, Length, Letters, Placing, Property, Role, Style,
    TextLook, Theme, View, bar, bar_button, bar_divider, bar_segmented_control, button, column,
    scrolled_bar, text, with_kit_fonts,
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
    /// The narrow bar's button "Underline", which shows "U".
    Underline,
    /// The narrow bar's button "Strikethrough", which shows "S".
    Strikethrough,
    /// The narrow bar's worded button "Select All".
    SelectAll,
    /// The narrow bar's worded button "Cut".
    Cut,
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
            Self::Undo => "Undo",
            Self::Add => "Add",
            Self::Fade => "Fade",
            Self::Underline => "Underline",
            Self::Strikethrough => "Strikethrough",
            Self::SelectAll => "Select All",
            Self::Cut => "Cut",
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
            Self::Bold
            | Self::Italic
            | Self::Clear
            | Self::Underline
            | Self::Strikethrough
            | Self::SelectAll
            | Self::Cut
            | Self::Undo
            | Self::Add
            | Self::Fade => None,
        }
    }
}

/// Where the bar page's bar has its top left corner.
pub const BAR_PAGE_BAR: Point = Point::new(20.0, 20.0);

/// Where the bar page's narrow bar has its top left corner.
pub const BAR_PAGE_NARROW_BAR: Point = Point::new(20.0, 140.0);

/// How wide the bar page's narrow bar is.
pub const BAR_PAGE_NARROW_BAR_WIDTH: f32 = 100.0;

/// What the bar page keeps: the button pressed last, whether "Bold" is shown on, the segment chosen, by its index, whether "Undo" is enabled and whether
/// the bar is faded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarPageModel {
    pressed: Option<BarPageButton>,
    bold_on: bool,
    chosen_segment: Option<usize>,
    undo_enabled: bool,
    faded: bool,
}

impl Default for BarPageModel {
    fn default() -> Self {
        Self {
            pressed: None,
            bold_on: false,
            chosen_segment: Some(0),
            undo_enabled: false,
            faded: false,
        }
    }
}

impl BarPageModel {
    /// The page after a press of `button`.
    pub fn apply(mut self, button: BarPageButton) -> Self {
        self.pressed = Some(button);
        self.bold_on ^= button == BarPageButton::Bold;
        self.chosen_segment = button.segment_index().or(self.chosen_segment);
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
    chosen_segment: Reactive<Option<usize>>,
    undo_enabled: Reactive<bool>,
    faded: Reactive<bool>,
}

impl BarPageValues {
    /// The values of `model`.
    pub fn new(model: BarPageModel) -> Self {
        Self {
            pressed: Reactive::new("bar pressed", model.pressed),
            bold_on: Reactive::new("bold on", model.bold_on),
            chosen_segment: Reactive::new("chosen bar segment", model.chosen_segment),
            undo_enabled: Reactive::new("undo enabled", model.undo_enabled),
            faded: Reactive::new("bar faded", model.faded),
        }
    }

    /// Writes `model` into the values.
    pub fn stamp(&self, model: BarPageModel) {
        self.pressed.set(model.pressed);
        self.bold_on.set(model.bold_on);
        self.chosen_segment.set(model.chosen_segment);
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

fn worded(word: &str) -> Button {
    with_kit_fonts(|fonts| Button::worded(fonts, word, &Theme::LIGHT))
}

fn pressing_button(
    name: &'static str,
    shown: Button,
    on: impl Property<bool> + Copy,
    pressed: BarPageButton,
) -> View<ControlsAction> {
    bar_button(name, Theme::LIGHT, shown, on, true).on_release(ControlsAction::BarPressed(pressed))
}

fn narrow_bar() -> View<ControlsAction> {
    let theme = Theme::LIGHT;
    let button = |name, shown, pressed| pressing_button(name, shown, false, pressed);
    scrolled_bar(
        theme,
        BAR_PAGE_NARROW_BAR,
        u8::MAX,
        BarScroll {
            scroller: ScrollerName("narrow bar"),
            width: BAR_PAGE_NARROW_BAR_WIDTH,
            offset_kept_in: None,
        },
        vec![
            button(
                "underline button",
                lettered("Underline", "U"),
                BarPageButton::Underline,
            ),
            button(
                "strikethrough button",
                lettered("Strikethrough", "S"),
                BarPageButton::Strikethrough,
            ),
            button(
                "select all button",
                worded("Select All"),
                BarPageButton::SelectAll,
            ),
            button("cut button", worded("Cut"), BarPageButton::Cut),
        ],
    )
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
/// "Clear", a segmented control of "Large Heading", "Small Heading" and "Body", "Undo" and "Add"; below it the words
/// "Nothing Pressed", or "Pressed" and the button pressed last, named `pressed words`; and below them the button "Fade",
/// which fades the bar. At [`BAR_PAGE_NARROW_BAR`] a bar [`BAR_PAGE_NARROW_BAR_WIDTH`] wide, whose scroller is
/// `narrow bar`, scrolls "Underline", "Strikethrough", "Select All" and "Cut" sideways.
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
                placing: Placing::At(Point::new(20.0, 104.0)),
                width: Length::Fixed(100.0),
                height: Length::Fixed(28.0),
                align_children: Alignment::Centre,
                justify_children: Alignment::Centre,
                ..Style::ROW
            })
            .on_press(ControlsAction::BarPressed(BarPageButton::Fade)),
        narrow_bar(),
    ))
    .style(Style {
        padding: Insets::new(76.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

fn page_bar(values: BarPageValues) -> View<ControlsAction> {
    let theme = Theme::LIGHT;
    let button = |name, shown, pressed| pressing_button(name, shown, false, pressed);
    let undo = lettered("Undo", "U");
    bar(
        theme,
        BAR_PAGE_BAR,
        values
            .faded
            .map(|faded| if *faded { FADED_OPACITY } else { u8::MAX }),
        vec![
            pressing_button(
                "bold button",
                lettered("Bold", "B"),
                values.bold_on,
                BarPageButton::Bold,
            ),
            button(
                "italic button",
                lettered("Italic", "I"),
                BarPageButton::Italic,
            ),
            bar_divider(theme),
            button("clear button", worded("Clear"), BarPageButton::Clear),
            bar_segmented_control(
                theme,
                values.chosen_segment,
                true,
                vec![
                    segment("large heading segment", "T1", BarPageButton::LargeHeading),
                    segment("small heading segment", "T2", BarPageButton::SmallHeading),
                    segment("body segment", "Aa", BarPageButton::Body),
                ],
            ),
            bar_button("undo button", theme, undo, false, values.undo_enabled)
                .on_release(ControlsAction::BarPressed(BarPageButton::Undo)),
            button("add button", Button::plus("Add"), BarPageButton::Add),
        ],
    )
}

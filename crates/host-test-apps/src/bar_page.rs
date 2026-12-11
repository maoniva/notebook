use geometry::{Insets, Point};
use host_contract::{Appearance, HitKind, ScrollerName};
use interface_kit::{
    Alignment, BarButtonContent, BarScroll, BarSegment, Length, Letters, ListRows, Placing,
    Property, Role, Style, TextLook, Theme, View, bar, bar_button, bar_divider, bar_items_by_key,
    bar_segmented_control, button, column, scrolled_bar, text, with_kit_fonts,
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
    /// The button "Add", which shows a plus, or the word "Added" while it has enabled "Undo".
    Add,
    /// The button "Fade" below the bar, which fades the bar after an odd number of presses.
    Fade,
    /// The button "Show Paste" below the bar, which shows a divider and "Paste" before the narrow bar's
    /// "Select All" after an odd number of presses.
    ShowPaste,
    /// The button "Dark" below the bar, which shows both bars in the dark theme after an odd number of presses.
    Dark,
    /// The button "Jump Back" beside the narrow bar, which has that bar jump back to its leading end.
    JumpBack,
    /// The button "Hide" beside the narrow bar, which hides that bar, faded but still drawn, after an odd number of
    /// presses.
    Hide,
    /// The narrow bar's worded button "Paste".
    Paste,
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
            Self::ShowPaste => "Show Paste",
            Self::Dark => "Dark",
            Self::JumpBack => "Jump Back",
            Self::Hide => "Hide",
            Self::Paste => "Paste",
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
            | Self::Fade
            | Self::ShowPaste
            | Self::Dark
            | Self::JumpBack
            | Self::Hide
            | Self::Paste => None,
        }
    }
}

/// Where the bar page's bar has its top left corner.
pub const BAR_PAGE_BAR: Point = Point::new(20.0, 20.0);

/// Where the bar page's narrow bar has its top left corner.
pub const BAR_PAGE_NARROW_BAR: Point = Point::new(20.0, 140.0);

/// How wide the bar page's narrow bar is.
pub const BAR_PAGE_NARROW_BAR_WIDTH: f32 = 100.0;

/// What the bar page keeps: the button pressed last, whether "Bold" is shown on, the segment chosen, by its index,
/// whether "Undo" is enabled, how opaque the bar is, whether the narrow bar shows "Paste", how many times it was asked to
/// jump back and how opaque it is, hidden while it is faded, and the appearance the bars are drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarPageModel {
    pressed: Option<BarPageButton>,
    bold_on: bool,
    chosen_segment: Option<usize>,
    undo_enabled: bool,
    opacity: u8,
    paste_shown: bool,
    narrow_bar_jumps: u32,
    narrow_bar_opacity: u8,
    appearance: Appearance,
}

impl Default for BarPageModel {
    fn default() -> Self {
        Self {
            pressed: None,
            bold_on: false,
            chosen_segment: Some(0),
            undo_enabled: false,
            opacity: u8::MAX,
            paste_shown: false,
            narrow_bar_jumps: 0,
            narrow_bar_opacity: u8::MAX,
            appearance: Appearance::Light,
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
        self.paste_shown ^= button == BarPageButton::ShowPaste;
        self.narrow_bar_jumps += u32::from(button == BarPageButton::JumpBack);
        match button {
            BarPageButton::Fade => self.opacity = toggled(self.opacity, FADED_OPACITY, u8::MAX),
            BarPageButton::Hide => {
                self.narrow_bar_opacity = toggled(self.narrow_bar_opacity, FADED_OPACITY, u8::MAX);
            }
            BarPageButton::Dark => {
                self.appearance = toggled(self.appearance, Appearance::Dark, Appearance::Light);
            }
            _ => {}
        }
        self
    }

    const fn theme(self) -> Theme {
        Theme::for_appearance(self.appearance)
    }

    fn narrow_bar_items(self) -> Vec<NarrowBarItem> {
        use NarrowBarItem::{Cut, DividerBeforePaste, Paste, SelectAll, Strikethrough, Underline};
        if self.paste_shown {
            vec![
                Underline,
                Strikethrough,
                DividerBeforePaste,
                Paste,
                SelectAll,
                Cut,
            ]
        } else {
            vec![Underline, Strikethrough, SelectAll, Cut]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NarrowBarItem {
    Underline = 1,
    Strikethrough,
    DividerBeforePaste,
    Paste,
    SelectAll,
    Cut,
}

impl NarrowBarItem {
    const fn key(self) -> u64 {
        let key = self as u64;
        assert!(key != 0, "the key 0 is the bar's own");
        key
    }
}

/// What the bar page's views read, from the [`BarPageModel`].
#[derive(Clone, Copy, Debug)]
pub struct BarPageValues {
    pressed: Reactive<Option<BarPageButton>>,
    bold_on: Reactive<bool>,
    chosen_segment: Reactive<Option<usize>>,
    undo_enabled: Reactive<bool>,
    opacity: Reactive<u8>,
    narrow_bar_items: Reactive<Vec<NarrowBarItem>>,
    narrow_bar_jumps: Reactive<u32>,
    narrow_bar_opacity: Reactive<u8>,
    theme: Reactive<Theme>,
}

impl BarPageValues {
    /// The values of `model`.
    pub fn new(model: BarPageModel) -> Self {
        Self {
            pressed: Reactive::new("bar pressed", model.pressed),
            bold_on: Reactive::new("bold on", model.bold_on),
            chosen_segment: Reactive::new("chosen bar segment", model.chosen_segment),
            undo_enabled: Reactive::new("undo enabled", model.undo_enabled),
            opacity: Reactive::new("bar opacity", model.opacity),
            narrow_bar_items: Reactive::new("narrow bar items", model.narrow_bar_items()),
            narrow_bar_jumps: Reactive::new("narrow bar jumps", model.narrow_bar_jumps),
            narrow_bar_opacity: Reactive::new("narrow bar opacity", model.narrow_bar_opacity),
            theme: Reactive::new("bar theme", model.theme()),
        }
    }

    /// Writes `model` into the values.
    pub fn stamp(&self, model: BarPageModel) {
        self.pressed.set(model.pressed);
        self.bold_on.set(model.bold_on);
        self.chosen_segment.set(model.chosen_segment);
        self.undo_enabled.set(model.undo_enabled);
        self.opacity.set(model.opacity);
        self.narrow_bar_items.set(model.narrow_bar_items());
        self.narrow_bar_jumps.set(model.narrow_bar_jumps);
        self.narrow_bar_opacity.set(model.narrow_bar_opacity);
        self.theme.set(model.theme());
    }
}

const FADED_OPACITY: u8 = 96;

fn toggled<T: Copy + PartialEq>(now: T, one: T, other: T) -> T {
    if now == one { other } else { one }
}

fn lettered(label: &str, letters: &str) -> BarButtonContent {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: letters,
            style: TextStyle::PLAIN,
        };
        BarButtonContent::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

fn worded(word: &str) -> BarButtonContent {
    with_kit_fonts(|fonts| BarButtonContent::worded(fonts, word, &Theme::LIGHT))
}

fn pressing_button(
    name: &'static str,
    theme: Reactive<Theme>,
    shown: impl Property<BarButtonContent>,
    on: impl Property<bool> + Copy,
    pressed: BarPageButton,
) -> View<ControlsAction> {
    bar_button(name, theme, shown, on, true).on_release(ControlsAction::BarPressed(pressed))
}

fn narrow_bar(values: BarPageValues) -> View<ControlsAction> {
    scrolled_bar(
        values.theme,
        BAR_PAGE_NARROW_BAR,
        values.narrow_bar_opacity,
        BarScroll {
            scroller: ScrollerName("narrow bar"),
            width: BAR_PAGE_NARROW_BAR_WIDTH,
            offset_kept_in: None,
            leading_end_jump_count: values.narrow_bar_jumps,
        },
        bar_items_by_key(
            "narrow bar item",
            values.narrow_bar_items,
            ListRows {
                key_of: |item| item.key(),
                props: values.theme,
                set_up: narrow_bar_item,
                on_press: None,
                on_menu: None,
            },
        ),
    )
    .named("narrow bar")
    .describe(Role::Group, "Narrow Bar")
    .hit_kind_throughout(HitKind::Toolbar)
    .out_of_reach_while(
        values
            .narrow_bar_opacity
            .map(|opacity| *opacity == FADED_OPACITY),
    )
}

fn narrow_bar_item(
    _: u64,
    item: Reactive<NarrowBarItem>,
    theme: Reactive<Theme>,
) -> View<ControlsAction> {
    let button = |name, content, pressed| pressing_button(name, theme, content, false, pressed);
    let shown = match item.get() {
        NarrowBarItem::Underline => button(
            "underline button",
            lettered("Underline", "U"),
            BarPageButton::Underline,
        ),
        NarrowBarItem::Strikethrough => button(
            "strikethrough button",
            lettered("Strikethrough", "S"),
            BarPageButton::Strikethrough,
        ),
        NarrowBarItem::DividerBeforePaste => bar_divider(theme),
        NarrowBarItem::Paste => button("paste button", worded("Paste"), BarPageButton::Paste),
        NarrowBarItem::SelectAll => button(
            "select all button",
            worded("Select All"),
            BarPageButton::SelectAll,
        ),
        NarrowBarItem::Cut => button("cut button", worded("Cut"), BarPageButton::Cut),
    };
    column((shown,)).style(Style {
        shrink: 0.0,
        ..Style::COLUMN
    })
}

fn segment(name: &'static str, text: &str, button: BarPageButton) -> BarSegment<ControlsAction> {
    BarSegment {
        name,
        content: with_kit_fonts(|fonts| {
            BarButtonContent::segment(fonts, button.word(), text, &Theme::LIGHT)
        }),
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
/// "Clear", a segmented control of "Large Heading", "Small Heading" and "Body", "Undo" and "Add", which shows the word
/// "Added" while "Undo" is enabled.
///
/// Below it are the words "Nothing Pressed", or "Pressed" and the button pressed last, named `pressed words`; and below
/// them the buttons "Fade", which fades the bar, "Show Paste", which shows or hides a divider and "Paste" before
/// "Select All" on the narrow bar, and "Dark", which shows both bars in the dark theme or the light. At
/// [`BAR_PAGE_NARROW_BAR`] a bar [`BAR_PAGE_NARROW_BAR_WIDTH`] wide, whose scroller is `narrow bar`, scrolls
/// "Underline", "Strikethrough", "Select All" and "Cut" sideways, named `underline button` and so on. That bar is a group
/// labelled "Narrow Bar" and answers [`HitKind::Toolbar`] throughout. Beside it "Jump Back" has it jump back to its
/// leading end, and "Hide" hides it, still drawn but faded, or shows it again.
pub fn bar_page(values: BarPageValues) -> View<ControlsAction> {
    let shown_words = derived("bar pressed words", move || {
        pressed_words(values.pressed.get())
    });
    column(vec![
        page_bar(values),
        text(TextLook::WORDS, shown_words)
            .named("pressed words")
            .describe(Role::Text, shown_words),
        page_button("fade button", Point::new(20.0, 104.0), BarPageButton::Fade),
        page_button(
            "show paste button",
            Point::new(128.0, 104.0),
            BarPageButton::ShowPaste,
        ),
        page_button("dark button", Point::new(236.0, 104.0), BarPageButton::Dark),
        page_button(
            "jump back button",
            Point::new(236.0, 144.0),
            BarPageButton::JumpBack,
        ),
        page_button("hide button", Point::new(236.0, 172.0), BarPageButton::Hide),
        narrow_bar(values),
    ])
    .style(Style {
        padding: Insets::new(76.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

fn page_button(name: &'static str, place: Point, pressed: BarPageButton) -> View<ControlsAction> {
    button(pressed.word())
        .named(name)
        .describe(Role::Button, pressed.word())
        .style(Style {
            placing: Placing::At(place),
            width: Length::Fixed(100.0),
            height: Length::Fixed(28.0),
            align_children: Alignment::Centre,
            justify_children: Alignment::Centre,
            ..Style::ROW
        })
        .on_press(ControlsAction::BarPressed(pressed))
}

fn page_bar(values: BarPageValues) -> View<ControlsAction> {
    let theme = values.theme;
    let button = |name, shown, pressed| pressing_button(name, theme, shown, false, pressed);
    let undo = lettered("Undo", "U");
    let add_face = derived("add button's face", move || {
        if values.undo_enabled.get() {
            worded("Added")
        } else {
            BarButtonContent::plus("Add")
        }
    });
    bar(
        theme,
        BAR_PAGE_BAR,
        values.opacity,
        vec![
            pressing_button(
                "bold button",
                theme,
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
                0,
                vec![
                    segment("large heading segment", "T1", BarPageButton::LargeHeading),
                    segment("small heading segment", "T2", BarPageButton::SmallHeading),
                    segment("body segment", "Aa", BarPageButton::Body),
                ],
            ),
            bar_button("undo button", theme, undo, false, values.undo_enabled)
                .on_release(ControlsAction::BarPressed(BarPageButton::Undo)),
            pressing_button("add button", theme, add_face, false, BarPageButton::Add),
        ],
    )
}

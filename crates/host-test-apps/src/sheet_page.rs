use drawing::{Colour, DisplayItem, DisplayList, PasteControlColours};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{ScrollAxis, ScrollBar, ScrollerName, SheetArea};
use interface_kit::{
    DrawContext, Length, PageBehindSheet, PasteControlLook, Placing, PlatformSheet, Role,
    ScrollViewOptions, SliderAmounts, SliderChange, SliderEvents, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, column, scroll_view, slider, text_field,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::list_page::{ListPageRow, rows_list};
use crate::menu_page::{FILLS_ITS_PARENT, fill_paper, page_button, page_line};

/// Where the sheet page's Open Sheet button lies.
pub const OPEN_SHEET_BUTTON: Rect = Rect::new(Point::new(20.0, 66.0), Size::new(120.0, 28.0));

/// How far below the top of the app area the sheet page's list begins.
pub const SHEET_PAGE_LIST_TOP: f32 = 104.0;

/// The height the sheet page asks for its sheet.
pub const SHEET_HEIGHT: f32 = 200.0;

/// Where the button "First" lies in the sheet.
pub const SHEET_FIRST_BUTTON: Rect = Rect::new(Point::new(20.0, 24.0), Size::new(100.0, 40.0));

/// Where the button "Close" lies in the sheet.
pub const SHEET_CLOSE_BUTTON: Rect = Rect::new(Point::new(140.0, 24.0), Size::new(100.0, 40.0));

/// Where the slider "Amount" begins in the sheet.
pub const SHEET_SLIDER_ORIGIN: Point = Point::new(20.0, 96.0);

/// How wide the slider "Amount" is.
pub const SHEET_SLIDER_WIDTH: f32 = 240.0;

/// Where the text field "Word" begins in the sheet, which is [`SHEET_FIELD_WIDTH`] wide.
pub const SHEET_FIELD_ORIGIN: Point = Point::new(20.0, 156.0);

/// How wide the text field "Word" and the page's own text field "Page Word" are.
pub const SHEET_FIELD_WIDTH: f32 = 240.0;

const SHEET_PASTE_PLACE: Rect = Rect::new(Point::new(280.0, 156.0), Size::new(80.0, 36.0));
const PLACE_OVER_PASTE_FILL: Colour = Colour::opaque(0, 150, 70);
const PLACE_OVER_PASTE_WITHIN_IT: Rect = Rect::new(Point::new(56.0, 0.0), Size::new(24.0, 36.0));

/// Where the page's own text field "Page Word" begins, behind the sheet.
pub const SHEET_PAGE_FIELD_ORIGIN: Point = Point::new(20.0, 20.0);

/// How tall what the sheet scrolls is.
pub const SHEET_CONTENT_HEIGHT: f32 = 420.0;

/// A point in the sheet's text field "Word", in app area coordinates.
pub const POINT_IN_SHEET_FIELD: Point = SheetArea::in_app_area_coordinates(Point::new(
    SHEET_FIELD_ORIGIN.x + 80.0,
    SHEET_FIELD_ORIGIN.y + 12.0,
));

/// A point in the sheet's button "Close", in app area coordinates.
pub const POINT_IN_SHEET_CLOSE_BUTTON: Point =
    SheetArea::in_app_area_coordinates(SHEET_CLOSE_BUTTON.middle());

const END_WORDS: Point = Point::new(20.0, 382.0);
const SHEET_WHEEL_LINE: f32 = 20.0;

const WORDS: Point = Point::new(160.0, 71.0);
const WORDS_WIDTH: f32 = 220.0;

/// Something on the sheet page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetAction {
    /// The sheet opens.
    Open,
    /// The sheet closes.
    Close,
    /// The sheet's button "First" was pressed.
    FirstPressed,
    /// The sheet's slider asks for this change.
    AmountSet(SliderChange),
    /// One of the page's two text fields was edited or asked to finish, which the page keeps nothing of.
    FieldUsed,
}

/// What the sheet page keeps: whether its sheet is open, how many times "First" was pressed, and the slider's amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetPageModel {
    open: bool,
    first_presses: u32,
    amount: i64,
}

impl Default for SheetPageModel {
    fn default() -> Self {
        Self {
            open: false,
            first_presses: 0,
            amount: 60,
        }
    }
}

impl SheetPageModel {
    /// The page after `action`.
    #[must_use]
    pub const fn apply(mut self, action: SheetAction) -> Self {
        match action {
            SheetAction::Open => self.open = true,
            SheetAction::Close => self.open = false,
            SheetAction::FirstPressed => self.first_presses += 1,
            SheetAction::AmountSet(change) => self.amount = change.value,
            SheetAction::FieldUsed => {}
        }
        self
    }
}

/// The sheet page's values: whether its sheet is open, how many times "First" was pressed, and the slider's amount.
#[derive(Clone, Copy, Debug)]
pub struct SheetPageValues {
    open: Reactive<bool>,
    first_presses: Reactive<u32>,
    amount: Reactive<i64>,
}

impl SheetPageValues {
    /// The values of `model`.
    #[must_use]
    pub fn new(model: SheetPageModel) -> Self {
        Self {
            open: Reactive::new("sheet open", model.open),
            first_presses: Reactive::new("sheet first presses", model.first_presses),
            amount: Reactive::new("sheet amount", model.amount),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: SheetPageModel) {
        self.open.set(model.open);
        self.first_presses.set(model.first_presses);
        self.amount.set(model.amount);
    }
}

fn sheet_button(
    name: &'static str,
    label: &'static str,
    rect: Rect,
    pressed: SheetAction,
) -> View<ControlsAction> {
    page_button(name, label, rect)
        .describe(Role::Button, label)
        .on_press_or_finger_release(ControlsAction::Sheet(pressed))
}

fn word_field(name: &'static str, label: &'static str, origin: Point) -> View<ControlsAction> {
    text_field(
        name,
        label,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |_| ControlsAction::Sheet(SheetAction::FieldUsed),
            finished: |_| ControlsAction::Sheet(SheetAction::FieldUsed),
        },
    )
    .style(Style {
        placing: Placing::At(origin),
        width: Length::Fixed(SHEET_FIELD_WIDTH),
        ..Style::COLUMN
    })
}

fn paste_place() -> View<ControlsAction> {
    let look = PasteControlLook {
        colours: PasteControlColours {
            ink: Colour::WHITE,
            fill: Colour::opaque(0, 90, 200),
        },
        takes_presses: true,
    };
    column(())
        .named("sheet paste place")
        .style(Style {
            width: Length::Fixed(SHEET_PASTE_PLACE.size.width),
            height: Length::Fixed(SHEET_PASTE_PLACE.size.height),
            ..Style::COLUMN
        })
        .platform_paste_control_over(Reactive::new("sheet paste look", Some(look)))
}

fn fill_place_over_paste(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: PLACE_OVER_PASTE_FILL,
    });
}

fn press_place_over_paste() -> View<ControlsAction> {
    column(())
        .named("sheet place over paste")
        .style(Style {
            placing: Placing::At(PLACE_OVER_PASTE_WITHIN_IT.origin),
            width: Length::Fixed(PLACE_OVER_PASTE_WITHIN_IT.size.width),
            height: Length::Fixed(PLACE_OVER_PASTE_WITHIN_IT.size.height),
            ..Style::COLUMN
        })
        .draw(fill_place_over_paste)
        .on_press_or_finger_release(ControlsAction::Sheet(SheetAction::FirstPressed))
}

fn paste_place_with_a_press_place_over_it() -> View<ControlsAction> {
    column((paste_place(), press_place_over_paste())).style(Style {
        placing: Placing::At(SHEET_PASTE_PLACE.origin),
        ..Style::COLUMN
    })
}

fn page_sheet(values: SheetPageValues) -> View<ControlsAction> {
    let amount = slider(
        "sheet slider",
        "Amount",
        values.amount,
        SliderAmounts {
            least: 0,
            most: 100,
            step: 1,
            default: 40,
        },
        SliderEvents {
            words: |amount| format!("{amount}%"),
            changed: |change| ControlsAction::Sheet(SheetAction::AmountSet(change)),
        },
    );
    let content = column((
        sheet_button(
            "first button",
            "First",
            SHEET_FIRST_BUTTON,
            SheetAction::FirstPressed,
        ),
        sheet_button(
            "close button",
            "Close",
            SHEET_CLOSE_BUTTON,
            SheetAction::Close,
        ),
        column((amount,)).style(Style {
            placing: Placing::At(SHEET_SLIDER_ORIGIN),
            width: Length::Fixed(SHEET_SLIDER_WIDTH),
            ..Style::COLUMN
        }),
        word_field("sheet field", "Word", SHEET_FIELD_ORIGIN),
        paste_place_with_a_press_place_over_it(),
        page_line("sheet end words", "The End", END_WORDS, SHEET_SLIDER_WIDTH),
    ))
    .style(Style {
        width: Length::Fill,
        height: Length::Fixed(SHEET_CONTENT_HEIGHT),
        shrink: 0.0,
        ..Style::COLUMN
    });
    column((scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("page sheet"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: SHEET_WHEEL_LINE,
        },
        content,
    )
    .style(FILLS_ITS_PARENT),))
    .style(FILLS_ITS_PARENT)
}

/// The sheet page: a button "Open Sheet" that opens a sheet of the platform's, over a list of `rows`, marked as
/// `marked` says, across the app area. The sheet scrolls a button "First", a button "Close", a slider "Amount", a text
/// field "Word", beside it the platform's paste control on a host that lays one, over whose trailing 24 points lies a
/// green view whose press counts as one of "First", and, out of sight at its end, the words "The End"; a line beside the button that opens it says how many times "First" was pressed and the slider's
/// amount, and above them the page has a text field "Page Word" of its own.
pub fn sheet_page(
    values: SheetPageValues,
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    let words = derived("sheet page words", move || {
        format!(
            "First {}, Amount {}",
            values.first_presses.get(),
            values.amount.get()
        )
    });
    column((
        rows_list(rows, marked).style(Style {
            grow: 1.0,
            shrinks_past_content: true,
            ..Style::COLUMN
        }),
        word_field("sheet page field", "Page Word", SHEET_PAGE_FIELD_ORIGIN),
        page_line("sheet page words", words, WORDS, WORDS_WIDTH),
        page_button("open sheet button", "Open Sheet", OPEN_SHEET_BUTTON)
            .describe(Role::Button, "Open Sheet")
            .on_press(ControlsAction::Sheet(SheetAction::Open))
            .platform_sheet(
                values.open,
                "page sheet",
                values,
                PlatformSheet {
                    set_up: page_sheet,
                    height: SHEET_HEIGHT,
                    page_behind: PageBehindSheet::InReach,
                    close: ControlsAction::Sheet(SheetAction::Close),
                },
            ),
    ))
    .named("sheet page")
    .style(Style {
        padding: Insets::new(SHEET_PAGE_LIST_TOP, 0.0, 0.0, 0.0),
        ..FILLS_ITS_PARENT
    })
    .draw(fill_paper)
}

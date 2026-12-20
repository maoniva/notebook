use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{
    HitKind, HostTime, PointerEvent, PointerPhase, ScrollAxis, ScrollBar, ScrollerName,
};
use interface_kit::{
    DrawContext, Length, Placing, Role, ScrollViewOptions, Style, Theme, View, column, row,
    scroll_view, text,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::list_page::{ListPageRow, rows_list};
use crate::menu_page::{LABEL, WHOLE_AREA, fill_paper, page_button, page_line};

/// Where the overlay page's Open Overlay button lies.
pub const OPEN_OVERLAY_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the overlay page's overlay shows its panel.
pub const OVERLAY_PANEL: Rect = Rect::new(Point::new(180.0, 20.0), Size::new(200.0, 240.0));

/// How many lines the overlay's scroll view holds, each [`OVERLAY_LINE_HEIGHT`] tall.
pub const OVERLAY_LINES: u16 = 10;

/// How tall each line of the overlay's scroll view is.
pub const OVERLAY_LINE_HEIGHT: f32 = 20.0;

const SCROLL_VIEW_HEIGHT: f32 = 100.0;
const PANEL_PADDING: f32 = 10.0;
const PANEL_CONTENT_WIDTH: f32 = OVERLAY_PANEL.size.width - PANEL_PADDING - PANEL_PADDING;
const ROWS_UNDER_PANEL_HEIGHT: f32 = 260.0;
const OVERLAY_BUTTON_SIZE: Size = Size::new(80.0, 28.0);
const PRESSED_LINE: Point = Point::new(20.0, 64.0);
const OVER_LINE: Point = Point::new(20.0, 88.0);
const SCROLLED_LINE: Point = Point::new(20.0, 112.0);
const LINE_WIDTH: f32 = 150.0;

/// A button of the overlay page's overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayButton {
    /// The button "First".
    First,
    /// The button "Second".
    Second,
}

/// Something on the overlay page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayAction {
    /// The overlay opens.
    Open,
    /// The overlay's Close button shuts it.
    Close,
    /// A button of the overlay was pressed.
    Pressed(OverlayButton),
    /// The mouse moved onto or over a button of the overlay, by this phase, or left it.
    Pointer(OverlayButton, PointerPhase),
}

/// What the overlay page keeps: whether its overlay is open, the button of it pressed last and the one the mouse is
/// over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlayPageModel {
    open: bool,
    pressed: Option<OverlayButton>,
    over: Option<OverlayButton>,
}

impl OverlayPageModel {
    /// The page after `action`.
    #[must_use]
    pub fn apply(self, action: OverlayAction) -> Self {
        match action {
            OverlayAction::Open => Self { open: true, ..self },
            OverlayAction::Close => Self {
                open: false,
                over: None,
                ..self
            },
            OverlayAction::Pressed(button) => Self {
                pressed: Some(button),
                ..self
            },
            OverlayAction::Pointer(button, PointerPhase::Enter | PointerPhase::Move) => Self {
                over: Some(button),
                ..self
            },
            OverlayAction::Pointer(button, PointerPhase::Leave | PointerPhase::Cancel)
                if self.over == Some(button) =>
            {
                Self { over: None, ..self }
            }
            OverlayAction::Pointer(..) => self,
        }
    }
}

/// The overlay page's values: whether its overlay is open, the button pressed last, the one under the mouse, and how
/// far its scroll view has scrolled.
#[derive(Clone, Copy, Debug)]
pub struct OverlayPageValues {
    open: Reactive<bool>,
    pressed: Reactive<Option<OverlayButton>>,
    over: Reactive<Option<OverlayButton>>,
    scrolled: Reactive<f64>,
}

impl OverlayPageValues {
    /// The values of `model`, its scroll view at its start.
    #[must_use]
    pub fn new(model: OverlayPageModel) -> Self {
        Self {
            open: Reactive::new("overlay open", model.open),
            pressed: Reactive::new("overlay pressed", model.pressed),
            over: Reactive::new("overlay button under the mouse", model.over),
            scrolled: Reactive::new("overlay scrolled", 0.0),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: OverlayPageModel) {
        self.open.set(model.open);
        self.pressed.set(model.pressed);
        self.over.set(model.over);
    }
}

const fn button_label(button: Option<OverlayButton>) -> &'static str {
    match button {
        None => "Nothing",
        Some(OverlayButton::First) => "First",
        Some(OverlayButton::Second) => "Second",
    }
}

fn fill_overlay_button(context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
        colour: if context.held() {
            theme.held_fill
        } else {
            theme.on_fill
        },
    });
}

fn fill_panel(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Theme::LIGHT.row_fill,
    });
}

const fn overlay_button_style(size: Size) -> Style {
    Style {
        width: Length::Fixed(size.width),
        height: Length::Fixed(size.height),
        padding: Insets::new(5.0, 10.0, 0.0, 10.0),
        ..Style::COLUMN
    }
}

fn overlay_button(
    name: &'static str,
    label: &'static str,
    action: OverlayAction,
) -> View<ControlsAction> {
    column((text(LABEL, label),))
        .named(name)
        .style(overlay_button_style(OVERLAY_BUTTON_SIZE))
        .draw(fill_overlay_button)
        .hit_kind(HitKind::Control)
        .describe(Role::Button, label)
        .on_press(ControlsAction::Overlay(action))
}

const fn over_first(pointer: PointerEvent, _: HostTime) -> ControlsAction {
    ControlsAction::Overlay(OverlayAction::Pointer(OverlayButton::First, pointer.phase))
}

const fn over_second(pointer: PointerEvent, _: HostTime) -> ControlsAction {
    ControlsAction::Overlay(OverlayAction::Pointer(OverlayButton::Second, pointer.phase))
}

fn followed_while_hovered(
    view: View<ControlsAction>,
    on_pointer: fn(PointerEvent, HostTime) -> ControlsAction,
) -> View<ControlsAction> {
    column((view,)).on_pointer(on_pointer)
}

fn scrolled_lines(scrolled: Reactive<f64>) -> View<ControlsAction> {
    let lines: Vec<View<ControlsAction>> = (1..=OVERLAY_LINES)
        .map(|line| {
            let words = format!("Line {line}");
            column((text(LABEL, words.clone()),))
                .describe(Role::Text, words)
                .style(Style {
                    height: Length::Fixed(OVERLAY_LINE_HEIGHT),
                    ..Style::COLUMN
                })
        })
        .collect();
    let options = ScrollViewOptions {
        scroller: ScrollerName("overlay lines"),
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length: OVERLAY_LINE_HEIGHT,
    };
    scroll_view(options, column(lines))
        .named("overlay lines")
        .style(Style {
            width: Length::Fixed(PANEL_CONTENT_WIDTH),
            height: Length::Fixed(SCROLL_VIEW_HEIGHT),
            ..Style::COLUMN
        })
        .clips()
        .offset_kept_in(scrolled)
}

fn views_overlay(scrolled: Reactive<f64>) -> View<ControlsAction> {
    let panel = column((
        row((
            followed_while_hovered(
                overlay_button(
                    "first button",
                    "First",
                    OverlayAction::Pressed(OverlayButton::First),
                ),
                over_first,
            ),
            followed_while_hovered(
                overlay_button(
                    "second button",
                    "Second",
                    OverlayAction::Pressed(OverlayButton::Second),
                ),
                over_second,
            ),
        ))
        .style(Style {
            gap: 8.0,
            ..Style::ROW
        }),
        scrolled_lines(scrolled),
        overlay_button("close button", "Close", OverlayAction::Close),
    ))
    .named("overlay panel")
    .style(Style {
        placing: Placing::At(OVERLAY_PANEL.origin),
        width: Length::Fixed(OVERLAY_PANEL.size.width),
        height: Length::Fixed(OVERLAY_PANEL.size.height),
        padding: Insets::new(PANEL_PADDING, PANEL_PADDING, PANEL_PADDING, PANEL_PADDING),
        gap: 8.0,
        ..Style::COLUMN
    })
    .draw(fill_panel);
    column((panel,)).named("views overlay").style(WHOLE_AREA)
}

fn rows_under_panel(
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    rows_list(rows, marked)
        .named("rows under the overlay")
        .style(Style {
            placing: Placing::At(OVERLAY_PANEL.origin),
            width: Length::Fixed(OVERLAY_PANEL.size.width),
            height: Length::Fixed(ROWS_UNDER_PANEL_HEIGHT),
            ..Style::COLUMN
        })
        .describe(Role::List, "Rows")
        .marked_row(marked)
}

/// The overlay page: a button "Open Overlay" whose overlay holds a panel of views, three lines of words, the button of
/// the overlay pressed last, the one under the mouse and how far the overlay's scroll view has scrolled, and a list of
/// `rows`, marked as `marked` says, under where the overlay's panel lies.
pub fn overlay_page(
    values: OverlayPageValues,
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    let OverlayPageValues {
        open,
        pressed,
        over,
        scrolled,
    } = values;
    let pressed_words = derived("overlay pressed words", move || {
        format!("Pressed {}", button_label(pressed.get()))
    });
    let over_words = derived("overlay over words", move || {
        format!("Over {}", button_label(over.get()))
    });
    let scrolled_words = derived("overlay scrolled words", move || {
        format!("Scrolled {}", scrolled.get())
    });
    column((
        rows_under_panel(rows, marked),
        page_button("open overlay button", "Open Overlay", OPEN_OVERLAY_BUTTON)
            .describe(Role::Button, "Open Overlay")
            .on_press(ControlsAction::Overlay(OverlayAction::Open))
            .overlay(open, "views overlay", scrolled, views_overlay),
        page_line(
            "overlay pressed words",
            pressed_words,
            PRESSED_LINE,
            LINE_WIDTH,
        ),
        page_line("overlay over words", over_words, OVER_LINE, LINE_WIDTH),
        page_line(
            "overlay scrolled words",
            scrolled_words,
            SCROLLED_LINE,
            LINE_WIDTH,
        ),
    ))
    .named("overlay page")
    .style(WHOLE_AREA)
    .draw(fill_paper)
}

use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{
    HitKind, HostTime, PointerEvent, PointerPhase, ScrollAxis, ScrollBar, ScrollerName,
};
use interface_kit::{
    Alignment, DragAxis, DragRelease, DrawContext, FieldEnd, Goal, Length, Motion, Placing, Role,
    ScrollViewOptions, Style, TextFieldEvents, TextFieldLook, TextFieldShape, Theme, View,
    animated, animation, column, row, scroll_view, text, text_field,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::animation_page::offset_across;
use crate::controls_app::ControlsAction;
use crate::field_page::finish_words_for;
use crate::list_page::{ListPageRow, rows_list};
use crate::menu_page::{LABEL, WHOLE_AREA, fill_paper, page_button, page_line};

/// Where the overlay page's Open Overlay button lies.
pub const OPEN_OVERLAY_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the overlay page's Open With Field button lies.
pub const OPEN_WITH_FIELD_BUTTON: Rect = Rect::new(Point::new(20.0, 160.0), Size::new(120.0, 28.0));

/// Where the overlay page's overlay shows its panel.
pub const OVERLAY_PANEL: Rect = Rect::new(Point::new(180.0, 20.0), Size::new(200.0, 240.0));

/// How many lines the overlay's scroll view holds, each [`OVERLAY_LINE_HEIGHT`] tall.
pub const OVERLAY_LINES: u16 = 10;

/// How tall each line of the overlay's scroll view is.
pub const OVERLAY_LINE_HEIGHT: f32 = 20.0;

const OVERLAY_LINE_NAMES: [&str; OVERLAY_LINES as usize] = [
    "overlay line 1",
    "overlay line 2",
    "overlay line 3",
    "overlay line 4",
    "overlay line 5",
    "overlay line 6",
    "overlay line 7",
    "overlay line 8",
    "overlay line 9",
    "overlay line 10",
];
const SCROLL_VIEW_HEIGHT: f32 = 100.0;
const PANEL_PADDING: f32 = 10.0;
const PANEL_CONTENT_WIDTH: f32 = OVERLAY_PANEL.size.width - PANEL_PADDING - PANEL_PADDING;
const ROWS_UNDER_PANEL_HEIGHT: f32 = 260.0;
const OVERLAY_BUTTON_SIZE: Size = Size::new(80.0, 28.0);
const PRESSED_LINE: Point = Point::new(20.0, 64.0);
const OVER_LINE: Point = Point::new(20.0, 88.0);
const SCROLLED_LINE: Point = Point::new(20.0, 112.0);
const HANDLE_LINE: Point = Point::new(20.0, 136.0);
const FIELD_LINE: Point = Point::new(20.0, 200.0);
const OVERLAY_FIELD_WIDTH: f32 = 92.0;
const LINE_WIDTH: f32 = 150.0;
const HANDLE_SIZE: Size = Size::new(40.0, 28.0);
const HANDLE_TRAVEL: f64 = 140.0;
const HANDLE_RESTS_WITHIN: f64 = 0.1;

/// A button of the overlay page's overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayButton {
    /// The button "First".
    First,
    /// The button "Second".
    Second,
}

/// What the panel of the overlay page's overlay holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayPanel {
    /// Its buttons, its scroll view and its handle.
    WithoutField,
    /// The same, and the text field "Word" beside its Close button.
    WithField,
}

/// Something on the overlay page.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlayAction {
    /// The overlay opens, its panel as this says.
    Open(OverlayPanel),
    /// The overlay's Close button shuts it.
    Close,
    /// A button of the overlay was pressed.
    Pressed(OverlayButton),
    /// The mouse moved onto or over a button of the overlay, by this phase, or left it.
    Pointer(OverlayButton, PointerPhase),
    /// A drag let the overlay's handle go: it rests where it was let go, kept within its travel.
    HandleReleased(DragRelease),
    /// The overlay's text field holds this text after an edit.
    FieldEdited(String),
    /// Return or Escape asked the overlay's text field to finish.
    FieldFinished(FieldEnd),
}

/// What the overlay page keeps: the panel its open overlay holds, the button of it pressed last, the one the mouse is
/// over, where the overlay's handle rests, the text of its field and how that was last finished.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayPageModel {
    open: Option<OverlayPanel>,
    pressed: Option<OverlayButton>,
    over: Option<OverlayButton>,
    handle_place: f64,
    field_text: String,
    field_finished: Option<FieldEnd>,
}

impl OverlayPageModel {
    /// The page after `action`.
    #[must_use]
    pub fn apply(self, action: OverlayAction) -> Self {
        match action {
            OverlayAction::Open(panel) => Self {
                open: Some(panel),
                field_text: String::new(),
                field_finished: None,
                ..self
            },
            OverlayAction::Close => Self {
                open: None,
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
            OverlayAction::HandleReleased(release) => Self {
                handle_place: release.place.clamp(0.0, HANDLE_TRAVEL),
                ..self
            },
            OverlayAction::FieldEdited(text) => Self {
                field_text: text,
                field_finished: None,
                ..self
            },
            OverlayAction::FieldFinished(end) => Self {
                field_finished: Some(end),
                ..self
            },
        }
    }

    fn field_words(&self) -> String {
        self.field_finished.map_or_else(
            || format!("Typed {}", self.field_text),
            |end| finish_words_for(end, &self.field_text),
        )
    }
}

/// The overlay page's values: whether its overlay is open without its field and with it, the button pressed last, the
/// one under the mouse, how far its scroll view has scrolled, the goal of its handle's place and the words that show
/// its field's text or how that was finished.
#[derive(Clone, Copy, Debug)]
pub struct OverlayPageValues {
    open_without_field: Reactive<bool>,
    open_with_field: Reactive<bool>,
    pressed: Reactive<Option<OverlayButton>>,
    over: Reactive<Option<OverlayButton>>,
    scrolled: Reactive<f64>,
    handle_goal: Reactive<Goal>,
    field_words: Reactive<String>,
}

impl OverlayPageValues {
    /// The values of `model`, its scroll view at its start.
    #[must_use]
    pub fn new(model: &OverlayPageModel) -> Self {
        Self {
            open_without_field: Reactive::new(
                "overlay open",
                model.open == Some(OverlayPanel::WithoutField),
            ),
            open_with_field: Reactive::new(
                "overlay with field open",
                model.open == Some(OverlayPanel::WithField),
            ),
            pressed: Reactive::new("overlay pressed", model.pressed),
            over: Reactive::new("overlay button under the mouse", model.over),
            scrolled: Reactive::new("overlay scrolled", 0.0),
            handle_goal: Reactive::new("overlay handle goal", handle_goal(model.handle_place)),
            field_words: Reactive::new("overlay field words", model.field_words()),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: &OverlayPageModel) {
        self.open_without_field
            .set(model.open == Some(OverlayPanel::WithoutField));
        self.open_with_field
            .set(model.open == Some(OverlayPanel::WithField));
        self.pressed.set(model.pressed);
        self.over.set(model.over);
        self.handle_goal.set(handle_goal(model.handle_place));
        self.field_words.set(model.field_words());
    }
}

const fn handle_goal(place: f64) -> Goal {
    Goal {
        place,
        motion: Motion::Spring(Theme::LIGHT.panel_spring),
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
        .zip(OVERLAY_LINE_NAMES)
        .map(|(line, name)| {
            let words = format!("Line {line}");
            column((text(LABEL, words.clone()),))
                .named(name)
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

fn dragged_handle(goal: Reactive<Goal>) -> View<ControlsAction> {
    let place = animated("overlay handle place", goal, HANDLE_RESTS_WITHIN);
    let handle = column(())
        .named("overlay handle")
        .style(overlay_button_style(HANDLE_SIZE))
        .draw(fill_overlay_button);
    animation(place, |place| offset_across(*place), handle)
        .named("overlay handle animation")
        .drag(place, DragAxis::X, |release| {
            ControlsAction::Overlay(OverlayAction::HandleReleased(release))
        })
}

fn overlay_field() -> View<ControlsAction> {
    text_field(
        "overlay field",
        "Word",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |text| ControlsAction::Overlay(OverlayAction::FieldEdited(text)),
            finished: |end| ControlsAction::Overlay(OverlayAction::FieldFinished(end)),
        },
    )
    .style(Style {
        width: Length::Fixed(OVERLAY_FIELD_WIDTH),
        ..Style::COLUMN
    })
}

fn close_button_and_field(panel: OverlayPanel) -> View<ControlsAction> {
    let close = overlay_button("close button", "Close", OverlayAction::Close);
    match panel {
        OverlayPanel::WithoutField => close,
        OverlayPanel::WithField => row((close, overlay_field())).style(Style {
            gap: 8.0,
            align_children: Alignment::Start,
            ..Style::ROW
        }),
    }
}

#[derive(Clone, Copy)]
struct OverlayViewsValues {
    panel: OverlayPanel,
    scrolled: Reactive<f64>,
    handle_goal: Reactive<Goal>,
}

fn views_overlay(values: OverlayViewsValues) -> View<ControlsAction> {
    let OverlayViewsValues {
        panel: panel_holds,
        scrolled,
        handle_goal,
    } = values;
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
        close_button_and_field(panel_holds),
        dragged_handle(handle_goal),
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
}

fn opening_button(
    name: &'static str,
    label: &'static str,
    place: Rect,
    open: Reactive<bool>,
    overlay: OverlayViewsValues,
) -> View<ControlsAction> {
    page_button(name, label, place)
        .describe(Role::Button, label)
        .on_press(ControlsAction::Overlay(OverlayAction::Open(overlay.panel)))
        .overlay(open, "views overlay", overlay, views_overlay)
}

/// The overlay page: a button "Open Overlay" whose overlay holds a panel of views, a button "Open With Field" whose
/// overlay holds the same panel with a text field in it, five lines of words, the button of the overlay pressed last,
/// the one under the mouse, how far the overlay's scroll view has scrolled, where its handle rests and what its text
/// field holds or how that was finished, and a list of `rows`, marked as `marked` says, under where the overlay's panel lies.
pub fn overlay_page(
    values: OverlayPageValues,
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    let OverlayPageValues {
        open_without_field,
        open_with_field,
        pressed,
        over,
        scrolled,
        handle_goal,
        field_words,
    } = values;
    let overlay_holding = |panel| OverlayViewsValues {
        panel,
        scrolled,
        handle_goal,
    };
    let pressed_words = derived("overlay pressed words", move || {
        format!("Pressed {}", button_label(pressed.get()))
    });
    let over_words = derived("overlay over words", move || {
        format!("Over {}", button_label(over.get()))
    });
    let scrolled_words = derived("overlay scrolled words", move || {
        format!("Scrolled {}", scrolled.get())
    });
    let handle_words = derived("overlay handle words", move || {
        format!("Handle at {}", handle_goal.get().place)
    });
    column(vec![
        rows_under_panel(rows, marked),
        opening_button(
            "open with field button",
            "Open With Field",
            OPEN_WITH_FIELD_BUTTON,
            open_with_field,
            overlay_holding(OverlayPanel::WithField),
        ),
        opening_button(
            "open overlay button",
            "Open Overlay",
            OPEN_OVERLAY_BUTTON,
            open_without_field,
            overlay_holding(OverlayPanel::WithoutField),
        ),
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
        page_line(
            "overlay handle words",
            handle_words,
            HANDLE_LINE,
            LINE_WIDTH,
        ),
        page_line("overlay field words", field_words, FIELD_LINE, LINE_WIDTH),
    ])
    .named("overlay page")
    .style(WHOLE_AREA)
    .draw(fill_paper)
}

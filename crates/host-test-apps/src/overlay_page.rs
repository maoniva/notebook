use geometry::{Point, Rect, Size};
use host_contract::PointerPhase;
use interface_kit::{
    DragRelease, FieldEnd, Goal, Length, Motion, OverlayOfViews, Placing, Role, Style,
    TextFieldEvents, TextFieldLook, TextFieldShape, Theme, View, column, text_field,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::dialog_page::{DialogPageValues, name_words};
use crate::field_page::finish_words_for;
use crate::list_page::{ListPageRow, rows_list};
use crate::menu_page::{FILLS_ITS_PARENT, MenuPageValues, fill_paper, page_button, page_line};

mod overlay_panel;

use overlay_panel::{OverlayViewsValues, views_overlay};

/// Where the overlay page's Open Overlay button lies.
pub const OPEN_OVERLAY_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the overlay page's Open With Field button lies.
pub const OPEN_WITH_FIELD_BUTTON: Rect = Rect::new(Point::new(20.0, 160.0), Size::new(120.0, 28.0));

/// Where the overlay page's Open With Menu button lies.
pub const OPEN_WITH_MENU_BUTTON: Rect = Rect::new(Point::new(20.0, 264.0), Size::new(120.0, 28.0));

/// Where the menu button "Fruit" lies in the overlay that holds one.
pub const OVERLAY_MENU_BUTTON: Rect = Rect::new(Point::new(190.0, 210.0), Size::new(80.0, 28.0));

/// Where the button "Rename…" lies in the overlay that holds one.
pub const OVERLAY_RENAME_BUTTON: Rect = Rect::new(Point::new(278.0, 210.0), Size::new(80.0, 28.0));

/// Where the overlay page's own text field lies.
pub const PAGE_FIELD: Rect = Rect::new(Point::new(20.0, 230.0), Size::new(120.0, 28.0));

/// Where the overlay page's overlay shows its panel.
pub const OVERLAY_PANEL: Rect = Rect::new(Point::new(180.0, 20.0), Size::new(200.0, 240.0));

/// How many lines the overlay's scroll view holds, each [`OVERLAY_LINE_HEIGHT`] tall.
pub const OVERLAY_LINES: u16 = 10;

/// How tall each line of the overlay's scroll view is.
pub const OVERLAY_LINE_HEIGHT: f32 = 20.0;

const ROWS_UNDER_PANEL_HEIGHT: f32 = 260.0;
const PRESSED_LINE: Point = Point::new(20.0, 64.0);
const OVER_LINE: Point = Point::new(20.0, 88.0);
const SCROLLED_LINE: Point = Point::new(20.0, 112.0);
const HANDLE_LINE: Point = Point::new(20.0, 136.0);
const FIELD_LINE: Point = Point::new(20.0, 200.0);
const CHOSEN_LINE: Point = Point::new(20.0, 304.0);
const FRUIT_NAME_LINE: Point = Point::new(20.0, 328.0);
const LINE_WIDTH: f32 = 150.0;
const HANDLE_TRAVEL: f64 = 140.0;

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
pub enum OverlayPanelContents {
    /// Its buttons, its scroll view and its handle.
    WithoutField,
    /// The same, the text field "Word" beside its Close button, and the platform's paste control on a host that lays
    /// one, which the handle drags over.
    WithField,
    /// The same with the field, and in place of the handle and the paste control a menu button "Fruit" and a button "Rename…" that opens a
    /// dialog.
    WithFieldMenuAndDialog,
}

/// Something on the overlay page.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlayAction {
    /// The overlay opens, its panel as this says.
    Open(OverlayPanelContents),
    /// The overlay's Close button, Escape or a press outside its panel shuts it.
    Close,
    /// A button of the overlay was pressed.
    Pressed(OverlayButton),
    /// The mouse moved onto or over a button of the overlay, by this phase, or left it.
    Pointer(OverlayButton, PointerPhase),
    /// A drag let the overlay's handle go: it rests where it was let go, kept within its travel.
    HandleReleased(DragRelease),
    /// The page's own text field was edited, or Return or Escape asked it to finish, which the page keeps nothing of.
    PageFieldUsed,
    /// The overlay's text field holds this text after an edit.
    FieldEdited(String),
    /// Return or Escape asked the overlay's text field to finish.
    FieldFinished(FieldEnd),
}

/// What the overlay page keeps: the panel its open overlay holds, the button of it pressed last, the one the mouse is
/// over, where the overlay's handle rests, the text of its field and how that was last finished.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayPageModel {
    open: Option<OverlayPanelContents>,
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
            OverlayAction::Pointer(..) | OverlayAction::PageFieldUsed => self,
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
}

/// The menu page's values and the dialog page's, which the overlay page's menu and dialog show and change.
#[derive(Clone, Copy, Debug)]
pub struct MenuAndDialogValues {
    pub menu: MenuPageValues,
    pub dialog: DialogPageValues,
}

/// The overlay page's values: the panel its open overlay holds, the button pressed last, the one under the mouse, how
/// far its scroll view has scrolled, the goal of its handle's place, its field's text and how that was last finished.
#[derive(Clone, Copy, Debug)]
pub struct OverlayPageValues {
    open: Reactive<Option<OverlayPanelContents>>,
    pressed: Reactive<Option<OverlayButton>>,
    over: Reactive<Option<OverlayButton>>,
    scrolled: Reactive<f64>,
    handle_goal: Reactive<Goal>,
    field_text: Reactive<String>,
    field_finished: Reactive<Option<FieldEnd>>,
}

impl OverlayPageValues {
    /// The values of `model`, its scroll view at its start.
    #[must_use]
    pub fn new(model: &OverlayPageModel) -> Self {
        Self {
            open: Reactive::new("overlay open", model.open),
            pressed: Reactive::new("overlay pressed", model.pressed),
            over: Reactive::new("overlay button under the mouse", model.over),
            scrolled: Reactive::new("overlay scrolled", 0.0),
            handle_goal: Reactive::new("overlay handle goal", handle_goal(model.handle_place)),
            field_text: Reactive::new("overlay field text", model.field_text.clone()),
            field_finished: Reactive::new("overlay field finished", model.field_finished),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: &OverlayPageModel) {
        self.open.set(model.open);
        self.pressed.set(model.pressed);
        self.over.set(model.over);
        self.handle_goal.set(handle_goal(model.handle_place));
        self.field_text.set(model.field_text.clone());
        self.field_finished.set(model.field_finished);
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

const fn shows(contents: OverlayPanelContents) -> fn(&Option<OverlayPanelContents>) -> bool {
    match contents {
        OverlayPanelContents::WithoutField => {
            |open| matches!(open, Some(OverlayPanelContents::WithoutField))
        }
        OverlayPanelContents::WithField => {
            |open| matches!(open, Some(OverlayPanelContents::WithField))
        }
        OverlayPanelContents::WithFieldMenuAndDialog => {
            |open| matches!(open, Some(OverlayPanelContents::WithFieldMenuAndDialog))
        }
    }
}

fn opening_button(
    name: &'static str,
    label: &'static str,
    place: Rect,
    open: Reactive<Option<OverlayPanelContents>>,
    overlay: OverlayViewsValues,
) -> View<ControlsAction> {
    page_button(name, label, place)
        .describe(Role::Button, label)
        .on_press(ControlsAction::Overlay(OverlayAction::Open(
            overlay.contents,
        )))
        .overlay_of_views(
            open.map(shows(overlay.contents)),
            "views overlay",
            overlay,
            OverlayOfViews {
                set_up: views_overlay,
                close: ControlsAction::Overlay(OverlayAction::Close),
            },
        )
}

fn page_field() -> View<ControlsAction> {
    text_field(
        "page field",
        "Page Word",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |_| ControlsAction::Overlay(OverlayAction::PageFieldUsed),
            finished: |_| ControlsAction::Overlay(OverlayAction::PageFieldUsed),
        },
    )
    .style(Style {
        placing: Placing::At(PAGE_FIELD.origin),
        width: Length::Fixed(PAGE_FIELD.size.width),
        ..Style::COLUMN
    })
}

fn page_words(values: OverlayPageValues) -> [View<ControlsAction>; 5] {
    let OverlayPageValues {
        pressed,
        over,
        scrolled,
        handle_goal,
        field_text,
        field_finished,
        ..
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
    let handle_words = derived("overlay handle words", move || {
        format!("Handle at {}", handle_goal.get().place)
    });
    let field_words = derived("overlay field words", move || {
        field_text.with(|text| {
            field_finished.get().map_or_else(
                || format!("Typed {text}"),
                |end| finish_words_for(end, text),
            )
        })
    });
    [
        ("overlay pressed words", pressed_words, PRESSED_LINE),
        ("overlay over words", over_words, OVER_LINE),
        ("overlay scrolled words", scrolled_words, SCROLLED_LINE),
        ("overlay handle words", handle_words, HANDLE_LINE),
        ("overlay field words", field_words, FIELD_LINE),
    ]
    .map(|(name, words, origin)| page_line(name, words, origin, LINE_WIDTH))
}

fn menu_and_dialog_lines(menu_and_dialog: MenuAndDialogValues) -> [View<ControlsAction>; 2] {
    let name = menu_and_dialog.dialog.name;
    let name_line = derived("overlay fruit name words", move || {
        name.with(|name| name_words(name.as_ref()))
    });
    [
        page_line(
            "chosen",
            menu_and_dialog.menu.chosen,
            CHOSEN_LINE,
            LINE_WIDTH,
        ),
        page_line("fruit name", name_line, FRUIT_NAME_LINE, LINE_WIDTH),
    ]
}

/// The overlay page: a text field of its own, a button "Open Overlay" whose overlay holds a panel of views, a button
/// "Open With Field" whose overlay holds the same panel with a text field in it, a button "Open With Menu" whose
/// overlay holds that panel with a menu button and a button that opens a dialog in place of its handle, which show and
/// change `menu_and_dialog`, and a list of `rows`, marked as `marked` says, under where the overlay's panel lies. Seven
/// lines of words say which button of the overlay was pressed last, which one is under the mouse, how far the overlay's
/// scroll view has scrolled, where its handle rests, what its text field holds or how that was finished, which item of
/// the menu was chosen last and what the fruit is named.
pub fn overlay_page(
    values: OverlayPageValues,
    menu_and_dialog: MenuAndDialogValues,
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    let overlay_holding = |contents| OverlayViewsValues {
        contents,
        scrolled: values.scrolled,
        handle_goal: values.handle_goal,
        menu_and_dialog,
    };
    let mut views = vec![
        page_field(),
        rows_under_panel(rows, marked),
        opening_button(
            "open with menu button",
            "Open With Menu",
            OPEN_WITH_MENU_BUTTON,
            values.open,
            overlay_holding(OverlayPanelContents::WithFieldMenuAndDialog),
        ),
        opening_button(
            "open with field button",
            "Open With Field",
            OPEN_WITH_FIELD_BUTTON,
            values.open,
            overlay_holding(OverlayPanelContents::WithField),
        ),
        opening_button(
            "open overlay button",
            "Open Overlay",
            OPEN_OVERLAY_BUTTON,
            values.open,
            overlay_holding(OverlayPanelContents::WithoutField),
        ),
    ];
    views.extend(page_words(values));
    views.extend(menu_and_dialog_lines(menu_and_dialog));
    column(views)
        .named("overlay page")
        .style(FILLS_ITS_PARENT)
        .draw(fill_paper)
}

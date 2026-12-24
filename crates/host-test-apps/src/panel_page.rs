use geometry::{Insets, Point, Rect, Size};
use host_contract::ScrollerName;
use interface_kit::{
    Alignment, Length, OverlayOfViews, PanelContent, PanelFoot, Role, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, column, panel, text, text_field,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::list_page::{ListPageRow, rows_list};
use crate::menu_page::{LABEL, WHOLE_AREA, fill_paper, page_button, page_line, style_around_words};

/// Where the panel page's Open Panel button lies.
pub const OPEN_PANEL_BUTTON: Rect = Rect::new(Point::new(20.0, 16.0), Size::new(120.0, 28.0));

/// How far below the top of the app area the panel page's list begins.
pub const PANEL_PAGE_LIST_TOP: f32 = 46.0;

/// How tall the body of the panel page's panel is.
pub const PANEL_BODY_HEIGHT: f32 = 420.0;

const PRESSED_LINE: Point = Point::new(160.0, 21.0);
const PRESSED_LINE_WIDTH: f32 = 150.0;
const BODY_PADDING: f32 = 16.0;
const FOOT_PADDING: f32 = 12.0;
const BODY_GAP: f32 = 8.0;
const LINE_HEIGHT: f32 = 20.0;
const LINE_NAMES: [&str; 14] = [
    "panel line 1",
    "panel line 2",
    "panel line 3",
    "panel line 4",
    "panel line 5",
    "panel line 6",
    "panel line 7",
    "panel line 8",
    "panel line 9",
    "panel line 10",
    "panel line 11",
    "panel line 12",
    "panel line 13",
    "panel line 14",
];

/// Something on the panel page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// The panel opens.
    Open,
    /// The panel closes.
    Close,
    /// The button of the panel with this label was pressed.
    Pressed(&'static str),
    /// The panel's text field was edited or asked to finish, which the page keeps nothing of.
    FieldUsed,
}

/// What the panel page keeps: whether its panel is open, and the button of it pressed last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelPageModel {
    open: bool,
    pressed: Option<&'static str>,
}

impl PanelPageModel {
    /// The page after `action`.
    #[must_use]
    pub const fn apply(self, action: PanelAction) -> Self {
        match action {
            PanelAction::Open => Self { open: true, ..self },
            PanelAction::Close => Self {
                open: false,
                ..self
            },
            PanelAction::Pressed(label) => Self {
                pressed: Some(label),
                ..self
            },
            PanelAction::FieldUsed => self,
        }
    }
}

/// The panel page's values: whether its panel is open, and the button of it pressed last.
#[derive(Clone, Copy, Debug)]
pub struct PanelPageValues {
    open: Reactive<bool>,
    pressed: Reactive<Option<&'static str>>,
}

impl PanelPageValues {
    /// The values of `model`.
    #[must_use]
    pub fn new(model: PanelPageModel) -> Self {
        Self {
            open: Reactive::new("panel open", model.open),
            pressed: Reactive::new("panel pressed", model.pressed),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: PanelPageModel) {
        self.open.set(model.open);
        self.pressed.set(model.pressed);
    }
}

fn panel_button(name: &'static str, label: &'static str) -> View<ControlsAction> {
    page_button(name, label, OPEN_PANEL_BUTTON)
        .style(Style {
            shrink: 0.0,
            ..style_around_words(Size::new(80.0, 28.0))
        })
        .describe(Role::Button, label)
        .on_press(ControlsAction::Panel(PanelAction::Pressed(label)))
}

fn panel_field() -> View<ControlsAction> {
    text_field(
        "panel field",
        "Word",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |_| ControlsAction::Panel(PanelAction::FieldUsed),
            finished: |_| ControlsAction::Panel(PanelAction::FieldUsed),
        },
    )
    .style(Style {
        width: Length::Fixed(160.0),
        ..Style::COLUMN
    })
}

fn panel_lines() -> View<ControlsAction> {
    let lines: Vec<View<ControlsAction>> = (1..)
        .zip(LINE_NAMES)
        .map(|(line, name)| {
            let words = format!("Line {line}");
            column((text(LABEL, words.clone()),))
                .named(name)
                .describe(Role::Text, words)
                .style(Style {
                    height: Length::Fixed(LINE_HEIGHT),
                    ..Style::COLUMN
                })
        })
        .collect();
    column(lines)
}

fn page_panel_foot(_: PanelPageValues) -> View<ControlsAction> {
    column((panel_button("foot button", "Foot"),)).style(Style {
        padding: Insets::new(FOOT_PADDING, BODY_PADDING, FOOT_PADDING, BODY_PADDING),
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

fn page_panel(values: PanelPageValues) -> View<ControlsAction> {
    panel(PanelContent {
        name: "panel",
        title: "Panel",
        scroller: ScrollerName("panel"),
        line_length: LINE_HEIGHT,
        close: ControlsAction::Panel(PanelAction::Close),
        foot: Some(PanelFoot::new("panel foot", values, page_panel_foot)),
        body: column((
            panel_button("first button", "First"),
            panel_field(),
            panel_lines(),
            panel_button("last button", "Last"),
        ))
        .style(Style {
            height: Length::Fixed(PANEL_BODY_HEIGHT),
            padding: Insets::new(BODY_PADDING, BODY_PADDING, BODY_PADDING, BODY_PADDING),
            gap: BODY_GAP,
            align_children: Alignment::Start,
            shrink: 0.0,
            ..Style::COLUMN
        }),
    })
}

/// The panel page: a button "Open Panel" that opens the kit's panel, titled "Panel", over a list of `rows`, marked as
/// `marked` says, across the app area. The panel holds a button "First", a text field "Word", fourteen lines and a
/// button "Last", and as a sheet its foot holds a button "Foot"; a line beside the button that opens it says which of
/// its buttons was pressed last.
pub fn panel_page(
    values: PanelPageValues,
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    let pressed = values.pressed;
    let pressed_words = derived("panel pressed words", move || {
        format!("Pressed {}", pressed.get().unwrap_or("Nothing"))
    });
    column((
        rows_list(rows, marked).style(Style {
            grow: 1.0,
            shrinks_past_content: true,
            ..Style::COLUMN
        }),
        page_line(
            "panel pressed words",
            pressed_words,
            PRESSED_LINE,
            PRESSED_LINE_WIDTH,
        ),
        page_button("open panel button", "Open Panel", OPEN_PANEL_BUTTON)
            .describe(Role::Button, "Open Panel")
            .on_press(ControlsAction::Panel(PanelAction::Open))
            .overlay_of_views(
                values.open,
                "page panel",
                values,
                OverlayOfViews {
                    set_up: page_panel,
                    close: ControlsAction::Panel(PanelAction::Close),
                },
            ),
    ))
    .named("panel page")
    .style(Style {
        padding: Insets::new(PANEL_PAGE_LIST_TOP, 0.0, 0.0, 0.0),
        ..WHOLE_AREA
    })
    .draw(fill_paper)
}

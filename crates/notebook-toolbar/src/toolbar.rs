use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::PointerEvent;
use interface_kit::{Button, Row, Theme};
use notebook_editor::{Action, action_named};
use notebook_model::Formats;
use text_layout::{Fonts, TextStyle};

/// One control of the toolbar: the action it names and how its label reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarControl {
    /// The name of its action in the action table.
    pub action_name: &'static str,
    /// The text of its label.
    pub label: &'static str,
    /// The style its label is drawn in.
    pub label_style: TextStyle,
}

const fn control(
    action_name: &'static str,
    label: &'static str,
    label_style: TextStyle,
) -> ToolbarControl {
    ToolbarControl {
        action_name,
        label,
        label_style,
    }
}

/// The toolbar's controls, from left to right.
pub const TOOLBAR_CONTROLS: &[ToolbarControl] = &[
    control("bold", "B", TextStyle::BOLD),
    control("italic", "I", TextStyle::ITALIC),
    control("underline", "U", TextStyle::UNDERLINE),
    control("strikethrough", "S", TextStyle::STRIKETHROUGH),
    control("highlight", "A", TextStyle::HIGHLIGHT),
];

/// How far the toolbar's bottom edge sits above the app area's, in pixels.
const ROOM_BELOW_TOOLBAR: f32 = 16.0;

/// The bar of controls that floats over a notebook view.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    row: Row,
    actions: Vec<Action>,
}

/// What the toolbar did with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolbarResponse {
    /// The event was the toolbar's, so the notebook view under it does not take it.
    pub taken: bool,
    /// The action of the control the event activated.
    pub action: Option<Action>,
    /// The toolbar looks different, so it needs drawing again.
    pub redraw: bool,
}

impl Toolbar {
    /// The toolbar of [`TOOLBAR_CONTROLS`], its labels laid out with `fonts`, at the app area's top left corner
    /// until it is placed.
    ///
    /// # Panics
    ///
    /// Panics if a control names no action from the action table.
    #[must_use]
    pub fn new(fonts: &mut Fonts, theme: Theme) -> Self {
        let actions = TOOLBAR_CONTROLS
            .iter()
            .map(|control| {
                action_named(control.action_name)
                    .unwrap_or_else(|| {
                        panic!(
                            "the toolbar control {:?} names no action from the table",
                            control.label
                        )
                    })
                    .action
            })
            .collect();
        let buttons = TOOLBAR_CONTROLS
            .iter()
            .map(|control| Button::labelled(fonts, control.label, control.label_style, &theme))
            .collect();
        Self {
            row: Row::new(buttons, theme),
            actions,
        }
    }

    /// Places the toolbar in the middle of the bottom of an app area of `area`.
    pub fn place_in(&mut self, area: Size) {
        let size = self.row.size();
        self.row.place_at(Point::new(
            ((area.width - size.width) / 2.0).floor(),
            area.height - size.height - ROOM_BELOW_TOOLBAR,
        ));
    }

    /// Gives the toolbar another theme, such as on a change of appearance.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.row.set_theme(theme);
    }

    /// Where the toolbar is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        self.row.rect()
    }

    /// Whether `point` is over the toolbar.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.row.contains(point)
    }

    /// The row of controls, to read how each looks.
    #[must_use]
    pub const fn row(&self) -> &Row {
        &self.row
    }

    /// Each control's action name and where it is, from left to right.
    #[must_use]
    pub fn control_rects(&self) -> Vec<(&'static str, Rect)> {
        TOOLBAR_CONTROLS
            .iter()
            .enumerate()
            .filter_map(|(index, control)| {
                Some((control.action_name, self.row.control_rect(index)?))
            })
            .collect()
    }

    /// Shows each format control on when `formats` holds its format, and says whether that changed how the
    /// toolbar looks.
    pub fn show_formats(&mut self, formats: Formats) -> bool {
        let mut changed = false;
        for (index, action) in self.actions.iter().enumerate() {
            if let Action::ToggleFormat(format) = action {
                changed |= self.row.set_on(index, formats.contains(*format));
            }
        }
        changed
    }

    /// Follows a pointer event over the toolbar, and names the action of a control it activates.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> ToolbarResponse {
        let response = self.row.handle_pointer(event);
        ToolbarResponse {
            taken: response.taken,
            action: response
                .activated
                .and_then(|index| self.actions.get(index).copied()),
            redraw: response.redraw,
        }
    }

    /// Adds the toolbar to a display list.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.row.draw(display_list);
    }
}

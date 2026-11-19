use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{PointerEvent, PointerKind};
use interface_kit::{Button, ControlLook, Row, Theme};
use notebook_editor::{Action, action_named};
use notebook_model::{Formats, Kind};
use text_layout::{Fonts, TextStyle};

/// One control of the toolbar: the action it names, how its label reads and which group it sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarControl {
    /// The name of its action in the action table.
    pub action_name: &'static str,
    /// The text of its label.
    pub label: &'static str,
    /// The style its label is drawn in.
    pub label_style: TextStyle,
    /// The group of controls it belongs to, which stays together on one row.
    pub group: ControlGroup,
}

/// A group of the toolbar's controls that stays together on one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlGroup {
    /// Bold, italic, underline, strikethrough and highlight.
    Formats,
    /// Large heading, small heading and body.
    Headings,
    /// Bullet, numbered and checkbox.
    Lists,
    /// Outdent and indent.
    Indents,
    /// Undo and redo, which the toolbar holds only when the pointer is a finger, since a phone has no keys for them.
    UndoAndRedo,
}

const fn control(
    action_name: &'static str,
    label: &'static str,
    label_style: TextStyle,
    group: ControlGroup,
) -> ToolbarControl {
    ToolbarControl {
        action_name,
        label,
        label_style,
        group,
    }
}

const PLAIN: TextStyle = TextStyle::PLAIN;

/// The toolbar's controls, from left to right.
pub const TOOLBAR_CONTROLS: &[ToolbarControl] = &[
    control("bold", "B", TextStyle::BOLD, ControlGroup::Formats),
    control("italic", "I", TextStyle::ITALIC, ControlGroup::Formats),
    control(
        "underline",
        "U",
        TextStyle::UNDERLINE,
        ControlGroup::Formats,
    ),
    control(
        "strikethrough",
        "S",
        TextStyle::STRIKETHROUGH,
        ControlGroup::Formats,
    ),
    control(
        "highlight",
        "A",
        TextStyle::HIGHLIGHT,
        ControlGroup::Formats,
    ),
    control("large heading", "T1", PLAIN, ControlGroup::Headings),
    control("small heading", "T2", PLAIN, ControlGroup::Headings),
    control("body", "Aa", PLAIN, ControlGroup::Headings),
    control("bullet", "•", PLAIN, ControlGroup::Lists),
    control("numbered", "1.", PLAIN, ControlGroup::Lists),
    control("checkbox", "[ ]", PLAIN, ControlGroup::Lists),
    control("outdent", "«", PLAIN, ControlGroup::Indents),
    control("indent", "»", PLAIN, ControlGroup::Indents),
    control("undo", "‹", PLAIN, ControlGroup::UndoAndRedo),
    control("redo", "›", PLAIN, ControlGroup::UndoAndRedo),
];

const ROW_GAP: f32 = 4.0;

const fn unchecked(kind: Kind) -> Kind {
    match kind {
        Kind::Checkbox { .. } => Kind::Checkbox { checked: false },
        other => other,
    }
}

/// What the toolbar's controls show: the formats every character of the selection has, the kind every block it
/// touches has, and whether there is a step to undo and one to redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarState {
    /// The formats every character of the selection has.
    pub formats: Formats,
    /// The kind every block the selection touches has, or `None` when they differ. A checkbox list item counts as
    /// the kind checkbox, checked or not.
    pub kind: Option<Kind>,
    /// There is an undo step to undo.
    pub can_undo: bool,
    /// There is an undone step to redo.
    pub can_redo: bool,
}

/// The bar of controls that floats over a notebook view, laid out in rows of whole groups.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    controls: Vec<ToolbarControl>,
    actions: Vec<Action>,
    buttons: Vec<Button>,
    theme: Theme,
    rows: Vec<Row>,
    first_control_in_row: Vec<usize>,
    arranged_width: Option<f32>,
    top_left: Point,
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
    /// The toolbar for an interface sized for `pointer`, its labels laid out with `fonts`, in one row at the app
    /// area's top left corner until it is arranged and placed. It holds every control of [`TOOLBAR_CONTROLS`],
    /// leaving out undo and redo unless the pointer is a finger.
    ///
    /// # Panics
    ///
    /// Panics if a control names no action from the action table.
    #[must_use]
    pub fn new(fonts: &mut Fonts, theme: Theme, pointer: PointerKind) -> Self {
        let controls: Vec<ToolbarControl> = TOOLBAR_CONTROLS
            .iter()
            .filter(|control| {
                control.group != ControlGroup::UndoAndRedo || pointer == PointerKind::Finger
            })
            .copied()
            .collect();
        let actions = controls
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
        let buttons = controls
            .iter()
            .map(|control| Button::labelled(fonts, control.label, control.label_style, &theme))
            .collect();
        let mut toolbar = Self {
            controls,
            actions,
            buttons,
            theme,
            rows: Vec::new(),
            first_control_in_row: Vec::new(),
            arranged_width: None,
            top_left: Point::new(0.0, 0.0),
        };
        toolbar.arrange_within(f32::INFINITY);
        toolbar
    }

    /// Lays the controls out in as few rows as keep each row within `width`, moving whole groups to the next row.
    pub fn arrange_within(&mut self, width: f32) {
        if self.arranged_width == Some(width) {
            return;
        }
        self.arranged_width = Some(width);
        let mut starts = vec![0];
        let mut row_start = 0;
        for index in 1..self.controls.len() {
            let starts_group = self.controls[index].group != self.controls[index - 1].group;
            let group_end = (index..self.controls.len())
                .find(|&later| self.controls[later].group != self.controls[index].group)
                .unwrap_or(self.controls.len());
            if starts_group && self.row_width(group_end - row_start) > width {
                starts.push(index);
                row_start = index;
            }
        }
        let ends = starts.iter().skip(1).copied().chain([self.controls.len()]);
        self.rows = starts
            .iter()
            .zip(ends)
            .map(|(&start, end)| Row::new(self.buttons[start..end].to_vec(), self.theme))
            .collect();
        self.first_control_in_row = starts;
        self.place_at(self.top_left);
    }

    /// The toolbar's width and height, as arranged.
    #[must_use]
    pub fn size(&self) -> Size {
        let width = self
            .rows
            .iter()
            .map(|row| row.size().width)
            .fold(0.0, f32::max);
        let heights: f32 = self.rows.iter().map(|row| row.size().height).sum();
        let gaps =
            ROW_GAP * f32::from(u16::try_from(self.rows.len().saturating_sub(1)).unwrap_or(0));
        Size::new(width, heights + gaps)
    }

    /// Puts the toolbar's top left corner at `top_left`, each row centred under the one above.
    pub fn place_at(&mut self, top_left: Point) {
        self.top_left = top_left;
        let width = self.size().width;
        let mut top = top_left.y;
        for row in &mut self.rows {
            let size = row.size();
            row.place_at(Point::new(
                top_left.x + ((width - size.width) / 2.0).floor(),
                top,
            ));
            top += size.height + ROW_GAP;
        }
    }

    /// Gives the toolbar another theme, such as on a change of appearance.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        for row in &mut self.rows {
            row.set_theme(theme);
        }
    }

    /// Where the toolbar is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, self.size())
    }

    /// Whether `point` is over one of the toolbar's rows.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.rows.iter().any(|row| row.contains(point))
    }

    /// Each control's action name and where it is, row by row and from left to right.
    #[must_use]
    pub fn control_rects(&self) -> Vec<(&'static str, Rect)> {
        self.each_control(Row::control_rect)
    }

    /// Each control's action name and how it looks now, row by row and from left to right.
    #[must_use]
    pub fn control_looks(&self) -> Vec<(&'static str, ControlLook)> {
        self.each_control(Row::control_look)
    }

    /// Shows the state of the selection on the controls: a format control on while every character has its format,
    /// a kind control on while every block has its kind, and undo and redo enabled while there is a step for them.
    /// Says whether that changed how the toolbar looks.
    pub fn show_state(&mut self, state: ToolbarState) -> bool {
        let mut changed = false;
        for index in 0..self.actions.len() {
            let (on, enabled) = match self.actions[index] {
                Action::ToggleFormat(format) => (state.formats.contains(format), true),
                Action::SetKind(kind) | Action::ToggleListKind(kind) => {
                    (state.kind.map(unchecked) == Some(unchecked(kind)), true)
                }
                Action::Undo => (false, state.can_undo),
                Action::Redo => (false, state.can_redo),
                _ => (false, true),
            };
            let (row, in_row) = self.place_of(index);
            if let Some(row) = self.rows.get_mut(row) {
                changed |= row.set_on(in_row, on);
                changed |= row.set_enabled(in_row, enabled);
            }
        }
        changed
    }

    /// Follows a pointer event over the toolbar, and names the action of a control it activates.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> ToolbarResponse {
        let mut response = ToolbarResponse::default();
        for (row_index, row) in self.rows.iter_mut().enumerate() {
            let row_response = row.handle_pointer(event);
            response.taken |= row_response.taken;
            response.redraw |= row_response.redraw;
            if let Some(in_row) = row_response.activated {
                let index = self.first_control_in_row[row_index] + in_row;
                response.action = self.actions.get(index).copied();
            }
        }
        response
    }

    /// Adds the toolbar to a display list.
    pub fn draw(&self, display_list: &mut DisplayList) {
        for row in &self.rows {
            row.draw(display_list);
        }
    }

    fn row_width(&self, controls: usize) -> f32 {
        let theme = &self.theme;
        let count = u16::try_from(controls).unwrap_or(u16::MAX);
        f32::from(
            count * theme.control_size
                + count.saturating_sub(1) * theme.control_gap
                + theme.row_side_padding * 2,
        )
    }

    fn place_of(&self, index: usize) -> (usize, usize) {
        let row = self
            .first_control_in_row
            .iter()
            .rposition(|&start| start <= index)
            .unwrap_or(0);
        (
            row,
            index - self.first_control_in_row.get(row).copied().unwrap_or(0),
        )
    }

    fn each_control<T>(&self, of: impl Fn(&Row, usize) -> Option<T>) -> Vec<(&'static str, T)> {
        self.controls
            .iter()
            .enumerate()
            .filter_map(|(index, control)| {
                let (row, in_row) = self.place_of(index);
                Some((control.action_name, of(self.rows.get(row)?, in_row)?))
            })
            .collect()
    }
}

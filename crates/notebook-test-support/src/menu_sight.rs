use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::Frame;
use interface_kit::{DescribesControls, Role};
use notebook_app::NotebookApp;

/// What a [`MenuSight`] saw in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenMenu {
    /// The middle of the menu's button in the app area, or `None` while the button does not show.
    pub button_middle: Option<Point>,
    /// Whether the frame draws any of a menu of the kit's, also while the menu comes and goes.
    pub shows: bool,
}

/// Looks at each frame the app draws for the menu a button opens, where the kit draws the menu.
#[derive(Clone, Debug)]
pub struct MenuSight {
    button: &'static str,
    panel: Option<Rect>,
}

impl MenuSight {
    /// Looks for the menu of the control named `button`.
    #[must_use]
    pub const fn of_button(button: &'static str) -> Self {
        Self {
            button,
            panel: None,
        }
    }

    /// What `frame`, which `app` has just drawn, shows of the button and its menu.
    pub fn look(&mut self, app: &NotebookApp, frame: &Frame) -> SeenMenu {
        let descriptions = app.control_descriptions();
        let described = descriptions.as_slice();
        let open_panel = described
            .iter()
            .find(|control| control.role == Role::Menu)
            .map(|menu| menu.rect);
        let shows = open_panel
            .or(self.panel)
            .is_some_and(|panel| casts_shadow(&frame.display_list, panel));
        self.panel = open_panel.or_else(|| self.panel.filter(|_| shows));
        SeenMenu {
            button_middle: described
                .iter()
                .find(|control| control.id.control == self.button)
                .map(|button| middle_of(button.rect)),
            shows,
        }
    }
}

fn casts_shadow(list: &DisplayList, panel: Rect) -> bool {
    list.items().iter().rev().any(|item| match item {
        DisplayItem::RoundedRectShadow(shadow) => shadow.rect == panel,
        DisplayItem::Clip { items, .. } => casts_shadow(items, panel),
        DisplayItem::Group(group) => casts_shadow(&group.items, panel),
        _ => false,
    })
}

fn middle_of(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

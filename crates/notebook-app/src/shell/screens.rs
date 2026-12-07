use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest, HostTime};
use interface_kit::{ControlDescriptions, ControlId, ViewsSeen, WrappedControl};

use super::NotebookShell;
use super::describing::Described;
use super::screen_events::is_app_event;

/// The last of today's screens, wrapped as one control of the view tree over the shell while the interface moves
/// onto views (`docs/design/components.md`, "The kit's views").
///
/// It is the notebook view's input and its description, with the new note control's and the pull's, while its leaf
/// draws it, holds its text input document and says what lies under a point of it; and over them the sidebars, or
/// the strip: their panels, buttons and edges, and the strip's pan, offered each event before the notebook view. It
/// moves the shell on before each frame, drains its requests, and keeps the shell's keyboard's focus and the kit's
/// together.
#[derive(Debug)]
pub struct WrappedScreen {
    shell: Rc<RefCell<NotebookShell>>,
}

impl WrappedScreen {
    /// The name of the view that wraps it, which a script and a failing check name it by.
    pub const NAME: &str = "notebook view and sidebars screen";

    /// The screen of `shell`.
    pub const fn new(shell: Rc<RefCell<NotebookShell>>) -> Self {
        Self { shell }
    }

    fn take_input(&self, event: &HostEvent) -> Option<EventOutcome> {
        let mut shell = self.shell.borrow_mut();
        shell.last_event_time = event.time;
        let settled = shell.sidebars_screen_takes(event).or_else(|| {
            Some(shell.notebook_view_screen_takes(event))
                .filter(|outcome| *outcome == EventOutcome::Handled)
        });
        if settled.is_some() {
            shell.remember_selection_head_note();
        }
        settled
    }
}

impl WrappedControl for WrappedScreen {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if is_app_event(event) {
            return None;
        }
        self.take_input(event)
    }

    fn advance(&mut self, time: HostTime) {
        self.shell.borrow_mut().advance_frame(time);
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        self.shell.borrow().draw_screen(display_list);
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        if self.shell.borrow().sidebars_hold(point) {
            return HitKind::Control;
        }
        HitKind::Background
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.shell.borrow_mut().drain_requests(requests);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.shell
            .borrow()
            .describe_screen(Described::OwnOnly, descriptions);
    }

    fn follow_views(&mut self, views: &ViewsSeen) {
        let mut shell = self.shell.borrow_mut();
        shell.views_described = views.descriptions.clone();
        let described = |focused: &ControlId| {
            views
                .descriptions
                .as_slice()
                .iter()
                .any(|description| description.id == *focused)
        };
        if let Some(focused) = views.focused_by_views.filter(described) {
            shell.follow_focus_of_views(focused);
        }
    }

    fn keyboard_focus(&self) -> Option<ControlId> {
        Some(self.shell.borrow().focus_given_to_views())
    }
}

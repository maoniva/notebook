use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest};
use interface_kit::{FocusRequest, ViewsSeen, WrappedControl};

use super::NotebookShell;
use super::screen_events::is_app_event;

/// The last of today's screens, wrapped as one control of the view tree over the shell while the interface moves
/// onto views (`docs/design/components.md`, "The kit's views").
///
/// It is the notebook view's input, with the new note control's and the pull's, while its leaf draws it, holds its
/// text input document and says what lies under a point of it, and views describe it; and over them the sidebars, or
/// the strip: the input of their panels, buttons and edges, offered each event before the notebook view, while the
/// strip's panes view takes the strip's pan. It draws nothing, since views draw the panels and the buttons, describes nothing, follows the kit's
/// keyboard focus and asks the kit to move it.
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

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, point: Point) -> HitKind {
        if self.shell.borrow().sidebars_hold(point) {
            return HitKind::Control;
        }
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}

    fn follow_views(&mut self, views: &ViewsSeen) {
        self.shell.borrow_mut().follow_kit_focus(views);
    }

    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.shell.borrow_mut().take_focus_request()
    }
}

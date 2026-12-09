use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest};
use interface_kit::WrappedControl;

use super::NotebookShell;
use super::screen_events::is_app_event;

/// The last of today's screens, wrapped as one control of the view tree over the shell while the interface moves onto
/// views (`docs/design/components.md`, "The kit's views").
///
/// Of the notebook view's input it keeps only what no view or leaf takes yet: a press of a mouse button other than the
/// primary and the secondary, a release of any button with no hold on, as the secondary's after a press no view used or
/// the primary's after a press the leaf did not use, which would end a selection still going for the primary's, the
/// pull's input and a host scroller's events, and it offers every input event but a scroll to the toolbar row's scroll
/// view first. The notebook view's leaf draws it, holds its text input document, says what lies under a point of it and
/// takes its pointer: a mouse's primary press and what follows it, with the new note control's and the list drag's, its
/// secondary press, which shows the toolbar, a mouse's enter or move without a press over it, which shapes the pointer,
/// shows the toolbar, hovers the new note control and shows the list marker's grab, and a finger's or a pen's press
/// with what follows it, which reaches the new note control and the list drag and, a finger's only, hides the toolbar
/// and taps in the margin (`docs/design/components.md`, "The kit's views"); its keys and text commands, its scroll with
/// the toolbar row's and the sideways swipe, the platform's editing events and the replies to the services the shell
/// drains, and views describe it. The menu bar's choices, and a key for an action that applies wherever the focus is
/// with the focus off the notebook view, go to the app's other events. It takes for itself no mouse's enter or move and
/// no finger's or pen's event: the root's news of every pointer hides the toolbar for a finger's press over a sidebar,
/// except on the toolbar, and shapes the pointer and shows the toolbar for a mouse's enter or move with no mouse button
/// held over a sidebar pane of the strip, while the notebook view's leaf takes one over the desktop sidebars and the
/// sidebars' buttons through the kit's hover, since those views follow the pointer and the hover passes over them. It
/// takes no mouse's leave of the window or cancel either: the hovered leaf is given a leave for each, and the root's
/// news of every pointer ends a selection still going for a cancel with no mouse button held (`docs/not-yet.md`); the
/// side panels' views take their presses, drags and keys, and the strip's panes view takes the strip's pan. It draws
/// nothing and describes nothing; the notebook view's leaf follows the kit's keyboard focus and asks the kit to move
/// it.
#[derive(Debug)]
pub struct WrappedScreen {
    shell: Rc<RefCell<NotebookShell>>,
}

impl WrappedScreen {
    /// The name of the view that wraps it, which a script and a failing check name it by.
    pub const NAME: &str = "notebook view screen";

    /// The screen of `shell`.
    pub const fn new(shell: Rc<RefCell<NotebookShell>>) -> Self {
        Self { shell }
    }

    fn take_input(&self, event: &HostEvent) -> Option<EventOutcome> {
        let mut shell = self.shell.borrow_mut();
        shell.last_event_time = event.time;
        let settled = Some(shell.notebook_view_screen_takes(event))
            .filter(|outcome| *outcome == EventOutcome::Handled);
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

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

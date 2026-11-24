//! What the measuring pass reaches of the host's scroll view.

use drawing::FrameSize;
use host_contract::{EventOutcome, Frame, PointerEvent};
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2_ui_kit::UIScrollView;

use super::HostScrollView;
use super::child_scroll_views::tallest_child_scrolling_up_and_down;
use crate::frame_drawing::FrameDrawing;

impl HostScrollView {
    /// Passes the app `pointer`, as a touch the host took would be.
    pub fn send_pointer_for_measuring(&self, pointer: PointerEvent) -> EventOutcome {
        self.with_host(|host, now| host.send_pointer(pointer, now))
            .unwrap_or(EventOutcome::Ignored)
    }

    /// The frame on screen, as the app last drew it.
    pub fn last_presented_frame(&self) -> Option<Frame> {
        self.ivars()
            .running
            .try_borrow()
            .ok()?
            .drawing
            .last_presented_frame()
    }

    /// Calls `call` with the host's drawing and the size frames are drawn at, in device pixels, unless the host is
    /// not started or is busy.
    pub fn with_drawing_for_measuring<R>(
        &self,
        call: impl FnOnce(&mut FrameDrawing, FrameSize) -> R,
    ) -> Option<R> {
        let mut running = self.ivars().running.try_borrow_mut().ok()?;
        let running = &mut *running;
        let size = running.host.as_ref()?.frame_size();
        Some(call(&mut running.drawing, size))
    }

    /// The scroll view of the tallest child scroller that scrolls up and down, which on a phone showing the notes
    /// sidebar is the note list's.
    pub fn tallest_child_scroll_view(&self) -> Option<Retained<UIScrollView>> {
        tallest_child_scrolling_up_and_down(&self.ivars().children.borrow())
    }
}

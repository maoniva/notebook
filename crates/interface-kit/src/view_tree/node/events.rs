use geometry::Point;
use host_contract::{HostEvent, HostEventKind};

#[derive(PartialEq, Eq)]
pub enum EventReach {
    EveryWrappedControl,
    FirstTaker,
}

pub const fn event_reach(event: &HostEvent) -> EventReach {
    match event.kind {
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_) => EventReach::EveryWrappedControl,
        HostEventKind::Pointer(_)
        | HostEventKind::Key(_)
        | HostEventKind::Scroll(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => EventReach::FirstTaker,
    }
}

pub const fn event_position(event: &mut HostEvent) -> Option<&mut Point> {
    match &mut event.kind {
        HostEventKind::Pointer(pointer) => Some(&mut pointer.position),
        HostEventKind::Scroll(scroll) => Some(&mut scroll.position),
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_)
        | HostEventKind::Key(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => None,
    }
}

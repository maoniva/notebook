use host_contract::{HostEvent, HostEventKind, KeyEvent, KeyState};

pub(super) const fn is_scroll(event: &HostEvent) -> bool {
    matches!(event.kind, HostEventKind::Scroll(_))
}

pub(super) const fn is_key_press(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Key(KeyEvent {
            state: KeyState::Pressed,
            ..
        })
    )
}

pub(super) const fn is_platform_editing_or_menu_bar_choice(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::EditMenuWanted { .. }
            | HostEventKind::PlatformSelectionDragStarted
            | HostEventKind::PlatformSelectionDragEnded
            | HostEventKind::KeyboardCaretFloatStarted
            | HostEventKind::KeyboardCaretFloatEnded
            | HostEventKind::TextInputEnded
            | HostEventKind::PlatformPasteControlPressed
            | HostEventKind::MenuBarItemChosen { .. }
    )
}

pub(super) const fn is_about_the_host(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Started(_) | HostEventKind::StateChanged(_)
    )
}

pub(super) const fn is_pointer_or_scroll(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Pointer(_) | HostEventKind::Scroll(_) | HostEventKind::ScrollerMoved { .. }
    )
}

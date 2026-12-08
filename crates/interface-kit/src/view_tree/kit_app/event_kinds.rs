use host_contract::{HostEvent, HostEventKind, KeyState};

pub(super) const fn is_scroll(event: &HostEvent) -> bool {
    matches!(event.kind, HostEventKind::Scroll(_))
}

pub(super) const fn is_key_press(event: &HostEvent) -> bool {
    matches!(&event.kind, HostEventKind::Key(key) if matches!(key.state, KeyState::Pressed))
}

pub(super) const fn is_about_the_host(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Started(_) | HostEventKind::StateChanged(_)
    )
}

pub(super) const fn is_about_the_app(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Started(_) | HostEventKind::StateChanged(_) | HostEventKind::Wake
    )
}

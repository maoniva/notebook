use std::time::Duration;

use winit::error::EventLoopError;
use winit::event_loop::EventLoop;
use winit::platform::macos::EventLoopBuilderExtMacOS;

use host_contract::{
    Appearance, HostAbilities, KeyConventions, PointerKind, Preferences, Scrolling,
};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostMomentum,
    key_conventions: KeyConventions::CommandKey,
};

pub const fn preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
    }
}

/// The event loop, which leaves the app in the background when it is launched while another app is active, as
/// macOS asks of apps since activation became cooperative. Launched from the Finder or the Dock, the system
/// activates it.
pub fn event_loop() -> Result<EventLoop, EventLoopError> {
    EventLoop::builder()
        .with_activate_ignoring_other_apps(false)
        .build()
}

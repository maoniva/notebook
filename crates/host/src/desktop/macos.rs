use winit::error::EventLoopError;
use winit::event_loop::EventLoop;
use winit::platform::macos::EventLoopBuilderExtMacOS;

use host_contract::{HostAbilities, KeyConventions, PointerKind, Scrolling};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostMomentum,
    key_conventions: KeyConventions::CommandKey,
};

/// The event loop, which leaves the app in the background when it is launched while another app is active, as
/// macOS asks of apps since activation became cooperative, so that launching it from a script or an agent never
/// takes the keyboard's focus. Whether the system activates it when it is launched from the Finder or the Dock
/// has not been checked.
pub fn event_loop() -> Result<EventLoop, EventLoopError> {
    EventLoop::builder()
        .with_activate_ignoring_other_apps(false)
        .build()
}

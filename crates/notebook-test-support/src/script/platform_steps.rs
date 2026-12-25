use geometry::Scale;
use host_contract::{App, Appearance, EventOutcome, PasteControl, TimeZoneOffsets};
use host_test::TestHost;
use notebook_app::NotebookApp;

/// Presses the platform's paste control the last frame's slot for it laid, whole or partly clipped, which comes to the app as the
/// platform's paste command, as on the iOS host.
///
/// # Errors
///
/// Returns why there is no such control to press.
pub fn press_platform_paste_control(
    host: &mut TestHost<NotebookApp>,
) -> Result<EventOutcome, String> {
    if host.state().abilities.paste_control != PasteControl::Platform {
        return Err("this host lays no paste control of the platform's".to_owned());
    }
    match host.last_paste_control_slot() {
        None => {
            return Err(
                "expected the last frame to hold a slot for the platform's paste control, but it holds none"
                    .to_owned(),
            );
        }
        Some(control) if !control.takes_presses => {
            return Err(
                "the last frame's slot for the platform's paste control takes no presses, as while the toolbar fades out"
                    .to_owned(),
            );
        }
        Some(_) => {}
    }
    Ok(host.send_platform_paste_control_press())
}

/// Changes the platform's appearance, as the person does in the platform's settings.
pub fn change_appearance(host: &mut TestHost<NotebookApp>, appearance: Appearance) -> EventOutcome {
    let mut state = host.state().clone();
    state.preferences.appearance = appearance;
    host.set_state(state)
}

/// Changes the scale of the screen the app area is on, as when the window moves to another screen.
pub fn change_screen_scale<A: App>(host: &mut TestHost<A>, scale: Scale) -> EventOutcome {
    let mut state = host.state().clone();
    state.area.scale = scale;
    host.set_state(state)
}

/// Changes the platform's time zone to the one `time_zone` gives, as when the person travels or sets another.
pub fn change_time_zone(
    host: &mut TestHost<NotebookApp>,
    time_zone: &TimeZoneOffsets,
) -> EventOutcome {
    let mut state = host.state().clone();
    state.preferences.time_zone = time_zone.clone();
    host.set_state(state)
}

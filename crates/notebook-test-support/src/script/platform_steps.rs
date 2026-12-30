use host_contract::{Appearance, EventOutcome, TimeZoneOffsets};
use host_test::TestHost;
use notebook_app::NotebookApp;

/// Changes the platform's appearance, as the person does in the platform's settings.
pub fn change_appearance(host: &mut TestHost<NotebookApp>, appearance: Appearance) -> EventOutcome {
    let mut state = host.state().clone();
    state.preferences.appearance = appearance;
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

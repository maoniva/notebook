use host_contract::{Appearance, EventOutcome, PasteControl, TextCommand};
use host_test::TestHost;
use notebook_app::NotebookApp;

/// Presses the platform's paste control the last frame named, whole or partly clipped, which comes to the app as the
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
    match host.last_frame().and_then(|frame| frame.paste_control) {
        None => {
            return Err(
                "expected the last frame to name the platform's paste control, but it names none"
                    .to_owned(),
            );
        }
        Some(control) if !control.takes_presses => {
            return Err(
                "the last frame names the platform's paste control taking no presses, as while the toolbar fades out"
                    .to_owned(),
            );
        }
        Some(_) => {}
    }
    Ok(host.send_text_command(TextCommand::Paste))
}

/// Changes the platform's appearance, as the person does in the platform's settings.
pub fn change_appearance(host: &mut TestHost<NotebookApp>, appearance: Appearance) -> EventOutcome {
    let mut state = host.state();
    state.preferences.appearance = appearance;
    host.set_state(state)
}

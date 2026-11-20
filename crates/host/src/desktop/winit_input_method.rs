use host_contract::{Capitalize, InputContentType};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::Ime;
use winit::window::{
    ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData,
    ImeSurroundingText, Window,
};

use super::window_host::{InputMethodEvent, InputMethodRequest, InputMethodState};
use crate::frame_log::FrameLog;

pub fn input_method_event(ime: &Ime) -> InputMethodEvent {
    match ime {
        Ime::Enabled => InputMethodEvent::Enabled,
        Ime::Preedit(text, selection) => InputMethodEvent::Preedit {
            text: text.clone(),
            selection: *selection,
        },
        Ime::Commit(text) => InputMethodEvent::Commit(text.clone()),
        Ime::DeleteSurrounding {
            before_bytes,
            after_bytes,
        } => InputMethodEvent::DeleteSurrounding {
            before_bytes: *before_bytes,
            after_bytes: *after_bytes,
        },
        Ime::Disabled => InputMethodEvent::Disabled,
    }
}

/// Passes `request` on to the window's input method, writing what it was told to `frame_log`.
pub fn tell_input_method(
    window: &dyn Window,
    request: InputMethodRequest,
    frame_log: Option<&FrameLog>,
) {
    if let Some(frame_log) = frame_log {
        frame_log.write_line(&told_line(&request));
    }
    let request = match request {
        InputMethodRequest::Enable(state) => {
            let capabilities = ImeCapabilities::new()
                .with_hint_and_purpose()
                .with_cursor_area()
                .with_surrounding_text();
            let Some(enable) = ImeEnableRequest::new(capabilities, request_data(&state)) else {
                note_refused(frame_log, "the enable request was not made");
                return;
            };
            ImeRequest::Enable(enable)
        }
        InputMethodRequest::Update(state) => ImeRequest::Update(request_data(&state)),
        InputMethodRequest::Disable => ImeRequest::Disable,
    };
    if let Err(why) = window.request_ime_update(request) {
        note_refused(frame_log, &format!("{why:?}"));
    }
}

fn note_refused(frame_log: Option<&FrameLog>, why: &str) {
    if let Some(frame_log) = frame_log {
        frame_log.write_line(&format!("input method request refused: {why}"));
    }
}

fn told_line(request: &InputMethodRequest) -> String {
    let (said, state) = match request {
        InputMethodRequest::Enable(state) => ("enabled", state),
        InputMethodRequest::Update(state) => ("updated", state),
        InputMethodRequest::Disable => return "input method disabled".to_owned(),
    };
    let surrounding = &state.surrounding_text;
    let caret = state.caret_area;
    format!(
        "input method {said}: surrounding text {:?}, cursor {}, anchor {}, caret area {} {}, {} by {}",
        surrounding.text,
        surrounding.cursor,
        surrounding.anchor,
        caret.origin.x,
        caret.origin.y,
        caret.size.width,
        caret.size.height
    )
}

fn request_data(state: &InputMethodState) -> ImeRequestData {
    let caret = state.caret_area;
    let mut data = ImeRequestData::default()
        .with_hint_and_purpose(hint(state.content_type), ImePurpose::Normal)
        .with_cursor_area(
            LogicalPosition::new(f64::from(caret.origin.x), f64::from(caret.origin.y)).into(),
            LogicalSize::new(f64::from(caret.size.width), f64::from(caret.size.height)).into(),
        );
    let surrounding = &state.surrounding_text;
    if let Ok(text) = ImeSurroundingText::new(
        surrounding.text.clone(),
        surrounding.cursor,
        surrounding.anchor,
    ) {
        data = data.with_surrounding_text(text);
    }
    data
}

fn hint(content_type: InputContentType) -> ImeHint {
    [
        (content_type.multiline, ImeHint::MULTILINE),
        (content_type.spellcheck, ImeHint::SPELLCHECK),
        (content_type.autocorrect, ImeHint::COMPLETION),
        (
            content_type.capitalize != Capitalize::None,
            ImeHint::AUTO_CAPITALIZATION,
        ),
    ]
    .into_iter()
    .filter(|(wanted, _)| *wanted)
    .fold(ImeHint::NONE, |hint, (_, flag)| hint | flag)
}

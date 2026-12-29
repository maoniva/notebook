use host_contract::{App, EventOutcome, HostEventKind};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// Tells the app the person pressed the platform's own paste control.
    pub fn send_platform_paste_control_press(&mut self) -> EventOutcome {
        self.deliver(HostEventKind::PlatformPasteControlPressed)
    }

    /// Tells the app the keyboard began floating the caret (`true`), as the person holds its space bar and drags, or
    /// that the finger lifted.
    pub fn send_keyboard_caret_float(&mut self, started: bool) -> EventOutcome {
        self.deliver(if started {
            HostEventKind::KeyboardCaretFloatStarted
        } else {
            HostEventKind::KeyboardCaretFloatEnded
        })
    }

    /// Tells the app the platform ended the text input it started, as when the person dismisses the on-screen keyboard.
    pub fn send_text_input_ended(&mut self) -> EventOutcome {
        self.deliver(HostEventKind::TextInputEnded)
    }
}

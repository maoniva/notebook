/// What an input method sends, in UTF-8 bytes, as winit reports it on Linux. The macOS host takes none yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMethodEvent {
    /// The input method is ready for the window, which winit says twice.
    Enabled,
    /// Composing text at the caret, with the selection within it, or `None` to hide the caret; empty text clears
    /// it.
    Preedit {
        /// The composing text.
        text: String,
        /// The selection within the composing text, as its start and end.
        selection: Option<(usize, usize)>,
    },
    /// Text to put over the composing text, or over the selection when there is none.
    Commit(String),
    /// Text to delete before and after the selection, measured from its ends in the text without the composing text.
    DeleteSurrounding {
        /// Bytes before the selection.
        before_bytes: usize,
        /// Bytes after the selection.
        after_bytes: usize,
    },
    /// The input method let go of the window.
    Disabled,
}

/// A movement of a wheel or of fingers on a touchpad, as the platform reports it: a positive `y` moves the content
/// down, which shows what lies above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// Lines, from a wheel that clicks.
    Lines {
        /// Lines to the right.
        x: f32,
        /// Lines down.
        y: f32,
    },
    /// Device pixels, from a touchpad or a smooth wheel.
    DevicePixels {
        /// Device pixels to the right.
        x: f64,
        /// Device pixels down.
        y: f64,
    },
}


use std::ffi::OsString;

use host_driving::scroll_trace::{
    FrameLayerDrawing, ScrollTraceError, ScrollTraceOptions, WindowOptions,
    trace_scrolling_measuring_layers,
};
use notebook_app::{FrameLayerSwitches, NotebookApp};
use notebook_test_support::{FrameWatch, WatchedApp};

/// The switches of frame layers a trace of the app was given.
#[derive(Clone, Copy, Default)]
pub struct TraceLayerSwitches(FrameLayerSwitches);

impl TraceLayerSwitches {
    /// The arguments without the switches, and the switches, where the arguments ask for a trace of the app.
    pub fn taken_from_arguments(arguments: Vec<OsString>) -> Result<(Vec<OsString>, Self), String> {
        let word = |place: usize| arguments.get(place).and_then(|word| word.to_str());
        if (word(0), word(2)) != (Some("trace"), Some("app")) {
            return Ok((arguments, Self::default()));
        }
        let (arguments, switches) = FrameLayerSwitches::taken_from_arguments(arguments)?;
        Ok((arguments, Self(switches)))
    }
}

/// `app` with the kinds of layer off that the switches name.
pub fn with_layers_of(app: NotebookApp, switches: TraceLayerSwitches) -> NotebookApp {
    app.with_layers_off(switches.0.layers_off)
}

/// Records a scroll trace of `app`, drawn as the switches say.
pub fn trace_drawn_as<Watch: FrameWatch + 'static>(
    TraceLayerSwitches(switches): TraceLayerSwitches,
    app: WatchedApp<Watch>,
    window: WindowOptions,
    options: ScrollTraceOptions,
) -> Result<(), ScrollTraceError> {
    let drawing = FrameLayerDrawing::of_switches(switches.straight_through, switches.band_length);
    trace_scrolling_measuring_layers(app, window, options, drawing)
}

use host_driving::scroll_trace::{
    ScrollTraceError, ScrollTraceOptions, WindowOptions, trace_scrolling,
};
use notebook_app::NotebookApp;
use notebook_test_support::{FrameWatch, WatchedApp};

/// The switches of frame layers in a build without the feature `layer-switches`, which takes none.
#[derive(Clone, Copy)]
pub struct TraceLayerSwitches;

/// `app` as it is.
pub const fn with_layers_of(app: NotebookApp, _switches: TraceLayerSwitches) -> NotebookApp {
    app
}

/// Records a scroll trace of `app`, drawn as the program people run draws it.
pub fn trace_drawn_as<Watch: FrameWatch + 'static>(
    _switches: TraceLayerSwitches,
    app: WatchedApp<Watch>,
    window: WindowOptions,
    options: ScrollTraceOptions,
) -> Result<(), ScrollTraceError> {
    trace_scrolling(app, window, options)
}

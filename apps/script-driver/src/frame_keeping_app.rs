use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, HostTime,
    TextInputDocument, ThreadWaker, WindowPlace,
};
use notebook_app::NotebookApp;

/// The app a driven window runs, keeping the last frame it drew so that a script reads the display list the host was
/// given, as on the test host.
pub struct FrameKeepingApp {
    app: NotebookApp,
    last_frame: Option<Frame>,
}

impl FrameKeepingApp {
    /// Runs `app`, keeping each frame it draws.
    pub const fn new(app: NotebookApp) -> Self {
        Self {
            app,
            last_frame: None,
        }
    }

    /// The app.
    pub const fn app(&self) -> &NotebookApp {
        &self.app
    }

    /// The last frame the app drew, if any.
    pub const fn last_frame(&self) -> Option<&Frame> {
        self.last_frame.as_ref()
    }
}

impl App for FrameKeepingApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.app.handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let frame = self.app.draw_frame(request);
        self.last_frame = Some(frame.clone());
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.app.text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.app.text_input_at(now)
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.app.hit_kind(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.app.drain_requests(requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.app.window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.app.wake_from_threads_with(waker);
    }
}

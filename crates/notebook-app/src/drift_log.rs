use std::fmt;
use std::io::Write;

use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, HostTime,
    TextInputDocument, ThreadWaker, WindowPlace,
};

use crate::{DrawnPlaces, Drift, NotebookApp};

/// A [`NotebookApp`] that writes how far a block drifted in each frame it draws.
///
/// For each frame after its first, it writes how far the block that drifted most moved on screen by other than the
/// scroll since the frame before: a line `frame drift: pixels=<n>`, 0 when none drifted. For every frame it writes
/// how much of the viewport's height it drew as paper in place of blocks not laid out yet: a line
/// `frame paper in place of blocks: pixels=<n>`. Each frame whose sync status line says other words than the frame
/// before writes them too, as `sync status: <words>`, so a run shows how far sync got.
///
/// A host runs it as it runs the app. It changes nothing the app does, so a program can write the lines beside the
/// host's frame log to measure drift in the real program.
pub struct DriftLog {
    app: NotebookApp,
    destination: Box<dyn Write>,
    last_places: Option<DrawnPlaces>,
    last_sync_status_line: Option<&'static str>,
}

impl fmt::Debug for DriftLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DriftLog")
            .field("app", &self.app)
            .field("last_places", &self.last_places)
            .finish_non_exhaustive()
    }
}

impl DriftLog {
    /// Runs `app`, writing a line to `destination` for each frame it draws.
    #[must_use]
    pub fn new(app: NotebookApp, destination: Box<dyn Write>) -> Self {
        Self {
            app,
            destination,
            last_places: None,
            last_sync_status_line: None,
        }
    }

    /// The app it runs, to read.
    #[must_use]
    pub const fn app(&self) -> &NotebookApp {
        &self.app
    }
}

impl App for DriftLog {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.app.handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let frame = self.app.draw_frame(request);
        let places = DrawnPlaces::of(&self.app);
        if let Some(before) = &self.last_places {
            let pixels = places
                .drift_since(before)
                .iter()
                .map(Drift::pixels)
                .max()
                .unwrap_or(0);
            writeln!(self.destination, "frame drift: pixels={pixels}").unwrap_or_default();
        }
        writeln!(
            self.destination,
            "frame paper in place of blocks: pixels={}",
            self.app.drawn_paper_in_place_of_blocks()
        )
        .unwrap_or_default();
        self.last_places = Some(places);
        let sync_status_line = self.app.sync_status_line();
        if sync_status_line != self.last_sync_status_line {
            if let Some(words) = sync_status_line {
                writeln!(self.destination, "sync status: {words}").unwrap_or_default();
            }
            self.last_sync_status_line = sync_status_line;
        }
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

use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, TextInputDocument,
    WindowPlace,
};
use notebook_app::{DrawnPlaces, NotebookApp};

/// The app, writing beside the host's frame log, for each frame it draws, how far the block that drifted most
/// moved on screen by other than the scroll since the frame before: `frame drift: pixels=<n>`.
pub struct DriftLog {
    app: NotebookApp,
    last_places: Option<DrawnPlaces>,
}

impl DriftLog {
    pub const fn new(app: NotebookApp) -> Self {
        Self {
            app,
            last_places: None,
        }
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
                .map(notebook_app::Drift::pixels)
                .max()
                .unwrap_or(0);
            eprintln!("frame drift: pixels={pixels}");
        }
        self.last_places = Some(places);
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.app.text_input()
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
}

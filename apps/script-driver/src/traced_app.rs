use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, TextInputDocument,
    ThreadWaker, WindowPlace,
};
use host_driving::scroll_trace::{FrameContents, note_frame_contents};
use notebook_app::{DriftLog, NotebookApp};

/// The app a scroll trace runs, with or without the drift log beside the frame log.
pub enum TracedNotebook {
    /// The app alone.
    Plain(NotebookApp),
    /// The app writing its drift and paper to the frame log.
    Logged(DriftLog),
}

/// An app that reports to the scroll trace what each frame it draws showed: how many blocks, how far past an end,
/// and whether it was the last frame kept.
pub struct TracedApp {
    traced: TracedNotebook,
}

impl TracedApp {
    /// Runs `traced`, reporting each frame it draws.
    pub const fn new(traced: TracedNotebook) -> Self {
        Self { traced }
    }

    const fn notebook_app(&self) -> &NotebookApp {
        match &self.traced {
            TracedNotebook::Plain(app) => app,
            TracedNotebook::Logged(logged) => logged.app(),
        }
    }

    fn app_mut(&mut self) -> &mut dyn App {
        match &mut self.traced {
            TracedNotebook::Plain(app) => app,
            TracedNotebook::Logged(logged) => logged,
        }
    }
}

impl App for TracedApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.app_mut().handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let frame = self.app_mut().draw_frame(request);
        let app = self.notebook_app();
        note_frame_contents(FrameContents {
            drawn_items: u32::try_from(app.drawn_blocks().len()).unwrap_or(u32::MAX),
            bounce: app.drawn_bounce(),
            kept: app.drawn_frame_kept(),
        });
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.app_mut().text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        match &self.traced {
            TracedNotebook::Plain(app) => app.hit_kind(point),
            TracedNotebook::Logged(logged) => logged.hit_kind(point),
        }
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.app_mut().drain_requests(requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.app_mut().window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.app_mut().wake_from_threads_with(waker);
    }
}

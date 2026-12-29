use std::fmt::{self, Write as _};
use std::io::Write;

use geometry::{Point, Rect};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HeldRow, HeldRowId, HitKind, HostEvent, HostRequest,
    HostTime, TextInputDocument, ThreadWaker, WindowPlace,
};
use interface_kit::DescribesControls;
use notebook_sync_contract::SyncStatus;
use notebook_view::{DrawnPlaces, Drift};

use crate::NotebookApp;

/// A [`NotebookApp`] that writes how far a block drifted in each frame it draws.
///
/// For each frame after its first, it writes how far the block that drifted most moved on screen by other than the
/// scroll since the frame before: a line `frame drift: pixels=<n>`, 0 when none drifted. For every frame it writes
/// how much of the viewport's height it drew as paper in place of blocks not laid out yet: a line
/// `frame paper in place of blocks: pixels=<n>`. Each frame drawn at another viewport offset than the frame before,
/// the first among them, writes it: a line `viewport offset: pixels=<n>`. Each frame after the engine told another
/// sync status than the frame before writes it too, as `sync status: <status>` by its [`sync_status_name`], such as
/// `up to date`, so a run shows how far sync got. Each frame that draws the
/// list item a list drag lifted at another place than the frame before writes `lifted item drawn at <x> <y>`, the top
/// left corner of its first block in whole pixels of the app area, and the first frame after with none writes
/// `no lifted item`, so a run of the real program sees where a lifted item is drawn, as a script does.
///
/// Logging controls too ([`Self::logging_controls`]), after each frame that placed, added or removed a control it
/// writes a line `controls:`, then a line for each control as the app describes it, in the order drawn:
/// `control <role> "<label>" at <x> <y> <width> by <height>`, in whole pixels of the app area.
///
/// A host runs it as it runs the app. It changes nothing the app does, so a program can write the lines beside the
/// host's frame log to measure drift in the real program, and a run of the real program can find a control by its
/// role and label, as a script does.
pub struct DriftLog {
    app: NotebookApp,
    destination: Box<dyn Write>,
    last_places: Option<DrawnPlaces>,
    last_viewport_offset: Option<u64>,
    last_sync_status: Option<SyncStatus>,
    last_lifted_item: Option<Point>,
    last_controls: Option<String>,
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
            last_viewport_offset: None,
            last_sync_status: None,
            last_lifted_item: None,
            last_controls: None,
        }
    }

    /// It also writes the controls' places after each frame that changed them.
    #[must_use]
    pub fn logging_controls(mut self) -> Self {
        self.last_controls = Some(String::new());
        self
    }

    fn write_controls(&mut self) {
        let Some(last_controls) = self.last_controls.as_mut() else {
            return;
        };
        let mut controls = String::from("controls:\n");
        for control in self.app.control_descriptions().as_slice() {
            let rect = control.rect;
            let _ = writeln!(
                controls,
                "control {:?} {:?} at {} {} {} by {}",
                control.role,
                control.label,
                rect.origin.x.round(),
                rect.origin.y.round(),
                rect.size.width.round(),
                rect.size.height.round()
            );
        }
        if *last_controls != controls {
            self.destination
                .write_all(controls.as_bytes())
                .unwrap_or_default();
            *last_controls = controls;
        }
    }

    fn write_viewport_offset(&mut self) {
        let viewport_offset = self.app.drawn_viewport_offset();
        if self.last_viewport_offset == Some(viewport_offset) {
            return;
        }
        writeln!(
            self.destination,
            "viewport offset: pixels={viewport_offset}"
        )
        .unwrap_or_default();
        self.last_viewport_offset = Some(viewport_offset);
    }

    fn write_lifted_item(&mut self) {
        let lifted_item = self
            .app
            .lifted_item_drawn_at()
            .map(|at| Point::new(at.x.round(), at.y.round()));
        if lifted_item == self.last_lifted_item {
            return;
        }
        match lifted_item {
            Some(at) => writeln!(self.destination, "lifted item drawn at {} {}", at.x, at.y),
            None => writeln!(self.destination, "no lifted item"),
        }
        .unwrap_or_default();
        self.last_lifted_item = lifted_item;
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
        let places = DrawnPlaces::of(
            &self.app.drawn_blocks(),
            self.app.viewport_offset().unwrap_or(0),
            self.app.drawn_scrolled_distance(),
        );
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
        self.write_viewport_offset();
        let sync_status = self.app.sync_status();
        if sync_status != self.last_sync_status {
            if let Some(status) = sync_status {
                writeln!(
                    self.destination,
                    "sync status: {}",
                    sync_status_name(status)
                )
                .unwrap_or_default();
            }
            self.last_sync_status = sync_status;
        }
        self.write_lifted_item();
        self.write_controls();
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.app.text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.app.text_input_at(now)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.app.takes_keys_before_text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.app.hit_kind(point)
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        self.app.is_bare_paper(point)
    }

    fn held_row(&self) -> Option<HeldRow> {
        self.app.held_row()
    }

    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> {
        self.app.place_of_row(row)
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

    fn warm_up_display_list(&mut self, number: usize) -> Option<drawing::DisplayList> {
        self.app.warm_up_display_list(number)
    }
}

/// The name the frame log and the scripts give `status`, such as `up to date` or `some unreadable`.
#[must_use]
pub const fn sync_status_name(status: SyncStatus) -> &'static str {
    match status {
        SyncStatus::UpToDate => "up to date",
        SyncStatus::Syncing => "syncing",
        SyncStatus::Offline => "offline",
        SyncStatus::Unavailable => "unavailable",
        SyncStatus::SomeUnreadable => "some unreadable",
        SyncStatus::NewerFormat => "newer format",
    }
}

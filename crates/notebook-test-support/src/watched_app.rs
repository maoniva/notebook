use geometry::{Point, Rect};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HeldRow, HeldRowId, HeldRows, HitKind, HostAbilities,
    HostEvent, HostEventKind, HostRequest, HostState, HostTime, Menus, ScrollerName,
    TextInputDocument, ThreadWaker, WindowPlace,
};
use notebook_app::{DriftLog, NotebookApp};

/// The app a real window runs for a script or a scroll trace, with or without the drift log beside the frame log.
#[derive(Debug)]
pub enum WatchedNotebook {
    /// The app alone.
    Plain(NotebookApp),
    /// The app writing its drift and paper to the frame log.
    Logged(DriftLog),
}

impl WatchedNotebook {
    const fn app(&self) -> &NotebookApp {
        match self {
            Self::Plain(app) => app,
            Self::Logged(logged) => logged.app(),
        }
    }
}

/// What a [`WatchedApp`] is told of each frame its app draws.
pub trait FrameWatch {
    /// `app` has just drawn `frame`.
    fn frame_drawn(&mut self, app: &NotebookApp, frame: &Frame);
}

/// The app a real window runs, telling its watch of each frame drawn and otherwise passing everything to the app.
#[derive(Debug)]
pub struct WatchedApp<W> {
    notebook: WatchedNotebook,
    watch: W,
    draws_its_menus: bool,
}

impl<W: FrameWatch> WatchedApp<W> {
    /// Runs `notebook`, telling `watch` of each frame it draws.
    pub const fn new(notebook: WatchedNotebook, watch: W) -> Self {
        Self {
            notebook,
            watch,
            draws_its_menus: false,
        }
    }

    /// Has the kit draw the app's menus also where the platform shows its own, to measure the two side by side on one
    /// host: the app is told of a host with every ability of the real one but that.
    #[must_use]
    pub const fn drawing_its_menus(mut self) -> Self {
        self.draws_its_menus = true;
        self
    }

    /// The app.
    pub const fn app(&self) -> &NotebookApp {
        self.notebook.app()
    }

    /// The watch.
    pub const fn watch(&self) -> &W {
        &self.watch
    }

    const fn running(&self) -> &dyn App {
        match &self.notebook {
            WatchedNotebook::Plain(app) => app,
            WatchedNotebook::Logged(logged) => logged,
        }
    }

    fn running_mut(&mut self) -> &mut dyn App {
        match &mut self.notebook {
            WatchedNotebook::Plain(app) => app,
            WatchedNotebook::Logged(logged) => logged,
        }
    }
}

impl<W: FrameWatch> App for WatchedApp<W> {
    fn handle_event(&mut self, mut event: HostEvent) -> EventOutcome {
        if self.draws_its_menus
            && let HostEventKind::Started(state) | HostEventKind::StateChanged(state) =
                &mut event.kind
        {
            state.abilities.menus = Menus::Drawn;
            state.abilities.held_rows = HeldRows::TimedByApp;
        }
        self.running_mut().handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let frame = self.running_mut().draw_frame(request);
        self.watch.frame_drawn(self.notebook.app(), &frame);
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.running_mut().text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.running_mut().text_input_at(now)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.running().takes_keys_before_text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.running().hit_kind(point)
    }

    fn leaves_finger_to_platform_view(&self, point: Point) -> bool {
        self.running().leaves_finger_to_platform_view(point)
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        self.running().is_bare_paper(point)
    }

    fn held_row(&self) -> Option<HeldRow> {
        self.running().held_row()
    }

    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> {
        self.running().place_of_row(row)
    }

    fn scroller_may_take_finger(&self, point: Point, scroller: ScrollerName) -> bool {
        self.running().scroller_may_take_finger(point, scroller)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.running_mut().drain_requests(requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.running_mut().window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.running_mut().wake_from_threads_with(waker);
    }

    fn warm_up_display_list(&mut self, number: usize) -> Option<drawing::DisplayList> {
        self.running_mut().warm_up_display_list(number)
    }
}

/// A [`FrameWatch`] that keeps the last frame drawn, so that a script reads the display list a real host was given,
/// as on the test host.
#[derive(Debug, Default)]
pub struct LastFrameKept {
    last_frame: Option<Frame>,
}

impl LastFrameKept {
    /// The last frame the app drew, if any.
    #[must_use]
    pub const fn last_frame(&self) -> Option<&Frame> {
        self.last_frame.as_ref()
    }
}

impl FrameWatch for LastFrameKept {
    fn frame_drawn(&mut self, _app: &NotebookApp, frame: &Frame) {
        self.last_frame = Some(frame.clone());
    }
}

/// Why a script does not run in a driven window with `abilities`, or `None` when it does.
///
/// The script's scene opens a host in `state`, written `host_words` in the script, and `test_host_step` is the first
/// step it takes that only the test host can, if any. The scene's checker of spelling is no reason, since the script
/// plays the checker and the window tells the app of the one the scene names.
#[must_use]
pub fn why_a_driven_window_does_not_run(
    state: &HostState,
    abilities: HostAbilities,
    host_words: &str,
    test_host_step: Option<&str>,
) -> Option<String> {
    let with_the_scene_s_checker = HostAbilities {
        spell_checker: state.abilities.spell_checker,
        ..abilities
    };
    if state.abilities != with_the_scene_s_checker {
        return Some(format!(
            "the script runs under the host abilities of {host_words}, which this host does not have"
        ));
    }
    if state.preferences.reduce_motion {
        return Some(
            "the script's scene asks for reduced motion, which this host's preferences do not set"
                .to_owned(),
        );
    }
    if state.preferences.time_zone != host_contract::TimeZoneOffsets::utc() {
        return Some(
            "the script's scene names a time zone other than UTC, which this host's preferences do not set"
                .to_owned(),
        );
    }
    if state.gesture_values != host_contract::GestureValues::LEFT_TO_THE_KIT {
        return Some(
            "the script's scene names a gesture value, which this host's platform does not give"
                .to_owned(),
        );
    }
    test_host_step
        .map(|step| format!("the script's step \"{step}\" is one only the test host can take"))
}

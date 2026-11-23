use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, InputContentType, Key, KeyEvent, KeyState, Lifecycle, PointerEvent,
    RequestId, ScrollEvent, Scroller, Scrolling, ServiceRequest, ServiceResult, TextCommand,
    TextInputRequest, ThreadWaker, WindowPlace,
};
use host_shared::{PlatformKeyStore, PlatformServices, service_result};

use crate::TestKeyStore;

mod menu_bar;
mod scrollers;
mod window_sizing;

pub use scrollers::PLATFORM_WHEEL_LINE;
pub use window_sizing::WindowGrowthAsked;
use window_sizing::WindowSizing;

const WAKES_AT_ONE_TIME_LIMIT: usize = 100;
const THREAD_WAKES_IN_A_ROW_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowState {
    Open,
    CloseRequested,
    Closed,
}

/// A host with no window, which a test feeds input and reads frames and requests from.
///
/// It sends [`HostEventKind::Started`] at time zero when it is made, and takes the app's requests after every call
/// it makes to the app.
#[derive(Debug)]
pub struct TestHost<A: App> {
    pub(crate) app: A,
    time: HostTime,
    state: HostState,
    requests: Vec<HostRequest>,
    frame_wanted: bool,
    wake_at: Option<HostTime>,
    last_frame: Option<Frame>,
    pressed_keys: HashSet<Key>,
    pub(crate) text_input_content_type: Option<InputContentType>,
    pub(crate) changing_document: bool,
    end_composing_wanted: bool,
    used_request_ids: HashSet<RequestId>,
    unanswered_request_ids: Vec<RequestId>,
    window: WindowState,
    scrollers: Vec<Scroller>,
    window_place_at_open: Option<WindowPlace>,
    woken_by_thread: Arc<AtomicBool>,
    edit_menus_shown: usize,
    key_store: Option<TestKeyStore>,
    key_store_requests: Vec<(RequestId, ServiceRequest)>,
    window_size: WindowSizing,
    menu_bar: Vec<host_contract::MenuBarMenu>,
    fingers_passed_on: Option<bool>,
    fingers_at: Point,
}

impl<A: App> TestHost<A> {
    /// Asks `app` where to open its window, as a desktop host does before it makes the window, and starts it with
    /// `state`, at time zero.
    pub fn new(mut app: A, state: HostState) -> Self {
        let window_place_at_open = app.window_place_at_open();
        let woken_by_thread = Arc::new(AtomicBool::new(false));
        let woken = Arc::clone(&woken_by_thread);
        app.wake_from_threads_with(ThreadWaker::new(move || {
            woken.store(true, Ordering::SeqCst);
        }));
        let mut host = Self {
            app,
            time: HostTime(Duration::ZERO),
            state,
            requests: Vec::new(),
            frame_wanted: false,
            wake_at: None,
            last_frame: None,
            pressed_keys: HashSet::new(),
            text_input_content_type: None,
            changing_document: false,
            end_composing_wanted: false,
            used_request_ids: HashSet::new(),
            unanswered_request_ids: Vec::new(),
            window: WindowState::Open,
            scrollers: Vec::new(),
            window_place_at_open,
            woken_by_thread,
            edit_menus_shown: 0,
            key_store: None,
            key_store_requests: Vec::new(),
            window_size: WindowSizing::default(),
            menu_bar: Vec::new(),
            fingers_passed_on: None,
            fingers_at: Point::new(0.0, 0.0),
        };
        host.deliver(HostEventKind::Started(state));
        host
    }

    /// The app, to read.
    pub const fn app(&self) -> &A {
        &self.app
    }

    /// The time on the host's clock.
    pub const fn time(&self) -> HostTime {
        self.time
    }

    /// How many times the app asked to show the platform's edit menu.
    pub const fn edit_menus_shown(&self) -> usize {
        self.edit_menus_shown
    }

    /// The state last sent to the app.
    pub const fn state(&self) -> HostState {
        self.state
    }

    /// Moves the clock on by `duration`, delivering a [`HostEventKind::Wake`] at each time the app asked for on the
    /// way, the last one included.
    ///
    /// # Panics
    ///
    /// Panics if the app asks to be woken at one time again and again, which would never let the clock move.
    pub fn advance_time(&mut self, duration: Duration) {
        let target = HostTime(self.time.0 + duration);
        let mut wakes_at_one_time = 0;
        while let Some(wake_at) = self.wake_at.filter(|wake_at| *wake_at <= target) {
            self.wake_at = None;
            if wake_at > self.time {
                self.time = wake_at;
                wakes_at_one_time = 0;
            }
            wakes_at_one_time += 1;
            assert!(
                wakes_at_one_time <= WAKES_AT_ONE_TIME_LIMIT,
                "the app asked to be woken at {:?} more than {WAKES_AT_ONE_TIME_LIMIT} times",
                self.time
            );
            self.deliver(HostEventKind::Wake);
        }
        self.time = target;
    }

    /// Sends a new state, as when the window is resized or an ability changes.
    pub fn set_state(&mut self, state: HostState) -> EventOutcome {
        self.state = state;
        self.deliver(HostEventKind::StateChanged(state))
    }

    /// The least size of the window's inside the app last asked for, or `None` before it asked for one.
    pub const fn least_window_size(&self) -> Option<Size> {
        self.window_size.least
    }

    /// Every growth of the window the app asked for since the last call, in order.
    pub fn take_window_growths(&mut self) -> Vec<WindowGrowthAsked> {
        std::mem::take(&mut self.window_size.growths)
    }

    /// The widest the app area may grow to when the app asks, as the screen's width bounds a window's, or `None`
    /// for no bound. It changes nothing now: a growth or a least size is cut to it from the next.
    pub const fn set_widest_area(&mut self, widest: Option<f32>) {
        self.window_size.widest = widest;
    }

    /// What the app answered when asked where to open its window.
    pub const fn window_place_at_open(&self) -> Option<WindowPlace> {
        self.window_place_at_open
    }

    /// Sends the window's place, as a desktop host does after starting the app and whenever the window moves.
    pub fn place_window(&mut self, place: WindowPlace) -> EventOutcome {
        self.deliver(HostEventKind::WindowPlaced(place))
    }

    /// Sends a change in the app's lifecycle.
    pub fn send_lifecycle(&mut self, lifecycle: Lifecycle) -> EventOutcome {
        if lifecycle == Lifecycle::CloseRequested {
            self.window = WindowState::CloseRequested;
        }
        self.deliver(HostEventKind::Lifecycle(lifecycle))
    }

    /// Sends the window gaining or losing the keyboard's focus.
    pub fn set_window_focus(&mut self, focused: bool) -> EventOutcome {
        self.deliver(HostEventKind::WindowFocus(focused))
    }

    /// Sends a pointer event.
    pub fn send_pointer(&mut self, pointer: PointerEvent) -> EventOutcome {
        self.deliver(HostEventKind::Pointer(pointer))
    }

    /// Sends a key going down or up, or drops a release whose press was never sent and gives `None`.
    ///
    /// A pressed key the app ignores, with text, is typed through the text input document over the selection when
    /// text input is started, as on a real host, and dropped otherwise.
    pub fn send_key(&mut self, key: KeyEvent) -> Option<EventOutcome> {
        let pressed = key.state == KeyState::Pressed;
        if pressed {
            self.pressed_keys.insert(key.key.clone());
        } else if !self.pressed_keys.remove(&key.key) {
            return None;
        }
        let typed_text = key.text.clone().filter(|_| pressed);
        let outcome = self.deliver(HostEventKind::Key(key));
        if let Some(text) = typed_text
            && outcome == EventOutcome::Ignored
            && self.text_input_content_type.is_some()
        {
            self.type_over_selection(&text);
        }
        Some(outcome)
    }

    /// Sends scrolling input.
    ///
    /// # Panics
    ///
    /// Panics if the host owns its scroller, since such a host sends no scrolling input.
    pub fn send_scroll(&mut self, scroll: ScrollEvent) -> EventOutcome {
        assert_ne!(
            self.state.abilities.scrolling,
            Scrolling::HostScroller,
            "a host that owns its scroller sends no scrolling input; move the scroller instead"
        );
        self.deliver(HostEventKind::Scroll(scroll))
    }

    /// Sends a named editing command from the input system.
    pub fn send_text_command(&mut self, command: TextCommand) -> EventOutcome {
        self.deliver(HostEventKind::TextCommand(command))
    }

    /// Tells the app the person pressed the platform's own paste control.
    pub fn send_platform_paste_control_press(&mut self) -> EventOutcome {
        self.deliver(HostEventKind::PlatformPasteControlPressed)
    }

    /// Tells the app the platform would show its own edit menu now, after a short tap that left the selection as it
    /// was when `after_tap_in_place`.
    pub fn send_edit_menu_wanted(&mut self, after_tap_in_place: bool) -> EventOutcome {
        self.deliver(HostEventKind::EditMenuWanted { after_tap_in_place })
    }

    /// Tells the app a finger began dragging the selection by a gesture of the platform's (`true`), or ended it.
    pub fn send_platform_selection_drag(&mut self, started: bool) -> EventOutcome {
        self.deliver(if started {
            HostEventKind::PlatformSelectionDragStarted
        } else {
            HostEventKind::PlatformSelectionDragEnded
        })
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

    /// The host service requests the app made that have no reply yet, oldest first.
    pub fn unanswered_services(&self) -> &[RequestId] {
        &self.unanswered_request_ids
    }

    /// Replies to a host service request.
    ///
    /// # Panics
    ///
    /// Panics if the app made no request with that id, or it was answered already.
    pub fn answer_service(&mut self, id: RequestId, result: ServiceResult) -> EventOutcome {
        let place = self
            .unanswered_request_ids
            .iter()
            .position(|unanswered| *unanswered == id)
            .unwrap_or_else(|| panic!("the app has no unanswered service request {id:?}"));
        self.unanswered_request_ids.remove(place);
        self.deliver(HostEventKind::ServiceReply { id, result })
    }

    /// Answers the app's key store requests from `key_store` when [`Self::answer_key_store_requests`] is called, in
    /// place of answering them unavailable.
    pub fn use_key_store(&mut self, key_store: TestKeyStore) {
        self.key_store = Some(key_store);
    }

    /// The key store given to [`Self::use_key_store`], if any.
    pub const fn key_store_mut(&mut self) -> Option<&mut TestKeyStore> {
        self.key_store.as_mut()
    }

    /// Takes back the key store given to [`Self::use_key_store`], as a test does to hand it to the host of a relaunch.
    pub const fn take_key_store(&mut self) -> Option<TestKeyStore> {
        self.key_store.take()
    }

    /// Answers every key store request the app made that has no reply yet, oldest first, each reply an event of its
    /// own: from the key store given to [`Self::use_key_store`], or unavailable when there is none. A request the app
    /// makes on taking a reply waits for the next call.
    pub fn answer_key_store_requests(&mut self) {
        for (id, service) in std::mem::take(&mut self.key_store_requests) {
            if !self.unanswered_request_ids.contains(&id) {
                continue;
            }
            let services = PlatformServices {
                clipboard: None,
                key_store: self
                    .key_store
                    .as_mut()
                    .map(|key_store| key_store as &mut dyn PlatformKeyStore),
            };
            let result = service_result(services, service);
            self.answer_service(id, result);
        }
    }

    /// Every request the app made since the last call, in order.
    pub fn take_requests(&mut self) -> Vec<HostRequest> {
        std::mem::take(&mut self.requests)
    }

    /// The kind of text the app last started text input for, or `None` while text input is stopped.
    pub const fn text_input_content_type(&self) -> Option<InputContentType> {
        self.text_input_content_type
    }

    /// Whether the app closed the window.
    pub const fn is_closed(&self) -> bool {
        matches!(self.window, WindowState::Closed)
    }

    /// Delivers one [`HostEventKind::WokenByThread`] if a thread woke the app since the last, as a host's main thread
    /// does when its platform wakes it. A wake made during a call to the app is delivered right after that call, so
    /// this is for wakes made outside one, such as by a thread the test let go on.
    ///
    /// # Panics
    ///
    /// Panics if the app wakes itself again in answer, over and over.
    pub fn pass_thread_wakes(&mut self) {
        self.take_app_requests();
    }

    /// What lies under a point, as a host whose platform runs its own gestures asks.
    pub fn hit_kind(&self, point: Point) -> HitKind {
        self.app.hit_kind(point)
    }

    /// The screen refreshes: draws a frame if the app asked for one since the last frame, and gives it.
    pub fn refresh(&mut self) -> Option<&Frame> {
        self.frame_wanted.then(|| self.draw_frame())
    }

    /// Draws a frame whether or not the app asked for one, as a host does when the platform needs the window's
    /// content again.
    pub fn force_frame(&mut self) -> &Frame {
        self.draw_frame()
    }

    /// The last frame drawn, if any.
    pub const fn last_frame(&self) -> Option<&Frame> {
        self.last_frame.as_ref()
    }

    fn draw_frame(&mut self) -> &Frame {
        self.frame_wanted = false;
        let frame = self.app.draw_frame(FrameRequest { time: self.time });
        self.take_app_requests();
        assert!(
            frame.size == self.state.area.size && frame.scale == self.state.area.scale,
            "the app drew a frame of {:?} at {:?}, but the app area is {:?} at {:?}",
            frame.size,
            frame.scale,
            self.state.area.size,
            self.state.area.scale
        );
        self.last_frame.insert(frame)
    }

    fn deliver(&mut self, kind: HostEventKind) -> EventOutcome {
        let outcome = self.app.handle_event(HostEvent {
            time: self.time,
            kind,
        });
        self.take_app_requests();
        outcome
    }

    pub(crate) fn take_app_requests(&mut self) {
        let mut wakes_in_a_row = 0;
        loop {
            self.take_requests_of_one_call();
            if !self.woken_by_thread.swap(false, Ordering::SeqCst) {
                return;
            }
            wakes_in_a_row += 1;
            assert!(
                wakes_in_a_row <= THREAD_WAKES_IN_A_ROW_LIMIT,
                "the app woke itself from a thread more than {THREAD_WAKES_IN_A_ROW_LIMIT} times in a row"
            );
            self.app.handle_event(HostEvent {
                time: self.time,
                kind: HostEventKind::WokenByThread,
            });
        }
    }

    fn take_requests_of_one_call(&mut self) {
        loop {
            let mut drained = Vec::new();
            self.app.drain_requests(&mut drained);
            for request in &drained {
                self.apply(request);
            }
            self.requests.append(&mut drained);
            self.check_scrollers_nest();
            if let Some(size) = self.window_size.area_to_report.take() {
                self.state.area.size = size;
                self.app.handle_event(HostEvent {
                    time: self.time,
                    kind: HostEventKind::StateChanged(self.state),
                });
                continue;
            }
            if !std::mem::take(&mut self.end_composing_wanted) {
                return;
            }
            if let Some(document) = self.app.text_input() {
                document.end_composing();
            }
        }
    }

    fn apply(&mut self, request: &HostRequest) {
        match request {
            HostRequest::Frame => self.frame_wanted = true,
            HostRequest::WakeAt(time) => self.wake_at = Some(*time),
            HostRequest::TextInput(TextInputRequest::Start { content_type, .. }) => {
                self.text_input_content_type = Some(*content_type);
            }
            HostRequest::TextInput(TextInputRequest::Stop) => self.text_input_content_type = None,
            HostRequest::TextInput(TextInputRequest::RaiseKeyboard) => assert!(
                self.text_input_content_type.is_some(),
                "the app asked to raise the keyboard while no text input was started"
            ),
            HostRequest::TextInput(TextInputRequest::EndComposing) => {
                self.end_composing_wanted = true;
            }
            HostRequest::Service { id, service } => {
                assert!(
                    self.used_request_ids.insert(*id),
                    "the app used the service request id {id:?} twice"
                );
                self.unanswered_request_ids.push(*id);
                if matches!(
                    service,
                    ServiceRequest::ReadSecrets { .. }
                        | ServiceRequest::WriteSecret { .. }
                        | ServiceRequest::DeleteSecret { .. }
                ) {
                    self.key_store_requests.push((*id, service.clone()));
                }
            }
            HostRequest::Close => {
                assert_ne!(
                    self.window,
                    WindowState::Open,
                    "the app closed the window before the host asked it to close"
                );
                self.window = WindowState::Closed;
            }
            HostRequest::SetScroller(scroller) => self.set_scroller(*scroller),
            HostRequest::RemoveScroller(name) => {
                self.scrollers.retain(|scroller| scroller.name != *name);
            }
            HostRequest::TextInput(TextInputRequest::Changed(changes)) => assert!(
                !self.changing_document,
                "the app reported a change made through the text input document back with Changed({changes:?})"
            ),
            HostRequest::PointerShape(_) => {}
            HostRequest::SetMinimumWindowSize(size) => self.keep_least_window_size(*size),
            HostRequest::GrowWindow { left, right, .. } => self.grow_window(*left, *right),
            HostRequest::SetMenuBar(menus) => self.menu_bar.clone_from(menus),
            HostRequest::ShowEditMenu => {
                assert!(
                    matches!(
                        self.state.abilities.edit_menu,
                        host_contract::EditMenu::OnRequest(_)
                    ),
                    "the app asked for the platform's edit menu of a host that has none"
                );
                self.edit_menus_shown += 1;
            }
        }
    }
}

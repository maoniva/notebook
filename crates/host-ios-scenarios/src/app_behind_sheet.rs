use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HeldRow, HeldRowId, HitKind, HostEvent, HostEventKind,
    HostRequest, HostTime, Lifecycle, RequestId, ScrollerName, SheetArea, TextInputDocument,
    TextInputRequest, ThreadWaker, WindowPlace,
};
use host_test_apps::{ControlsApp, ControlsPage, OPEN_SHEET_BUTTON, finger_tap};

/// An app with a platform sheet over it that holds the kit's sheet page's button, slider and text field, for a scenario
/// to check the sheet on its platform before a screen of the app shows one.
///
/// The sheet opens as the app starts, and again as it comes back to the screen. Everything in the sheet area is the
/// page's, and everything else the app's, but for text input, which is the page's while its field has the focus and the
/// app's again afterwards. The answer to a host service goes to the one that asked. Each action of the page, each sheet
/// area the host tells of, and each move of what the sheet scrolls, is a line on standard error that starts with
/// `sheet page`. Each keyboard the host tells of over the app area is one that starts with `app behind`.
#[derive(Debug)]
pub struct AppBehindSheet<A> {
    behind: A,
    page: ControlsApp,
    sheet_told: Option<SheetArea>,
    keyboard_told: Option<Rect>,
    sheet_scrollers: Vec<ScrollerName>,
    page_wakes_at: Option<HostTime>,
    behind_wakes_at: Option<HostTime>,
    page_takes_text: bool,
    behind_started_text: Option<TextInputRequest>,
}

impl<A: App> AppBehindSheet<A> {
    /// `behind`, with the sheet over it.
    #[must_use]
    pub fn new(behind: A) -> Self {
        Self {
            behind,
            page: ControlsApp::new(ControlsPage::Sheet),
            sheet_told: None,
            keyboard_told: None,
            sheet_scrollers: Vec::new(),
            page_wakes_at: None,
            behind_wakes_at: None,
            page_takes_text: false,
            behind_started_text: None,
        }
    }

    fn open_sheet(&mut self, time: HostTime) {
        for press in finger_tap(middle(OPEN_SHEET_BUTTON)) {
            self.page.handle_event(HostEvent {
                time,
                kind: HostEventKind::Pointer(press),
            });
        }
    }

    fn tell_both(&mut self, event: HostEvent) -> EventOutcome {
        self.page.handle_event(event.clone());
        self.behind.handle_event(event)
    }

    fn wake(&mut self, event: HostEvent) -> EventOutcome {
        if self.page_wakes_at.take_if(|at| *at <= event.time).is_some() {
            self.page.handle_event(event.clone());
        }
        if self
            .behind_wakes_at
            .take_if(|at| *at <= event.time)
            .is_some()
        {
            self.behind.handle_event(event);
        }
        EventOutcome::Handled
    }

    fn app_taking_text(&mut self) -> &mut dyn App {
        if self.page_takes_text {
            &mut self.page
        } else {
            &mut self.behind
        }
    }

    fn pass_on_text_input(
        &mut self,
        of_behind: Vec<TextInputRequest>,
        of_page: Vec<TextInputRequest>,
        requests: &mut Vec<HostRequest>,
    ) {
        for request in of_behind {
            match request {
                TextInputRequest::Start { .. } => self.behind_started_text = Some(request),
                TextInputRequest::Stop => self.behind_started_text = None,
                _ => {}
            }
            if !self.page_takes_text {
                requests.push(HostRequest::TextInput(request));
            }
        }
        let page_took_text = self.page_takes_text;
        for request in of_page {
            match request {
                TextInputRequest::Start { .. } => self.page_takes_text = true,
                TextInputRequest::Stop => self.page_takes_text = false,
                _ => {}
            }
            requests.push(HostRequest::TextInput(request));
        }
        if page_took_text && !self.page_takes_text {
            requests.extend(self.behind_started_text.map(HostRequest::TextInput));
        }
    }

    fn tell_of_page(&self) {
        for action in self.page.actions_applied() {
            eprintln!("sheet page did {action}");
        }
    }

    fn tell_of_sheet(&mut self, sheet: Option<SheetArea>) {
        if sheet != self.sheet_told {
            self.sheet_told = sheet;
            match sheet {
                Some(sheet) => eprintln!(
                    "sheet page has {} by {}, {} of them unsafe at its foot",
                    sheet.size.width, sheet.size.height, sheet.covered.bottom
                ),
                None => eprintln!("sheet page has no sheet"),
            }
        }
    }

    fn tell_of_keyboard(&mut self, keyboard: Option<Rect>) {
        if keyboard != self.keyboard_told {
            self.keyboard_told = keyboard;
            match keyboard {
                Some(keyboard) => {
                    eprintln!("app behind has a keyboard from {}", keyboard.origin.y);
                }
                None => eprintln!("app behind has no keyboard"),
            }
        }
    }
}

const MARK_OF_THE_PAGES_REQUESTS: u64 = 1 << 63;

const fn is_of_page(id: RequestId) -> bool {
    id.0 & MARK_OF_THE_PAGES_REQUESTS != 0
}

const fn is_of_text_input(kind: &HostEventKind) -> bool {
    matches!(
        kind,
        HostEventKind::Key(_)
            | HostEventKind::TextCommand(_)
            | HostEventKind::EditMenuWanted { .. }
            | HostEventKind::PlatformPasteControlPressed
            | HostEventKind::PlatformSelectionDragStarted
            | HostEventKind::PlatformSelectionDragEnded
            | HostEventKind::KeyboardCaretFloatStarted
            | HostEventKind::KeyboardCaretFloatEnded
            | HostEventKind::TextInputEnded
    )
}

const fn middle(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

impl<A: App> App for AppBehindSheet<A> {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        let time = event.time;
        match &event.kind {
            HostEventKind::Started(_) | HostEventKind::Lifecycle(Lifecycle::Foreground) => {
                let outcome = self.tell_both(event);
                if self.sheet_told.is_none() {
                    self.open_sheet(time);
                }
                outcome
            }
            HostEventKind::StateChanged(state) => {
                self.tell_of_sheet(state.sheet);
                self.tell_of_keyboard(state.area.keyboard);
                self.tell_both(event)
            }
            HostEventKind::Lifecycle(_) | HostEventKind::WindowFocus(_) => self.tell_both(event),
            HostEventKind::Wake => self.wake(event),
            HostEventKind::SheetDismissed => {
                eprintln!("sheet page was dismissed");
                self.page.handle_event(event)
            }
            HostEventKind::Pointer(pointer) if SheetArea::is_place_of(pointer.position) => {
                self.page.handle_event(event)
            }
            HostEventKind::ScrollerMoved {
                scroller,
                scroller_offset,
                motion,
            } if self.sheet_scrollers.contains(scroller) => {
                eprintln!("sheet page scrolled to {scroller_offset:.1} {motion:?}");
                self.page.handle_event(event)
            }
            HostEventKind::ServiceReply { id, result } if is_of_page(*id) => {
                let kind = HostEventKind::ServiceReply {
                    id: RequestId(id.0 & !MARK_OF_THE_PAGES_REQUESTS),
                    result: result.clone(),
                };
                self.page.handle_event(HostEvent { time, kind })
            }
            kind if self.page_takes_text && is_of_text_input(kind) => self.page.handle_event(event),
            _ => self.behind.handle_event(event),
        }
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        let sheet = self.page.draw_frame(request).sheet;
        self.tell_of_page();
        Frame {
            sheet,
            ..self.behind.draw_frame(request)
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.app_taking_text().text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.app_taking_text().text_input_at(now)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        if self.page_takes_text {
            self.page.takes_keys_before_text_input()
        } else {
            self.behind.takes_keys_before_text_input()
        }
    }

    fn leaves_finger_to_platform_view(&self, point: Point) -> bool {
        if SheetArea::is_place_of(point) {
            self.page.leaves_finger_to_platform_view(point)
        } else {
            self.behind.leaves_finger_to_platform_view(point)
        }
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        if SheetArea::is_place_of(point) {
            self.page.hit_kind(point)
        } else {
            self.behind.hit_kind(point)
        }
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        self.behind.is_bare_paper(point)
    }

    fn held_row(&self) -> Option<HeldRow> {
        self.behind.held_row()
    }

    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> {
        self.behind.place_of_row(row)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        let (mut of_behind, mut of_page) = (Vec::new(), Vec::new());
        self.behind.drain_requests(&mut of_behind);
        self.page.drain_requests(&mut of_page);
        let (mut text_of_behind, mut text_of_page) = (Vec::new(), Vec::new());
        let mut wakes_asked = false;
        for request in of_behind {
            match request {
                HostRequest::WakeAt(at) => {
                    self.behind_wakes_at = Some(at);
                    wakes_asked = true;
                }
                HostRequest::TextInput(request) => text_of_behind.push(request),
                _ => requests.push(request),
            }
        }
        for request in of_page {
            match request {
                HostRequest::WakeAt(at) => {
                    self.page_wakes_at = Some(at);
                    wakes_asked = true;
                }
                HostRequest::TextInput(request) => text_of_page.push(request),
                HostRequest::SetScroller(scroller) if scroller.lies_in_sheet_area() => {
                    if !self.sheet_scrollers.contains(&scroller.name) {
                        self.sheet_scrollers.push(scroller.name);
                    }
                    requests.push(request);
                }
                HostRequest::RemoveScroller(name) if self.sheet_scrollers.contains(&name) => {
                    self.sheet_scrollers.retain(|kept| *kept != name);
                    requests.push(request);
                }
                HostRequest::Service { id, service } => requests.push(HostRequest::Service {
                    id: RequestId(id.0 | MARK_OF_THE_PAGES_REQUESTS),
                    service,
                }),
                HostRequest::Frame | HostRequest::ShowSheet { .. } | HostRequest::CloseSheet => {
                    requests.push(request);
                }
                _ => {}
            }
        }
        self.pass_on_text_input(text_of_behind, text_of_page, requests);
        let next = [self.behind_wakes_at, self.page_wakes_at];
        if let (true, Some(at)) = (wakes_asked, next.into_iter().flatten().min()) {
            requests.push(HostRequest::WakeAt(at));
        }
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.behind.window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.behind.wake_from_threads_with(waker);
    }

    fn warm_up_display_list(&mut self, number: usize) -> Option<DisplayList> {
        self.behind.warm_up_display_list(number)
    }
}

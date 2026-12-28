use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostTime, Lifecycle, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase, ScrollerName, SheetArea, TextInputDocument, ThreadWaker, WindowPlace,
};
use host_test_apps::{ControlsApp, ControlsPage, OPEN_SHEET_BUTTON};

/// An app with a platform sheet over it that holds the kit's sheet page's button and slider, for a scenario to check
/// the sheet on its platform before a screen of the app shows one.
///
/// The sheet opens as the app starts, and again as it comes back to the screen. Everything in the sheet area is the
/// page's, and everything else the app's. Each action of the page, each sheet area the host tells of, and each move of
/// what the sheet scrolls, is a line on standard error that starts with `sheet page`.
#[derive(Debug)]
pub struct AppBehindSheet<A> {
    behind: A,
    page: ControlsApp,
    sheet_told: Option<SheetArea>,
    sheet_scrollers: Vec<ScrollerName>,
    page_wakes_at: Option<HostTime>,
    behind_wakes_at: Option<HostTime>,
}

impl<A: App> AppBehindSheet<A> {
    /// `behind`, with the sheet over it.
    #[must_use]
    pub fn new(behind: A) -> Self {
        Self {
            behind,
            page: ControlsApp::new(ControlsPage::Sheet),
            sheet_told: None,
            sheet_scrollers: Vec::new(),
            page_wakes_at: None,
            behind_wakes_at: None,
        }
    }

    fn open_sheet(&mut self, time: HostTime) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let press = PointerEvent {
                pointer: PointerId(0),
                kind: PointerKind::Finger,
                phase,
                position: middle(OPEN_SHEET_BUTTON),
                button: Some(PointerButton::Primary),
                modifiers: Modifiers::NONE,
                told_late_by: std::time::Duration::ZERO,
            };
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
        self.behind.text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.behind.text_input_at(now)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.behind.takes_keys_before_text_input()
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

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        let (mut of_behind, mut of_page) = (Vec::new(), Vec::new());
        self.behind.drain_requests(&mut of_behind);
        self.page.drain_requests(&mut of_page);
        let mut wakes_asked = false;
        for request in of_behind {
            if let HostRequest::WakeAt(at) = request {
                self.behind_wakes_at = Some(at);
                wakes_asked = true;
            } else {
                requests.push(request);
            }
        }
        for request in of_page {
            match request {
                HostRequest::WakeAt(at) => {
                    self.page_wakes_at = Some(at);
                    wakes_asked = true;
                }
                HostRequest::SetScroller(scroller)
                    if SheetArea::is_place_of(scroller.region.origin) =>
                {
                    if !self.sheet_scrollers.contains(&scroller.name) {
                        self.sheet_scrollers.push(scroller.name);
                    }
                    requests.push(request);
                }
                HostRequest::RemoveScroller(name) if self.sheet_scrollers.contains(&name) => {
                    self.sheet_scrollers.retain(|kept| *kept != name);
                    requests.push(request);
                }
                HostRequest::Frame | HostRequest::ShowSheet { .. } | HostRequest::CloseSheet => {
                    requests.push(request);
                }
                _ => {}
            }
        }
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

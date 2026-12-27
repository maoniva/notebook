use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    App, EventOutcome, HostEvent, HostEventKind, HostRequest, RequestId, ServiceRequest,
    ServiceResult, TextInputDocument,
};
use interface_kit::{DrawContext, Leaf, LeafContext, View, column, leaf, shown_when};

use crate::own_text_input::OneWord;
use crate::view_tree::{Action, Values, at, frame_at, started_app};

thread_local! {
    pub static TAKEN: RefCell<Vec<HostEventKind>> = const { RefCell::new(Vec::new()) };
    static REPLIED: RefCell<Vec<(RequestId, ServiceResult)>> = const { RefCell::new(Vec::new()) };
    static HOLDS_OWN_TEXT_INPUT: Cell<bool> = const { Cell::new(true) };
}

const OWN_REQUEST: RequestId = RequestId(7);
const REQUEST_LEFT_TO_OTHERS: RequestId = RequestId(9);

pub struct PlatformTaker {
    holds_own_text_input: bool,
    document: RefCell<OneWord>,
    has_drained: Cell<bool>,
}

impl PlatformTaker {
    pub fn holding_own_text_input() -> Self {
        Self {
            holds_own_text_input: true,
            document: RefCell::new(OneWord::default()),
            has_drained: Cell::new(true),
        }
    }
}

impl<A: 'static> Leaf<A> for PlatformTaker {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn holds_own_text_input(&self) -> bool {
        self.holds_own_text_input
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.document.borrow_mut(), |document| {
            document as &mut dyn TextInputDocument
        }))
    }

    fn platform_event(&self, event: &HostEvent, _: &mut LeafContext<'_, A>) -> EventOutcome {
        TAKEN.with_borrow_mut(|taken| taken.push(event.kind.clone()));
        EventOutcome::Handled
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        if !self.has_drained.replace(true) {
            requests.push(HostRequest::Service {
                id: OWN_REQUEST,
                service: ServiceRequest::ReadClipboard {
                    formats: vec!["text/plain".to_owned()],
                },
            });
            requests.push(HostRequest::Service {
                id: REQUEST_LEFT_TO_OTHERS,
                service: ServiceRequest::ReadClipboard {
                    formats: vec!["text/html".to_owned()],
                },
            });
        }
    }

    fn reply_to_drained(
        &self,
        id: RequestId,
        result: &ServiceResult,
        _: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        REPLIED.with_borrow_mut(|replied| replied.push((id, result.clone())));
        if id == OWN_REQUEST {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}

fn taker_alone(_: &Values) -> View<Action> {
    column((leaf(
        "platform taker",
        PlatformTaker {
            holds_own_text_input: HOLDS_OWN_TEXT_INPUT.with(Cell::get),
            document: RefCell::new(OneWord::default()),
            has_drained: Cell::new(false),
        },
    ),))
}

fn started(
    holds_own_text_input: bool,
) -> interface_kit::KitApp<crate::view_tree::Model, Values, Action> {
    TAKEN.with_borrow_mut(Vec::clear);
    REPLIED.with_borrow_mut(Vec::clear);
    HOLDS_OWN_TEXT_INPUT.with(|cell| cell.set(holds_own_text_input));
    let mut app = started_app(taker_alone, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    app
}

pub fn platform_events() -> Vec<HostEventKind> {
    vec![
        HostEventKind::EditMenuWanted {
            after_tap_in_place: true,
        },
        HostEventKind::PlatformSelectionDragStarted,
        HostEventKind::PlatformSelectionDragEnded,
        HostEventKind::KeyboardCaretFloatStarted,
        HostEventKind::KeyboardCaretFloatEnded,
        HostEventKind::TextInputEnded,
        HostEventKind::PlatformPasteControlPressed,
        HostEventKind::MenuBarItemChosen {
            action: "bold".to_owned(),
        },
    ]
}

#[test]
fn the_leaf_that_holds_its_own_text_input_takes_the_platform_s_editing_events_and_the_menu_bar_s_choices()
 {
    let mut app = started(true);

    let outcomes: Vec<EventOutcome> = platform_events()
        .into_iter()
        .enumerate()
        .map(|(place, kind)| app.handle_event(at(10 + place as u64, kind)))
        .collect();

    assert_eq!(outcomes, vec![EventOutcome::Handled; 8]);
    assert_eq!(TAKEN.with_borrow(Clone::clone), platform_events());
}

#[test]
fn a_leaf_that_does_not_hold_the_text_input_takes_no_platform_event() {
    let mut app = started(false);

    let outcome = app.handle_event(at(10, HostEventKind::PlatformSelectionDragStarted));

    assert_eq!(outcome, EventOutcome::Ignored);
    assert!(TAKEN.with_borrow(Vec::is_empty));
}

#[test]
fn a_leaf_takes_the_reply_to_a_request_it_drained_itself() {
    let mut app = started(false);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::ServiceReply {
            id: OWN_REQUEST,
            result: ServiceResult::ClipboardChecked(true),
        },
    ));

    assert!(requests.contains(&HostRequest::Service {
        id: OWN_REQUEST,
        service: ServiceRequest::ReadClipboard {
            formats: vec!["text/plain".to_owned()],
        },
    }));
    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(
        REPLIED.with_borrow(Clone::clone),
        vec![(OWN_REQUEST, ServiceResult::ClipboardChecked(true))]
    );
}

#[test]
fn a_reply_to_a_request_no_leaf_drained_goes_on() {
    let mut app = started(false);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::ServiceReply {
            id: RequestId(8),
            result: ServiceResult::ClipboardChecked(true),
        },
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
    assert!(REPLIED.with_borrow(Vec::is_empty));
}

#[test]
fn a_reply_to_a_request_a_leaf_drained_and_ignores_goes_on_past_it() {
    let mut app = started(false);
    app.drain_requests(&mut Vec::new());

    let outcome = app.handle_event(at(
        10,
        HostEventKind::ServiceReply {
            id: REQUEST_LEFT_TO_OTHERS,
            result: ServiceResult::ClipboardChecked(false),
        },
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(
        REPLIED.with_borrow(Clone::clone),
        vec![(
            REQUEST_LEFT_TO_OTHERS,
            ServiceResult::ClipboardChecked(false)
        )]
    );
}

struct DrainerThatHides {
    has_drained: Cell<bool>,
}

impl Leaf<Action> for DrainerThatHides {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn holds_own_text_input(&self) -> bool {
        true
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        if !self.has_drained.replace(true) {
            requests.push(HostRequest::Service {
                id: OWN_REQUEST,
                service: ServiceRequest::CheckClipboard {
                    formats: vec!["text/plain".to_owned()],
                },
            });
        }
    }

    fn platform_event(&self, _: &HostEvent, context: &mut LeafContext<'_, Action>) -> EventOutcome {
        context.send(Action::HideInner);
        EventOutcome::Handled
    }

    fn reply_to_drained(
        &self,
        id: RequestId,
        result: &ServiceResult,
        _: &mut LeafContext<'_, Action>,
    ) -> EventOutcome {
        REPLIED.with_borrow_mut(|replied| replied.push((id, result.clone())));
        EventOutcome::Handled
    }
}

fn drainer_shown_while_inner(values: &Values) -> View<Action> {
    column((shown_when(values.inner_shown, "drainer", (), |()| {
        leaf(
            "drainer that hides",
            DrainerThatHides {
                has_drained: Cell::new(false),
            },
        )
    }),))
}

#[test]
fn a_reply_to_a_request_drained_by_a_leaf_that_is_gone_goes_on() {
    REPLIED.with_borrow_mut(Vec::clear);
    let mut app = started_app(drainer_shown_while_inner, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut drained = Vec::new();
    app.drain_requests(&mut drained);
    app.handle_event(at(10, HostEventKind::PlatformSelectionDragStarted));
    app.draw_frame(frame_at(20));

    let outcome = app.handle_event(at(
        30,
        HostEventKind::ServiceReply {
            id: OWN_REQUEST,
            result: ServiceResult::ClipboardChecked(true),
        },
    ));

    assert!(drained.contains(&HostRequest::Service {
        id: OWN_REQUEST,
        service: ServiceRequest::CheckClipboard {
            formats: vec!["text/plain".to_owned()],
        },
    }));
    assert_eq!(outcome, EventOutcome::Ignored);
    assert!(REPLIED.with_borrow(Vec::is_empty));
}

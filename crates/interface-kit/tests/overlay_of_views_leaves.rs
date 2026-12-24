use std::cell::{Cell, RefCell};
use std::time::Duration;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    App, EventOutcome, Haptics, HostEventKind, HostRequest, HostTime, RequestId, ServiceRequest,
    ServiceResult,
};
use interface_kit::{
    ControlId, DrawContext, FocusCause, FocusRequest, FocusSeen, KitApp, Leaf, LeafContext, Role,
    View, button, column, leaf,
};
use reactive_values::Reactive;

use crate::support::{NoProps, WHOLE_AREA};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, focused, log_view, logged, press_key, started, tab,
};
use crate::view_tree::{at, frame_at};
use crate::views_follower::{
    ViewsFollower, ask_for_focus, first_views_seen, forget_views_seen, last_focus_seen,
};

const CLIPBOARD_CHECK: RequestId = RequestId(7);

thread_local! {
    static ADVANCED_TO: RefCell<Vec<HostTime>> = const { RefCell::new(Vec::new()) };
}

struct ClipboardChecker {
    has_asked: Cell<bool>,
}

impl Leaf<Logged> for ClipboardChecker {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn advance(&self, time: HostTime) {
        ADVANCED_TO.with_borrow_mut(|advanced| advanced.push(time));
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        if !self.has_asked.replace(true) {
            requests.push(clipboard_check());
        }
    }

    fn reply_to_drained(
        &self,
        _: RequestId,
        _: &ServiceResult,
        context: &mut LeafContext<'_, Logged>,
    ) -> EventOutcome {
        context.send(Logged::Field("clipboard checker"));
        EventOutcome::Handled
    }
}

fn clipboard_check() -> HostRequest {
    HostRequest::Service {
        id: CLIPBOARD_CHECK,
        service: ServiceRequest::CheckClipboard {
            formats: vec!["text/plain".to_owned()],
        },
    }
}

fn overlay_with_a_follower(_: NoProps) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
        button("Inside")
            .named("inside")
            .style(BUTTON)
            .describe(Role::Button, "Inside"),
    ))
    .style(WHOLE_AREA)
}

fn overlay_with_a_clipboard_checker(_: NoProps) -> View<Logged> {
    column((leaf(
        "clipboard checker",
        ClipboardChecker {
            has_asked: Cell::new(false),
        },
    ),))
    .style(WHOLE_AREA)
}

fn page_under(values: &Values, set_up: fn(NoProps) -> View<Logged>) -> View<Logged> {
    column((log_view(values),)).named("root").overlay(
        Reactive::new("overlay open", true),
        "overlay",
        NoProps,
        set_up,
    )
}

fn page_under_a_follower(values: &Values) -> View<Logged> {
    page_under(values, overlay_with_a_follower)
}

fn page_under_a_clipboard_checker(values: &Values) -> View<Logged> {
    page_under(values, overlay_with_a_clipboard_checker)
}

fn started_with_window_focus(root: fn(&Values) -> View<Logged>) -> KitApp<Model, Values, Logged> {
    let mut app = started(root, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::WindowFocus(true)));
    app
}

#[test]
fn a_leaf_inside_an_overlay_is_told_what_the_views_describe_and_where_the_kit_s_focus_is() {
    let mut app = started_with_window_focus(page_under_a_follower);
    forget_views_seen();

    press_key(&mut app, 10, tab());

    assert_eq!(
        first_views_seen().described.ids().collect::<Vec<_>>(),
        vec![ControlId::new("log", 0), ControlId::new("inside", 0)]
    );
    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("inside", 0),
            ring_shows: true,
        }
    );
}

#[test]
fn a_leaf_inside_an_overlay_moves_the_kit_s_focus_to_a_view_of_the_overlay() {
    let mut app = started_with_window_focus(page_under_a_follower);

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("inside", 0),
            cause: FocusCause::App,
        },
    );

    assert_eq!(focused(&app), vec![ControlId::new("inside", 0)]);
}

#[test]
fn a_leaf_inside_an_overlay_takes_the_reply_to_a_request_it_drained() {
    let mut app = started_with_window_focus(page_under_a_clipboard_checker);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::ServiceReply {
            id: CLIPBOARD_CHECK,
            result: ServiceResult::ClipboardChecked(true),
        },
    ));

    assert!(requests.contains(&clipboard_check()));
    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(logged(&app), "Field(\"clipboard checker\")");
}

#[test]
fn a_leaf_inside_an_overlay_moves_on_to_each_frame() {
    let mut app = started_with_window_focus(page_under_a_clipboard_checker);
    ADVANCED_TO.with_borrow_mut(Vec::clear);

    app.draw_frame(frame_at(16));

    assert_eq!(
        ADVANCED_TO.with_borrow(Clone::clone),
        vec![HostTime(Duration::from_millis(16))]
    );
}

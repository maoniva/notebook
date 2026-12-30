use std::cell::RefCell;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, HostEventKind};
use interface_kit::{ControlId, DrawContext, FocusRequest, FocusSeen, Leaf, ViewsSeen};

use crate::view_tree::at;

thread_local! {
    static VIEWS_SEEN: RefCell<Vec<ViewsSeen>> = const { RefCell::new(Vec::new()) };
    static FOCUS_ASKED: RefCell<Option<FocusRequest>> = const { RefCell::new(None) };
    static FOCUS_ASKED_ONCE_TOLD_OF: RefCell<Vec<(ControlId, FocusRequest)>> =
        const { RefCell::new(Vec::new()) };
}

pub struct ViewsFollower;

impl<A> Leaf<A> for ViewsFollower {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follows_views(&self) -> bool {
        true
    }

    fn follow_views(&self, views: &ViewsSeen) {
        VIEWS_SEEN.with_borrow_mut(|seen| seen.push(views.clone()));
        FOCUS_ASKED_ONCE_TOLD_OF.with_borrow_mut(|asked| {
            if let Some(told) = (asked.iter()).position(|(told, _)| *told == views.focus.focused) {
                give_follower_a_focus_request(asked.remove(told).1);
            }
        });
    }

    fn take_focus_request(&self) -> Option<FocusRequest> {
        FOCUS_ASKED.with_borrow_mut(Option::take)
    }
}

pub fn last_focus_seen() -> FocusSeen {
    VIEWS_SEEN
        .with_borrow(|seen| seen.last().map(|views| views.focus))
        .expect("the leaf is told of the views")
}

pub fn last_views_seen() -> ViewsSeen {
    VIEWS_SEEN
        .with_borrow(|seen| seen.last().cloned())
        .expect("the leaf is told of the views")
}

pub fn first_views_seen() -> ViewsSeen {
    VIEWS_SEEN
        .with_borrow(|seen| seen.first().cloned())
        .expect("the leaf is told of the views")
}

pub fn views_seen_count() -> usize {
    VIEWS_SEEN.with_borrow(Vec::len)
}

pub fn forget_views_seen() {
    VIEWS_SEEN.with_borrow_mut(Vec::clear);
}

pub fn give_follower_a_focus_request(asked: FocusRequest) {
    FOCUS_ASKED.with_borrow_mut(|request| *request = Some(asked));
}

pub fn give_follower_a_focus_request_once_told_of(focused: ControlId, asked: FocusRequest) {
    FOCUS_ASKED_ONCE_TOLD_OF.with_borrow_mut(|requests| requests.push((focused, asked)));
}

pub fn ask_for_focus(app: &mut impl App, millis: u64, asked: FocusRequest) {
    give_follower_a_focus_request(asked);
    app.handle_event(at(millis, HostEventKind::Wake));
}

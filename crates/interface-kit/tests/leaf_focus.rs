use std::cell::RefCell;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, HostEventKind, NamedKey};
use interface_kit::{
    ControlId, DrawContext, FocusCause, FocusRequest, FocusSeen, KitApp, Leaf, Role, View,
    ViewsSeen, button, column, leaf,
};

use crate::view_tree::{Action, BUTTON_STYLE, Model, Values, at, frame_at, sized, started_app};
use crate::views_among_wrapped::key;

thread_local! {
    static FOCUS_SEEN: RefCell<Vec<FocusSeen>> = const { RefCell::new(Vec::new()) };
    static FOCUS_ASKED: RefCell<Option<FocusRequest>> = const { RefCell::new(None) };
}

struct FocusFollower;

impl Leaf<Action> for FocusFollower {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follows_views(&self) -> bool {
        true
    }

    fn follow_views(&self, views: &ViewsSeen) {
        FOCUS_SEEN.with_borrow_mut(|seen| seen.push(views.focus));
    }

    fn take_focus_request(&self) -> Option<FocusRequest> {
        FOCUS_ASKED.with_borrow_mut(Option::take)
    }
}

fn follower_in_a_described_column_beside_a_button(_: &Values) -> View<Action> {
    column((
        column((leaf("focus follower", FocusFollower),))
            .named("notes column")
            .describe(Role::TextArea, "Notes")
            .style(sized(100.0, 60.0)),
        button("Press")
            .named("the button")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Press")
            .on_press(Action::PressedOuter),
    ))
    .named("root")
}

fn started() -> KitApp<Model, Values, Action> {
    FOCUS_SEEN.with_borrow_mut(Vec::clear);
    FOCUS_ASKED.with_borrow_mut(|asked| *asked = None);
    started_app(
        follower_in_a_described_column_beside_a_button,
        Size::new(300.0, 200.0),
        1.0,
    )
}

fn last_focus_seen() -> FocusSeen {
    FOCUS_SEEN
        .with_borrow(|seen| seen.last().copied())
        .expect("the leaf is told of the views")
}

#[test]
fn a_leaf_that_follows_the_views_is_told_the_kit_s_focus_after_a_tab_moves_it() {
    let mut app = started();

    key(&mut app, 10, NamedKey::Tab);

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("notes column", 0),
            ring_shows: true,
        }
    );
}

#[test]
fn a_leaf_that_follows_the_views_is_told_the_kit_s_focus_before_each_frame() {
    let mut app = started();
    FOCUS_SEEN.with_borrow_mut(Vec::clear);

    app.draw_frame(frame_at(10));

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("root", 0),
            ring_shows: false,
        }
    );
}

#[test]
fn a_leaf_that_asks_for_the_focus_on_the_view_around_it_gets_it_and_is_told() {
    let mut app = started();

    FOCUS_ASKED.with_borrow_mut(|asked| {
        *asked = Some(FocusRequest::MoveTo {
            control: ControlId::new("notes column", 0),
            cause: FocusCause::App,
        });
    });
    app.handle_event(at(10, HostEventKind::Wake));

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("notes column", 0),
            ring_shows: false,
        }
    );
}

#[test]
fn a_leaf_that_asks_for_the_focus_back_to_start_moves_it_to_the_main_control() {
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    FOCUS_ASKED.with_borrow_mut(|asked| {
        *asked = Some(FocusRequest::BackToStart {
            cause: FocusCause::Key,
        });
    });
    app.handle_event(at(30, HostEventKind::Wake));

    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}

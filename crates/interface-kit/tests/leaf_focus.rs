use geometry::Size;
use host_contract::App;
use interface_kit::{
    ControlId, FocusCause, FocusRequest, FocusSeen, KitApp, Role, View, button, column, leaf,
};

use crate::view_tree::{Action, BUTTON_STYLE, Model, Values, frame_at, sized, started_app};
use crate::views_follower::{ViewsFollower, ask_for_focus, forget_views_seen, last_focus_seen};

fn follower_in_a_described_column_beside_a_button(_: &Values) -> View<Action> {
    column((
        column((leaf("views follower", ViewsFollower),))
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
    started_app(
        follower_in_a_described_column_beside_a_button,
        Size::new(300.0, 200.0),
        1.0,
    )
}

#[test]
fn a_leaf_that_follows_the_views_is_told_the_kit_s_focus_before_each_frame() {
    let mut app = started();
    forget_views_seen();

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

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("notes column", 0),
            cause: FocusCause::App,
        },
    );

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("notes column", 0),
            ring_shows: false,
        }
    );
}

use std::cell::RefCell;
use std::time::Duration;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, HostEventKind, HostRequest, HostTime};
use interface_kit::{DrawContext, KitApp, KitParts, Leaf, column, leaf};
use reactive_values::set_time_limit_clock;

use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static ADVANCED_TO: RefCell<Vec<HostTime>> = const { RefCell::new(Vec::new()) };
}

struct MovingLeaf;

impl Leaf<()> for MovingLeaf {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn advance(&self, time: HostTime) {
        ADVANCED_TO.with_borrow_mut(|advanced| advanced.push(time));
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        requests.push(HostRequest::WakeAt(HostTime(Duration::from_millis(500))));
    }
}

fn moving_app() -> KitApp<(), (), ()> {
    set_time_limit_clock(stopped_clock);
    ADVANCED_TO.with_borrow_mut(Vec::clear);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: (),
        make_values: |()| (),
        stamp_values: |(), ()| {},
        root: |&()| column(vec![leaf("moving", MovingLeaf)]),
        apply: |(), ()| (),
        other_events: |(), _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(100.0, 100.0), 1.0)),
    ));
    app
}

#[test]
fn a_leaf_moves_on_to_each_frame_before_it_is_drawn() {
    let mut app = moving_app();

    app.draw_frame(frame_at(16));
    app.draw_frame(frame_at(32));

    assert_eq!(
        ADVANCED_TO.with_borrow(Clone::clone),
        vec![
            HostTime(Duration::from_millis(16)),
            HostTime(Duration::from_millis(32))
        ]
    );
}

#[test]
fn a_leaf_requests_go_to_the_host_with_the_kit_s() {
    let mut app = moving_app();
    let mut requests = Vec::new();

    app.drain_requests(&mut requests);

    assert!(requests.contains(&HostRequest::WakeAt(HostTime(Duration::from_millis(500)))));
}

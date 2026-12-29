use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, TextInputDocument,
};
use host_shared::{AppActivity, FirstUse, WarmUp};

struct ViewsApp {
    views: usize,
    asked: Vec<usize>,
}

fn view(number: usize) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
        colour: Colour::opaque(u8::try_from(number).unwrap(), 0, 0),
    });
    display_list
}

impl App for ViewsApp {
    fn handle_event(&mut self, _event: HostEvent) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn draw_frame(&mut self, _request: FrameRequest) -> Frame {
        Frame {
            size: Size::new(10.0, 10.0),
            scale: Scale(1.0),
            display_list: DisplayList::new(),
            sheet: None,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _point: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _requests: &mut Vec<HostRequest>) {}

    fn warm_up_display_list(&mut self, number: usize) -> Option<DisplayList> {
        self.asked.push(number);
        (number < self.views).then(|| view(number))
    }
}

const fn warming_up() -> FirstUse {
    FirstUse {
        warm_up: true,
        keep_pipelines: false,
    }
}

#[test]
fn the_warm_up_waits_for_the_first_frame_and_then_takes_one_display_list_a_step_in_order() {
    let mut app = ViewsApp {
        views: 2,
        asked: Vec::new(),
    };
    let mut warm_up = WarmUp::new(&warming_up());

    assert_eq!(warm_up.next_display_list(&mut app), None);
    assert!(!warm_up.has_step_waiting());
    warm_up.frame_presented();
    assert!(warm_up.has_step_waiting());
    assert_eq!(warm_up.next_display_list(&mut app), Some((0, view(0))));
    assert!(warm_up.has_step_waiting());
    assert_eq!(warm_up.next_display_list(&mut app), Some((1, view(1))));
    assert!(warm_up.has_step_waiting());
    assert_eq!(warm_up.next_display_list(&mut app), None);
    assert!(!warm_up.has_step_waiting());
    assert_eq!(warm_up.next_display_list(&mut app), None);
    assert_eq!(app.asked, vec![0, 1, 2]);
}

#[test]
fn a_first_use_without_a_warm_up_asks_the_app_for_nothing() {
    let mut app = ViewsApp {
        views: 2,
        asked: Vec::new(),
    };
    let mut warm_up = WarmUp::new(&FirstUse::default());
    warm_up.frame_presented();

    assert_eq!(warm_up.next_display_list(&mut app), None);
    assert!(!warm_up.has_step_waiting());
    assert_eq!(app.asked, Vec::<usize>::new());
}

const fn steps_now(warm_up: &WarmUp, frame_or_layout_wanted: bool, wake_due: bool) -> bool {
    warm_up.steps_now(AppActivity {
        frame_or_layout_wanted,
        wake_due,
        platform_menu_or_alert_open: false,
    })
}

#[test]
fn a_host_takes_a_step_only_once_a_frame_is_presented_while_the_app_wants_no_frame_and_no_wake_is_due()
 {
    let mut app = ViewsApp {
        views: 1,
        asked: Vec::new(),
    };
    let mut warm_up = WarmUp::new(&warming_up());
    let before_the_first_frame = steps_now(&warm_up, false, false);
    warm_up.frame_presented();

    let after_it = [
        steps_now(&warm_up, false, false),
        steps_now(&warm_up, true, false),
        steps_now(&warm_up, false, true),
        steps_now(&warm_up, true, true),
    ];
    while warm_up.next_display_list(&mut app).is_some() {}

    assert_eq!(
        (
            before_the_first_frame,
            after_it,
            steps_now(&warm_up, false, false)
        ),
        (false, [true, false, false, false], false)
    );
}

#[test]
fn a_step_waits_until_a_menu_of_the_platform_s_has_closed() {
    let mut warm_up = WarmUp::new(&warming_up());
    warm_up.frame_presented();
    let steps_with_menu = |platform_menu_or_alert_open| {
        warm_up.steps_now(AppActivity {
            frame_or_layout_wanted: false,
            wake_due: false,
            platform_menu_or_alert_open,
        })
    };

    assert!(!steps_with_menu(true));
    assert!(steps_with_menu(false));
}

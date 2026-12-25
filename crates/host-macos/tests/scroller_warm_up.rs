use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Scale, Size};
use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_contract::{
    App, Appearance, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, HostTime,
    Preferences, TextInputDocument,
};
use host_macos::MACOS_ABILITIES;
use host_shared::{FirstUse, WarmUp};

struct ViewsApp;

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
        (number < 2).then(|| view(number))
    }
}

fn host() -> ScrollerHost<ViewsApp> {
    ScrollerHost::new(
        ViewsApp,
        StartingState {
            view: ViewSize {
                width: 800.0,
                height: 600.0,
                scale: 2.0,
                window_buttons: None,
                covered: Insets::default(),
            },
            abilities: MACOS_ABILITIES,
            preferences: Preferences {
                appearance: Appearance::Light,
                double_click_interval: Duration::from_millis(500),
                caret_blink_interval: None,
                reduce_motion: false,
                body_text_size: 13,
                time_zone: host_contract::TimeZoneOffsets::utc(),
                replaces_misspelled_words: false,
            },
            window_focused: true,
        },
        HostTime(Duration::ZERO),
    )
}

#[test]
fn the_macos_host_warms_up_with_the_app_s_views_in_order_once_a_frame_is_presented() {
    let mut host = host();
    let mut warm_up = WarmUp::new(&FirstUse {
        warm_up: true,
        keep_pipelines: false,
    });

    assert_eq!(host.warm_up_display_list(&mut warm_up), None);
    warm_up.frame_presented();
    assert_eq!(host.warm_up_display_list(&mut warm_up), Some((0, view(0))));
    assert_eq!(host.warm_up_display_list(&mut warm_up), Some((1, view(1))));
    assert_eq!(host.warm_up_display_list(&mut warm_up), None);
    assert!(!warm_up.has_step_waiting());
}

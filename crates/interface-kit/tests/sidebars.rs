use std::time::Duration;

use geometry::{Point, Rect, Scale, Size};
use host_contract::{HostRequest, HostTime, PointerPhase, WindowGrowth, WindowGrowthMotion};
use interface_kit::{
    OpenSidebars, SidebarSide, SidebarWidthRange, SidebarWidths, Sidebars, SidebarsRoom,
    SidebarsSizes, Theme,
};

use crate::support::mouse;

const SIZES: SidebarsSizes = SidebarsSizes {
    left: SidebarWidthRange {
        least: 230.0,
        most: 400.0,
    },
    right: SidebarWidthRange {
        least: 230.0,
        most: 500.0,
    },
    middle_widest: 688.0,
    middle_least: 440.0,
    least_height: 360.0,
};

const WIDTHS: SidebarWidths = SidebarWidths {
    left: 250.0,
    right: 230.0,
};

const LEFT_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: false,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn room(width: f32, window_growth: WindowGrowth) -> SidebarsRoom {
    SidebarsRoom {
        area: Size::new(width, 800.0),
        window_growth,
        reduce_motion: false,
        window_buttons: None,
        scale: Scale(1.0),
    }
}

const fn rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 800.0))
}

fn closed_in(width: f32, window_growth: WindowGrowth) -> Sidebars {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT);
    sidebars.lay_out(room(width, window_growth), at(0));
    sidebars
}

fn requests_of(sidebars: &mut Sidebars) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    sidebars.drain_requests(&mut requests);
    requests.retain(|request| *request != HostRequest::Frame);
    requests
}

const fn opening_growth(left: f32, right: f32) -> HostRequest {
    HostRequest::GrowWindow {
        left,
        right,
        motion: WindowGrowthMotion::Spring {
            response: Duration::from_millis(320),
            damping: 0.85,
        },
    }
}

#[test]
fn the_middle_part_is_centred_at_its_widest_with_both_sidebars_closed() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    let places = sidebars.places();
    assert_eq!(places.middle, rect(256.0, 688.0));
    assert_eq!(places.left.shown, rect(0.0, 0.0));
    assert_eq!(
        requests_of(&mut sidebars),
        [HostRequest::SetMinimumWindowSize(Size::new(440.0, 360.0))]
    );
}

#[test]
fn a_sidebar_with_room_beside_the_middle_part_slides_in_over_the_paper_and_moves_nothing() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    requests_of(&mut sidebars);
    sidebars.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));
    let part_way = sidebars.places();
    assert_eq!(
        (
            part_way.left.shown,
            part_way.left.content,
            part_way.left.progress
        ),
        (rect(0.0, 161.0), rect(-89.0, 250.0), 0.642_339_94)
    );
    assert_eq!(part_way.middle, rect(256.0, 688.0));
    assert!(!sidebars.is_still());
    sidebars.advance(at(600));
    let open = sidebars.places();
    assert_eq!(
        (open.left.shown, open.left.progress, open.middle),
        (rect(0.0, 250.0), 1.0, rect(256.0, 688.0))
    );
    assert!(sidebars.is_still());
    assert_eq!(
        requests_of(&mut sidebars),
        [HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))]
    );
}

#[test]
fn a_sidebar_part_way_open_at_a_scale_of_2_is_shown_to_a_half_pixel() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT);
    sidebars.lay_out(
        SidebarsRoom {
            scale: Scale(2.0),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
        at(0),
    );
    sidebars.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));

    assert_eq!(sidebars.places().left.shown, rect(0.0, 160.5));
}

#[test]
fn a_sidebar_wholly_open_at_a_scale_of_1_25_keeps_its_width_rather_than_the_nearest_device_pixel() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT);
    sidebars.lay_out(
        SidebarsRoom {
            scale: Scale(1.25),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
        at(0),
    );
    sidebars.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));
    let part_way = sidebars.places().left.shown;
    sidebars.advance(at(5_000));

    assert_eq!(
        (part_way, sidebars.places().left.shown),
        (rect(0.0, 160.8), rect(0.0, 250.0))
    );
}

#[test]
fn a_sidebar_without_room_pushes_the_middle_part_and_asks_for_the_rest_on_its_own_side() {
    let mut sidebars = closed_in(900.0, WindowGrowth::EitherSide);
    assert_eq!(sidebars.places().middle, rect(106.0, 688.0));
    requests_of(&mut sidebars);
    sidebars.set_open(LEFT_OPEN, at(0));
    assert_eq!(
        requests_of(&mut sidebars),
        [
            opening_growth(38.0, 0.0),
            HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))
        ]
    );
    sidebars.lay_out(room(938.0, WindowGrowth::EitherSide), at(10));
    assert_eq!(sidebars.places().middle, rect(144.0, 688.0));
    sidebars.advance(at(100));
    assert_eq!(sidebars.places().middle, rect(161.0, 688.0));
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
    assert!(sidebars.is_still());
}

#[test]
fn a_host_that_grows_only_on_the_right_is_asked_for_the_room_there() {
    let mut sidebars = closed_in(900.0, WindowGrowth::RightSide);
    requests_of(&mut sidebars);
    sidebars.set_open(LEFT_OPEN, at(0));
    assert_eq!(requests_of(&mut sidebars)[0], opening_growth(0.0, 38.0));
    sidebars.lay_out(room(938.0, WindowGrowth::RightSide), at(10));
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
}

#[test]
fn room_that_never_comes_narrows_the_middle_part_once_the_sidebar_settles() {
    let mut sidebars = closed_in(900.0, WindowGrowth::EitherSide);
    sidebars.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(200));
    assert_eq!(sidebars.places().middle, rect(212.0, 688.0));
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert!(sidebars.is_still());
}

#[test]
fn on_a_host_that_cannot_grow_the_middle_part_narrows_as_the_sidebar_starts_to_open() {
    let mut sidebars = closed_in(900.0, WindowGrowth::Never);
    requests_of(&mut sidebars);
    sidebars.set_open(LEFT_OPEN, at(0));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert_eq!(
        requests_of(&mut sidebars),
        [HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))]
    );
}

#[test]
fn a_closing_sidebar_moves_nothing() {
    let mut sidebars = closed_in(900.0, WindowGrowth::Never);
    sidebars.set_open(LEFT_OPEN, at(0));
    sidebars.set_open(OpenSidebars::default(), at(1000));
    sidebars.advance(at(2000));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 0.0));
}

#[test]
fn with_less_motion_a_sidebar_opens_at_once() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT);
    sidebars.lay_out(
        SidebarsRoom {
            reduce_motion: true,
            ..room(1200.0, WindowGrowth::EitherSide)
        },
        at(0),
    );
    sidebars.set_open(LEFT_OPEN, at(0));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 250.0));
    assert!(sidebars.is_still());
}

#[test]
fn dragging_the_inner_edge_sets_the_width_within_its_range_and_pushes_the_middle_part() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    requests_of(&mut sidebars);
    assert!(
        sidebars
            .drag_edge(
                SidebarSide::Left,
                &mouse(PointerPhase::Down, 246.0, 300.0),
                at(10)
            )
            .taken
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 296.0, 310.0),
        at(20),
    );
    assert_eq!(sidebars.places().left.shown, rect(0.0, 300.0));
    assert_eq!(sidebars.places().middle, rect(300.0, 688.0));
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 600.0, 310.0),
        at(30),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Up, 600.0, 310.0),
        at(40),
    );
    assert_eq!(sidebars.widths().left, 400.0);
    assert_eq!(sidebars.places().middle, rect(400.0, 688.0));
    assert_eq!(
        requests_of(&mut sidebars),
        [
            HostRequest::SetMinimumWindowSize(Size::new(740.0, 360.0)),
            HostRequest::SetMinimumWindowSize(Size::new(840.0, 360.0))
        ]
    );
}

#[test]
fn a_drag_ending_between_pixels_as_a_trackpad_s_can_sets_the_nearest_whole_width_the_sidebar_rests_at()
 {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 246.0, 300.0),
        at(10),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 296.3, 310.0),
        at(20),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Up, 296.3, 310.0),
        at(30),
    );

    assert_eq!(
        (sidebars.widths().left, sidebars.places().left.shown),
        (300.0, rect(0.0, 300.0))
    );
}

#[test]
fn a_drag_with_nowhere_to_push_the_middle_part_asks_for_room_on_the_far_side() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1000.0, WindowGrowth::EitherSide),
        at(0),
    );
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
    requests_of(&mut sidebars);
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 250.0, 300.0),
        at(10),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 350.0, 300.0),
        at(20),
    );
    assert_eq!(sidebars.widths().left, 312.0);
    assert_eq!(
        requests_of(&mut sidebars),
        [
            HostRequest::GrowWindow {
                left: 0.0,
                right: 38.0,
                motion: WindowGrowthMotion::AtOnce
            },
            HostRequest::SetMinimumWindowSize(Size::new(752.0, 360.0))
        ]
    );
    sidebars.lay_out(room(1038.0, WindowGrowth::EitherSide), at(30));
    assert_eq!(sidebars.widths().left, 350.0);
    assert_eq!(sidebars.places().middle, rect(350.0, 688.0));
}

#[test]
fn where_no_room_can_come_a_drag_narrows_the_middle_part_down_to_its_least() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(800.0, WindowGrowth::Never),
        at(0),
    );
    assert_eq!(sidebars.places().middle, rect(250.0, 550.0));
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 250.0, 300.0),
        at(10),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 400.0, 300.0),
        at(20),
    );
    assert_eq!(sidebars.widths().left, 360.0);
    assert_eq!(sidebars.places().middle, rect(360.0, 440.0));
}

#[test]
fn either_edge_lies_left_of_the_area_and_takes_no_press_while_its_sidebar_is_closed() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    assert_eq!(
        (
            sidebars.edge_place(SidebarSide::Left),
            sidebars.edge_place(SidebarSide::Right)
        ),
        (rect(-16.0, 16.0), rect(-16.0, 16.0))
    );
    let response = sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 250.0, 300.0),
        at(10),
    );
    assert!(!response.taken);
}

#[test]
fn an_open_sidebar_s_edge_lies_across_its_inner_edge_the_whole_height() {
    let sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        OpenSidebars {
            left: true,
            right: true,
        },
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    assert_eq!(
        (
            sidebars.edge_place(SidebarSide::Left),
            sidebars.edge_place(SidebarSide::Right)
        ),
        (rect(242.0, 16.0), rect(962.0, 16.0))
    );
}

#[test]
fn the_pointer_over_an_edge_is_over_it_until_it_leaves() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    let over = sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 250.0, 300.0),
        at(10),
    );
    let left = sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Leave, 270.0, 300.0),
        at(20),
    );
    assert_eq!(
        (over.over_edge, over.taken, left.over_edge, left.taken),
        (true, false, false, false)
    );
}

#[test]
fn a_move_beyond_the_edge_s_place_is_not_over_it() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    let beyond = sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Move, 600.0, 300.0),
        at(10),
    );
    assert!(!beyond.over_edge);
}

#[test]
fn a_shown_button_is_placed_in_its_corner() {
    let sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT)
        .with_buttons(true, false)
        .opened(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide), at(0));
    assert_eq!(
        sidebars.button_place(SidebarSide::Left),
        Some(Rect::new(Point::new(12.0, 12.0), Size::new(28.0, 26.0)))
    );
    assert_eq!(sidebars.button_place(SidebarSide::Right), None);
}

#[test]
fn the_buttons_sit_level_with_the_window_buttons_where_the_platform_draws_them_the_left_one_beside_them()
 {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).with_buttons(true, true);
    sidebars.lay_out(
        SidebarsRoom {
            window_buttons: Some(Rect::new(Point::new(7.0, 6.0), Size::new(54.0, 16.0))),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
        at(0),
    );
    assert_eq!(
        sidebars.button_place(SidebarSide::Left),
        Some(Rect::new(Point::new(69.0, 1.0), Size::new(28.0, 26.0)))
    );
    assert_eq!(
        sidebars.button_place(SidebarSide::Right),
        Some(Rect::new(Point::new(1160.0, 1.0), Size::new(28.0, 26.0)))
    );
}

#[test]
fn without_the_window_buttons_as_in_full_screen_the_buttons_go_back_to_the_corners() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).with_buttons(true, true);
    let beside = SidebarsRoom {
        window_buttons: Some(Rect::new(Point::new(7.0, 6.0), Size::new(54.0, 16.0))),
        ..room(1200.0, WindowGrowth::EitherSide)
    };
    sidebars.lay_out(beside, at(0));
    sidebars.lay_out(room(1200.0, WindowGrowth::Never), at(10));
    assert_eq!(
        [SidebarSide::Left, SidebarSide::Right].map(|side| sidebars.button_place(side)),
        [
            Some(Rect::new(Point::new(12.0, 12.0), Size::new(28.0, 26.0))),
            Some(Rect::new(Point::new(1160.0, 12.0), Size::new(28.0, 26.0))),
        ]
    );
}

#[test]
fn a_panel_is_drawn_at_its_whole_width_with_its_hairline_along_its_inner_edge() {
    let paper = drawing::Colour::opaque(250, 250, 248);
    let hairline = drawing::Colour {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 18,
    };
    let sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT);
    let size = Size::new(250.0, 800.0);
    let drawn = |side| {
        let mut display_list = drawing::DisplayList::new();
        sidebars
            .drawn_panel(side, paper)
            .draw(size, &mut display_list);
        display_list.into_items()
    };
    let rect = |x, w| Rect::new(Point::new(x, 0.0), Size::new(w, 800.0));

    assert_eq!(
        drawn(SidebarSide::Left),
        vec![
            drawing::DisplayItem::FillRect {
                rect: rect(0.0, 250.0),
                colour: paper,
            },
            drawing::DisplayItem::FillRect {
                rect: rect(249.0, 1.0),
                colour: hairline,
            },
        ]
    );
    assert_eq!(
        drawn(SidebarSide::Right),
        vec![
            drawing::DisplayItem::FillRect {
                rect: rect(0.0, 250.0),
                colour: paper,
            },
            drawing::DisplayItem::FillRect {
                rect: rect(0.0, 1.0),
                colour: hairline,
            },
        ]
    );
}

#[test]
fn the_pointer_leaving_an_edge_while_it_drags_is_still_over_it() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        LEFT_OPEN,
        room(1200.0, WindowGrowth::EitherSide),
        at(0),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 250.0, 300.0),
        at(10),
    );
    let left = sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Leave, 1300.0, 300.0),
        at(20),
    );
    assert_eq!(
        (left.taken, left.over_edge, left.redraw),
        (true, true, false)
    );
}

#[test]
fn the_other_edge_s_events_leave_a_drag_alone() {
    let mut sidebars = Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(
        OpenSidebars {
            left: true,
            right: true,
        },
        room(1400.0, WindowGrowth::EitherSide),
        at(0),
    );
    sidebars.drag_edge(
        SidebarSide::Left,
        &mouse(PointerPhase::Down, 250.0, 300.0),
        at(10),
    );
    let left = sidebars.drag_edge(
        SidebarSide::Right,
        &mouse(PointerPhase::Leave, 1180.0, 300.0),
        at(20),
    );
    let moved = sidebars.drag_edge(
        SidebarSide::Right,
        &mouse(PointerPhase::Move, 300.0, 300.0),
        at(30),
    );
    assert_eq!(
        (
            left.taken,
            left.over_edge,
            moved.taken,
            sidebars.widths().left
        ),
        (false, false, false, 250.0)
    );
}

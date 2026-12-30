use drawing::{
    Colour, DisplayItem, DisplayList, Group, PasteControlColours, PlatformView, PlatformViewSlot,
    SlotKey,
};
use drawing_skia::{SplitOntoSurfaces, SurfaceFault, SurfaceSplitter};
use geometry::{Point, Rect, Scale, Scaling, Size, Vector};

use crate::display_lists::{fill, list, rect};

const AREA: Size = Size::new(400.0, 800.0);
const INK: Colour = Colour::opaque(30, 30, 40);

const PASTE_CONTROL: PlatformView = PlatformView::PasteControl(PasteControlColours {
    ink: Colour::WHITE,
    fill: Colour::BLACK,
});

pub const fn slot(rect: Rect) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        key: SlotKey(1),
        view: PASTE_CONTROL,
        rect,
        takes_presses: true,
    })
}

const fn ink(x: f32, y: f32, width: f32, height: f32) -> DisplayItem {
    fill(rect(x, y, width, height), INK)
}

fn split_at(scale: f32, display_list: &DisplayList) -> SplitOntoSurfaces {
    SurfaceSplitter::default().split(display_list, AREA, Scale(scale))
}

fn split(items: impl IntoIterator<Item = DisplayItem>) -> SplitOntoSurfaces {
    split_at(1.0, &list(items))
}

fn places(split: &SplitOntoSurfaces) -> Vec<(usize, Rect)> {
    (split.upper.iter())
        .map(|surface| (surface.views_under, surface.rect))
        .collect()
}

#[test]
fn a_list_with_no_slot_is_drawn_onto_the_main_surface_alone() {
    let whole = list([ink(0.0, 0.0, 400.0, 800.0), ink(10.0, 10.0, 20.0, 20.0)]);

    let split = split_at(1.0, &whole);

    assert_eq!(split.main, whole);
    assert_eq!(split.upper, []);
    assert_eq!(split.views, []);
}

#[test]
fn drawing_after_a_view_that_does_not_meet_it_stays_on_the_main_surface() {
    let split = split([
        ink(0.0, 0.0, 400.0, 800.0),
        slot(rect(100.0, 100.0, 60.0, 30.0)),
        ink(160.0, 100.0, 60.0, 30.0),
    ]);

    assert_eq!(
        split.main,
        list([ink(0.0, 0.0, 400.0, 800.0), ink(160.0, 100.0, 60.0, 30.0)])
    );
    assert_eq!(split.upper, []);
    assert_eq!(split.views.len(), 1);
}

#[test]
fn drawing_that_meets_a_view_goes_on_a_surface_over_it_with_the_groups_and_clips_around_it() {
    let clipped = |items: DisplayList| DisplayItem::Clip {
        rect: rect(0.0, 0.0, 130.0, 300.0),
        corner_radius: 0.0,
        items: list([DisplayItem::Group(
            Group::new(items).moved(Vector::new(10.0, 20.0)),
        )]),
    };

    let split = split([clipped(list([
        ink(0.0, 0.0, 50.0, 50.0),
        slot(rect(90.0, 80.0, 60.0, 30.0)),
        ink(100.0, 90.0, 60.0, 10.0),
        ink(0.0, 200.0, 10.0, 10.0),
    ]))]);

    assert_eq!(
        split.main,
        list([clipped(list([
            ink(0.0, 0.0, 50.0, 50.0),
            ink(0.0, 200.0, 10.0, 10.0)
        ]))])
    );
    assert_eq!(places(&split), [(1, rect(110.0, 110.0, 64.0, 64.0))]);
    assert_eq!(
        split.upper[0].display_list,
        list([clipped(list([ink(100.0, 90.0, 60.0, 10.0)]))])
    );
}

#[test]
fn drawing_that_meets_drawing_over_a_view_goes_over_it_on_the_lowest_surface_that_keeps_the_order()
{
    let split = split([
        slot(rect(100.0, 100.0, 60.0, 30.0)),
        ink(150.0, 100.0, 60.0, 30.0),
        slot(rect(0.0, 400.0, 60.0, 30.0)),
        ink(200.0, 100.0, 60.0, 30.0),
    ]);

    assert_eq!(split.main, DisplayList::new());
    assert_eq!(places(&split), [(1, rect(150.0, 100.0, 128.0, 64.0))]);
    assert_eq!(
        split.upper[0].display_list,
        list([ink(150.0, 100.0, 60.0, 30.0), ink(200.0, 100.0, 60.0, 30.0)])
    );
}

#[test]
fn drawing_that_meets_two_views_goes_over_the_one_in_front() {
    let split = split([
        slot(rect(100.0, 100.0, 60.0, 30.0)),
        ink(100.0, 100.0, 10.0, 10.0),
        slot(rect(100.0, 200.0, 60.0, 30.0)),
        ink(100.0, 100.0, 60.0, 130.0),
    ]);

    assert_eq!(
        places(&split),
        [
            (1, rect(100.0, 100.0, 64.0, 64.0)),
            (2, rect(100.0, 100.0, 64.0, 192.0))
        ]
    );
}

#[test]
fn parts_over_the_same_view_that_lie_apart_have_a_surface_each() {
    let split = split([
        slot(rect(0.0, 0.0, 400.0, 800.0)),
        ink(0.0, 0.0, 400.0, 59.0),
        ink(20.0, 700.0, 360.0, 50.0),
    ]);

    assert_eq!(
        places(&split),
        [
            (1, rect(0.0, 0.0, 448.0, 64.0)),
            (1, rect(20.0, 700.0, 384.0, 64.0))
        ]
    );
}

#[test]
fn drawing_that_meets_two_parts_over_the_same_view_joins_them_in_the_order_they_are_drawn() {
    let drawn = [
        ink(0.0, 0.0, 100.0, 20.0),
        ink(0.0, 80.0, 100.0, 20.0),
        ink(40.0, 10.0, 20.0, 80.0),
    ];
    let [first, second, across] = drawn.clone();

    let split = split([slot(rect(0.0, 0.0, 400.0, 800.0)), first, second, across]);

    assert_eq!(places(&split), [(1, rect(0.0, 0.0, 128.0, 128.0))]);
    assert_eq!(split.upper[0].display_list, list(drawn));
}

#[test]
fn parts_over_the_same_view_that_need_no_more_room_together_share_a_surface() {
    let split = split([
        slot(rect(0.0, 0.0, 400.0, 800.0)),
        ink(0.0, 790.0, 400.0, 5.0),
        ink(0.0, 795.0, 400.0, 5.0),
        ink(0.0, 100.0, 40.0, 40.0),
        ink(70.0, 100.0, 40.0, 40.0),
        ink(200.0, 100.0, 40.0, 40.0),
    ]);

    assert_eq!(
        places(&split),
        [
            (1, rect(0.0, 790.0, 448.0, 64.0)),
            (1, rect(0.0, 100.0, 128.0, 64.0)),
            (1, rect(200.0, 100.0, 64.0, 64.0))
        ]
    );
}

#[test]
fn past_four_surfaces_the_two_over_the_same_view_that_grow_least_by_it_are_joined() {
    let split = split([
        slot(rect(0.0, 0.0, 400.0, 800.0)),
        ink(0.0, 0.0, 400.0, 40.0),
        ink(0.0, 200.0, 40.0, 40.0),
        ink(100.0, 200.0, 40.0, 40.0),
        ink(300.0, 400.0, 40.0, 40.0),
        ink(0.0, 700.0, 400.0, 40.0),
    ]);

    assert_eq!(
        places(&split),
        [
            (1, rect(0.0, 0.0, 448.0, 64.0)),
            (1, rect(0.0, 200.0, 192.0, 64.0)),
            (1, rect(300.0, 400.0, 64.0, 64.0)),
            (1, rect(0.0, 700.0, 448.0, 64.0))
        ]
    );
    assert_eq!(split.faults, []);
}

#[test]
fn a_frame_past_four_surfaces_with_none_to_join_keeps_them_all_and_says_so() {
    let over_views_one_by_one = [0.0_f32, 100.0, 200.0, 300.0, 400.0]
        .into_iter()
        .flat_map(|top| [slot(rect(0.0, top, 60.0, 30.0)), ink(10.0, top, 20.0, 20.0)]);

    let split = split(over_views_one_by_one);

    assert_eq!(
        places(&split),
        [
            (1, rect(10.0, 0.0, 64.0, 64.0)),
            (2, rect(10.0, 100.0, 64.0, 64.0)),
            (3, rect(10.0, 200.0, 64.0, 64.0)),
            (4, rect(10.0, 300.0, 64.0, 64.0)),
            (5, rect(10.0, 400.0, 64.0, 64.0))
        ]
    );
    assert_eq!(split.faults, [SurfaceFault::MoreSurfacesThanAllowed]);
}

#[test]
fn a_small_change_of_size_keeps_the_size_of_the_surface() {
    let size_over_a_view = |width: f32, height: f32| {
        let split = split([
            slot(rect(0.0, 0.0, 400.0, 800.0)),
            ink(10.0, 10.0, width, height),
        ]);
        split.upper[0].rect.size
    };

    assert_eq!(size_over_a_view(65.0, 20.0), Size::new(128.0, 64.0));
    assert_eq!(size_over_a_view(100.0, 64.0), Size::new(128.0, 64.0));
    assert_eq!(size_over_a_view(128.0, 64.0), Size::new(128.0, 64.0));
    assert_eq!(size_over_a_view(129.0, 65.0), Size::new(192.0, 128.0));
}

#[test]
fn a_surface_starts_on_a_whole_device_pixel_and_its_size_is_in_points() {
    let whole = list([
        slot(rect(0.0, 0.0, 400.0, 800.0)),
        ink(10.4, 20.0, 65.0, 20.0),
    ]);

    let split = split_at(2.0, &whole);

    assert_eq!(places(&split), [(1, rect(9.5, 19.5, 128.0, 64.0))]);
}

#[test]
fn what_shows_nothing_in_the_area_needs_no_surface() {
    let clear = Group::new(list([ink(0.0, 0.0, 400.0, 800.0)])).faded(0);
    let split = split([
        slot(rect(0.0, 0.0, 400.0, 800.0)),
        ink(400.0, 0.0, 100.0, 800.0),
        DisplayItem::Clip {
            rect: rect(0.0, 0.0, 50.0, 50.0),
            corner_radius: 0.0,
            items: list([ink(60.0, 0.0, 50.0, 50.0)]),
        },
        DisplayItem::Group(clear),
    ]);

    assert_eq!(split.upper, []);
}

#[test]
fn a_view_that_shows_nothing_is_met_by_no_drawing() {
    let clear = Group::new(list([slot(rect(0.0, 0.0, 400.0, 800.0))])).faded(0);

    let split = split([DisplayItem::Group(clear), ink(0.0, 0.0, 50.0, 50.0)]);

    assert_eq!(split.main, list([ink(0.0, 0.0, 50.0, 50.0)]));
    assert_eq!(split.upper, []);
}

const fn selection_views(rect: Rect) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        key: SlotKey(1),
        view: PlatformView::SelectionViews,
        rect,
        takes_presses: true,
    })
}

#[test]
fn drawing_beside_the_selection_views_that_a_handle_can_reach_lies_over_them() {
    let split = split([
        selection_views(rect(100.0, 100.0, 200.0, 40.0)),
        ink(100.0, 70.0, 200.0, 20.0),
        ink(100.0, 150.0, 200.0, 20.0),
        ink(100.0, 200.0, 200.0, 20.0),
    ]);

    assert_eq!(split.main, list([ink(100.0, 200.0, 200.0, 20.0)]));
    assert_eq!(places(&split), [(1, rect(100.0, 70.0, 256.0, 128.0))]);
}

#[test]
fn a_handle_reaches_32_points_past_the_text() {
    let drawn_past_the_text = |distance: f32| {
        split([
            selection_views(rect(100.0, 100.0, 200.0, 40.0)),
            ink(100.0, 140.0 + distance, 200.0, 20.0),
        ])
    };

    assert_eq!(
        places(&drawn_past_the_text(31.0)),
        [(1, rect(100.0, 171.0, 256.0, 64.0))]
    );
    assert_eq!(places(&drawn_past_the_text(32.0)), []);
}

#[test]
fn the_top_of_a_sheet_lies_over_the_selection_views_of_a_field_scrolled_under_it() {
    let field_scrolled_to = |y: f32| {
        split([
            DisplayItem::Clip {
                rect: rect(0.0, 60.0, 400.0, 700.0),
                corner_radius: 0.0,
                items: list([selection_views(rect(20.0, y, 300.0, 40.0))]),
            },
            ink(0.0, 0.0, 400.0, 50.0),
        ])
    };

    assert_eq!(places(&field_scrolled_to(120.0)), []);
    for y in [40.0, 5.0] {
        assert_eq!(
            places(&field_scrolled_to(y)),
            [(1, rect(0.0, 0.0, 448.0, 64.0))]
        );
    }
}

#[test]
fn selection_views_that_are_faded_away_are_still_met_since_the_platform_shows_them_whole() {
    let clear = Group::new(list([selection_views(rect(0.0, 0.0, 400.0, 800.0))])).faded(0);

    let split = split([DisplayItem::Group(clear), ink(0.0, 0.0, 50.0, 50.0)]);

    assert_eq!(places(&split), [(1, rect(0.0, 0.0, 64.0, 64.0))]);
}

#[test]
fn a_view_is_met_where_the_groups_around_it_scale_it_to() {
    let scaled = Group::new(list([slot(rect(100.0, 100.0, 60.0, 60.0))]))
        .scaled(Scaling::new(Point::new(100.0, 100.0), 0.5));

    let split = split([
        DisplayItem::Group(scaled),
        ink(130.0, 130.0, 30.0, 30.0),
        ink(100.0, 100.0, 30.0, 30.0),
    ]);

    assert_eq!(split.main, list([ink(130.0, 130.0, 30.0, 30.0)]));
    assert_eq!(places(&split), [(1, rect(100.0, 100.0, 64.0, 64.0))]);
}

#[test]
fn a_fading_group_that_holds_no_slot_is_drawn_on_one_surface() {
    let fading = DisplayItem::Group(
        Group::new(list([
            ink(0.0, 0.0, 20.0, 20.0),
            ink(200.0, 0.0, 20.0, 20.0),
        ]))
        .faded(100),
    );

    let split = split([slot(rect(0.0, 0.0, 60.0, 30.0)), fading.clone()]);

    assert_eq!(split.main, DisplayList::new());
    assert_eq!(split.upper[0].display_list, list([fading]));
    assert_eq!(split.faults, []);
}

#[test]
fn a_group_that_fades_around_a_view_is_reported_only_when_it_is_drawn_on_several_surfaces() {
    let fading_around = |behind: DisplayItem, in_front: DisplayItem| {
        let items = list([behind, slot(rect(0.0, 0.0, 60.0, 30.0)), in_front]);
        split([DisplayItem::Group(Group::new(items).faded(100))]).faults
    };

    assert_eq!(
        fading_around(ink(0.0, 0.0, 200.0, 30.0), ink(100.0, 0.0, 20.0, 20.0)),
        []
    );
    assert_eq!(
        fading_around(ink(0.0, 0.0, 200.0, 30.0), ink(10.0, 0.0, 20.0, 20.0)),
        [SurfaceFault::GroupFadedInParts]
    );
}

#[test]
fn a_fading_group_that_draws_nothing_behind_its_view_is_faded_on_one_surface() {
    let clipped_away = DisplayItem::Clip {
        rect: rect(0.0, 0.0, 50.0, 50.0),
        corner_radius: 0.0,
        items: list([ink(60.0, 0.0, 50.0, 50.0)]),
    };

    for draws_nothing in [ink(500.0, 0.0, 20.0, 20.0), clipped_away] {
        let items = list([
            draws_nothing,
            slot(rect(0.0, 0.0, 60.0, 30.0)),
            ink(10.0, 0.0, 20.0, 20.0),
        ]);

        let split = split([DisplayItem::Group(Group::new(items).faded(100))]);

        assert_eq!(places(&split), [(1, rect(10.0, 0.0, 64.0, 64.0))]);
        assert_eq!(split.faults, []);
    }
}

#[test]
fn a_list_with_no_slot_makes_no_typeface_which_only_the_splitter_s_debug_text_shows() {
    let mut splitter = SurfaceSplitter::default();

    splitter.split(&list([ink(0.0, 0.0, 400.0, 800.0)]), AREA, Scale(1.0));

    assert_eq!(
        format!("{splitter:?}"),
        format!("{:?}", SurfaceSplitter::default())
    );
}

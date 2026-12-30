use drawing::{
    ClippedPlace, Colour, DisplayItem, DisplayList, Group, LaidPlatformView, Layer,
    PasteControlColours, PlatformView, PlatformViewSlot, RoundedClip, SlotKey,
};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};

const INK: Colour = Colour::opaque(28, 27, 24);

const fn fill(x: f32, y: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(4.0, 2.0)),
        colour: INK,
    }
}

const COLOURS: PasteControlColours = PasteControlColours {
    ink: INK,
    fill: Colour::opaque(255, 254, 252),
};

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

const fn slot(view: PlatformView, x: f32, y: f32) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        key: SlotKey(7),
        view,
        rect: rect(x, y, 100.0, 40.0),
        takes_presses: true,
    })
}

const fn selection_views(x: f32, y: f32) -> DisplayItem {
    slot(PlatformView::SelectionViews, x, y)
}

const fn paste_control(x: f32, y: f32) -> DisplayItem {
    slot(PlatformView::PasteControl(COLOURS), x, y)
}

const fn laid(view: PlatformView, x: f32, y: f32) -> LaidPlatformView {
    LaidPlatformView {
        key: SlotKey(7),
        view,
        place: ClippedPlace {
            rect: rect(x, y, 100.0, 40.0),
            clips: Vec::new(),
        },
        opacity: 255,
        scaling: Scaling::NONE,
        takes_presses: true,
    }
}

const fn laid_paste_control(x: f32, y: f32) -> LaidPlatformView {
    laid(PlatformView::PasteControl(COLOURS), x, y)
}

fn grouped(item: DisplayItem) -> Group {
    Group::new(list(vec![item]))
}

const fn clip(rect: Rect, corner_radius: f32) -> RoundedClip {
    RoundedClip {
        rect,
        corner_radius,
    }
}

fn clipped(clip: RoundedClip, item: DisplayItem) -> DisplayItem {
    DisplayItem::Clip {
        rect: clip.rect,
        corner_radius: clip.corner_radius,
        items: list(vec![item]),
    }
}

fn list(items: Vec<DisplayItem>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

const fn layer(key: u64) -> Layer {
    Layer {
        key,
        content_number: 1,
        covered: Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 600.0)),
    }
}

#[test]
#[should_panic(expected = "a platform view slot inside a group that is turned")]
fn a_slot_deep_inside_a_turned_group_is_refused() {
    let turned = grouped(DisplayItem::Group(grouped(paste_control(0.0, 0.0))))
        .turned(Turn::new(Point::new(0.0, 0.0), 10.0));
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Group(turned));
}

#[test]
fn a_view_fades_with_every_group_around_it() {
    let inner = grouped(paste_control(0.0, 0.0)).faded(128);
    let frame = list(vec![DisplayItem::Group(
        grouped(DisplayItem::Group(inner)).faded(100),
    )]);

    assert_eq!(
        frame.slots(),
        [LaidPlatformView {
            opacity: 50,
            ..laid_paste_control(0.0, 0.0)
        }]
    );
}

#[test]
fn a_view_is_scaled_by_the_group_around_it_about_that_group_s_point_as_its_offset_moves_it() {
    let group = grouped(paste_control(10.0, 20.0))
        .scaled(Scaling::new(Point::new(50.0, 60.0), 0.5))
        .moved(Vector::new(100.0, 200.0));

    assert_eq!(
        list(vec![DisplayItem::Group(group)]).slots(),
        [LaidPlatformView {
            scaling: Scaling::new(Point::new(150.0, 260.0), 0.5),
            ..laid_paste_control(110.0, 220.0)
        }]
    );
}

#[test]
fn a_view_in_two_scaled_groups_is_scaled_once_by_both() {
    let inner = grouped(paste_control(0.0, 0.0)).scaled(Scaling::new(Point::new(70.0, 0.0), 0.5));
    let outer =
        grouped(DisplayItem::Group(inner)).scaled(Scaling::new(Point::new(0.0, 140.0), 0.25));

    assert_eq!(
        list(vec![DisplayItem::Group(outer)]).slots(),
        [LaidPlatformView {
            scaling: Scaling::new(Point::new(10.0, 120.0), 0.125),
            ..laid_paste_control(0.0, 0.0)
        }]
    );
}

#[test]
fn a_view_in_a_group_that_undoes_the_scaling_of_the_one_around_it_is_only_moved() {
    let inner = grouped(paste_control(0.0, 0.0)).scaled(Scaling::new(Point::new(0.0, 0.0), 2.0));
    let outer =
        grouped(DisplayItem::Group(inner)).scaled(Scaling::new(Point::new(20.0, 40.0), 0.5));

    assert_eq!(
        list(vec![DisplayItem::Group(outer)]).slots(),
        [laid_paste_control(10.0, 20.0)]
    );
}

#[test]
fn a_view_is_clipped_by_every_clip_around_it_the_outermost_first() {
    let capsule = clip(rect(10.0, 0.0, 200.0, 50.0), 25.0);
    let panel = clip(rect(0.0, 0.0, 120.0, 300.0), 10.0);
    let moved = Group::new(list(vec![clipped(capsule, paste_control(20.0, 5.0))]))
        .moved(Vector::new(5.0, 6.0));

    let slots = list(vec![clipped(panel, DisplayItem::Group(moved))]).slots();

    assert_eq!(
        slots[0].place,
        ClippedPlace {
            rect: rect(25.0, 11.0, 100.0, 40.0),
            clips: vec![panel, clip(rect(15.0, 6.0, 200.0, 50.0), 25.0)],
        }
    );
    assert_eq!(slots[0].place.shown(), Some(rect(25.0, 11.0, 95.0, 40.0)));
}

fn clips_kept_of(outer: RoundedClip, inner: RoundedClip) -> Vec<RoundedClip> {
    let frame = list(vec![clipped(
        outer,
        clipped(inner, paste_control(0.0, 0.0)),
    )]);
    frame.slots().remove(0).place.clips
}

#[test]
fn a_clip_that_another_lies_wholly_within_is_left_out() {
    let area = clip(rect(0.0, 0.0, 400.0, 600.0), 0.0);
    let capsule = clip(rect(10.0, 0.0, 200.0, 50.0), 25.0);
    let round_room = clip(rect(0.0, 0.0, 400.0, 400.0), 40.0);
    let square_in_its_corner = clip(rect(2.0, 2.0, 50.0, 50.0), 0.0);
    let square_in_its_middle = clip(rect(100.0, 100.0, 50.0, 50.0), 0.0);

    assert_eq!(clips_kept_of(area, capsule), [capsule]);
    assert_eq!(clips_kept_of(capsule, area), [capsule]);
    assert_eq!(
        clips_kept_of(round_room, square_in_its_middle),
        [square_in_its_middle]
    );
    assert_eq!(
        clips_kept_of(round_room, square_in_its_corner),
        [round_room, square_in_its_corner]
    );
}

#[test]
fn a_tall_clip_rounded_by_more_than_half_its_width_keeps_the_rounder_clip_around_it() {
    let around = clip(rect(0.0, 0.0, 200.0, 200.0), 20.0);
    let tall_in_its_corner = clip(rect(0.0, 0.0, 20.0, 50.0), 25.0);

    assert_eq!(
        clips_kept_of(around, tall_in_its_corner),
        [around, clip(rect(0.0, 0.0, 20.0, 50.0), 10.0)]
    );
}

#[test]
fn two_clips_with_square_corners_are_one_where_they_overlap() {
    assert_eq!(
        clips_kept_of(
            clip(rect(0.0, 0.0, 60.0, 60.0), 0.0),
            clip(rect(20.0, 10.0, 100.0, 20.0), 0.0)
        ),
        [clip(rect(20.0, 10.0, 40.0, 20.0), 0.0)]
    );
}

#[test]
fn a_clip_around_a_scaled_group_stays_put_as_the_view_in_it_is_scaled() {
    let scaled = grouped(paste_control(0.0, 0.0)).scaled(Scaling::new(Point::new(40.0, 0.0), 0.5));
    let frame = list(vec![clipped(
        clip(rect(30.0, 10.0, 20.0, 8.0), 4.0),
        DisplayItem::Group(scaled),
    )]);

    assert_eq!(
        frame.slots()[0].place.clips,
        [clip(rect(20.0, 20.0, 40.0, 16.0), 8.0)]
    );
}

#[test]
#[should_panic(expected = "a platform view slot inside a layer group other than the root")]
fn a_slot_inside_a_layer_group_other_than_the_root_is_refused() {
    let pane = Group::new(list(vec![selection_views(0.0, 0.0)])).layered(layer(2));
    let root = Group::new(list(vec![DisplayItem::Group(pane)])).layered(layer(1));
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Group(root));
}

#[test]
#[should_panic(expected = "a platform view slot inside a layer group other than the root")]
fn a_slot_inside_a_clipped_layer_group_is_refused() {
    let content = Group::new(list(vec![selection_views(0.0, 0.0)])).layered(layer(2));
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 600.0)),
        corner_radius: 0.0,
        items: list(vec![DisplayItem::Group(content)]),
    });
}

#[test]
fn a_list_without_slots_is_one_stretch_of_itself() {
    let frame = list(vec![
        fill(0.0, 0.0),
        DisplayItem::Group(Group::new(list(vec![fill(1.0, 1.0)])).faded(100)),
    ]);

    let split = frame.split_at_slots();

    assert_eq!(split.slots, Vec::new());
    assert_eq!(frame.slots(), Vec::new());
    assert_eq!(split.stretches, vec![frame]);
}

#[test]
fn slots_split_the_list_into_the_stretches_between_them_each_slot_in_the_app_area() {
    let pane = Group::new(list(vec![
        fill(1.0, 1.0),
        selection_views(5.0, 6.0),
        fill(2.0, 2.0),
    ]))
    .moved(Vector::new(10.0, 20.0));
    let root = Group::new(list(vec![
        fill(0.0, 0.0),
        DisplayItem::Group(pane),
        fill(3.0, 3.0),
        paste_control(30.0, 40.0),
    ]))
    .layered(layer(1));
    let frame = list(vec![DisplayItem::Group(root)]);

    let split = frame.split_at_slots();

    assert_eq!(frame.slots(), split.slots);
    assert_eq!(
        split.slots,
        vec![
            laid(PlatformView::SelectionViews, 15.0, 26.0),
            laid_paste_control(30.0, 40.0),
        ]
    );
    let first_pane = Group::new(list(vec![fill(1.0, 1.0)])).moved(Vector::new(10.0, 20.0));
    let second_pane = Group::new(list(vec![fill(2.0, 2.0)])).moved(Vector::new(10.0, 20.0));
    assert_eq!(
        split.stretches,
        vec![
            list(vec![DisplayItem::Group(
                Group::new(list(vec![fill(0.0, 0.0), DisplayItem::Group(first_pane)]))
                    .layered(layer(1))
            )]),
            list(vec![DisplayItem::Group(
                Group::new(list(vec![DisplayItem::Group(second_pane), fill(3.0, 3.0)]))
                    .layered(layer(1))
            )]),
            DisplayList::new(),
        ]
    );
}

#[test]
fn a_moved_slot_moves_its_place() {
    assert_eq!(
        paste_control(30.0, 40.0).moved_by(Vector::new(-20.0, 5.0)),
        paste_control(10.0, 45.0)
    );
}

#[test]
fn a_list_split_around_the_selection_views_alone_keeps_a_fading_group_that_holds_another_view_whole()
 {
    let toolbar = Group::new(list(vec![
        fill(1.0, 1.0),
        paste_control(30.0, 40.0),
        fill(2.0, 2.0),
    ]))
    .faded(100);
    let frame = list(vec![
        fill(0.0, 0.0),
        selection_views(0.0, 0.0),
        DisplayItem::Group(toolbar.clone()),
    ]);

    assert_eq!(
        frame.around_selection_views(),
        Some((
            list(vec![fill(0.0, 0.0)]),
            list(vec![DisplayItem::Group(toolbar)])
        ))
    );
}

#[test]
fn a_list_with_no_selection_views_slot_has_nothing_around_one() {
    let frame = list(vec![fill(0.0, 0.0), paste_control(30.0, 40.0)]);

    assert_eq!(frame.around_selection_views(), None);
}

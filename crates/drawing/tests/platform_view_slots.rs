use drawing::{
    ClippedPlace, Colour, DisplayItem, DisplayList, Group, Layer, PlatformPasteControl,
    PlatformViewSlot,
};
use geometry::{Point, Rect, Scaling, Size, Vector};

const INK: Colour = Colour::opaque(28, 27, 24);

const ROOT_KEY_IN_SECOND_STRETCH: u64 = 13_254_165_369_098_851_020;

const fn fill(x: f32, y: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(4.0, 2.0)),
        colour: INK,
    }
}

const fn place(x: f32, y: f32) -> ClippedPlace {
    let rect = Rect::new(Point::new(x, y), Size::new(100.0, 40.0));
    ClippedPlace {
        rect,
        clip: rect,
        clip_corner_radius: 0.0,
    }
}

const fn selection_views(x: f32, y: f32) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot::SelectionViews(place(x, y)))
}

fn paste_control(x: f32, y: f32) -> PlatformPasteControl {
    PlatformPasteControl {
        place: place(x, y),
        ink: INK,
        fill: Colour::opaque(255, 254, 252),
        opacity: 200,
        scaling: Scaling::new(Point::new(x + 50.0, y + 20.0), 0.5),
        takes_presses: false,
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
#[should_panic(expected = "a platform view slot inside a group that is scaled, turned or faded")]
fn a_slot_inside_a_fading_group_is_refused() {
    let faded = Group::new(list(vec![fill(0.0, 0.0), selection_views(0.0, 0.0)])).faded(128);
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Group(faded));
}

#[test]
#[should_panic(expected = "a platform view slot inside a group that is scaled, turned or faded")]
fn a_slot_deep_inside_a_scaled_group_is_refused() {
    let plain = Group::new(list(vec![selection_views(0.0, 0.0)]));
    let scaled = Group::new(list(vec![DisplayItem::Group(plain)]))
        .scaled(Scaling::new(Point::new(0.0, 0.0), 0.5));
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Group(scaled));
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
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(30.0, 40.0))),
    ]))
    .layered(layer(1));
    let frame = list(vec![DisplayItem::Group(root)]);

    let split = frame.split_at_slots();

    assert_eq!(frame.slots(), split.slots);
    assert_eq!(
        split.slots,
        vec![
            PlatformViewSlot::SelectionViews(place(15.0, 26.0)),
            PlatformViewSlot::PasteControl(paste_control(30.0, 40.0)),
        ]
    );
    let first_pane = Group::new(list(vec![fill(1.0, 1.0)])).moved(Vector::new(10.0, 20.0));
    let second_pane = Group::new(list(vec![fill(2.0, 2.0)])).moved(Vector::new(10.0, 20.0));
    assert_eq!(
        split.stretches,
        vec![
            list(vec![DisplayItem::Group(
                Group::new(list(vec![fill(0.0, 0.0), DisplayItem::Group(first_pane)])).layered(
                    Layer {
                        content_number: 2_381_761_099_373_589_948,
                        ..layer(1)
                    }
                )
            )]),
            list(vec![DisplayItem::Group(
                Group::new(list(vec![DisplayItem::Group(second_pane), fill(3.0, 3.0)])).layered(
                    Layer {
                        content_number: 1_892_280_412_738_325_062,
                        ..layer(ROOT_KEY_IN_SECOND_STRETCH)
                    }
                )
            )]),
            DisplayList::new(),
        ]
    );
}

#[test]
fn a_slot_moved_by_a_vector_moves_its_place_and_the_point_it_is_scaled_about() {
    let moved =
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(30.0, 40.0)))
            .moved_by(Vector::new(-20.0, 5.0));

    assert_eq!(
        moved,
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(10.0, 45.0)))
    );
}

#[test]
fn the_stretches_around_the_selection_views_slot_are_joined_into_the_list_under_it_and_the_list_over_it()
 {
    let frame = list(vec![
        fill(0.0, 0.0),
        selection_views(0.0, 0.0),
        fill(1.0, 1.0),
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(30.0, 40.0))),
        fill(2.0, 2.0),
    ]);

    assert_eq!(
        frame.split_at_slots().around_selection_views(),
        Some((
            list(vec![fill(0.0, 0.0)]),
            list(vec![fill(1.0, 1.0), fill(2.0, 2.0)])
        ))
    );
}

#[test]
fn a_list_with_no_selection_views_slot_has_nothing_around_one() {
    let frame = list(vec![
        fill(0.0, 0.0),
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(30.0, 40.0))),
    ]);

    assert_eq!(frame.split_at_slots().around_selection_views(), None);
}

#[test]
fn a_list_gives_its_paste_control_slot_in_its_top_level_coordinates() {
    let frame = list(vec![
        selection_views(0.0, 0.0),
        DisplayItem::Group(
            Group::new(list(vec![DisplayItem::PlatformViewSlot(
                PlatformViewSlot::PasteControl(paste_control(30.0, 40.0)),
            )]))
            .moved(Vector::new(-20.0, 5.0)),
        ),
    ]);

    assert_eq!(frame.paste_control_slot(), Some(paste_control(10.0, 45.0)));
    assert_eq!(
        list(vec![selection_views(0.0, 0.0)]).paste_control_slot(),
        None
    );
}

#[test]
fn a_layer_group_split_at_slots_has_a_key_of_its_own_in_each_stretch_and_one_that_is_not_split_keeps_its_key()
 {
    let whole = Group::new(list(vec![fill(4.0, 4.0)])).layered(layer(2));
    let root = Group::new(list(vec![
        fill(0.0, 0.0),
        selection_views(0.0, 0.0),
        DisplayItem::Group(whole),
        DisplayItem::PlatformViewSlot(PlatformViewSlot::PasteControl(paste_control(30.0, 40.0))),
        fill(3.0, 3.0),
    ]))
    .layered(layer(1));

    let split = list(vec![DisplayItem::Group(root)]).split_at_slots();

    let keys: Vec<Vec<u64>> = split.stretches.iter().map(layer_keys).collect();
    assert_eq!(
        keys,
        vec![
            vec![1],
            vec![ROOT_KEY_IN_SECOND_STRETCH, 2],
            vec![1_504_367_516_292_067_631],
        ]
    );
}

fn layer_keys(display_list: &DisplayList) -> Vec<u64> {
    let mut keys = Vec::new();
    for item in display_list.items() {
        if let DisplayItem::Group(group) = item {
            keys.extend(group.layer.map(|layer| layer.key));
            keys.extend(layer_keys(&group.items));
        }
    }
    keys
}

#[test]
fn a_list_knows_whether_a_layer_group_is_anywhere_in_it() {
    let plain = Group::new(list(vec![fill(0.0, 0.0)]));
    let inside = DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 600.0)),
        corner_radius: 0.0,
        items: list(vec![DisplayItem::Group(plain.clone().layered(layer(2)))]),
    };

    assert!(!list(vec![DisplayItem::Group(plain)]).holds_layer_group());
    assert!(list(vec![DisplayItem::Group(Group::new(list(vec![inside])))]).holds_layer_group());
}

fn content_numbers_of_stretches(items: Vec<DisplayItem>) -> Vec<u64> {
    let root = Group::new(list(items)).layered(layer(1));
    list(vec![DisplayItem::Group(root)])
        .split_at_slots()
        .stretches
        .iter()
        .filter_map(|stretch| match stretch.items().first() {
            Some(DisplayItem::Group(group)) => group.layer.map(|layer| layer.content_number),
            _ => None,
        })
        .collect()
}

#[test]
fn a_part_of_a_split_layer_group_has_another_content_number_when_the_slots_around_it_lie_elsewhere()
{
    let (below, above) = (fill(1.0, 1.0), fill(2.0, 2.0));
    let slot = selection_views(0.0, 0.0);

    let whole = content_numbers_of_stretches(vec![below.clone(), above.clone()]);
    let between = content_numbers_of_stretches(vec![below.clone(), slot.clone(), above.clone()]);
    let first = content_numbers_of_stretches(vec![slot, below.clone(), above.clone()]);
    let slot_moved_on_the_screen =
        content_numbers_of_stretches(vec![below, selection_views(7.0, 9.0), above]);

    assert_eq!(whole, [1]);
    assert_eq!(between, slot_moved_on_the_screen);
    assert_ne!(between[0], whole[0]);
    assert_ne!(between[1], first[0]);
}

#[test]
fn a_part_of_a_split_layer_group_with_nothing_cut_off_it_keeps_the_groups_content_number() {
    let item = fill(1.0, 1.0);
    let slot = selection_views(0.0, 0.0);

    let slot_after = content_numbers_of_stretches(vec![item.clone(), slot.clone()]);
    let slot_before = content_numbers_of_stretches(vec![slot, item]);

    assert_eq!(slot_after, [1]);
    assert_eq!(slot_before, [1]);
}

#[test]
fn a_group_or_a_clip_that_holds_only_a_slot_is_no_item_a_later_slot_lies_after() {
    let slot = || selection_views(0.0, 0.0);
    let in_a_group = DisplayItem::Group(Group::new(list(vec![slot()])));
    let in_a_clip = DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 40.0)),
        corner_radius: 0.0,
        items: list(vec![slot()]),
    };
    let drawn = [fill(1.0, 1.0), fill(2.0, 2.0)];
    let last_part = |items: Vec<DisplayItem>| content_numbers_of_stretches(items).pop();

    for holding_a_slot in [in_a_group, in_a_clip] {
        let [first, second] = drawn.clone();
        let after_the_first = last_part(vec![slot(), first.clone(), slot(), second.clone()]);
        let before_the_first = last_part(vec![
            holding_a_slot.clone(),
            slot(),
            first.clone(),
            second.clone(),
        ]);
        let after_the_first_with_it_wrapped =
            last_part(vec![holding_a_slot, first, slot(), second]);

        assert_ne!(before_the_first, after_the_first);
        assert_eq!(after_the_first_with_it_wrapped, after_the_first);
    }
}

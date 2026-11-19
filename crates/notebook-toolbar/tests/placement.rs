use geometry::{Insets, Point, Rect, Size};
use host_contract::PointerKind;
use notebook_model::{BlockId, Id, Selection, TextOffset, TextPosition, Time};
use notebook_toolbar::{
    toolbar_reach_below_caret,
    SelectionOnScreen, ToolbarPlacement, ToolbarRoom, placement_input,
    selection_keeps_toolbar_place,
};

fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn previous() -> BlockId {
    id(3)
}

fn first() -> BlockId {
    id(2)
}

fn at(block: BlockId, offset: usize) -> TextPosition {
    TextPosition {
        block,
        offset: TextOffset::new(&"x".repeat(40), offset).expect("an offset in the text"),
    }
}

fn span(block: BlockId, from: usize, to: usize) -> Selection {
    Selection {
        anchor: at(block, from),
        head: at(block, to),
    }
}

fn between(anchor: (BlockId, usize), head: (BlockId, usize)) -> Selection {
    Selection {
        anchor: at(anchor.0, anchor.1),
        head: at(head.0, head.1),
    }
}

fn comes_before(one: TextPosition, other: TextPosition) -> bool {
    let place = |block: BlockId| usize::from(block != previous());
    (place(one.block), one.offset.get()) < (place(other.block), other.offset.get())
}

fn word() -> Selection {
    span(first(), 4, 15)
}

const fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(left, top), Size::new(width, height))
}

struct Case {
    pointer: PointerKind,
    selection: Selection,
    rect: Rect,
    block_tops: Vec<(BlockId, f32)>,
    room: ToolbarRoom,
    toolbar: Size,
}

impl Case {
    fn desktop() -> Self {
        Self {
            pointer: PointerKind::Mouse,
            selection: word(),
            rect: rect(400.0, 300.0, 200.0, 20.0),
            block_tops: vec![(first(), 290.0)],
            room: ToolbarRoom {
                area: Size::new(1000.0, 800.0),
                covered: Insets::ZERO,
                keyboard: None,
            },
            toolbar: Size::new(300.0, 36.0),
        }
    }

    fn touch() -> Self {
        Self {
            pointer: PointerKind::Finger,
            selection: word(),
            rect: rect(100.0, 200.0, 120.0, 22.0),
            block_tops: vec![(first(), 196.0)],
            room: phone_room(Some(300.0)),
            toolbar: Size::new(366.0, 44.0),
        }
    }

    fn caret_on_touch() -> Self {
        Self {
            selection: span(first(), 5, 5),
            rect: rect(150.0, 200.0, 2.0, 22.0),
            toolbar: Size::new(200.0, 44.0),
            ..Self::touch()
        }
    }

    fn at(self, rect: Rect) -> Self {
        Self { rect, ..self }
    }

    fn place(&self, placement: &mut ToolbarPlacement) -> Option<(f32, f32)> {
        let block_top = |block: BlockId| {
            self.block_tops
                .iter()
                .find(|(each, _)| *each == block)
                .map(|(_, top)| *top)
        };
        let input = placement_input(
            self.pointer,
            SelectionOnScreen {
                selection: self.selection,
                rect: self.rect,
                block_top: &block_top,
                comes_before: &comes_before,
            },
            self.room,
            self.toolbar,
        );
        placement
            .place(&input)
            .map(|top_left| (top_left.x, top_left.y))
    }

    fn placed(&self) -> Option<(f32, f32)> {
        self.place(&mut ToolbarPlacement::default())
    }
}

fn phone_room(keyboard_height: Option<f32>) -> ToolbarRoom {
    ToolbarRoom {
        area: Size::new(390.0, 844.0),
        covered: Insets::new(47.0, 0.0, 34.0, 0.0),
        keyboard: keyboard_height.map(|height| rect(0.0, 844.0 - height, 390.0, height)),
    }
}

#[test]
fn a_mouse_floats_the_toolbar_8_pixels_above_the_selection_centred_on_it() {
    assert_eq!(Case::desktop().placed(), Some((350.0, 256.0)));
}

#[test]
fn the_toolbar_stays_12_pixels_inside_the_left_and_right_edges() {
    assert_eq!(
        Case::desktop().at(rect(0.0, 300.0, 100.0, 20.0)).placed(),
        Some((12.0, 256.0))
    );
    assert_eq!(
        Case::desktop().at(rect(900.0, 300.0, 100.0, 20.0)).placed(),
        Some((688.0, 256.0))
    );
}

#[test]
fn a_toolbar_wider_than_the_app_area_keeps_to_the_left_edge() {
    let case = Case {
        toolbar: Size::new(1000.0, 36.0),
        ..Case::desktop()
    };
    assert_eq!(case.placed(), Some((12.0, 256.0)));
}

#[test]
fn a_mouse_floats_the_toolbar_above_when_the_room_above_is_exactly_enough() {
    assert_eq!(
        Case::desktop().at(rect(400.0, 44.0, 200.0, 20.0)).placed(),
        Some((350.0, 0.0))
    );
}

#[test]
fn under_a_covered_top_the_toolbar_floats_above_only_when_it_clears_the_covered_part() {
    let covered = |top| Case {
        room: ToolbarRoom {
            covered: Insets::new(32.0, 0.0, 0.0, 0.0),
            ..Case::desktop().room
        },
        ..Case::desktop().at(rect(400.0, top, 200.0, 20.0))
    };
    assert_eq!(covered(76.0).placed(), Some((350.0, 32.0)));
    assert_eq!(covered(75.0).placed(), Some((350.0, 103.0)));
}

#[test]
fn a_mouse_floats_the_toolbar_8_pixels_below_the_selection_when_there_is_no_room_above() {
    assert_eq!(
        Case::desktop().at(rect(400.0, 20.0, 200.0, 20.0)).placed(),
        Some((350.0, 48.0))
    );
}

#[test]
fn below_a_selection_taller_than_the_app_area_the_toolbar_keeps_inside_it() {
    assert_eq!(
        Case::desktop().at(rect(400.0, 30.0, 200.0, 780.0)).placed(),
        Some((350.0, 764.0))
    );
}

#[test]
fn a_toolbar_that_would_lie_outside_the_app_area_is_not_shown() {
    assert_eq!(
        Case::desktop()
            .at(rect(400.0, -500.0, 200.0, 20.0))
            .placed(),
        None
    );
}

#[test]
fn the_same_selection_keeps_the_toolbar_while_its_block_reflows_moving_it_only_to_clear_the_text() {
    let mut placement = ToolbarPlacement::default();
    let places: Vec<Option<(f32, f32)>> = [
        rect(400.0, 300.0, 200.0, 20.0),
        rect(380.0, 320.0, 260.0, 30.0),
        rect(380.0, 280.0, 260.0, 40.0),
        rect(380.0, 20.0, 260.0, 30.0),
    ]
    .into_iter()
    .map(|reflowed| {
        Case {
            rect: reflowed,
            ..Case::desktop()
        }
        .place(&mut placement)
    })
    .collect();
    assert_eq!(
        places,
        [
            Some((350.0, 256.0)),
            Some((350.0, 256.0)),
            Some((350.0, 244.0)),
            Some((350.0, 58.0)),
        ]
    );
}

#[test]
fn a_block_moved_by_the_app_carries_the_toolbar_with_it() {
    let mut placement = ToolbarPlacement::default();
    Case::desktop().place(&mut placement);
    let moved = Case {
        block_tops: vec![(first(), 390.0)],
        ..Case::desktop().at(rect(400.0, 400.0, 200.0, 20.0))
    };
    assert_eq!(moved.place(&mut placement), Some((350.0, 356.0)));
}

#[test]
fn a_toolbar_that_changes_width_stays_centred_where_it_was_and_only_the_edges_push_it_sideways() {
    let mut placement = ToolbarPlacement::default();
    let places: Vec<Option<(f32, f32)>> = [10.0, 300.0, 700.0, 1000.0]
        .into_iter()
        .map(|width| {
            Case {
                toolbar: Size::new(width, 36.0),
                ..Case::desktop()
            }
            .place(&mut placement)
        })
        .collect();
    assert_eq!(
        places[1..],
        [
            Some((350.0, 256.0)),
            Some((150.0, 256.0)),
            Some((12.0, 256.0))
        ]
    );
}

#[test]
fn a_narrower_app_area_places_the_toolbar_afresh_on_the_rewrapped_selection() {
    let rewrapped = || Case::desktop().at(rect(100.0, 300.0, 120.0, 20.0));
    let mut same_width = ToolbarPlacement::default();
    Case::desktop().place(&mut same_width);
    let mut narrower = same_width.clone();
    let narrower_case = Case {
        room: ToolbarRoom {
            area: Size::new(700.0, 800.0),
            ..Case::desktop().room
        },
        ..rewrapped()
    };
    assert_eq!(rewrapped().place(&mut same_width), Some((350.0, 256.0)));
    assert_eq!(narrower_case.place(&mut narrower), Some((12.0, 256.0)));
}

#[test]
fn a_selection_that_does_not_overlap_the_last_centres_the_toolbar_on_it_again() {
    let mut placement = ToolbarPlacement::default();
    Case::desktop().place(&mut placement);
    let elsewhere = Case {
        selection: span(first(), 16, 30),
        ..Case::desktop().at(rect(380.0, 300.0, 260.0, 20.0))
    };
    assert_eq!(elsewhere.place(&mut placement), Some((360.0, 256.0)));
}

#[test]
fn a_finger_floats_the_toolbar_below_the_selection_handles_clamped_to_the_edges() {
    assert_eq!(Case::touch().placed(), Some((12.0, 254.0)));
}

#[test]
fn a_finger_leaves_room_for_the_system_menu_below_when_it_has_no_room_above_the_selection() {
    assert_eq!(
        Case::touch().at(rect(100.0, 80.0, 120.0, 22.0)).placed(),
        Some((12.0, 200.0))
    );
    assert_eq!(
        Case::touch().at(rect(100.0, 114.0, 120.0, 22.0)).placed(),
        Some((12.0, 234.0))
    );
}

#[test]
fn a_finger_floats_the_toolbar_above_the_system_menu_when_the_keyboard_covers_the_room_below() {
    assert_eq!(
        Case::touch().at(rect(100.0, 480.0, 120.0, 22.0)).placed(),
        Some((12.0, 362.0))
    );
}

#[test]
fn with_no_keyboard_a_finger_keeps_the_toolbar_clear_of_the_covered_bottom() {
    let case = Case {
        room: phone_room(None),
        ..Case::touch().at(rect(100.0, 790.0, 120.0, 22.0))
    };
    assert_eq!(case.placed(), Some((12.0, 672.0)));
}

#[test]
fn a_finger_sits_the_toolbar_on_the_keyboard_when_neither_side_has_room() {
    assert_eq!(
        Case::touch().at(rect(100.0, 150.0, 120.0, 340.0)).placed(),
        Some((12.0, 500.0))
    );
    assert_eq!(
        Case::touch().at(rect(100.0, 60.0, 120.0, 500.0)).placed(),
        Some((12.0, 500.0))
    );
}

#[test]
fn a_toolbar_with_no_room_between_the_covered_top_and_the_keyboard_is_not_shown() {
    let case = Case {
        room: phone_room(Some(780.0)),
        ..Case::touch().at(rect(100.0, 50.0, 120.0, 22.0))
    };
    assert_eq!(case.placed(), None);
}

#[test]
fn a_finger_hides_the_toolbar_while_the_selection_is_under_the_covered_top_or_the_keyboard() {
    for top in [-200.0, 20.0, 600.0] {
        assert_eq!(
            Case::touch().at(rect(100.0, top, 120.0, 22.0)).placed(),
            None
        );
    }
}

#[test]
fn a_finger_floats_a_carets_toolbar_below_its_line_and_handle_with_no_room_for_a_menu() {
    assert_eq!(Case::caret_on_touch().placed(), Some((51.0, 254.0)));
}

#[test]
fn a_finger_floats_a_carets_toolbar_above_its_line_when_the_keyboard_covers_the_room_below() {
    assert_eq!(
        Case::caret_on_touch()
            .at(rect(150.0, 480.0, 2.0, 22.0))
            .placed(),
        Some((51.0, 428.0))
    );
}

#[test]
fn a_kind_change_at_a_caret_keeps_the_toolbar_and_a_caret_moved_along_takes_it_along() {
    let mut placement = ToolbarPlacement::default();
    let tapped = Case::caret_on_touch().place(&mut placement);
    let titled = Case::caret_on_touch()
        .at(rect(170.0, 213.0, 2.0, 34.0))
        .place(&mut placement);
    let moved = Case {
        selection: span(first(), 9, 9),
        ..Case::caret_on_touch().at(rect(250.0, 213.0, 2.0, 34.0))
    }
    .place(&mut placement);
    assert_eq!(
        [tapped, titled, moved],
        [
            Some((51.0, 254.0)),
            Some((51.0, 254.0)),
            Some((151.0, 279.0))
        ]
    );
}

#[test]
fn a_carets_toolbar_stays_above_its_line_while_the_keyboard_falls() {
    let mut placement = ToolbarPlacement::default();
    let places: Vec<Option<(f32, f32)>> = [Some(300.0), Some(200.0), Some(1.0)]
        .into_iter()
        .map(|keyboard| {
            Case {
                room: phone_room(keyboard),
                ..Case::caret_on_touch().at(rect(150.0, 480.0, 2.0, 22.0))
            }
            .place(&mut placement)
        })
        .collect();
    assert_eq!(places, [Some((51.0, 428.0)); 3]);
}

#[test]
fn the_same_selection_a_range_from_the_same_anchor_or_over_the_last_and_a_range_grown_from_the_caret_keep_its_place()
 {
    let caret = span(first(), 5, 5);
    let held: Vec<bool> = [
        (word(), word()),
        (word(), span(first(), 4, 20)),
        (word(), span(first(), 4, 9)),
        (word(), between((first(), 4), (previous(), 3))),
        (word(), span(first(), 10, 30)),
        (word(), span(first(), 12, 2)),
        (caret, span(first(), 5, 12)),
        (caret, span(first(), 5, 1)),
    ]
    .into_iter()
    .map(|(was, now)| selection_keeps_toolbar_place(was, now, &comes_before))
    .collect();
    assert_eq!(held, [true; 8]);
}

#[test]
fn a_range_that_only_touches_or_misses_the_last_a_range_away_from_the_caret_a_collapse_and_a_moved_caret_place_afresh()
 {
    let caret = span(first(), 5, 5);
    let held: Vec<bool> = [
        (word(), span(first(), 15, 20)),
        (word(), span(first(), 16, 30)),
        (word(), between((previous(), 0), (previous(), 3))),
        (caret, span(first(), 6, 12)),
        (word(), span(first(), 4, 4)),
        (word(), span(first(), 15, 15)),
        (caret, span(first(), 9, 9)),
    ]
    .into_iter()
    .map(|(was, now)| selection_keeps_toolbar_place(was, now, &comes_before))
    .collect();
    assert_eq!(held, [false; 7]);
}

fn near_top() -> Case {
    Case {
        block_tops: vec![(first(), 10.0)],
        ..Case::desktop().at(rect(400.0, 20.0, 200.0, 20.0))
    }
}

fn grown_back(first_top: Option<f32>) -> Case {
    let mut block_tops = vec![(previous(), -20.0)];
    block_tops.extend(first_top.map(|top| (first(), top)));
    Case {
        selection: between((first(), 4), (previous(), 3)),
        block_tops,
        ..Case::desktop().at(rect(300.0, -10.0, 300.0, 50.0))
    }
}

#[test]
fn a_selection_grown_back_into_the_block_before_keeps_the_toolbar_measured_from_the_block_it_was_placed_by()
 {
    let mut placement = ToolbarPlacement::default();
    near_top().place(&mut placement);
    let grown = grown_back(Some(10.0)).place(&mut placement);
    let reflowed = grown_back(Some(30.0)).place(&mut placement);
    assert_eq!(
        [grown, reflowed],
        [Some((350.0, 48.0)), Some((350.0, 68.0))]
    );
}

#[test]
fn a_kept_place_whose_block_is_not_laid_out_places_afresh_at_the_grown_selection() {
    let mut placement = ToolbarPlacement::default();
    near_top().place(&mut placement);
    assert_eq!(grown_back(None).place(&mut placement), Some((300.0, 48.0)));
}

#[test]
fn a_toolbar_under_a_caret_reaches_past_the_handle_with_a_finger_and_8_pixels_below_with_a_mouse() {
    let toolbar = Size::new(316.0, 76.0);
    assert_eq!(
        [
            toolbar_reach_below_caret(PointerKind::Finger, toolbar),
            toolbar_reach_below_caret(PointerKind::Mouse, toolbar),
        ],
        [108.0, 84.0]
    );
}

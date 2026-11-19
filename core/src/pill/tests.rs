use super::*;

fn line(x: f64, y: f64, width: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height: 22.0,
    }
}

const ROOM: Room = Room {
    top: 1000.0,
    bottom: 1400.0,
    width: 375.0,
};

fn caret(offset: usize) -> Selection {
    Selection {
        anchor: offset,
        focus: offset,
        upstream: false,
    }
}

fn range(anchor: usize, focus: usize) -> Selection {
    Selection {
        anchor,
        focus,
        upstream: false,
    }
}

fn request(selection: Selection, bounds: Rect, menu: Option<Rect>) -> Request {
    Request {
        selection,
        bounds,
        room: ROOM,
        menu,
    }
}

fn menu(y: f64) -> Rect {
    Rect {
        x: 40.0,
        y,
        width: 300.0,
        height: 46.0,
    }
}

#[test]
fn a_caret_pill_sits_below_the_line_past_the_handles_centred_on_it() {
    let (pill, latch) = place(&request(caret(5), line(150.0, 1144.0, 60.0), None), None);
    assert_eq!(pill.side, Side::Below);
    assert_eq!(pill.rect.y, 1144.0 + 22.0 + 16.0 + 8.0);
    assert_eq!(pill.rect.x, 180.0 - width() / 2.0);
    assert_eq!(latch.top, pill.rect.y);
}

#[test]
fn a_range_leaves_room_for_the_menu_uikit_puts_below_it() {
    let (pill, _) = place(&request(range(1, 9), line(100.0, 1030.0, 80.0), None), None);
    assert_eq!(pill.side, Side::Below);
    assert_eq!(pill.rect.y, 1030.0 + 22.0 + 16.0 + 8.0 + 56.0);
}

#[test]
fn a_range_low_on_the_screen_goes_above_with_room_for_the_menu() {
    let (pill, _) = place(&request(range(1, 9), line(100.0, 1320.0, 80.0), None), None);
    assert_eq!(pill.side, Side::Above);
    assert_eq!(pill.rect.y, 1320.0 - 8.0 - 44.0 - 56.0);
}

#[test]
fn a_measured_menu_on_the_pill_moves_it_below_the_menu() {
    let selection = range(1, 9);
    let bounds = line(100.0, 1100.0, 80.0);
    let (before, latch) = place(&request(selection, bounds, None), None);
    assert_eq!(before.rect.y, 1146.0 + 56.0);
    let (after, latch) = place(&request(selection, bounds, Some(menu(1190.0))), Some(latch));
    assert_eq!(after.side, Side::Below);
    assert_eq!(after.rect.y, 1190.0 + 46.0 + 8.0);
    let (closed, _) = place(&request(selection, bounds, None), Some(latch));
    assert_eq!(closed.rect.y, after.rect.y);
}

#[test]
fn a_menu_that_leaves_no_room_below_sends_the_pill_above() {
    let selection = range(1, 9);
    let bounds = line(100.0, 1250.0, 80.0);
    let (pill, _) = place(&request(selection, bounds, Some(menu(1300.0))), None);
    assert_eq!(pill.side, Side::Above);
    assert_eq!(pill.rect.y, 1250.0 - 8.0 - 44.0 - 56.0);
}

#[test]
fn a_menu_away_from_the_pill_changes_nothing() {
    let selection = caret(4);
    let bounds = line(100.0, 1100.0, 2.0);
    let (pill, latch) = place(&request(selection, bounds, None), None);
    let (again, _) = place(&request(selection, bounds, Some(menu(1040.0))), Some(latch));
    assert_eq!(again, pill);
}

#[test]
fn growing_a_selection_from_the_same_anchor_keeps_the_pill_still() {
    let (first, latch) = place(&request(range(10, 14), line(100.0, 1100.0, 40.0), None), None);
    let (grown, _) = place(&request(range(10, 30), Rect { x: 20.0, y: 1100.0, width: 300.0, height: 22.0 }, None), Some(latch));
    assert_eq!(grown.rect, first.rect);
}

#[test]
fn a_selection_elsewhere_is_placed_fresh() {
    let (_, latch) = place(&request(range(10, 14), line(100.0, 1100.0, 40.0), None), None);
    let (moved, _) = place(&request(range(200, 204), line(100.0, 1200.0, 40.0), None), Some(latch));
    assert_eq!(moved.rect.y, 1200.0 + 22.0 + 24.0 + 56.0);
}

#[test]
fn a_grown_selection_that_covers_the_pill_pushes_it_clear() {
    let (_, latch) = place(&request(range(10, 14), line(100.0, 1100.0, 40.0), None), None);
    let taller = Rect { x: 20.0, y: 1100.0, width: 300.0, height: 88.0 };
    let (pill, _) = place(&request(range(10, 60), taller, None), Some(latch));
    assert_eq!(pill.rect.y, 1100.0 + 88.0 + 16.0);
}

#[test]
fn the_keyboard_rising_over_a_latched_pill_moves_it() {
    let (pill, latch) = place(&request(caret(3), line(100.0, 1300.0, 2.0), None), None);
    assert_eq!(pill.side, Side::Below);
    let lower = Request {
        room: Room { bottom: 1340.0, ..ROOM },
        ..request(caret(3), line(100.0, 1300.0, 2.0), None)
    };
    let (moved, _) = place(&lower, Some(latch));
    assert_eq!(moved.side, Side::Above);
    assert_eq!(moved.rect.y, 1300.0 - 8.0 - 44.0);
}

#[test]
fn nothing_fits_clamps_the_pill_inside_the_room() {
    let tall = Rect { x: 20.0, y: 900.0, width: 300.0, height: 600.0 };
    let (pill, _) = place(&request(range(1, 900), tall, None), None);
    assert_eq!(pill.side, Side::Below);
    assert_eq!(pill.rect.y, 1400.0 - 8.0 - 44.0);
}

#[test]
fn the_pill_is_clamped_to_the_side_margins() {
    let (left, _) = place(&request(caret(1), line(20.0, 1100.0, 10.0), None), None);
    assert_eq!(left.rect.x, 12.0);
    let (right, _) = place(&request(caret(1), line(350.0, 1100.0, 10.0), None), None);
    assert_eq!(right.rect.x + right.rect.width, 375.0 - 12.0);
}

#[test]
fn the_slots_tile_the_pill_inside_its_inset() {
    let (pill, _) = place(&request(caret(1), line(100.0, 1100.0, 50.0), None), None);
    assert_eq!(pill.slots[0].x, pill.rect.x + 4.0);
    assert_eq!(pill.slots[3].x + pill.slots[3].width, pill.rect.x + pill.rect.width - 4.0);
    assert!(pill.slots.windows(2).all(|pair| pair[0].x + pair[0].width == pair[1].x));
    assert!(pill.slots.iter().all(|slot| slot.y == pill.rect.y + 4.0 && slot.height == 36.0));
}

#[test]
fn same_key_follows_the_shipping_rule() {
    assert!(same_key(range(4, 9), range(4, 9)));
    assert!(same_key(caret(4), range(4, 12)));
    assert!(same_key(range(4, 9), range(6, 20)));
    assert!(!same_key(range(4, 9), caret(6)));
    assert!(!same_key(range(4, 9), range(10, 12)));
    assert!(!same_key(caret(4), caret(5)));
}

const VIEW: View = View {
    offset: 1000.0,
    height: 800.0,
    inset_top: 50.0,
    inset_bottom: 300.0,
    content: 100_000.0,
};

#[test]
fn a_caret_low_on_the_page_scrolls_until_the_pill_room_clears_the_keyboard() {
    let target = reveal(line(20.0, 1450.0, 2.0), VIEW);
    assert_eq!(target, 1000.0 + 1472.0 + 76.0 - 1500.0);
}

#[test]
fn a_caret_with_the_room_below_it_does_not_scroll() {
    assert_eq!(reveal(line(20.0, 1300.0, 2.0), VIEW), 1000.0);
}

#[test]
fn a_caret_above_the_top_band_scrolls_down_to_it_with_a_margin() {
    assert_eq!(reveal(line(20.0, 1020.0, 2.0), VIEW), 1000.0 - (1050.0 - 1012.0));
}

#[test]
fn reveal_never_scrolls_past_the_ends() {
    let start = View { offset: 0.0, ..VIEW };
    assert_eq!(reveal(line(20.0, 2.0, 2.0), start), -50.0);
    let end = View { content: 1600.0, ..VIEW };
    assert_eq!(reveal(line(20.0, 1590.0, 2.0), end), 1600.0 - 800.0 + 300.0);
}

#[test]
fn pill_layer_is_985_by_301_pixels_at_3x() {
    assert_eq!(layer_pixels(3.0), (985, 301));
}

#[test]
fn pill_layer_starts_on_a_device_pixel_with_the_shadow_margin() {
    let frame = layer_frame(
        Rect {
            x: 51.5,
            y: 416.0,
            width: 272.0,
            height: 44.0,
        },
        3.0,
    );
    assert_eq!((frame.x * 3.0, frame.y * 3.0), (70.0, 1164.0));
    assert_eq!((frame.width * 3.0, frame.height * 3.0), (985.0, 301.0));
}

#[test]
fn pill_layer_rounds_a_fractional_origin_down_and_still_holds_the_margin() {
    let frame = layer_frame(
        Rect {
            x: 91.4,
            y: 214.2,
            width: 272.0,
            height: 44.0,
        },
        3.0,
    );
    assert_eq!((frame.x * 3.0, frame.y * 3.0), (190.0, 558.0));
    assert!(frame.x + frame.width >= 91.4 + 272.0 + LAYER_MARGIN);
    assert!(frame.y + frame.height >= 214.2 + 44.0 + LAYER_MARGIN);
}

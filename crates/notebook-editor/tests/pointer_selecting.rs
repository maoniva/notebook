use std::ops::Range;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, ModifierKey, Modifiers, PointerButton};
use notebook_editor::{
    Action, PointerSelecting, RightClicked, SelectingBy, SelectingPress, TextUnitsAt,
};
use notebook_model::{
    BlockId, Id, Selection, SelectionEnd, TextOffset, TextPosition, TextSelection, Time,
};

const TEXT: &str = "one two three";
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(500);
const VIEWPORT_HEIGHT: u32 = 100;

fn block() -> BlockId {
    BlockId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [1; 10]))
}

fn at(byte: usize) -> TextPosition {
    TextPosition::new(
        block(),
        TextOffset::new(TEXT, byte).expect("a character boundary"),
    )
}

fn end_at(byte: usize) -> SelectionEnd {
    SelectionEnd::Text(at(byte))
}

fn from_to(anchor: usize, head: usize) -> Selection {
    Selection::of_text(TextSelection {
        anchor: at(anchor),
        head: at(head),
    })
}

struct LineOfTenPixelCharacters;

impl TextUnitsAt for LineOfTenPixelCharacters {
    fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<SelectionEnd>> {
        let byte = (0..=TEXT.len())
            .min_by_key(|byte| {
                (point.x / 10.0 - f32::from(u8::try_from(*byte).unwrap_or(u8::MAX)))
                    .abs()
                    .to_bits()
            })
            .unwrap_or(0);
        match by {
            SelectingBy::Character => Some(end_at(byte)..end_at(byte)),
            SelectingBy::Word => {
                let start = TEXT[..byte].rfind(' ').map_or(0, |space| space + 1);
                let end = TEXT[byte..]
                    .find(' ')
                    .map_or(TEXT.len(), |space| byte + space);
                Some(end_at(start)..end_at(end))
            }
            SelectingBy::Block => Some(end_at(0)..end_at(TEXT.len())),
        }
    }

    fn word_drawn_at(&self, point: Point) -> Option<Range<SelectionEnd>> {
        let pressed = (0..TEXT.len())
            .find(|byte| self.text_is_drawn_at(point, &(end_at(*byte)..end_at(*byte + 1))))?;
        if TEXT[pressed..].starts_with(' ') {
            return None;
        }
        self.text_unit_at(point, SelectingBy::Word)
    }

    fn text_is_drawn_at(&self, point: Point, text: &Range<SelectionEnd>) -> bool {
        let left_edge = |end: SelectionEnd| {
            let byte = end.text_position().text_offset.get();
            f32::from(u8::try_from(byte).unwrap_or(u8::MAX)) * 10.0
        };
        (left_edge(text.start)..left_edge(text.end)).contains(&point.x)
    }

    fn comes_before(&self, one: SelectionEnd, other: SelectionEnd) -> bool {
        one.text_position().text_offset < other.text_position().text_offset
    }
}

const fn press_at(x: f32, millis: u64, modifiers: Modifiers) -> SelectingPress {
    SelectingPress {
        point: Point::new(x, 10.0),
        modifiers,
        time: HostTime(Duration::from_millis(millis)),
        double_click_interval: DOUBLE_CLICK_INTERVAL,
    }
}

#[test]
fn a_press_places_the_caret_under_the_pointer() {
    let mut selecting = PointerSelecting::default();

    let action = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );

    assert_eq!(
        action,
        Some(Action::Press {
            selection: from_to(5, 5),
            button: PointerButton::Primary,
        })
    );
}

#[test]
fn a_double_click_selects_the_word_and_a_triple_click_the_block() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );
    let _ = selecting.release();

    let double = selecting.press(
        press_at(53.0, 200, Modifiers::NONE),
        Some(from_to(5, 5)),
        &LineOfTenPixelCharacters,
    );
    let _ = selecting.release();
    let triple = selecting.press(
        press_at(53.0, 400, Modifiers::NONE),
        Some(from_to(4, 7)),
        &LineOfTenPixelCharacters,
    );

    assert_eq!(
        [double, triple],
        [
            Some(Action::Press {
                selection: from_to(4, 7),
                button: PointerButton::Primary,
            }),
            Some(Action::Press {
                selection: from_to(0, 13),
                button: PointerButton::Primary,
            }),
        ]
    );
}

#[test]
fn a_press_with_shift_extends_the_selection_from_its_anchor() {
    let mut selecting = PointerSelecting::default();

    let action = selecting.press(
        press_at(110.0, 0, Modifiers::NONE.with(ModifierKey::Shift)),
        Some(from_to(2, 2)),
        &LineOfTenPixelCharacters,
    );

    assert_eq!(
        action,
        Some(Action::Press {
            selection: from_to(2, 11),
            button: PointerButton::Primary,
        })
    );
}

#[test]
fn a_drag_moves_the_selection_head_and_a_move_that_leaves_it_gives_nothing() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );

    selecting.follow(Point::new(88.0, 10.0));
    let dragged = selecting.selection_under_pointer(
        Some(from_to(5, 5)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );
    let unchanged = selecting.selection_under_pointer(
        Some(from_to(5, 9)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );
    selecting.follow(Point::new(10.0, 10.0));
    let backward = selecting.selection_under_pointer(
        Some(from_to(5, 9)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );

    assert_eq!(
        [dragged, unchanged, backward],
        [
            Some(Action::DragSelection(from_to(5, 9))),
            None,
            Some(Action::DragSelection(from_to(5, 1))),
        ]
    );
}

#[test]
fn a_drag_after_a_double_click_selects_whole_words() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );
    let _ = selecting.release();
    let _ = selecting.press(
        press_at(52.0, 100, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );

    selecting.follow(Point::new(100.0, 10.0));
    let forward = selecting.selection_under_pointer(
        Some(from_to(4, 7)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );
    selecting.follow(Point::new(10.0, 10.0));
    let backward = selecting.selection_under_pointer(
        Some(from_to(4, 13)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );

    assert_eq!(
        [forward, backward],
        [
            Some(Action::DragSelection(from_to(4, 13))),
            Some(Action::DragSelection(from_to(7, 0))),
        ]
    );
}

#[test]
fn a_move_after_the_release_gives_nothing() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );
    let _ = selecting.release();

    selecting.follow(Point::new(88.0, 10.0));

    assert_eq!(
        selecting.selection_under_pointer(
            Some(from_to(5, 5)),
            &LineOfTenPixelCharacters,
            VIEWPORT_HEIGHT
        ),
        None
    );
}

fn right_click_at(x: f32, selection: Selection) -> Option<RightClicked> {
    PointerSelecting::default().press_secondary(
        Point::new(x, 10.0),
        Some(selection),
        &LineOfTenPixelCharacters,
    )
}

#[test]
fn a_right_click_on_a_word_outside_the_selection_selects_the_word() {
    assert_eq!(
        right_click_at(92.0, from_to(4, 7)),
        Some(RightClicked::Elsewhere(from_to(8, 13)))
    );
    assert_eq!(
        right_click_at(52.0, from_to(5, 5)),
        Some(RightClicked::Elsewhere(from_to(4, 7)))
    );
}

#[test]
fn a_right_click_hides_the_toolbar_alone_on_the_selection_and_presses_elsewhere() {
    assert_eq!(RightClicked::OnSelection.action(), Action::HideToolbar);
    assert_eq!(
        RightClicked::Elsewhere(from_to(8, 13)).action(),
        Action::Press {
            selection: from_to(8, 13),
            button: PointerButton::Secondary,
        }
    );
}

#[test]
fn a_right_click_beside_the_words_puts_a_caret_there() {
    assert_eq!(
        right_click_at(72.0, from_to(0, 3)),
        Some(RightClicked::Elsewhere(from_to(7, 7)))
    );
    assert_eq!(
        right_click_at(300.0, from_to(0, 3)),
        Some(RightClicked::Elsewhere(from_to(13, 13)))
    );
}

#[test]
fn a_right_click_on_a_selection_of_characters_keeps_it() {
    assert_eq!(
        right_click_at(52.0, from_to(7, 4)),
        Some(RightClicked::OnSelection)
    );
    assert_eq!(
        right_click_at(41.0, from_to(4, 7)),
        Some(RightClicked::OnSelection)
    );
    assert_eq!(
        right_click_at(69.0, from_to(4, 7)),
        Some(RightClicked::OnSelection)
    );
}

#[test]
fn a_right_click_right_beside_a_selection_does_not_count_as_on_it() {
    assert_eq!(
        right_click_at(38.0, from_to(4, 7)),
        Some(RightClicked::Elsewhere(from_to(4, 4)))
    );
    assert_eq!(
        right_click_at(71.0, from_to(4, 7)),
        Some(RightClicked::Elsewhere(from_to(7, 7)))
    );
    assert_eq!(
        right_click_at(300.0, from_to(8, 13)),
        Some(RightClicked::Elsewhere(from_to(13, 13)))
    );
}

#[test]
fn a_right_click_between_two_clicks_keeps_them_from_counting_as_a_double_click() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );
    let _ = selecting.release();
    let _ = selecting.press_secondary(
        Point::new(52.0, 10.0),
        Some(from_to(5, 5)),
        &LineOfTenPixelCharacters,
    );

    let after = selecting.press(
        press_at(52.0, 200, Modifiers::NONE),
        Some(from_to(5, 5)),
        &LineOfTenPixelCharacters,
    );

    assert_eq!(
        after,
        Some(Action::Press {
            selection: from_to(5, 5),
            button: PointerButton::Primary,
        })
    );
}

#[test]
fn releasing_a_press_gives_the_release_and_releasing_none_gives_nothing() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );

    let released = selecting.release();
    let released_again = selecting.release();

    assert_eq!(released, Some(Action::ReleasePress { after_drag: false }));
    assert_eq!(released_again, None);
}

#[test]
fn a_release_says_whether_its_own_press_dragged_the_selection() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );
    selecting.follow(Point::new(82.0, 10.0));
    let _ = selecting.selection_under_pointer(
        Some(from_to(5, 5)),
        &LineOfTenPixelCharacters,
        VIEWPORT_HEIGHT,
    );
    let after_the_drag = selecting.release();
    let _ = selecting.press(
        press_at(52.0, 2000, Modifiers::NONE),
        Some(from_to(5, 8)),
        &LineOfTenPixelCharacters,
    );
    let after_the_next_click = selecting.release();

    assert_eq!(
        after_the_drag,
        Some(Action::ReleasePress { after_drag: true })
    );
    assert_eq!(
        after_the_next_click,
        Some(Action::ReleasePress { after_drag: false })
    );
}

#[test]
fn a_cancelled_press_gives_no_release() {
    let mut selecting = PointerSelecting::default();
    let _ = selecting.press(
        press_at(52.0, 0, Modifiers::NONE),
        None,
        &LineOfTenPixelCharacters,
    );

    selecting.cancel();

    assert!(!selecting.is_pressed());
    assert_eq!(selecting.release(), None);
}

use geometry::Vector;
use host_contract::{HostTime, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase, Scrolling};
use notebook_editor::ViewportScrolling;
use notebook_model::{Id, NoteId, Time};
use notebook_view::{NoteEntry, NoteViewMargins, NotebookView};
use std::time::Duration;

const LINE_HEIGHT: u16 = 26;

fn tall_notebook_view() -> NotebookView {
    NotebookView::new(
        vec![NoteEntry {
            id: NoteId::new(Id::new(Time::from_unix_millis(0), [1; 10])),
            block_count: 100,
            exact_height: None,
            estimated_height: 2_000,
        }],
        NoteViewMargins {
            top_margin: 40,
            bottom_margin: 40,
            separator_height: 1,
            room_above_short_note_percent: 40,
        },
        300,
    )
}

const AT_START: HostTime = HostTime(Duration::ZERO);

const fn wheel(delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        delta,
        phase: ScrollPhase::Wheel,
        position: geometry::Point::new(0.0, 0.0),
        modifiers: Modifiers::NONE,
    }
}

const fn lines(y: f32) -> ScrollEvent {
    wheel(ScrollDelta::Lines(Vector::new(0.0, y)))
}

const fn pixels(y: f32) -> ScrollEvent {
    wheel(ScrollDelta::Pixels(Vector::new(0.0, y)))
}

fn linux_scrolling() -> ViewportScrolling {
    ViewportScrolling::new(Scrolling::AppMomentum, LINE_HEIGHT)
}

#[test]
fn a_click_of_the_wheel_moves_the_viewport_three_text_lines() {
    let mut view = tall_notebook_view();
    let mut scrolling = linux_scrolling();

    let moved = scrolling.scroll(&mut view, lines(1.0), AT_START);

    assert!(moved);
    assert_eq!(view.viewport_offset(), 78);
}

#[test]
fn fractions_of_a_pixel_are_carried_until_they_make_a_whole_one() {
    let mut view = tall_notebook_view();
    let mut scrolling = linux_scrolling();

    let first = scrolling.scroll(&mut view, pixels(0.75), AT_START);
    let first_offset = view.viewport_offset();
    let second = scrolling.scroll(&mut view, pixels(0.75), AT_START);

    assert!(!first);
    assert_eq!(first_offset, 0);
    assert!(second);
    assert_eq!(view.viewport_offset(), 1);
}

#[test]
fn scrolling_up_at_the_start_does_not_move_the_viewport() {
    let mut view = tall_notebook_view();
    let mut scrolling = linux_scrolling();

    let moved = scrolling.scroll(&mut view, lines(-1.0), AT_START);

    assert!(!moved);
    assert_eq!(view.viewport_offset(), 0);
}

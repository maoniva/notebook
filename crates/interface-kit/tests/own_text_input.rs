use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, Composition, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, WritingDirection,
};
use interface_kit::{DrawContext, GroupNumbers, Leaf, View, column, leaf};

use crate::view_tree::{Action, Values, sized, started_app};

#[derive(Default)]
pub struct OneWord {
    written: String,
}

impl TextInputDocument for OneWord {
    fn text_len(&self) -> InputOffset {
        InputOffset(self.written.len())
    }

    fn text_in_range(&self, _: InputRange) -> String {
        self.written.clone()
    }

    fn selection(&self) -> InputSelection {
        InputSelection::default()
    }

    fn composing_range(&self) -> Option<InputRange> {
        None
    }

    fn line_rects(&self, _: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn character_rects(&self, _: InputRange) -> Vec<RangeRect> {
        Vec::new()
    }

    fn caret_rect(&self, _: InputOffset) -> Rect {
        Rect::new(Point::new(5.0, 5.0), Size::new(2.0, 10.0))
    }

    fn offset_at_point(&self, _: Point) -> InputOffset {
        InputOffset(0)
    }

    fn unit_boundary(&self, _: InputOffset, _: TextUnit, _: TextDirection) -> Option<InputOffset> {
        None
    }

    fn writing_direction(&self, _: InputOffset) -> WritingDirection {
        WritingDirection::LeftToRight
    }

    fn has_step_to_undo(&self) -> bool {
        false
    }

    fn has_step_to_redo(&self) -> bool {
        false
    }

    fn replace_range(&mut self, _: InputRange, text: &str) {
        self.written.push_str(text);
    }

    fn replace_range_as_own_step(&mut self, _: InputRange, text: &str) {
        self.written = format!("{text}, as its own step");
    }

    fn set_composing(&mut self, _: Composition) {}

    fn end_composing(&mut self) {}

    fn set_selection(&mut self, _: InputSelection) {}
}

pub struct OwnInputHolder {
    pub holds: Cell<bool>,
    pub document: RefCell<OneWord>,
}

impl<A: 'static> Leaf<A> for OwnInputHolder {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn holds_own_text_input(&self) -> bool {
        self.holds.get()
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.document.borrow_mut(), |document| {
            document as &mut dyn TextInputDocument
        }))
    }
}

thread_local! {
    static HOLDS: Cell<bool> = const { Cell::new(true) };
}

fn own_input_holder() -> View<Action> {
    leaf(
        "own input holder",
        OwnInputHolder {
            holds: Cell::new(HOLDS.with(Cell::get)),
            document: RefCell::new(OneWord::default()),
        },
    )
}

fn below_a_box(holder: View<Action>) -> View<Action> {
    column((column(()).style(sized(100.0, 40.0)), holder))
}

fn holder_below_a_box(_: &Values) -> View<Action> {
    below_a_box(own_input_holder())
}

fn holder_with_moved_content_below_a_box(values: &Values) -> View<Action> {
    below_a_box(
        own_input_holder().group_numbers_from(values.inner_shown, |_| GroupNumbers {
            content_offset: Vector::new(0.0, -500.0),
            ..GroupNumbers::NONE
        }),
    )
}

#[test]
fn a_leaf_that_holds_its_own_text_input_lends_its_document_without_the_focus_in_its_own_coordinates()
 {
    HOLDS.with(|holds| holds.set(true));
    let mut app = started_app(holder_below_a_box, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(crate::view_tree::frame_at(0));

    let document = app.text_input().expect("the holder lends its document");
    document.replace_range(InputRange::default(), "Milk");

    assert_eq!(document.text_in_range(InputRange::default()), "Milk");
    assert_eq!(
        document.caret_rect(InputOffset(0)),
        Rect::new(Point::new(5.0, 45.0), Size::new(2.0, 10.0))
    );
}

#[test]
fn the_document_of_a_leaf_whose_content_is_moved_answers_from_its_view_s_corner() {
    HOLDS.with(|holds| holds.set(true));
    let mut app = started_app(
        holder_with_moved_content_below_a_box,
        Size::new(200.0, 200.0),
        1.0,
    );
    app.draw_frame(crate::view_tree::frame_at(0));

    let document = app.text_input().expect("the holder lends its document");
    document.replace_range(InputRange::default(), "Milk");

    assert_eq!(
        document.caret_rect(InputOffset(0)),
        Rect::new(Point::new(5.0, 45.0), Size::new(2.0, 10.0))
    );
}

#[test]
fn a_word_the_platform_puts_in_reaches_the_document_of_a_leaf_as_its_own_step() {
    HOLDS.with(|holds| holds.set(true));
    let mut app = started_app(holder_below_a_box, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(crate::view_tree::frame_at(0));

    let document = app.text_input().expect("the holder lends its document");
    document.replace_range_as_own_step(InputRange::default(), "Milk");

    assert_eq!(
        document.text_in_range(InputRange::default()),
        "Milk, as its own step"
    );
}

#[test]
fn a_leaf_that_does_not_hold_its_own_text_input_lends_nothing_without_the_focus() {
    HOLDS.with(|holds| holds.set(false));
    let mut app = started_app(holder_below_a_box, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(crate::view_tree::frame_at(0));

    assert!(app.text_input().is_none());
}

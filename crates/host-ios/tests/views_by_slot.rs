use std::cell::RefCell;

use host_contract::SlotKey;
use host_ios::ViewsBySlot;

const MODE: SlotKey = SlotKey(11);
const FONT: SlotKey = SlotKey(12);
const WEIGHT: SlotKey = SlotKey(13);

#[derive(Default)]
struct Stack {
    views: ViewsBySlot<&'static str>,
    made: Vec<&'static str>,
    put: Vec<(&'static str, Option<&'static str>)>,
}

const fn name(key: SlotKey) -> &'static str {
    match key {
        MODE => "mode's",
        FONT => "font's",
        _ => "weight's",
    }
}

impl Stack {
    fn follow(&mut self, slots: &[SlotKey]) {
        let made = RefCell::new(&mut self.made);
        self.views.follow(
            slots,
            |key| {
                made.borrow_mut().push(name(key));
                name(key)
            },
            |view, under| self.put.push((*view, under.copied())),
        );
    }

    fn shown(&self) -> Vec<(SlotKey, &'static str)> {
        (self.views.shown())
            .map(|(key, view)| (key, *view))
            .collect()
    }
}

fn showing(slots: &[SlotKey]) -> Stack {
    let mut stack = Stack::default();
    stack.follow(slots);
    stack.made.clear();
    stack.put.clear();
    stack
}

#[test]
fn each_slot_has_a_view_of_its_own_over_the_one_before() {
    let mut stack = Stack::default();

    stack.follow(&[MODE, FONT]);

    assert_eq!(stack.shown(), [(MODE, "mode's"), (FONT, "font's")]);
    assert_eq!(stack.put, [("mode's", None), ("font's", Some("mode's"))]);
}

#[test]
fn a_slot_that_goes_leaves_the_others_their_views_where_they_are() {
    let mut stack = showing(&[MODE, FONT, WEIGHT]);

    stack.follow(&[FONT, WEIGHT]);

    assert_eq!(stack.shown(), [(FONT, "font's"), (WEIGHT, "weight's")]);
    assert_eq!(stack.views.gone().copied().collect::<Vec<_>>(), ["mode's"]);
    assert_eq!((stack.made, stack.put), (vec![], vec![]));
}

#[test]
fn a_slot_that_comes_back_has_the_view_it_had() {
    let mut stack = showing(&[MODE, FONT]);
    stack.follow(&[FONT]);

    stack.follow(&[MODE, FONT]);

    assert_eq!(stack.shown(), [(MODE, "mode's"), (FONT, "font's")]);
    assert_eq!(stack.views.gone().count(), 0);
    assert_eq!(
        (stack.made, stack.put),
        (vec![], vec![("mode's", None)]),
        "only the view that comes back is put in its place"
    );
}

#[test]
fn a_view_whose_slot_moves_in_front_of_another_is_put_over_it() {
    let mut stack = showing(&[MODE, FONT, WEIGHT]);

    stack.follow(&[FONT, MODE, WEIGHT]);

    assert_eq!(
        stack.shown(),
        [(FONT, "font's"), (MODE, "mode's"), (WEIGHT, "weight's")]
    );
    assert_eq!(stack.put, [("mode's", Some("font's"))]);
}

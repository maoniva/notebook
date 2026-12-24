use std::cell::Cell;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    App, EventOutcome, HostEventKind, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey,
    PointerEvent, PointerPhase,
};
use interface_kit::{DrawContext, Leaf, LeafContext, View, column, leaf};

use crate::support::mouse_at;
use crate::view_tree::{Action, Values, at, started_app};

thread_local! {
    static KEYS_SEEN: Cell<usize> = const { Cell::new(0) };
    static ASKS_FOR_ESCAPE: Cell<bool> = const { Cell::new(false) };
}

struct HeldLeaf;

impl Leaf<Action> for HeldLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        _: &PointerEvent,
        _: HostTime,
        _: &mut LeafContext<'_, Action>,
    ) -> EventOutcome {
        EventOutcome::Handled
    }

    fn takes_escape_while_held(&self) -> bool {
        ASKS_FOR_ESCAPE.get()
    }

    fn key(&self, _: &KeyEvent, _: &mut LeafContext<'_, Action>) -> EventOutcome {
        KEYS_SEEN.set(KEYS_SEEN.get() + 1);
        EventOutcome::Handled
    }
}

fn held_leaf(_: &Values) -> View<Action> {
    column((leaf("held leaf", HeldLeaf),)).named("root")
}

fn escapes_seen_while_held(asks_for_escape: bool) -> usize {
    KEYS_SEEN.set(0);
    ASKS_FOR_ESCAPE.set(asks_for_escape);
    let mut app = started_app(held_leaf, Size::new(300.0, 200.0), 1.0);
    mouse_at(&mut app, 10, PointerPhase::Down, 50.0, 30.0);
    app.handle_event(at(
        20,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Escape),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
    KEYS_SEEN.get()
}

#[test]
fn a_leaf_that_holds_the_pointer_without_the_focus_is_offered_escape_only_when_it_asks_for_it() {
    assert_eq!(escapes_seen_while_held(true), 1);
    assert_eq!(escapes_seen_while_held(false), 0);
}

use std::cell::Cell;
use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    EventOutcome, GestureValues, Haptic, HitKind, HostState, HostTime, Key, KeyEvent, KeyState,
    ModifierKey, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

mod amounts;
mod bar;

pub use amounts::SliderAmounts;

use crate::animation::DragAxis;
use crate::describing::{Role, ValueSteps};
use crate::gesture_values::GestureValuesInEffect;
use crate::kit_scroller::{PressedMove, pressed_move};
use crate::second_press::PointerAt;
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf};

const STEPS_WITH_SHIFT: i64 = 10;

/// A change a [`slider`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderChange {
    /// The amount to show.
    pub value: i64,
    /// Whether it is the change's end. A change while the slider is dragged is not settled; the last one is sent once
    /// more, settled, as the drag ends, and a key's, a double-click's and Escape's are settled at once.
    pub settled: bool,
}

/// How a [`slider`] says an amount and sends a change.
#[derive(Debug)]
pub struct SliderEvents<A> {
    /// The words for an amount, shown on the bar and described as its value.
    pub words: fn(i64) -> String,
    /// The action for a change.
    pub changed: fn(SliderChange) -> A,
}

impl<A> Clone for SliderEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for SliderEvents<A> {}

/// A slider: a rounded bar as wide as it is given that holds its `label` at the leading side and the words of `value`
/// at the trailing side, and is filled from the leading side to the value.
///
/// It keeps no value: it shows `value`, and sends each change through `events`. A press of the mouse sets it to where
/// it lies and a drag follows the pointer, also outside the bar. A finger's sideways drag moves it by as much as the
/// finger moves, an up-and-down drag goes to the scroll view behind it, and a tap does nothing. A drag within a few
/// pixels of the default stays there, and plays a haptic as it lands, on a host that plays them. A double-click or
/// double tap puts it at its default. While it has the keyboard's focus, Left and Right move it a step, with Shift ten,
/// and on past an amount whose words are the ones shown, and Home and End go to its ends, but for during a drag, when
/// they do nothing; Escape during a drag puts back the value from before the drag, wherever the focus is. A press
/// leaves the focus where it was. It is described as a slider labelled `label`, and its view is named `name`.
///
/// # Panics
///
/// On `amounts` whose least is not below its most, whose step is not above zero, or whose default is outside them.
#[must_use]
pub fn slider<A: 'static>(
    name: &'static str,
    label: &'static str,
    value: impl Property<i64>,
    amounts: SliderAmounts,
    events: SliderEvents<A>,
) -> View<A> {
    assert!(
        amounts.are_in_order(),
        "a slider's least, default and most are in order and its step is above zero"
    );
    let value = derived_for_kit("slider value", move || value.read_with(|value| *value));
    let words = derived_for_kit("slider words", move || (events.words)(value.get()));
    let steps = derived_for_kit("slider steps", move || {
        let value = value.get();
        ValueSteps {
            up: value < amounts.most,
            down: value > amounts.least,
        }
    });
    let slider = SliderLeaf {
        label,
        value,
        words,
        words_of: events.words,
        amounts,
        changed: events.changed,
        theme: Reactive::new_for_kit("slider theme", Theme::LIGHT),
        width: Cell::new(0.0),
        double_click_interval: Cell::new(Duration::ZERO),
        gesture_values: Cell::new(GestureValues::LEFT_TO_THE_KIT),
        hold: Cell::new(Hold::Nothing),
        last_press: Cell::new(None),
    };
    leaf(name, slider)
        .named(name)
        .describe(Role::Slider, label)
        .describe_value(words)
        .describe_steps(steps)
}

#[derive(Clone, Copy)]
enum Hold {
    Nothing,
    FingerNotYetMoved { pointer: PointerId, down_at: Point },
    Drag(SliderDrag),
}

#[derive(Clone, Copy)]
struct SliderDrag {
    pointer: PointerId,
    place_from_pointer: f32,
    value_before: i64,
    value_sent: i64,
    sent_unsettled: bool,
}

struct SliderLeaf<A> {
    label: &'static str,
    value: Derived<i64>,
    words: Derived<String>,
    words_of: fn(i64) -> String,
    amounts: SliderAmounts,
    changed: fn(SliderChange) -> A,
    theme: Reactive<Theme>,
    width: Cell<f32>,
    double_click_interval: Cell<Duration>,
    gesture_values: Cell<GestureValues>,
    hold: Cell<Hold>,
    last_press: Cell<Option<PointerAt>>,
}

impl<A> SliderLeaf<A> {
    fn send(&self, value: i64, settled: bool, context: &mut LeafContext<'_, A>) {
        context.send((self.changed)(SliderChange { value, settled }));
    }

    fn settle_at(&self, value: i64, context: &mut LeafContext<'_, A>) {
        if value != self.value.get() {
            self.send(value, true, context);
        }
    }

    fn stepped_to_other_words(&self, value: i64, steps: i64) -> i64 {
        let words = (self.words_of)(value);
        let mut to = self.amounts.stepped(value, steps);
        while (self.words_of)(to) == words {
            let next = self.amounts.stepped(to, steps.signum());
            if next == to {
                break;
            }
            to = next;
        }
        to
    }

    fn double_tap_distance(&self, kind: PointerKind) -> f32 {
        GestureValuesInEffect::of(self.gesture_values.get(), kind).double_tap_distance
    }

    fn follows_last_press(&self, press: PointerAt, kind: PointerKind) -> bool {
        let distance = self.double_tap_distance(kind);
        let interval = self.double_click_interval.get();
        let follows =
            (self.last_press.get()).is_some_and(|last| press.follows(last, interval, distance));
        self.last_press.set((!follows).then_some(press));
        follows
    }

    fn start_drag(&self, pointer: PointerId, place_from_pointer: f32) {
        let value = self.value.get();
        self.hold.set(Hold::Drag(SliderDrag {
            pointer,
            place_from_pointer,
            value_before: value,
            value_sent: value,
            sent_unsettled: false,
        }));
    }

    fn drag_to(&self, x: f32, context: &mut LeafContext<'_, A>) {
        let Hold::Drag(drag) = self.hold.get() else {
            return;
        };
        let place = x + drag.place_from_pointer;
        let catch_distance = f32::from(self.theme.get().sizes.slider_catch_distance);
        let value = (self.amounts).amount_at(place, self.width.get(), catch_distance);
        if value == drag.value_sent {
            return;
        }
        self.send(value, false, context);
        if value == self.amounts.default {
            context.play_haptic(Haptic::Caught);
        }
        self.hold.set(Hold::Drag(SliderDrag {
            value_sent: value,
            sent_unsettled: true,
            ..drag
        }));
    }

    fn end_hold(&self, context: &mut LeafContext<'_, A>) {
        if let Hold::Drag(drag) = self.hold.replace(Hold::Nothing)
            && drag.sent_unsettled
        {
            self.send(drag.value_sent, true, context);
        }
    }

    fn put_back(&self, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let Hold::Drag(drag) = self.hold.get() else {
            return EventOutcome::Ignored;
        };
        self.hold.set(Hold::Nothing);
        self.last_press.set(None);
        if drag.sent_unsettled {
            self.send(drag.value_before, true, context);
        }
        EventOutcome::Handled
    }

    fn press(&self, pointer: &PointerEvent, time: HostTime, context: &mut LeafContext<'_, A>) {
        self.end_hold(context);
        let at = pointer.position;
        if pointer.kind == PointerKind::Finger {
            self.hold.set(Hold::FingerNotYetMoved {
                pointer: pointer.pointer,
                down_at: at,
            });
        } else if self.follows_last_press(PointerAt { time, point: at }, pointer.kind) {
            self.settle_at(self.amounts.default, context);
        } else {
            self.start_drag(pointer.pointer, 0.0);
            self.drag_to(at.x, context);
        }
    }

    fn follow(&self, pointer: &PointerEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        match self.hold.get() {
            Hold::FingerNotYetMoved { down_at, .. } => {
                match pressed_move(DragAxis::X, down_at, pointer.position) {
                    PressedMove::TooShort => {}
                    PressedMove::Along => {
                        let place = self.amounts.place_of(self.value.get(), self.width.get());
                        self.last_press.set(None);
                        self.start_drag(pointer.pointer, place - down_at.x);
                        self.drag_to(pointer.position.x, context);
                    }
                    PressedMove::Across => {
                        self.last_press.set(None);
                        self.hold.set(Hold::Nothing);
                        return EventOutcome::Ignored;
                    }
                }
            }
            Hold::Drag(_) => {
                let distance = self.double_tap_distance(pointer.kind);
                self.last_press.set(
                    (self.last_press.get()).filter(|last| last.is_near(pointer.position, distance)),
                );
                self.drag_to(pointer.position.x, context);
            }
            Hold::Nothing => return EventOutcome::Ignored,
        }
        EventOutcome::Handled
    }

    fn lift(&self, pointer: &PointerEvent, time: HostTime, context: &mut LeafContext<'_, A>) {
        let _ = self.follow(pointer, context);
        if let Hold::FingerNotYetMoved { down_at, .. } = self.hold.get()
            && self.follows_last_press(
                PointerAt {
                    time,
                    point: down_at,
                },
                pointer.kind,
            )
        {
            self.settle_at(self.amounts.default, context);
        }
        self.end_hold(context);
    }

    fn is_held_by(&self, pointer: PointerId) -> bool {
        match self.hold.get() {
            Hold::Nothing => false,
            Hold::FingerNotYetMoved { pointer: held, .. } => held == pointer,
            Hold::Drag(drag) => drag.pointer == pointer,
        }
    }
}

fn key_steps(key: &KeyEvent) -> Option<i64> {
    let steps = if key.modifiers == Modifiers::NONE {
        1
    } else if key.modifiers == Modifiers::NONE.with(ModifierKey::Shift) {
        STEPS_WITH_SHIFT
    } else {
        return None;
    };
    match key.key {
        Key::Named(NamedKey::ArrowLeft) => Some(-steps),
        Key::Named(NamedKey::ArrowRight) => Some(steps),
        _ => None,
    }
}

impl<A: 'static> Leaf<A> for SliderLeaf<A> {
    fn measure(&self) -> Size {
        Size::new(0.0, f32::from(self.theme.get().sizes.slider_height))
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        let size = context.size();
        self.width.set(size.width);
        let filled = self.amounts.place_of(self.value.get(), size.width);
        self.theme.with(|theme| {
            self.words.with(|amount_words| {
                let shown = bar::SliderShown {
                    label: self.label,
                    amount_words,
                    filled,
                };
                bar::draw_slider(&shown, size, theme, display_list);
            });
        });
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        if key.state != KeyState::Pressed {
            return EventOutcome::Ignored;
        }
        if key.key == Key::Named(NamedKey::Escape) {
            return self.put_back(context);
        }
        let value = self.value.get();
        let to = match key.key {
            Key::Named(NamedKey::Home) if key.modifiers == Modifiers::NONE => self.amounts.least,
            Key::Named(NamedKey::End) if key.modifiers == Modifiers::NONE => self.amounts.most,
            _ => match key_steps(key) {
                Some(steps) => self.stepped_to_other_words(value, steps),
                None => return EventOutcome::Ignored,
            },
        };
        if !matches!(self.hold.get(), Hold::Drag(_)) {
            self.settle_at(to, context);
        }
        EventOutcome::Handled
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Down if primary => self.press(pointer, time, context),
            _ if !self.is_held_by(pointer.pointer) => return EventOutcome::Ignored,
            PointerPhase::Move | PointerPhase::Enter => return self.follow(pointer, context),
            PointerPhase::Up if primary => self.lift(pointer, time, context),
            PointerPhase::Cancel => self.end_hold(context),
            PointerPhase::Leave => {}
            PointerPhase::Down | PointerPhase::Up => return EventOutcome::Ignored,
        }
        EventOutcome::Handled
    }

    fn takes_pointer(&self) -> bool {
        true
    }

    fn takes_escape_while_held(&self) -> bool {
        matches!(self.hold.get(), Hold::Drag(_))
    }

    fn keeps_finger_from_scrolling(&self, finger: &PointerEvent) -> bool {
        self.is_held_by(finger.pointer)
            && match self.hold.get() {
                Hold::Nothing => false,
                Hold::FingerNotYetMoved { down_at, .. } => {
                    pressed_move(DragAxis::X, down_at, finger.position) == PressedMove::Along
                }
                Hold::Drag(_) => true,
            }
    }

    fn follow_host(&self, state: &HostState) {
        self.theme.set(Theme::for_host(state));
        self.double_click_interval
            .set(state.preferences.double_click_interval);
        self.gesture_values.set(state.gesture_values);
    }

    fn hit_kind(&self, _: Point) -> Option<HitKind> {
        Some(HitKind::Control)
    }
}

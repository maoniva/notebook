use std::iter::once;
use std::rc::Rc;

use geometry::{Point, Rect};
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, InputChanges, InputOffset,
    KeyEvent, PointerButton, PointerEvent, PointerKind, PointerPhase, SlotKey, TextCommand,
    TextInputDocument, TextInputRequest,
};
use part_timing::time_part;
use reactive_values::revision;

use crate::describing::{ControlId, moved_from_place, moved_to_place};
use crate::keyboard_focus::FocusCause;
use crate::picked_version::{Version, VersionChoice};
use crate::view_tree::kit_app::held_presses::{FingerHeldStill, HeldPress, HeldView, ReleasePress};
use crate::view_tree::kit_app::raising_the_keyboard_again::TakersKeyboard;
use crate::view_tree::kit_app::routing::{cancelled, ends_press};
use crate::view_tree::kit_app::timed_parts::{TEXT_INPUT_CHANGES, WRITTEN_TEXT_INPUT};
use crate::view_tree::kit_app::{KitApp, LeafHold};
use crate::view_tree::leaf::{Leaf, LeafIdentity, holds_text_input, is_same_leaf, leaf_identity};
use crate::view_tree::leaf_context::LeafContext;
use crate::view_tree::leaf_document::LeafDocument;
use crate::view_tree::view::{DragStart, PressSends};

#[derive(Clone, Copy)]
pub(super) struct TextInputTaker {
    pub(super) control: ControlId,
    first_caret_rect_told: Option<Rect>,
    pub(super) keyboard: TakersKeyboard,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_pointer(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        if self.route_drag(pointer, time) || self.follow_pointer(pointer, time) {
            return true;
        }
        let point = match pointer.phase {
            PointerPhase::Leave | PointerPhase::Cancel => None,
            PointerPhase::Enter | PointerPhase::Move | PointerPhase::Down | PointerPhase::Up => {
                Some(pointer.position)
            }
        };
        let down = pointer.phase == PointerPhase::Down;
        if !down && self.follow_release_press(pointer) {
            return true;
        }
        if !down && self.follow_row_hold(pointer, time) {
            return true;
        }
        if down
            && pointer.button == Some(PointerButton::Secondary)
            && let Some(action) = self.views_at(pointer.position).menu_at(pointer.position)
        {
            self.requests.send(action);
            return true;
        }
        let pressed = down && pointer.button == Some(PointerButton::Primary);
        let Some(point) = point.filter(|_| pressed) else {
            let held_by_leaf = self
                .leaf_hold
                .as_ref()
                .is_some_and(|hold| hold.holds(pointer.pointer));
            return self.pointer_to_held_leaf(pointer, time)
                || (!held_by_leaf && self.hover_leaf(pointer, time))
                || (down
                    && (self.secondary_press_to_leaf(pointer, time)
                        || self.mouse_press_taken_at(pointer)));
        };
        self.end_leaf_hold_for_press(pointer, point, time);
        self.focus.pointer_pressed();
        if let Some(control) = self.views_at(point).focus_taker_at(point) {
            self.focus.move_to(control, FocusCause::Pointer);
            self.follow_text_input();
            self.note_press_on_field_without_keyboard(control, pointer);
        }
        let drag = self.begin_drag(pointer, time);
        if drag == Some(DragStart::OnPress) {
            return true;
        }
        if self.press_leaf_at(pointer, point, time) {
            return true;
        }
        if pointer.button == Some(PointerButton::Primary)
            && !self.overlay_of_views_holds(point)
            && self.hold_row(pointer, point, time)
        {
            return true;
        }
        self.press_view_at(pointer, point, time)
            || self.mouse_press_taken_at(pointer)
            || drag.is_some()
    }

    fn press_leaf_at(&mut self, pointer: &PointerEvent, point: Point, time: HostTime) -> bool {
        let Some((leaf, place)) = self.views_at(point).leaf_at(point) else {
            return false;
        };
        self.leaf_hold = Some(LeafHold {
            leaf,
            leaf_place: place,
            last_event: *pointer,
        });
        if self.pointer_to_held_leaf(pointer, time) {
            return true;
        }
        self.leaf_hold = None;
        false
    }

    fn secondary_press_to_leaf(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        if pointer.button != Some(PointerButton::Secondary) || self.a_press_is_held(pointer) {
            return false;
        }
        let Some((leaf, place)) = self
            .views_at(pointer.position)
            .leaf_pressed_secondarily_at(pointer.position)
            .filter(|(leaf, _)| leaf.takes_pointer())
        else {
            return false;
        };
        self.pointer_to_leaf(&leaf, place, pointer, time)
    }

    pub(super) fn a_press_is_held(&self, pointer: &PointerEvent) -> bool {
        self.leaf_hold.is_some()
            || self
                .held_press
                .is_some_and(|press| press.holds(pointer.pointer))
            || self.release_press_held_by(pointer.pointer)
            || self.pointer_with_taken_press == Some(pointer.pointer)
            || self
                .row_hold
                .is_some_and(|hold| hold.holds(pointer.pointer))
    }

    fn mouse_press_taken_at(&self, pointer: &PointerEvent) -> bool {
        pointer.kind == PointerKind::Mouse
            && self
                .views_at(pointer.position)
                .takes_pointer_at_but_for_pointer_leaves(pointer.position)
    }

    fn press_view_at(&mut self, pointer: &PointerEvent, point: Point, time: HostTime) -> bool {
        let Some(press) = self.views_at(point).press_at(point, pointer.kind) else {
            return false;
        };
        let (action, haptic, held) = (press.action.clone(), press.haptic, press.held);
        let (sends_when, path, enabled) = (press.sends_when, press.path, press.enabled);
        let press_shows_held = press.shows_held;
        let rest = (press.menu_under_a_finger)
            .filter(|menu| self.the_platforms_version_shows(&menu.choice))
            .map(|menu| menu.rest);
        self.let_go_of_held_press();
        self.let_go_of_release_press();
        if !enabled {
            self.release_press = Some(ReleasePress::holding_nothing(pointer.pointer));
            return true;
        }
        held.set(press_shows_held);
        if sends_when == PressSends::OnRelease {
            let finger_still = rest.map(|rest| FingerHeldStill {
                went_down_at: point,
                opens_menu_at: HostTime(time.0 + rest.duration()),
            });
            self.release_press = Some(ReleasePress {
                pointer: pointer.pointer,
                view: Some(HeldView {
                    action,
                    haptic,
                    held,
                    path,
                    finger_still,
                }),
            });
            return true;
        }
        self.requests.press(action, haptic);
        self.held_press = Some(HeldPress {
            pointer: pointer.pointer,
            held,
        });
        true
    }

    fn the_platforms_version_shows(&self, choice: &VersionChoice) -> bool {
        (self.host_state.state())
            .is_some_and(|state| choice.picked_on(&state.abilities) == Version::Platform)
    }

    pub(super) fn let_go_when_the_pressing_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && ends_press(pointer)
            && self
                .held_press
                .is_some_and(|press| press.holds(pointer.pointer))
        {
            self.let_go_of_held_press();
        }
    }

    fn let_go_of_held_press(&mut self) {
        if let Some(press) = self.held_press.take() {
            press.let_go();
        }
    }

    fn pointer_to_held_leaf(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        let Some(hold) = self
            .leaf_hold
            .clone()
            .filter(|hold| hold.holds(pointer.pointer))
        else {
            return false;
        };
        if is_press_or_release_of_another_button(pointer) {
            return false;
        }
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.leaf_hold = None;
        } else if let Some(held) = &mut self.leaf_hold {
            held.last_event = *pointer;
        }
        self.pointer_to_leaf(&hold.leaf, hold.leaf_place, pointer, time)
    }

    pub(super) fn offer_key_to_held_leaf(&mut self, key: &KeyEvent) -> bool {
        let Some(hold) =
            (self.leaf_hold.clone()).filter(|hold| hold.leaf.takes_escape_while_held())
        else {
            return false;
        };
        let mut context = LeafContext::new(&mut self.requests, &hold.leaf, hold.leaf_place);
        hold.leaf.key(key, &mut context) == EventOutcome::Handled
    }

    fn end_leaf_hold_for_press(&mut self, pointer: &PointerEvent, point: Point, time: HostTime) {
        let Some(hold) = self.leaf_hold.take() else {
            return;
        };
        if hold.holds(pointer.pointer) || self.press_reaches_leaf(&hold.leaf, point) {
            return;
        }
        self.send_cancel_to_leaf(&hold, time);
    }

    fn press_reaches_leaf(&self, leaf: &Rc<dyn Leaf<A>>, point: Point) -> bool {
        let begins_drag = self.dragging.is_none()
            && self
                .drag_at(point)
                .is_some_and(|drag| drag.start == DragStart::OnPress);
        !begins_drag
            && self
                .views_at(point)
                .leaf_at(point)
                .is_some_and(|(pressed, _)| is_same_leaf(&pressed, leaf))
    }

    pub(super) fn let_go_of_presses_on_views_that_go(&mut self, time: HostTime) {
        self.cancel_hold_of_a_leaf_whose_overlay_closes(time);
        self.let_go_of_release_press_on_a_view_that_lets_go();
    }

    fn cancel_hold_of_a_leaf_whose_overlay_closes(&mut self, time: HostTime) {
        let overlay_closes = self.overlays_mounted.has_overlay_of_views()
            && (self.leaf_hold.as_ref())
                .is_some_and(|hold| self.tree.closes_an_overlay_holding(&hold.leaf));
        if overlay_closes {
            self.cancel_leaf_hold(time);
            self.apply_sent_actions();
            self.stamp();
        }
    }

    pub(super) fn cancel_leaf_hold(&mut self, time: HostTime) {
        if let Some(hold) = self.leaf_hold.take() {
            self.send_cancel_to_leaf(&hold, time);
        }
    }

    fn send_cancel_to_leaf(&mut self, hold: &LeafHold<A>, time: HostTime) {
        let cancel = cancelled(&hold.last_event);
        let _ = self.pointer_to_leaf(&hold.leaf, hold.leaf_place, &cancel, time);
    }

    pub(super) fn pointer_to_leaf(
        &mut self,
        leaf: &Rc<dyn Leaf<A>>,
        place: Point,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> bool {
        let own_pointer = PointerEvent {
            position: moved_from_place(pointer.position, place),
            ..*pointer
        };
        leaf.pointer(
            &own_pointer,
            time,
            &mut LeafContext::new(&mut self.requests, leaf, place),
        ) == EventOutcome::Handled
    }

    pub(super) fn route_text_command(&mut self, command: TextCommand) -> bool {
        let focused = self.focus.focused();
        self.overlays_mounted
            .open_overlays_of_views_that_may_hold(&self.tree, &self.focus, focused)
            .into_iter()
            .rev()
            .any(|overlay| overlay.text_command_taken(focused, command, &mut self.requests))
            || self
                .tree
                .text_command_taken(focused, command, &mut self.requests)
    }

    pub(super) fn route_platform_event(&mut self, event: &HostEvent) -> bool {
        [
            self.focused_leaf_of_overlay_of_views(self.focus.focused())
                .filter(|(leaf, _)| holds_text_input(leaf.as_ref())),
            self.tree_leaf_for_text_input(),
        ]
        .into_iter()
        .flatten()
        .any(|(leaf, place)| {
            leaf.platform_event(
                event,
                &mut LeafContext::new(&mut self.requests, &leaf, place),
            ) == EventOutcome::Handled
        })
    }

    pub(super) fn route_to_view_of_slot(&mut self, key: SlotKey, event: &HostEvent) -> bool {
        once(&self.tree)
            .chain(self.open_overlays_of_views())
            .find_map(|views| views.leaf_of_slot(key))
            .is_some_and(|(leaf, place)| {
                let mut context = LeafContext::new(&mut self.requests, &leaf, place);
                leaf.platform_event(event, &mut context) == EventOutcome::Handled
            })
    }

    pub(super) fn follow_text_input(&mut self) {
        self.note_focus_way_into_overlays();
        let input_leaf = self.text_input_leaf();
        let content_type = input_leaf
            .as_ref()
            .and_then(|(_, leaf, _)| leaf.text_input_content_type());
        let taking = input_leaf
            .filter(|_| content_type.is_some())
            .map(|(control, _, _)| control);
        let taker = self.text_input_taker.map(|taker| taker.control);
        if taking == taker {
            return;
        }
        self.take_written_text_input();
        if let Some(leaving) = taker {
            self.end_composition_of(leaving);
            self.requests
                .request(HostRequest::TextInput(TextInputRequest::Stop));
        }
        if let Some(content_type) = content_type {
            self.requests
                .request(HostRequest::TextInput(TextInputRequest::Start {
                    content_type,
                    scroller: None,
                }));
            self.requests
                .request(HostRequest::TextInput(TextInputRequest::RaiseKeyboard));
        }
        self.text_input_taker = taking.map(|control| TextInputTaker {
            control,
            first_caret_rect_told: None,
            keyboard: TakersKeyboard::AsThePlatformHasIt,
        });
        self.lent_document = None;
    }

    fn end_composition_of(&mut self, leaving: ControlId) {
        let Some((leaf, place)) = self.leaf_of_input_control(leaving) else {
            return;
        };
        let composing = leaf.text_input().is_some_and(|mut document| {
            let composing = document.composing_range().is_some();
            if composing {
                document.end_composing();
            }
            composing
        });
        if composing {
            leaf.text_input_written(&mut LeafContext::new(&mut self.requests, &leaf, place));
        }
    }

    pub(super) fn take_written_text_input(&mut self) {
        let Some(document) = self.lent_document.take() else {
            return;
        };
        if !document.written {
            return;
        }
        time_part(WRITTEN_TEXT_INPUT, || {
            self.apply_written_text_input(&document);
        });
    }

    fn apply_written_text_input(&mut self, document: &LeafDocument<A>) {
        let revision_before = revision();
        document.leaf.text_input_written(&mut LeafContext::new(
            &mut self.requests,
            &document.leaf,
            document.place,
        ));
        self.apply_sent_actions();
        if revision() != revision_before {
            self.want_frame();
            if let Some(area) = self.host_state.area() {
                self.lay_out(area.size, area.scale.0);
                self.tell_followers_of_views();
            }
        }
    }

    pub(super) fn tell_text_input_of_changes(&mut self, after_its_own_write: bool) {
        let Some(taker) = self.text_input_taker else {
            return;
        };
        time_part(TEXT_INPUT_CHANGES, || {
            let Some((leaf, place)) = self.leaf_of_input_control(taker.control) else {
                return;
            };
            let first_caret_rect_now = leaf
                .text_input()
                .map(|document| moved_to_place(document.caret_rect(InputOffset(0)), place));
            self.text_input_taker = Some(TextInputTaker {
                first_caret_rect_told: first_caret_rect_now.or(taker.first_caret_rect_told),
                ..taker
            });
            let moved = taker
                .first_caret_rect_told
                .zip(first_caret_rect_now)
                .is_some_and(|(told, now)| told != now && !after_its_own_write);
            let changes = leaf.text_input_changed();
            if moved || changes.is_some() {
                let changes = changes.unwrap_or_default();
                let changes = InputChanges {
                    geometry: changes.geometry || moved,
                    ..changes
                };
                self.requests
                    .request(HostRequest::TextInput(TextInputRequest::Changed(changes)));
            }
        });
    }

    pub(super) fn text_input_holder(&self) -> Option<LeafIdentity> {
        self.leaf_lending_text_input()
            .map(|(leaf, _)| leaf_identity(&leaf))
    }

    fn leaf_lending_text_input(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.tree
            .overlay_text_input_leaf()
            .map(|(_, leaf, place)| (leaf, place))
            .or_else(|| {
                self.focused_leaf_of_uncovered_overlay_of_views(self.focus.focused())
                    .filter(|(leaf, _)| holds_text_input(leaf.as_ref()))
            })
            .or_else(|| self.tree_leaf_for_text_input())
    }

    fn tree_leaf_for_text_input(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.tree
            .focused_text_input_leaf(self.focus.focused())
            .or_else(|| self.tree.leaf_holding_own_text_input())
    }

    pub(super) fn lend_text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        let (leaf, place) = self.leaf_lending_text_input()?;
        let written = self
            .lent_document
            .as_ref()
            .is_some_and(|document| document.written);
        let document = self.lent_document.insert(LeafDocument {
            leaf,
            place,
            written,
        });
        Some(document)
    }
}

fn is_press_or_release_of_another_button(pointer: &PointerEvent) -> bool {
    matches!(pointer.phase, PointerPhase::Down | PointerPhase::Up)
        && pointer
            .button
            .is_some_and(|button| button != PointerButton::Primary)
}

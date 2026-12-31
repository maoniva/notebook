use std::cell::RefMut;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostRequest, HostState, HostTime, InputChanges,
    InputContentType, KeyEvent, PointerEvent, RequestId, ScrollEvent, ServiceRequest,
    ServiceResult, TextCommand, TextInputDocument,
};

use crate::describing::ControlDescriptions;
use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::leaf_context::LeafContext;
use crate::view_tree::list::{ListParts, RowSource, RowSwipeParts, RowsParts};
use crate::view_tree::sent::{Sent, SentMap};
use crate::view_tree::view::{
    Drag, OnKey, OnPointer, OnSecondaryPress, OverlayOpening, PlatformLeaf, ShownWhen, View,
    ViewMotion, ViewPressParts,
};
use crate::view_tree::views_seen::{FocusRequest, ViewsSeen};

struct BoundaryLeaf<B, A> {
    inner: Rc<dyn Leaf<B>>,
    map: SentMap<B, A>,
}

impl<B: 'static, A: 'static> Leaf<A> for BoundaryLeaf<B, A> {
    fn measure(&self) -> Size {
        self.inner.measure()
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        self.inner.draw(context, display_list);
    }

    fn sized(&self, size: Size) {
        self.inner.sized(size);
    }

    fn is_still(&self) -> bool {
        self.inner.is_still()
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.inner.key(key, &mut context.mapped(&self.map))
    }

    fn scroll(&self, scroll: &ScrollEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.inner.scroll(scroll, &mut context.mapped(&self.map))
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        self.inner
            .pointer(pointer, time, &mut context.mapped(&self.map))
    }

    fn text_command(&self, command: TextCommand, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.inner
            .text_command(command, &mut context.mapped(&self.map))
    }

    fn is_modal(&self) -> bool {
        self.inner.is_modal()
    }

    fn takes_pointer(&self) -> bool {
        self.inner.takes_pointer()
    }

    fn takes_escape_while_held(&self) -> bool {
        self.inner.takes_escape_while_held()
    }

    fn keeps_finger_from_scrolling(&self, finger: &PointerEvent) -> bool {
        self.inner.keeps_finger_from_scrolling(finger)
    }

    fn takes_focus(&self) -> bool {
        self.inner.takes_focus()
    }

    fn follow_host(&self, state: &HostState) {
        self.inner.follow_host(state);
    }

    fn close(&self, time: HostTime) {
        self.inner.close(time);
    }

    fn advance(&self, time: HostTime) {
        self.inner.advance(time);
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        self.inner.drain_requests(requests);
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        self.inner.ask_unprompted(ask);
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        self.inner.unmount(requests);
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        self.inner.hit_kind(point)
    }

    fn is_bare_paper(&self, point: Point) -> Option<bool> {
        self.inner.is_bare_paper(point)
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        self.inner.text_input_content_type()
    }

    fn stops_text_input_under_it(&self) -> bool {
        self.inner.stops_text_input_under_it()
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.inner.takes_keys_before_text_input()
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        self.inner.text_input()
    }

    fn text_input_changed(&self) -> Option<InputChanges> {
        self.inner.text_input_changed()
    }

    fn text_input_written(&self, context: &mut LeafContext<'_, A>) {
        self.inner
            .text_input_written(&mut context.mapped(&self.map));
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        self.inner.reply(id, result, &mut context.mapped(&self.map));
    }

    fn reply_to_drained(
        &self,
        id: RequestId,
        result: &ServiceResult,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        self.inner
            .reply_to_drained(id, result, &mut context.mapped(&self.map))
    }

    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.inner
            .platform_event(event, &mut context.mapped(&self.map))
    }

    fn holds_own_text_input(&self) -> bool {
        self.inner.holds_own_text_input()
    }

    fn follows_views(&self) -> bool {
        self.inner.follows_views()
    }

    fn follow_views(&self, views: &ViewsSeen) {
        self.inner.follow_views(views);
    }

    fn take_focus_request(&self) -> Option<FocusRequest> {
        self.inner.take_focus_request()
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.inner.describe(descriptions);
    }
}

struct BoundaryRows<B, A> {
    inner: Rc<dyn RowSource<B>>,
    map: SentMap<B, A>,
}

impl<B: 'static, A: 'static> RowSource<A> for BoundaryRows<B, A> {
    fn list_name(&self) -> &'static str {
        self.inner.list_name()
    }

    fn count(&self) -> usize {
        self.inner.count()
    }

    fn key_at(&self, index: usize) -> u64 {
        self.inner.key_at(index)
    }

    fn index_of(&self, key: u64) -> Option<usize> {
        self.inner.index_of(key)
    }

    fn set_up_row(&self, index: usize) -> View<A> {
        self.inner.set_up_row(index).across(&self.map)
    }

    fn write_row_data(&self, index: usize, key: u64) {
        self.inner.write_row_data(index, key);
    }

    fn forget_row(&self, key: u64) {
        self.inner.forget_row(key);
    }

    fn press(&self, key: u64) -> Option<Sent<A>> {
        self.inner.press(key).map(|sent| self.map.sent(sent))
    }

    fn menu(&self, key: u64, at: Point) -> Option<Sent<A>> {
        self.inner.menu(key, at).map(|sent| self.map.sent(sent))
    }
}

fn rows_across<B: 'static, A: 'static>(
    rows: Rc<dyn RowSource<B>>,
    map: &SentMap<B, A>,
) -> Rc<dyn RowSource<A>> {
    Rc::new(BoundaryRows {
        inner: rows,
        map: map.clone(),
    })
}

fn rows_parts_across<B: 'static, A: 'static>(
    rows: RowsParts<B>,
    map: &SentMap<B, A>,
) -> RowsParts<A> {
    RowsParts {
        source: rows_across(rows.source, map),
        sizes: rows.sizes,
        swiping: rows.swiping,
        lifted: rows.lifted,
    }
}

fn keyed_parts_across<B: 'static, A: 'static>(
    keyed: KeyedParts<B>,
    map: &SentMap<B, A>,
) -> KeyedParts<A> {
    KeyedParts {
        source: rows_across(keyed.source, map),
        keys: keyed.keys,
    }
}

fn platform_leaf_across<B: 'static, A: 'static>(
    platform: PlatformLeaf<B>,
    map: &SentMap<B, A>,
) -> PlatformLeaf<A> {
    let map = map.clone();
    PlatformLeaf {
        choice: platform.choice,
        leaf: Box::new(move || Some(leaf_across((platform.leaf)()?, &map))),
    }
}

impl<B: 'static> View<B> {
    pub(crate) fn across<A: 'static>(self, map: &SentMap<B, A>) -> View<A> {
        View {
            name: self.name,
            named_by_builder: self.named_by_builder,
            visit_timing: self.visit_timing,
            style: self.style,
            style_from: self.style_from,
            children: self
                .children
                .into_iter()
                .map(|child| child.across(map))
                .collect(),
            leaf: self.leaf.map(|leaf| leaf_across(leaf, map)),
            platform_leaf: (self.platform_leaf).map(|platform| platform_leaf_across(platform, map)),
            leaf_work: self.leaf_work,
            looks: self.looks,
            press: self.press.map(|press| press_across(press, map)),
            press_taking: self.press_taking,
            gestures: (self.gestures.into_iter())
                .map(|gesture| gesture.across(map))
                .collect(),
            on_key: self.on_key.map(|on_key| on_key_across(on_key, map)),
            on_pointer: self
                .on_pointer
                .map(|on_pointer| pointer_across(on_pointer, map)),
            on_any_pointer: None,
            on_secondary_press: self
                .on_secondary_press
                .map(|on_press| secondary_press_across(on_press, map)),
            description: self.description,
            hit: self.hit,
            out_of_reach: self.out_of_reach,
            laid_in_place: self.laid_in_place,
            shown_when: self
                .shown_when
                .map(|shown_when| shown_when_across(shown_when, map)),
            overlays: (self.overlays.into_iter())
                .map(|overlay| overlay_opening_across(overlay, map))
                .collect(),
            layer: self.layer,
            layer_while: self.layer_while,
            motion: motion_across(self.motion, map),
            group_numbers: self.group_numbers,
            scroller: self.scroller,
            panes: self.panes.map(|panes| panes.across(map)),
            list: self.list.map(|list| list_across(list, map)),
            rows: self.rows.map(|rows| rows_parts_across(rows, map)),
            keyed: self.keyed.map(|keyed| keyed_parts_across(keyed, map)),
            focused_at_start: self.focused_at_start,
            described_focus: self.described_focus,
            clipping: self.clipping,
            described_place: self.described_place,
            scope: self.scope,
            scope_owners: self.scope_owners,
            drawn_rect_kept_in: self.drawn_rect_kept_in,
        }
    }

    /// The view, its actions of type `B` mapped by the plain function `map` into its parent's type `A` at the boundary
    /// of a component with an action type of its own, such as a stepper's `Next` becoming a form's `Step(Next)`.
    #[must_use]
    pub fn map_actions<A: 'static>(self, map: fn(B) -> A) -> View<A> {
        self.across(&SentMap::new(move |action| Sent::Action(map(action))))
    }
}

fn press_across<B: 'static, A: 'static>(
    press: ViewPressParts<B>,
    map: &SentMap<B, A>,
) -> ViewPressParts<A> {
    ViewPressParts {
        action: map.sent(press.action),
        sends_when: press.sends_when,
        finger_release: press.finger_release.map(|sent| map.sent(sent)),
    }
}

fn leaf_across<B: 'static, A: 'static>(
    leaf: Rc<dyn Leaf<B>>,
    map: &SentMap<B, A>,
) -> Rc<dyn Leaf<A>> {
    Rc::new(BoundaryLeaf {
        inner: leaf,
        map: map.clone(),
    })
}

fn on_key_across<B: 'static, A: 'static>(on_key: OnKey<B>, map: &SentMap<B, A>) -> OnKey<A> {
    let map = map.clone();
    Rc::new(move |key: &KeyEvent| on_key(key).map(|sent| map.sent(sent)))
}

fn secondary_press_across<B: 'static, A: 'static>(
    on_press: OnSecondaryPress<B>,
    map: &SentMap<B, A>,
) -> OnSecondaryPress<A> {
    let map = map.clone();
    Rc::new(move |point| map.sent(on_press(point)))
}

fn pointer_across<B: 'static, A: 'static>(
    on_pointer: OnPointer<B>,
    map: &SentMap<B, A>,
) -> OnPointer<A> {
    let map = map.clone();
    Rc::new(move |pointer, time| map.sent(on_pointer(pointer, time)))
}

fn shown_when_across<B: 'static, A: 'static>(
    shown_when: ShownWhen<B>,
    map: &SentMap<B, A>,
) -> ShownWhen<A> {
    let ShownWhen { shown, set_up } = shown_when;
    let map = map.clone();
    ShownWhen {
        shown,
        set_up: Box::new(move || set_up().across(&map)),
    }
}

fn overlay_opening_across<B: 'static, A: 'static>(
    opening: OverlayOpening<B>,
    map: &SentMap<B, A>,
) -> OverlayOpening<A> {
    OverlayOpening {
        shown_when: shown_when_across(opening.shown_when, map),
        close: opening.close.map(|close| map.sent(close)),
        sheet: opening.sheet,
        host_abilities: opening.host_abilities,
    }
}

fn list_across<B: 'static, A: 'static>(list: ListParts<B>, map: &SentMap<B, A>) -> ListParts<A> {
    ListParts {
        source: rows_across(list.source, map),
        sizes: list.sizes,
        marked: list.marked,
        revealed: list.revealed,
        swiping: list.swiping,
        lifted: list.lifted,
        swipe: list.swipe.map(|RowSwipeParts { action, swipes }| {
            let map = map.clone();
            RowSwipeParts {
                action: Rc::new(move |key| map.sent(action(key))),
                swipes,
            }
        }),
        drag_begun: list.drag_begun.map(|drag_begun| {
            let map = map.clone();
            Box::new(move || map.sent(drag_begun())) as Box<dyn Fn() -> Sent<A>>
        }),
    }
}

fn motion_across<B: 'static, A: 'static>(
    motion: ViewMotion<B>,
    map: &SentMap<B, A>,
) -> ViewMotion<A> {
    let ViewMotion {
        kept_animated,
        drag,
        glide,
    } = motion;
    ViewMotion {
        kept_animated,
        drag: drag.map(
            |Drag {
                 value,
                 axis,
                 start,
                 least_place,
                 release,
                 can_be_dragged,
             }| {
                let map = map.clone();
                Drag {
                    value,
                    axis,
                    start,
                    can_be_dragged,
                    least_place,
                    release: Rc::new(move |drag_release| {
                        release(drag_release).map(|sent| map.sent(sent))
                    }),
                }
            },
        ),
        glide,
    }
}

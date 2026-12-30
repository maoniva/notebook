use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState, HostTime, KeyEvent,
    PointerEvent, RequestId, ServiceRequest, ServiceResult,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::shown_by_platform::{MenuShownByPlatform, platform_anchor};
use super::{Menu, MenuContent, MenuFrom, MenuItemKey, MenuOpenedBy, MenuOpening, MenuResponse};
use crate::animation::current_event_time;
use crate::describing::ControlDescriptions;
use crate::room::room_above_keyboard;
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf, with_kit_fonts};

/// What a menu view shows and where it opens from: its content, where it opens, and what opened it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuShown<K> {
    /// Its items, its id and its label.
    pub content: MenuContent<K>,
    /// Where it opens from, in the app area.
    pub from: MenuFrom,
    /// What opened it.
    pub opened_by: MenuOpenedBy,
}

impl<K> MenuShown<K> {
    /// A menu of no items, for a menu view's property while no menu of its opener is open, since an overlay is set
    /// up only while it shows but its property is read once more as it closes.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            content: MenuContent {
                id: crate::ControlId::new("empty menu", 0),
                label: String::new(),
                items: Vec::new(),
            },
            from: MenuFrom::Point(geometry::Point::new(0.0, 0.0)),
            opened_by: MenuOpenedBy::Press,
        }
    }
}

/// The plain functions that make a menu view's actions: one of the key of the item chosen, and one for its closing,
/// by a choice, Escape, Tab or a press outside it.
#[derive(Debug)]
pub struct MenuEvents<K, A> {
    /// The action for the item chosen.
    pub chosen: fn(K) -> A,
    /// The action for its closing, sent after a choice's.
    pub closed: fn() -> A,
}

impl<K, A> Clone for MenuEvents<K, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, A> Copy for MenuEvents<K, A> {}

struct MenuLeaf<K, A> {
    shown: Derived<MenuShown<K>>,
    opened: RefCell<Option<(MenuShown<K>, Menu<K>)>>,
    by_platform: RefCell<Option<MenuShownByPlatform<K>>>,
    host: Cell<Option<(Theme, Rect)>>,
    drawn_changes: Reactive<u64>,
    events: MenuEvents<K, A>,
}

/// A menu: a column of items in a panel, opened from a control or at a point inside the app area.
///
/// It lies over the whole app area, with one level of submenu (`docs/design/components.md`, "The menu").
///
/// It is meant as an overlay, which [`View::overlay`] opens in its opener's scope on top of everything: it takes every
/// pointer while it is open, since a press outside it closes it, and its keys, and it takes no keyboard's focus. It
/// sends `events.chosen` with the key of an item chosen and `events.closed` when it closes, after which its opener's
/// value turns false and it fades as a bar of controls does.
///
/// On a host whose menus are the platform's ([`host_contract::Menus`]) it draws nothing: it hands the host what it
/// shows, and sends the same actions when the host says what was chosen or that it closed. A menu from text is the
/// kit's there too ([`MenuFrom::Text`]).
#[must_use]
pub fn menu<A: 'static, K: MenuItemKey + 'static>(
    shown: impl Property<MenuShown<K>>,
    events: MenuEvents<K, A>,
) -> View<A> {
    let mut view = leaf(
        "menu",
        MenuLeaf {
            shown: derived_for_kit("menu shown", move || shown.read_with(Clone::clone)),
            opened: RefCell::new(None),
            by_platform: RefCell::new(None),
            host: Cell::new(None),
            drawn_changes: Reactive::new_for_kit("menu drawn changes", 0),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

impl<K: MenuItemKey + 'static, A> MenuLeaf<K, A> {
    fn hand_to_platform_and_say_if_handed(&self, state: &HostState, theme: &Theme) -> bool {
        if !state.abilities.menus.are_the_platforms() || self.opened.borrow().is_some() {
            return false;
        }
        let mut by_platform = self.by_platform.borrow_mut();
        if by_platform.is_none() {
            let MenuShown { content, from, .. } = self.shown.get();
            *by_platform = platform_anchor(from, f32::from(theme.sizes.menu_gap)).map(|anchor| {
                MenuShownByPlatform::ToAsk {
                    content,
                    menus: state.abilities.menus,
                    anchor,
                }
            });
        }
        by_platform.is_some()
    }

    fn opened_menu(&self) -> Option<RefMut<'_, Menu<K>>> {
        let (theme, within) = self.host.get()?;
        let mut opened = self.opened.borrow_mut();
        if opened.is_none() {
            let shown = self.shown.get();
            let menu = with_kit_fonts(|fonts| {
                Menu::open(
                    shown.content.clone(),
                    MenuOpening {
                        from: shown.from,
                        within,
                        opened_by: shown.opened_by,
                        time: current_event_time(),
                    },
                    &theme,
                    fonts,
                )
            });
            *opened = Some((shown, menu));
        }
        Some(RefMut::map(opened, |opened| {
            &mut opened.as_mut().expect("the menu was just opened").1
        }))
    }

    fn take(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let Some(mut menu) = self.opened_menu() else {
            return EventOutcome::Ignored;
        };
        let response: MenuResponse<K> = menu.handle_event(event);
        drop(menu);
        if response.redraw {
            self.drawn_changes
                .set(self.drawn_changes.get_untracked_for_kit() + 1);
        }
        if let Some(chosen) = response.chosen {
            context.send((self.events.chosen)(chosen));
        }
        if response.closed {
            context.send((self.events.closed)());
        }
        if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}

impl<K: MenuItemKey + 'static, A: 'static> Leaf<A> for MenuLeaf<K, A> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        self.drawn_changes.get();
        let time = context.frame_time();
        if let Some(mut menu) = self.opened_menu() {
            menu.advance(time);
            menu.draw(time, display_list);
        }
    }

    fn is_still(&self) -> bool {
        self.opened
            .borrow()
            .as_ref()
            .is_none_or(|(_, menu)| menu.is_still(current_event_time()))
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let event = HostEvent {
            time: current_event_time(),
            kind: HostEventKind::Key(key.clone()),
        };
        self.take(&event, context)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.opened
            .borrow()
            .as_ref()
            .is_some_and(|(_, menu)| menu.is_open())
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        if let Some(menu) = self.by_platform.borrow().as_ref() {
            return if menu.is_open() {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        }
        let event = HostEvent {
            time,
            kind: HostEventKind::Pointer(*pointer),
        };
        self.take(&event, context)
    }

    fn close(&self, time: HostTime) {
        if let Some((_, menu)) = self.opened.borrow_mut().as_mut()
            && menu.is_open()
        {
            menu.close(time);
            self.drawn_changes
                .set(self.drawn_changes.get_untracked_for_kit() + 1);
        }
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        if let Some(menu) = self.by_platform.borrow_mut().as_mut() {
            menu.ask(ask);
        }
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        if let Some(menu) = self.by_platform.borrow_mut().as_mut() {
            menu.close_unanswered(requests);
        }
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let closed = (self.by_platform.borrow_mut().as_mut())
            .and_then(|menu| menu.closed_by_reply(id, result));
        let Some(closed) = closed else {
            return;
        };
        if let Some(chosen) = closed.chosen {
            context.send((self.events.chosen)(chosen));
        }
        context.send((self.events.closed)());
    }

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::for_host(state);
        if self.hand_to_platform_and_say_if_handed(state, &theme) {
            return;
        }
        let within = room_above_keyboard(&state.area);
        self.host.set(Some((theme, within)));
        drop(self.opened_menu());
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        self.opened
            .borrow()
            .as_ref()
            .is_some_and(|(_, menu)| menu.contains(point))
            .then_some(HitKind::Control)
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        if let Some((_, menu)) = self.opened.borrow().as_ref() {
            menu.describe(descriptions);
        }
    }
}

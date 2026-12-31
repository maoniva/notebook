use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostState, HostTime, KeyEvent, PointerEvent,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::shown_by_platform::platform_menu;
use super::{Menu, MenuContent, MenuFrom, MenuItemKey, MenuOpenedBy, MenuOpening, MenuResponse};
use crate::adaptive::adaptive_overlay;
use crate::animation::current_event_time;
use crate::describing::ControlDescriptions;
use crate::over_everything::{KeptFromUnderIt, over_everything};
use crate::picked_version::{Version, VersionChoice, VersionOnEachPlatform};
use crate::room::room_above_keyboard;
use crate::theme::Theme;
use crate::view_tree::{
    DrawContext, Leaf, LeafContext, PlatformLeaf, Property, View, leaf, with_kit_fonts,
};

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
    host: Cell<Option<(Theme, Rect)>>,
    drawn_changes: Reactive<u64>,
    events: MenuEvents<K, A>,
}

/// The version of a [`menu`] wanted on each platform, where its use does not say otherwise.
///
/// Linux has none of its own, so its host can show none.
pub const MENU_VERSIONS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Platform,
    linux: Version::Platform,
};

/// What the version of a menu is picked by, whose use wants the versions `wanted`.
pub fn menu_version_choice(wanted: VersionOnEachPlatform) -> VersionChoice {
    VersionChoice {
        wanted,
        host_can_show: |abilities| abilities.menus.are_the_platforms(),
    }
}

/// A menu: a column of items, opened from a control or at a point inside the app area.
///
/// It is an adaptive component, which opens the version of [`MENU_VERSIONS`] where the host can show it
/// ([`host_contract::Menus`]). It is the one view of an overlay, which [`View::overlay`] opens in its opener's scope on
/// top of everything. It sends `events.chosen` with the key of an item chosen and `events.closed` when it closes.
///
/// The drawn one is a panel over the whole app area, with one level of submenu (`docs/design/components.md`, "The
/// menu"). It takes every pointer while it is open, since a press outside it closes it, and its keys, and it takes no
/// keyboard's focus. Once it closes, its opener's value turns false and it fades as a bar of controls does.
///
/// The platform's draws nothing: the host is handed what it shows, and says what was chosen or that it closed.
#[must_use]
pub fn menu<A: 'static, K: MenuItemKey + 'static>(
    shown: impl Property<MenuShown<K>>,
    events: MenuEvents<K, A>,
) -> View<A> {
    menu_wanting(MENU_VERSIONS, shown, events)
}

/// The [`menu`] whose use wants the versions `wanted`, such as [`MENU_VERSIONS`] with another on one platform.
///
/// A button that opens it under a resting finger says the same with
/// [`View::opens_menu_wanting_under_a_resting_finger`].
#[must_use]
pub fn menu_wanting<A: 'static, K: MenuItemKey + 'static>(
    wanted: VersionOnEachPlatform,
    shown: impl Property<MenuShown<K>>,
    events: MenuEvents<K, A>,
) -> View<A> {
    let shown = derived_for_kit("menu shown", move || shown.read_with(Clone::clone));
    adaptive_overlay(
        drawn_menu(shown, events),
        PlatformLeaf {
            choice: menu_version_choice(wanted),
            leaf: Box::new(move || {
                Some(over_everything(KeptFromUnderIt::Pointer, move |state| {
                    shown.with(|shown| platform_menu(shown, events, state))
                }))
            }),
        },
    )
}

fn drawn_menu<A: 'static, K: MenuItemKey + 'static>(
    shown: Derived<MenuShown<K>>,
    events: MenuEvents<K, A>,
) -> View<A> {
    let mut view = leaf(
        "menu",
        MenuLeaf {
            shown,
            opened: RefCell::new(None),
            host: Cell::new(None),
            drawn_changes: Reactive::new_for_kit("menu drawn changes", 0),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

impl<K: MenuItemKey + 'static, A> MenuLeaf<K, A> {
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

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::for_host(state);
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

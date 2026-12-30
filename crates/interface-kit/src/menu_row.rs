use std::rc::Rc;

use geometry::Rect;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::bar_button_content::BarButtonContent;
use crate::bar_views::bar_button;
use crate::describing::{ControlId, ControlState, ControlStates};
use crate::form::host_theme_at_form_row_sizes;
use crate::keyboard_focus::opens_menu;
use crate::menu::{
    MenuContent, MenuEvents, MenuFrom, MenuItem, MenuItemKey, MenuOpenedBy, MenuShown, menu,
};
use crate::view_tree::{FingerRestForMenu, Property, Sent, SentMap, View, column, with_kit_fonts};

/// One value of a [`menu_row`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRowValue<K> {
    /// What choosing it answers, which the row's user turns into an action.
    pub key: K,
    /// The words it shows, in the row and as its item in the menu.
    pub words: String,
}

/// The view of a form's row for a choice of more than four values: a button that opens the kit's [`menu`] of `values`.
///
/// The button shows the words of the value `chosen` names, and opens the menu as an overlay of itself, below where it
/// is drawn, or above it where only there it fits. It is a [`bar_button`] at the form's sizes,
/// [`crate::ControlSizes::form_control_height`] tall and as wide as its words, in the host's theme. A mouse's press
/// opens the menu as it goes down, and a finger's when it is let go over the button, so that a pan of a scroll view
/// around it opens nothing. Where the platform shows the menus, a finger that rests on the button opens it too
/// ([`View::opens_menu_under_a_resting_finger`]). The keys of [`opens_menu`] open it too while the button has the
/// focus, the menu then starting with its first item highlighted. The menu's check mark is on the value chosen, and
/// choosing an item sends the action `choose` gives for its key. It is described as a menu button labelled `label`, the
/// row's label, with the chosen value's words as its value, and expanded while its menu is open; its view is named
/// `name`, and its menu is labelled `label` too. A `chosen` that names none of `values` shows no words. Its words
/// follow `values` as they change, and a menu that is open keeps the items it opened with.
#[must_use]
pub fn menu_row<K: MenuItemKey + 'static, A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<K> + Copy,
    values: impl Property<Vec<MenuRowValue<K>>>,
    choose: fn(K) -> A,
) -> View<A> {
    let (theme, follower) = host_theme_at_form_row_sizes("menu row theme");
    let chosen = derived_for_kit("menu row chosen", move || {
        chosen.read_with(|chosen| *chosen)
    });
    let values = derived_for_kit("menu row values", move || values.read_with(Clone::clone));
    let words = words_of_the_chosen(chosen, values);
    let content = derived_for_kit("menu row content", move || {
        theme.with(|theme| {
            words.with(|words| {
                let mut content =
                    with_kit_fonts(|fonts| BarButtonContent::worded(fonts, words, theme))
                        .opening_menu();
                label.clone_into(&mut content.label);
                content
            })
        })
    });
    let menu_opened_by = Reactive::new_for_kit("menu row menu opened by", None::<MenuOpenedBy>);
    let button_drawn_rect = Reactive::new_for_kit("menu row button drawn rect", Rect::default());
    let button = bar_button(name, theme, content, false, true)
        .describe_value(words)
        .describe_states_from(menu_opened_by, |menu_opened_by| {
            ControlStates::NONE.with_if(ControlState::Expanded, menu_opened_by.is_some())
        })
        .on_press_or_finger_release_sent(
            set_menu_opened_by(menu_opened_by, Some(MenuOpenedBy::Press)),
            set_menu_opened_by(menu_opened_by, Some(MenuOpenedBy::Release)),
        )
        .opens_menu_under_a_resting_finger(FingerRestForMenu::OnAScrolledButton)
        .on_keys_sent(
            opens_menu,
            set_menu_opened_by(menu_opened_by, Some(MenuOpenedBy::Key)),
        )
        .drawn_rect_kept_in(button_drawn_rect);
    let menu_row_menu = MenuRowMenu {
        name,
        label,
        chosen,
        values,
        menu_opened_by,
        button_drawn_rect,
        choose,
    };
    column((
        follower,
        button.overlay(
            menu_opened_by.map(Option::is_some),
            "menu row menu",
            menu_row_menu,
            menu_row_menu_view,
        ),
    ))
}

fn words_of_the_chosen<K: MenuItemKey + 'static>(
    chosen: Derived<K>,
    values: Derived<Vec<MenuRowValue<K>>>,
) -> Derived<String> {
    derived_for_kit("menu row words", move || {
        let chosen = chosen.get();
        values.with(|values| {
            values
                .iter()
                .find(|value| value.key == chosen)
                .map(|value| value.words.clone())
                .unwrap_or_default()
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuRowMenuEvent<K> {
    Chosen(K),
    Closed,
}

struct MenuRowMenu<K: 'static, A> {
    name: &'static str,
    label: &'static str,
    chosen: Derived<K>,
    values: Derived<Vec<MenuRowValue<K>>>,
    menu_opened_by: Reactive<Option<MenuOpenedBy>>,
    button_drawn_rect: Reactive<Rect>,
    choose: fn(K) -> A,
}

impl<K, A> Clone for MenuRowMenu<K, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, A> Copy for MenuRowMenu<K, A> {}

fn set_menu_opened_by<A>(
    menu_opened_by: Reactive<Option<MenuOpenedBy>>,
    by: Option<MenuOpenedBy>,
) -> Sent<A> {
    Sent::ToStore(Rc::new(move |_| {
        menu_opened_by.set(by);
        None
    }))
}

fn menu_row_menu_view<K: MenuItemKey + 'static, A: 'static>(
    menu_row_menu: MenuRowMenu<K, A>,
) -> View<A> {
    let MenuRowMenu {
        name,
        label,
        chosen,
        values,
        menu_opened_by,
        button_drawn_rect,
        choose,
    } = menu_row_menu;
    let shown = derived_for_kit("menu row menu shown", move || {
        let chosen = chosen.get();
        MenuShown {
            content: MenuContent {
                id: ControlId::new(name, MENU_PART_NO_ITEM_HAS),
                label: label.to_owned(),
                items: values.with(|values| {
                    values
                        .iter()
                        .map(|value| {
                            MenuItem::item(value.key, &value.words).checked(value.key == chosen)
                        })
                        .collect()
                }),
            },
            from: MenuFrom::Control(button_drawn_rect.get()),
            opened_by: menu_opened_by.get().unwrap_or(MenuOpenedBy::Press),
        }
    });
    menu(
        shown,
        MenuEvents {
            chosen: MenuRowMenuEvent::Chosen,
            closed: || MenuRowMenuEvent::Closed,
        },
    )
    .across(&SentMap::new(move |event| match event {
        MenuRowMenuEvent::Chosen(key) => {
            Sent::ToStore(Rc::new(move |_| Some(Sent::Action(choose(key)))))
        }
        MenuRowMenuEvent::Closed => set_menu_opened_by(menu_opened_by, None),
    }))
}

const MENU_PART_NO_ITEM_HAS: u64 = u64::MAX;

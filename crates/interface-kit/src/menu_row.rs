use std::rc::Rc;

use geometry::Rect;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::bar_button_content::BarButtonContent;
use crate::bar_views::bar_button;
use crate::choice::theme_at_choice_sizes;
use crate::describing::{ControlId, ControlState, ControlStates};
use crate::form::host_theme;
use crate::keyboard_focus::opens_menu;
use crate::menu::{MenuContent, MenuEvents, MenuFrom, MenuItem, MenuItemKey, MenuShown, menu};
use crate::view_tree::{Property, Sent, SentMap, View, column, with_kit_fonts};

/// One value of a [`menu_row`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRowValue<K> {
    /// What choosing it answers, which the row's user turns into an action.
    pub key: K,
    /// The words it shows, in the row and as its item in the menu.
    pub words: String,
}

/// The view of a form's row for a choice of more than four values: a button showing the words of the value `chosen`
/// names, which opens the kit's [`menu`] of `values` below itself, as an overlay of it.
///
/// It is a [`bar_button`] at the form's sizes, [`crate::ControlSizes::choice_height`] tall and as wide as its words,
/// in the host's theme. A press opens the menu, and so do the keys of [`opens_menu`] while it has the focus, the menu
/// then starting with its first item highlighted. The menu's check mark is on the value chosen, and choosing an item
/// sends `choose` with its key. It is described as a menu button labelled `label`, the row's label, with the chosen
/// value's words as its value, and expanded while its menu is open; its view is named `name`, and its menu is
/// labelled `label` too. A `chosen` that names none of `values` shows no words.
#[must_use]
pub fn menu_row<K: MenuItemKey + 'static, A: Clone + 'static>(
    name: &'static str,
    label: &'static str,
    chosen: impl Property<K> + Copy,
    values: Vec<MenuRowValue<K>>,
    choose: fn(K) -> A,
) -> View<A> {
    let (host_theme, follower) = host_theme("menu row theme");
    let theme = derived_for_kit("menu row button theme", move || {
        host_theme.with(theme_at_choice_sizes)
    });
    let chosen = derived_for_kit("menu row chosen", move || {
        chosen.read_with(|chosen| *chosen)
    });
    let values = derived_for_kit("menu row values", move || values.clone());
    let words = derived_for_kit("menu row words", move || {
        let chosen = chosen.get();
        values.with(|values| {
            values
                .iter()
                .find(|value| value.key == chosen)
                .map(|value| value.words.clone())
                .unwrap_or_default()
        })
    });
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
    let opening = Reactive::new_for_kit("menu row opening", None::<MenuOpenedBy>);
    let placed = Reactive::new_for_kit("menu row place", Rect::default());
    let button = bar_button(name, theme, content, false, true)
        .describe_value(words)
        .describe_states_from(opening, |opening| {
            ControlStates::NONE.with_if(ControlState::Expanded, opening.is_some())
        })
        .on_press_sent(open_by(opening, MenuOpenedBy::Press))
        .on_keys_sent(opens_menu, open_by(opening, MenuOpenedBy::Key))
        .placed_into(placed);
    let row_menu = RowMenu {
        name,
        label,
        chosen,
        values,
        opening,
        placed,
        choose,
    };
    column((
        follower,
        button.overlay(
            opening.map(Option::is_some),
            "menu row menu",
            row_menu,
            row_menu_view,
        ),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuOpenedBy {
    Press,
    Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowMenuEvent<K> {
    Chosen(K),
    Closed,
}

struct RowMenu<K: 'static, A> {
    name: &'static str,
    label: &'static str,
    chosen: Derived<K>,
    values: Derived<Vec<MenuRowValue<K>>>,
    opening: Reactive<Option<MenuOpenedBy>>,
    placed: Reactive<Rect>,
    choose: fn(K) -> A,
}

impl<K, A> Clone for RowMenu<K, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, A> Copy for RowMenu<K, A> {}

fn open_by<A>(opening: Reactive<Option<MenuOpenedBy>>, by: MenuOpenedBy) -> Sent<A> {
    Sent::ToStore(Rc::new(move |_| {
        opening.set(Some(by));
        None
    }))
}

fn row_menu_view<K: MenuItemKey + 'static, A: 'static>(row_menu: RowMenu<K, A>) -> View<A> {
    let RowMenu {
        name,
        label,
        chosen,
        values,
        opening,
        placed,
        choose,
    } = row_menu;
    let shown = derived_for_kit("menu row menu shown", move || {
        let chosen = chosen.get();
        MenuShown {
            content: MenuContent {
                id: ControlId::new(name, MENU_PART),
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
            from: MenuFrom::Control(placed.get()),
            by_key: opening.get() == Some(MenuOpenedBy::Key),
        }
    });
    menu(
        shown,
        MenuEvents {
            chosen: RowMenuEvent::Chosen,
            closed: || RowMenuEvent::Closed,
        },
    )
    .across(&SentMap::new(move |event| match event {
        RowMenuEvent::Chosen(key) => Sent::Action(choose(key)),
        RowMenuEvent::Closed => Sent::ToStore(Rc::new(move |_| {
            opening.set(None);
            None
        })),
    }))
}

const MENU_PART: u64 = 1;

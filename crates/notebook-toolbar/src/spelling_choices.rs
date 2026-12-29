use interface_kit::{MenuEvents, MenuItem, MenuShown, View, menu};
use reactive_values::Reactive;

use crate::spelling_bar::{SpellingBar, SpellingBarEvents, SpellingBarValues};

/// A choice for a misspelled word: an item of the menu a right-click on it opens, or of the bar a tap on it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingMenuItem {
    /// The suggestion at this place, best first.
    Suggestion(usize),
    /// No Suggestions, which cannot be chosen.
    NoSuggestions,
    /// Learn Spelling, only where the platform's checker learns words.
    LearnSpelling,
    /// Ignore Spelling, or Ignore with a finger.
    IgnoreSpelling,
}

/// The items of the choices for a misspelled word with these `suggestions`, best first, whose last is Ignore: those of
/// the menu a right-click opens, on every host, and of the spelling bar.
#[must_use]
pub fn spelling_menu_items(
    suggestions: &[String],
    learns_words: bool,
) -> Vec<MenuItem<SpellingMenuItem>> {
    let mut items: Vec<_> = suggestions
        .iter()
        .enumerate()
        .map(|(place, spelling)| MenuItem::item(SpellingMenuItem::Suggestion(place), spelling))
        .collect();
    if items.is_empty() {
        items
            .push(MenuItem::item(SpellingMenuItem::NoSuggestions, "No Suggestions").enabled(false));
    }
    items.push(MenuItem::Section);
    if learns_words {
        items.extend([
            MenuItem::item(SpellingMenuItem::LearnSpelling, "Learn Spelling"),
            MenuItem::item(SpellingMenuItem::IgnoreSpelling, "Ignore Spelling"),
        ]);
    } else {
        items.push(MenuItem::item(SpellingMenuItem::IgnoreSpelling, "Ignore"));
    }
    items
}

/// What the views of the choices for a misspelled word read: the menu a right-click opened, and the spelling bar.
#[derive(Clone, Copy, Debug)]
pub struct SpellingChoicesValues {
    menu: Reactive<Option<MenuShown<SpellingMenuItem>>>,
    bar: SpellingBarValues<SpellingMenuItem>,
}

struct SpellingMenuProps<A> {
    menu: Reactive<Option<MenuShown<SpellingMenuItem>>>,
    events: MenuEvents<SpellingMenuItem, A>,
}

impl<A> Clone for SpellingMenuProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for SpellingMenuProps<A> {}

impl SpellingChoicesValues {
    /// The values with neither shown, made in the current scope.
    #[must_use]
    pub fn not_shown() -> Self {
        Self {
            menu: Reactive::new("spelling menu", None),
            bar: SpellingBarValues::not_shown(),
        }
    }

    /// Shows `menu` and `bar`, each where there is one.
    pub fn stamp(
        self,
        menu: Option<&MenuShown<SpellingMenuItem>>,
        bar: Option<&SpellingBar<SpellingMenuItem>>,
    ) {
        self.menu
            .set_when_changed(|held| held.as_ref() == menu, || menu.cloned());
        self.bar.stamp(bar);
    }

    /// `root` with the menu and the bar over it while each is shown, which send `events`.
    #[must_use]
    pub fn menu_and_bar_over<A: Clone + 'static>(
        self,
        root: View<A>,
        events: MenuEvents<SpellingMenuItem, A>,
    ) -> View<A> {
        let root = root.overlay(
            self.menu.map(Option::is_some),
            "spelling menu",
            SpellingMenuProps {
                menu: self.menu,
                events,
            },
            spelling_menu,
        );
        self.bar.bar_over(
            root,
            SpellingBarEvents {
                chosen: events.chosen,
                closed: (events.closed)(),
            },
        )
    }
}

fn spelling_menu<A: 'static>(props: SpellingMenuProps<A>) -> View<A> {
    menu(
        (props.menu).map(|shown| shown.clone().unwrap_or_else(MenuShown::empty)),
        props.events,
    )
}

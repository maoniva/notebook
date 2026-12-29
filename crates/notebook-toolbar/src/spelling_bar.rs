use geometry::{Point, Rect, Size};
use host_contract::{
    HitKind, HostEventKind, Key, KeyEvent, KeyState, ModifierKey, NamedKey, ScrollerName,
};
use interface_kit::{
    BarButtonContent, BarComing, BarItemSized, BarMotion, BarScroll, ControlState, ControlStates,
    Length, ListRows, MenuContent, MenuItem, OverlayOfViews, Placing, Role, Style, Theme, View,
    animation_with, bar_button, bar_coming, bar_divider, bar_group_numbers, bar_items_by_key,
    bar_size, column, scrolled_bar,
};
use reactive_values::{Reactive, Readable, derived};
use text_layout::Fonts;

use crate::placement::{PlacedBar, ToolbarPlacement};

/// The name of the scroller of the spelling bar's row.
pub const SPELLING_BAR_SCROLLER: ScrollerName = ScrollerName("spelling bar");

const DIVIDER_KEYS_START_AT: u64 = 1000;

/// The choices for a misspelled word a finger tapped, side by side in a bar that looks as the toolbar does.
///
/// It holds the items of the menu a right-click opens on such a word, each answering its key, with a divider between
/// each two in place of the menu's sections.
#[derive(Clone, Debug, PartialEq)]
pub struct SpellingBar<K> {
    theme: Theme,
    label: String,
    items: Vec<SpellingBarItem<K>>,
    keys_are_on: Option<u64>,
    room_width: f32,
    placement: ToolbarPlacement,
    placed: Option<PlacedBar>,
}

#[derive(Clone, Debug, PartialEq)]
struct SpellingBarItem<K> {
    key: u64,
    shown: ItemShown<K>,
}

#[derive(Clone, Debug, PartialEq)]
enum ItemShown<K> {
    Divider,
    Choice {
        choice: K,
        content: BarButtonContent,
        enabled: bool,
    },
}

impl<K: Copy> SpellingBar<K> {
    /// The bar of the items of `menu`, whose words are laid out with `fonts`, not placed yet.
    #[must_use]
    pub fn new(fonts: &mut Fonts, theme: Theme, menu: &MenuContent<K>) -> Self {
        let mut items = Vec::new();
        for (key, item) in (1..).zip(&menu.items) {
            let MenuItem::Item {
                key: choice,
                label,
                enabled,
                ..
            } = item
            else {
                continue;
            };
            if !items.is_empty() {
                items.push(SpellingBarItem {
                    key: DIVIDER_KEYS_START_AT + key,
                    shown: ItemShown::Divider,
                });
            }
            items.push(SpellingBarItem {
                key,
                shown: ItemShown::Choice {
                    choice: *choice,
                    content: BarButtonContent::worded(fonts, label, &theme).as_menu_item(),
                    enabled: *enabled,
                },
            });
        }
        Self {
            theme,
            label: menu.label.clone(),
            items,
            ..Self::empty()
        }
    }

    /// Takes a hardware keyboard's `key` as a menu does: the arrows, Home and End move among the choices, Return and
    /// Space choose the one the keys are on, and letters and digits do nothing.
    pub fn take_key(&mut self, key: &KeyEvent) -> SpellingBarKey<K> {
        let Some(bar_key) = bar_key(key) else {
            return SpellingBarKey::NotTaken;
        };
        if key.state == KeyState::Pressed {
            match bar_key {
                BarKey::MovesTo(to) => self.move_keys(to),
                BarKey::Chooses => {
                    if let Some(choice) = self.enabled_choice_the_keys_are_on() {
                        return SpellingBarKey::Chose(choice);
                    }
                }
                BarKey::DoesNothing => {}
            }
        }
        SpellingBarKey::Taken
    }

    fn move_keys(&mut self, to: KeysMoveTo) {
        let choices: Vec<u64> = (self.items.iter())
            .filter(|item| item.shown.is_choice())
            .map(|item| item.key)
            .collect();
        let place = (choices.iter()).position(|key| self.keys_are_on == Some(*key));
        let first = choices.first();
        let last = choices.last();
        self.keys_are_on = match (to, place) {
            (KeysMoveTo::First, _) | (KeysMoveTo::Next, None) => first,
            (KeysMoveTo::Last, _) | (KeysMoveTo::Previous, None | Some(0)) => last,
            (KeysMoveTo::Next, Some(place)) => choices.get(place + 1).or(first),
            (KeysMoveTo::Previous, Some(place)) => choices.get(place - 1),
        }
        .copied();
    }

    fn enabled_choice_the_keys_are_on(&self) -> Option<K> {
        (self.items.iter())
            .filter(|item| self.keys_are_on == Some(item.key))
            .find_map(|item| match item.shown {
                ItemShown::Choice {
                    choice,
                    enabled: true,
                    ..
                } => Some(choice),
                ItemShown::Choice { .. } | ItemShown::Divider => None,
            })
    }
}

/// What a key did to the spelling bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingBarKey<K> {
    /// The bar has no use for it.
    NotTaken,
    /// The bar took it, and nothing was chosen.
    Taken,
    /// It chose this.
    Chose(K),
}

/// Whether an event of this kind closes the spelling bar and then goes on to what else takes it, as a press of Tab does.
#[must_use]
pub fn closes_spelling_bar(kind: &HostEventKind) -> bool {
    matches!(kind, HostEventKind::Key(key)
        if key.state == KeyState::Pressed && key.key == Key::Named(NamedKey::Tab))
}

#[derive(Clone, Copy)]
enum BarKey {
    MovesTo(KeysMoveTo),
    Chooses,
    DoesNothing,
}

#[derive(Clone, Copy)]
enum KeysMoveTo {
    First,
    Previous,
    Next,
    Last,
}

fn bar_key(key: &KeyEvent) -> Option<BarKey> {
    let of_a_shortcut = [ModifierKey::Command, ModifierKey::Control, ModifierKey::Alt]
        .into_iter()
        .any(|modifier| key.modifiers.contains(modifier));
    if of_a_shortcut {
        return None;
    }
    Some(match &key.key {
        Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => BarKey::MovesTo(KeysMoveTo::Next),
        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => {
            BarKey::MovesTo(KeysMoveTo::Previous)
        }
        Key::Named(NamedKey::Home) => BarKey::MovesTo(KeysMoveTo::First),
        Key::Named(NamedKey::End) => BarKey::MovesTo(KeysMoveTo::Last),
        Key::Named(NamedKey::Enter) => BarKey::Chooses,
        Key::Character(text) if text == " " => BarKey::Chooses,
        Key::Character(text) if text.chars().all(char::is_alphanumeric) => BarKey::DoesNothing,
        _ => return None,
    })
}

impl<K> ItemShown<K> {
    const fn is_choice(&self) -> bool {
        matches!(self, Self::Choice { .. })
    }
}

impl<K> SpellingBar<K> {
    fn empty() -> Self {
        Self {
            theme: Theme::LIGHT,
            label: String::new(),
            items: Vec::new(),
            keys_are_on: None,
            room_width: 0.0,
            placement: ToolbarPlacement::default(),
            placed: None,
        }
    }

    /// Gives the bar another theme for the same pointer, such as on a change of appearance.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Makes the bar as wide as its items, at most `room_width`.
    pub const fn arrange_within(&mut self, room_width: f32) {
        self.room_width = room_width;
    }

    /// Puts the bar where `place` places it, by the placement the bar has kept, or takes its place away.
    pub fn place_by(
        &mut self,
        place: impl FnOnce(&mut ToolbarPlacement, Size) -> Option<PlacedBar>,
    ) {
        let size = self.size();
        self.placed = place(&mut self.placement, size);
    }

    /// Whether it has a place in the app area.
    #[must_use]
    pub const fn is_placed(&self) -> bool {
        self.placed.is_some()
    }

    fn top_left(&self) -> Point {
        (self.placed).map_or(Point::new(0.0, 0.0), |placed| placed.top_left)
    }

    /// The bar's width and height.
    #[must_use]
    pub fn size(&self) -> Size {
        let sized: Vec<BarItemSized<'_>> = self
            .items
            .iter()
            .map(|item| match &item.shown {
                ItemShown::Divider => BarItemSized::Divider,
                ItemShown::Choice { content, .. } => BarItemSized::Button(content),
            })
            .collect();
        let of_items = bar_size(&self.theme, &sized);
        Size::new(of_items.width.min(self.room_width), of_items.height)
    }

    fn rect(&self) -> Rect {
        Rect::new(self.top_left(), self.size())
    }

    fn growth(&self) -> BarGrowth {
        let top_left = self.top_left();
        let grows_from = self.placed.map_or(top_left, |placed| placed.grows_from);
        BarGrowth {
            motion: self.theme.bar_motion,
            grows_from: Point::new(grows_from.x - top_left.x, grows_from.y - top_left.y),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BarGrowth {
    motion: BarMotion,
    grows_from: Point,
}

/// What the spelling bar's views read: whether it is shown, the bar as it was last shown, which it goes on showing while
/// it goes, and how far it has come.
#[derive(Debug)]
pub struct SpellingBarValues<K: 'static> {
    shown: Reactive<bool>,
    bar: Reactive<SpellingBar<K>>,
    coming: BarComing,
}

impl<K> Clone for SpellingBarValues<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for SpellingBarValues<K> {}

impl<K: Copy + PartialEq + Send + 'static> SpellingBarValues<K> {
    /// The values of a bar not shown, made in the current scope.
    #[must_use]
    pub fn not_shown() -> Self {
        Self {
            shown: Reactive::new("spelling bar shown", false),
            bar: Reactive::new("spelling bar", SpellingBar::empty()),
            coming: bar_coming("spelling bar coming"),
        }
    }

    /// Shows `bar`, or has the bar shown before go when it is `None`.
    pub fn stamp(self, bar: Option<&SpellingBar<K>>) {
        if let Some(bar) = bar {
            self.bar
                .set_when_changed(|held| held == bar, || bar.clone());
        }
        self.shown.set(bar.is_some());
        let motion = self.bar.with(|bar| bar.theme.bar_motion);
        self.coming.show(bar.is_some(), motion);
    }

    /// `root` with the bar over it while it is shown, as an overlay of views: a press beside the bar and Escape send
    /// `events.closed`, and a press of a choice sends what `events.chosen` gives of its key.
    ///
    /// The bar is the kit's bar, scrolling sideways by [`SPELLING_BAR_SCROLLER`] when its choices are wider than it, and
    /// is described as a menu labelled with the word, its choices as the menu's items.
    #[must_use]
    pub fn bar_over<A: Clone + 'static>(
        self,
        root: View<A>,
        events: SpellingBarEvents<K, A>,
    ) -> View<A> {
        root.overlay_of_views(
            self.shown,
            "spelling bar overlay",
            SpellingBarProps {
                values: self,
                chosen: events.chosen,
            },
            OverlayOfViews {
                set_up: spelling_bar,
                close: events.closed,
            },
        )
    }
}

/// What the spelling bar sends.
#[derive(Debug)]
pub struct SpellingBarEvents<K, A> {
    /// What a press of a choice sends, given its key.
    pub chosen: fn(K) -> A,
    /// What a press beside the bar and Escape send.
    pub closed: A,
}

struct SpellingBarProps<K: 'static, A> {
    values: SpellingBarValues<K>,
    chosen: fn(K) -> A,
}

impl<K, A> Clone for SpellingBarProps<K, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, A> Copy for SpellingBarProps<K, A> {}

fn spelling_bar<K: Copy + PartialEq + Send + 'static, A: Clone + 'static>(
    props: SpellingBarProps<K, A>,
) -> View<A> {
    let SpellingBarValues { shown, bar, coming } = props.values;
    let rect = derived("spelling bar rect", move || bar.with(SpellingBar::rect));
    let growth = derived("spelling bar growth", move || bar.with(SpellingBar::growth));
    column((animation_with(
        coming.come(),
        growth,
        |come, growth| bar_group_numbers(come, growth.motion, growth.grows_from),
        bar_of_choices(props).out_of_reach_while(shown.map(|shown| !shown)),
    )
    .named("spelling bar animation")
    .style_from(rect, |rect| Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }),))
}

fn bar_of_choices<K: Copy + PartialEq + Send + 'static, A: Clone + 'static>(
    props: SpellingBarProps<K, A>,
) -> View<A> {
    let bar = props.values.bar;
    let theme = derived("spelling bar theme", move || bar.with(|bar| bar.theme));
    let width = derived("spelling bar width", move || {
        bar.with(|bar| bar.size().width)
    });
    let items = bar_items_by_key(
        "spelling bar item",
        derived("spelling bar items", move || {
            bar.with(|bar| bar.items.clone())
        }),
        ListRows {
            key_of: |item: &SpellingBarItem<K>| item.key,
            props,
            set_up: |_, item, props| item_view(item, props),
            on_press: None,
            on_menu: None,
        },
    );
    let top_left_of_the_animation = Point::new(0.0, 0.0);
    let never_jumps = 0;
    scrolled_bar(
        theme,
        top_left_of_the_animation,
        u8::MAX,
        BarScroll {
            scroller: SPELLING_BAR_SCROLLER,
            width,
            offset_kept_in: None,
            leading_end_jump_count: never_jumps,
        },
        items,
    )
    .named("spelling bar")
    .describe(
        Role::Menu,
        derived("spelling bar label", move || {
            bar.with(|bar| bar.label.clone())
        }),
    )
    .hit_kind_throughout(HitKind::Toolbar)
}

fn item_view<K: Copy + PartialEq + Send + 'static, A: Clone + 'static>(
    item: Reactive<SpellingBarItem<K>>,
    props: SpellingBarProps<K, A>,
) -> View<A> {
    let bar = props.values.bar;
    let theme = derived("spelling bar theme", move || bar.with(|bar| bar.theme));
    match item.with(|item| item.shown.clone()) {
        ItemShown::Divider => bar_divider(theme),
        ItemShown::Choice {
            choice,
            content,
            enabled,
        } => {
            let key = item.with(|item| item.key);
            let keys_are_on_it = derived("the keys are on the spelling choice", move || {
                bar.with(|bar| bar.keys_are_on == Some(key))
            });
            let button = bar_button("spelling choice", theme, content, keys_are_on_it, enabled)
                .describe_states_from(keys_are_on_it, |keys_are_on_it| {
                    ControlStates::NONE.with_if(ControlState::Focused, *keys_are_on_it)
                })
                .on_release((props.chosen)(choice));
            if enabled {
                button.on_secondary_press_anywhere((props.chosen)(choice))
            } else {
                button
            }
        }
    }
}

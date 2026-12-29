use geometry::{Point, Rect, Size};
use host_contract::{HitKind, ScrollerName};
use interface_kit::{
    BarButtonContent, BarComing, BarItemSized, BarMotion, BarScroll, Length, ListRows, MenuContent,
    MenuItem, OverlayOfViews, Placing, Role, Style, Theme, View, animation_with, bar_button,
    bar_coming, bar_divider, bar_group_numbers, bar_items_by_key, bar_size, column, scrolled_bar,
};
use reactive_values::{Reactive, Readable, derived};
use text_layout::Fonts;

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
    room_width: f32,
    top_left: Point,
    grows_from: Point,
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
    /// The bar of the items of `menu`, whose words are laid out with `fonts`, at the app area's top left corner until it
    /// is placed.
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
}

impl<K> SpellingBar<K> {
    const fn empty() -> Self {
        Self {
            theme: Theme::LIGHT,
            label: String::new(),
            items: Vec::new(),
            room_width: 0.0,
            top_left: Point::new(0.0, 0.0),
            grows_from: Point::new(0.0, 0.0),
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

    /// Puts the bar's top left corner at `top_left`, in the app area, growing from the point `grows_from` there.
    pub const fn place_at(&mut self, top_left: Point, grows_from: Point) {
        self.top_left = top_left;
        self.grows_from = grows_from;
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
        Rect::new(self.top_left, self.size())
    }

    fn growth(&self) -> BarGrowth {
        BarGrowth {
            motion: self.theme.bar_motion,
            grows_from: Point::new(
                self.grows_from.x - self.top_left.x,
                self.grows_from.y - self.top_left.y,
            ),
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
            let shown_on = false;
            bar_button("spelling choice", theme, content, shown_on, enabled)
                .on_release((props.chosen)(choice))
        }
    }
}

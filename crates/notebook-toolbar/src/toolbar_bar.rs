use drawing::Colour;
use geometry::{Point, Scaling};
use host_contract::{HitKind, PointerKind, ScrollerName};
use interface_kit::{
    BarScroll, BarSegment, ControlState, ControlStates, ListRows, PasteControlLook, Role, Style,
    Theme, View, bar_button, bar_divider, bar_items_by_key, bar_segmented_control, column,
    scrolled_bar,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::bar_controls::Press;
use crate::toolbar::{Toolbar, ToolbarCounts};
use crate::toolbar_items::{ItemShown, ShownControl, ToolbarItem, size_in_room};

/// The name of the scroller of the toolbar's row.
pub const TOOLBAR_ROW_SCROLLER: ScrollerName = ScrollerName("toolbar row");

/// How the platform's paste control comes and goes with the toolbar it lies over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PasteControlComing {
    /// How opaque it is, from 0 for not drawn to 255 for drawn whole.
    pub opacity: u8,
    /// How far it has grown, and from where.
    pub scaling: Scaling,
    /// Whether it takes presses.
    pub takes_presses: bool,
}

impl PasteControlComing {
    fn look(self, theme: &Theme, paper: Colour) -> Option<PasteControlLook> {
        let opaque_fill_as_the_platform_draws_a_see_through_one_black = theme.row_fill.over(paper);
        (self.opacity > 0).then_some(PasteControlLook {
            ink: theme.ink,
            fill: opaque_fill_as_the_platform_draws_a_see_through_one_black,
            opacity: self.opacity,
            scaling: self.scaling,
            takes_presses: self.takes_presses,
        })
    }
}

/// What the views of the toolbar's bar read, each value made in the current scope.
///
/// [`Self::stamp`] writes them, but for how far the row is scrolled, which the bar writes, and the bar's width and the
/// paste control's look, which are derived from the others.
#[derive(Clone, Copy, Debug)]
pub struct ToolbarBarValues {
    theme: Reactive<Theme>,
    top_left: Reactive<Point>,
    pointer: Reactive<PointerKind>,
    room_width: Reactive<f32>,
    width: Derived<f32>,
    items: Reactive<Vec<ToolbarItem>>,
    menu_open: Reactive<bool>,
    counts: Reactive<ToolbarCounts>,
    row_offset: Reactive<f64>,
    paste_control_coming: Reactive<Option<PasteControlComing>>,
    paste_control: Derived<Option<PasteControlLook>>,
}

impl ToolbarBarValues {
    /// The values of a bar that holds nothing yet, over the paper in `paper`, with no platform's paste control while
    /// there is none.
    #[must_use]
    pub fn new(paper: Derived<Option<Colour>>) -> Self {
        let theme = Reactive::new("toolbar theme", Theme::LIGHT);
        let items = Reactive::new("toolbar items", Vec::new());
        let pointer = Reactive::new("toolbar pointer", PointerKind::Mouse);
        let room_width = Reactive::new("toolbar room width", 0.0);
        let paste_control_coming = Reactive::new("toolbar paste control coming", None);
        Self {
            theme,
            top_left: Reactive::new("toolbar top left", Point::new(0.0, 0.0)),
            pointer,
            room_width,
            width: derived("toolbar width", move || {
                theme.with(|theme| {
                    items.with(|items| {
                        size_in_room(theme, items, pointer.get(), room_width.get()).width
                    })
                })
            }),
            items,
            menu_open: Reactive::new("toolbar menu open", false),
            counts: Reactive::new("toolbar counts", ToolbarCounts::default()),
            row_offset: Reactive::new("toolbar row offset", 0.0),
            paste_control_coming,
            paste_control: derived("toolbar paste control", move || {
                let coming: PasteControlComing = paste_control_coming.get()?;
                theme.with(|theme| coming.look(theme, paper.get()?))
            }),
        }
    }

    /// Makes the bar look as `toolbar` does, with the platform's paste control, where the platform draws it, coming
    /// and going as `paste_control_coming` says.
    pub fn stamp(self, toolbar: &Toolbar, paste_control_coming: PasteControlComing) {
        self.paste_control_coming.set(Some(paste_control_coming));
        self.show(toolbar);
    }

    fn show(self, toolbar: &Toolbar) {
        self.theme.set(toolbar.theme);
        self.top_left.set(toolbar.top_left);
        self.pointer.set(toolbar.pointer);
        self.room_width.set(toolbar.room_width);
        self.items
            .set_when_changed(|held| *held == toolbar.items, || toolbar.items.clone());
        self.menu_open.set(toolbar.open_menu().is_some());
        self.counts.set(toolbar.counts);
    }

    /// How far along from its leading end the bar has scrolled its row.
    #[must_use]
    pub const fn row_offset(self) -> Reactive<f64> {
        self.row_offset
    }
}

/// The toolbar's bar as `toolbar` looks, whose controls take presses that do nothing, for views mounted apart from the
/// app's, such as the renderer's warm-up's.
///
/// They are the views the toolbar shows. Each control's view has the control's name, and the bar scrolls by the
/// scroller [`TOOLBAR_ROW_SCROLLER`].
#[must_use]
pub fn still_toolbar_bar(toolbar: &Toolbar) -> View<()> {
    let values = ToolbarBarValues::new(derived("still toolbar's paper", || None));
    values.show(toolbar);
    bar_of_controls(values, |_| ())
}

pub fn bar_of_controls<A: Clone + 'static>(
    values: ToolbarBarValues,
    control_pressed: fn(&'static str) -> A,
) -> View<A> {
    let items = bar_items_by_key(
        "toolbar item",
        values.items,
        ListRows {
            key_of: |item: &ToolbarItem| item.key,
            props: ItemProps {
                values,
                control_pressed,
            },
            set_up: |_, item, props| item_view(item, props),
            on_press: None,
            on_menu: None,
        },
    );
    scrolled_bar(
        values.theme,
        values.top_left,
        u8::MAX,
        BarScroll {
            scroller: TOOLBAR_ROW_SCROLLER,
            width: values.width,
            offset_kept_in: Some(values.row_offset),
            leading_end_jump_count: values.counts.map(|counts| counts.leading_end_jumps),
        },
        items,
    )
    .named("toolbar")
    .describe(Role::Group, "Toolbar")
    .hit_kind_throughout(HitKind::Toolbar)
}

struct ItemProps<A> {
    values: ToolbarBarValues,
    control_pressed: fn(&'static str) -> A,
}

impl<A> Clone for ItemProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for ItemProps<A> {}

fn item_view<A: Clone + 'static>(item: Reactive<ToolbarItem>, props: ItemProps<A>) -> View<A> {
    match item.with(|item| item.shown.clone()) {
        ItemShown::Divider => bar_divider(props.values.theme),
        ItemShown::Button(control) => column((button(item, &control, props),)).style(Style {
            shrink: 0.0,
            ..Style::COLUMN
        }),
        ItemShown::Headings(segments) => headings(item, segments, props),
    }
}

fn button<A: Clone + 'static>(
    item: Reactive<ToolbarItem>,
    shown: &ShownControl,
    props: ItemProps<A>,
) -> View<A> {
    let control = shown.control;
    let name = control.listed.name;
    let view = bar_button(
        name,
        props.values.theme,
        item.map(|item| button_of(item).content.clone()),
        item.map(|item| button_of(item).standing.on),
        item.map(|item| button_of(item).standing.enabled),
    )
    .on_release((props.control_pressed)(name));
    match control.press {
        Press::PlatformPaste => view.platform_paste_control_over(props.values.paste_control),
        Press::More => view.describe_states_from(props.values.menu_open, |open| {
            ControlStates::NONE.with_if(ControlState::Expanded, *open)
        }),
        Press::Run(_) | Press::List => view,
    }
}

const fn button_of(item: &ToolbarItem) -> &ShownControl {
    item.button()
        .expect("an item keeps its key, and a button's key is never another kind of item's")
}

fn headings<A: Clone + 'static>(
    item: Reactive<ToolbarItem>,
    segments: Vec<ShownControl>,
    props: ItemProps<A>,
) -> View<A> {
    let segments = segments
        .into_iter()
        .map(|segment| {
            let name = segment.control.listed.name;
            BarSegment {
                name,
                content: segment.content,
                action: (props.control_pressed)(name),
            }
        })
        .collect();
    bar_segmented_control(
        props.values.theme,
        item.map(ToolbarItem::chosen_heading),
        props.values.counts.map(|counts| counts.fresh_showings),
        segments,
    )
}

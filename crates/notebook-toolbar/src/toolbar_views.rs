use geometry::Point;
use host_contract::HitKind;
use interface_kit::{
    BarComing, BarMotion, GroupNumbers, Length, Placing, Property, Role, Style, Theme, View,
    animation_with, bar, bar_button, bar_group_numbers, column, shown_when,
};
use reactive_values::{Reactive, Readable};

use crate::controls::{MORE, MORE_MENU};
use crate::toolbar_bar::{ToolbarBarValues, bar_of_controls};
use crate::{MoreMenu, OPEN_EDIT_MENU};

/// How the toolbar comes and goes, beside how far it has come: by a fade or a grow, and the point it grows from, in
/// the app area; with no motion before the first frame places it, when it shows nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarComingAndGoing {
    /// How it comes and goes, which the host's pointer and the theme decide, once a frame has placed it.
    pub motion: Option<BarMotion>,
    /// The point of its edge it grows from and shrinks into.
    pub grows_from: Point,
}

/// What the toolbar's views read, and what they send for presses on its controls.
///
/// They read its bar and its open menu as the toolbar last looked, how it comes and goes, and whether it is placed.
#[derive(Debug)]
pub struct ToolbarProps<A> {
    /// Whether the toolbar is placed beside the selection or still drawn, when its bar is set up.
    pub bar_shown: Reactive<bool>,
    /// The bar.
    pub bar: ToolbarBarValues,
    /// The more control's menu, while it is open and the toolbar is placed or still drawn.
    pub menu: Reactive<Option<MoreMenu>>,
    /// How far the toolbar has come.
    pub coming_progress: BarComing,
    /// How it comes and goes, and the point it grows from.
    pub coming_motion: Reactive<ToolbarComingAndGoing>,
    /// Whether it is placed beside the selection, when its bar and its open menu take the pointer.
    pub takes_pointer: Reactive<bool>,
    /// What a press of the control of a name sends.
    pub control_pressed: fn(&'static str) -> A,
    /// What a press of its open menu's item sends.
    pub edit_menu_asked: fn() -> A,
}

impl<A> Clone for ToolbarProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for ToolbarProps<A> {}

const OVER_THE_APP_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// The toolbar as views (`docs/design/toolbar.md`, "The toolbar's views").
///
/// Its bar, named `toolbar`, is the kit's bar of controls, set up while the toolbar is placed or drawn, so that it shows
/// afresh at its leading end, and its open menu, named `more menu`, the kit's bar of one button, each at its place in
/// the app area, inside an animation view that fades and grows them as one by its group's opacity and scaling, with a
/// layer of the kind "animation" while it runs. While the toolbar is not placed both are out of the person's reach. Its
/// visits in each pass of the layout and in drawing are timed ([`View::timed`]), with part timing on.
#[must_use]
pub fn toolbar_views<A: Clone + 'static>(props: ToolbarProps<A>) -> View<A> {
    let bars = column((
        shown_when(props.bar_shown, "toolbar bar", props, |props| {
            toolbar_bar(&props)
        })
        .named("toolbar bar when shown")
        .style(OVER_THE_APP_AREA),
        shown_when(props.menu.map(Option::is_some), MORE_MENU, props, |props| {
            more_menu(&props)
        })
        .named("toolbar menu")
        .style(OVER_THE_APP_AREA),
    ))
    .named("toolbar rows")
    .style(OVER_THE_APP_AREA);
    column((animation_with(
        props.coming_progress.come(),
        props.coming_motion,
        toolbar_numbers,
        bars,
    )
    .named("toolbar animation")
    .style(OVER_THE_APP_AREA),))
    .style(OVER_THE_APP_AREA)
    .timed()
}

fn toolbar_bar<A: Clone + 'static>(props: &ToolbarProps<A>) -> View<A> {
    bar_of_controls(props.bar, props.control_pressed)
        .out_of_reach_while(not_placed(props.takes_pointer))
}

fn not_placed(takes_pointer: Reactive<bool>) -> impl Property<bool> {
    takes_pointer.map(|takes_pointer| !takes_pointer)
}

fn more_menu<A: Clone + 'static>(props: &ToolbarProps<A>) -> View<A> {
    let Some(item) = props
        .menu
        .with(|menu| menu.as_ref().map(|menu| menu.item.clone()))
    else {
        return column(());
    };
    let theme = props
        .menu
        .map(|menu| menu.as_ref().map_or(Theme::LIGHT, |menu| menu.theme));
    let top_left = props.menu.map(|menu| {
        menu.as_ref()
            .map_or(Point::new(0.0, 0.0), |menu| menu.top_left)
    });
    let shown_on = false;
    let enabled = true;
    let drawn_whole = u8::MAX;
    let item = bar_button(OPEN_EDIT_MENU, theme, item, shown_on, enabled)
        .on_release((props.edit_menu_asked)());
    bar(theme, top_left, drawn_whole, vec![item])
        .named(MORE_MENU)
        .describe(Role::Menu, MORE.label)
        .hit_kind_throughout(HitKind::Toolbar)
        .out_of_reach_while(not_placed(props.takes_pointer))
}

fn toolbar_numbers(come: f64, coming_motion: &ToolbarComingAndGoing) -> GroupNumbers {
    coming_motion.motion.map_or(
        GroupNumbers {
            opacity: 0,
            ..GroupNumbers::NONE
        },
        |motion| bar_group_numbers(come, motion, coming_motion.grows_from),
    )
}

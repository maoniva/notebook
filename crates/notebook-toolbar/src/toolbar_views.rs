use geometry::Point;
use host_contract::{HitKind, HostTime, PlatformPasteControl, PointerEvent};
use interface_kit::{
    BarComing, BarMotion, ControlDescriptions, GroupNumbers, Length, PlacedRow, Placing, Role,
    Style, Theme, View, animation_with, bar, bar_button, bar_group_numbers, bar_row, column,
    paste_control_slot, shown_when,
};
use reactive_values::{Reactive, Readable};

use crate::controls::{MORE, MORE_MENU};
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

/// What the toolbar's views read, and what they send for the pointer's events over it.
///
/// They read its bar and its open menu as the toolbar last looked, how it comes and goes, where the platform's paste
/// control goes over it, and where it takes the pointer and what it describes.
#[derive(Debug)]
pub struct ToolbarProps<A> {
    /// The bar, while the toolbar is drawn.
    pub bar: Reactive<PlacedRow>,
    /// The more control's menu, while it is open and the toolbar is placed or still drawn.
    pub menu: Reactive<Option<MoreMenu>>,
    /// How far the toolbar has come.
    pub coming_progress: BarComing,
    /// How it comes and goes, and the point it grows from.
    pub coming_motion: Reactive<ToolbarComingAndGoing>,
    /// Where the platform's paste control goes, while the platform draws it over the Paste control.
    pub paste_control: Reactive<Option<PlatformPasteControl>>,
    /// Whether it is placed beside the selection, when it takes the pointer over its bar and presses on its open menu.
    pub takes_pointer: Reactive<bool>,
    /// The bar where it takes the pointer, while it is placed, drawn or not.
    pub input_bar: Reactive<PlacedRow>,
    /// Its controls, as it describes them while it takes the pointer.
    pub described: Reactive<ControlDescriptions>,
    /// What it sends for each of the pointer's events it follows, in the app area.
    pub pointer: fn(PointerEvent, HostTime) -> A,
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
/// Its bar, named `toolbar bar`, is the kit's row of controls, and its open menu, named `more menu`, the kit's bar of
/// one button, each at its place in the app area, inside an animation view that fades and grows them as one by its
/// group's opacity and scaling, with a layer of the kind "animation" while it runs; beside them is the paste control's
/// place. While it is placed, a view over the bar, named `toolbar bar input`, follows the pointer
/// ([`View::on_pointer`]), says the toolbar lies there and describes the toolbar's controls, and the menu's button
/// takes presses; otherwise the menu is out of the person's reach. Its visits in each pass of
/// the layout and in drawing are timed ([`View::timed`]), with part timing on.
#[must_use]
pub fn toolbar_views<A: Clone + 'static>(props: ToolbarProps<A>) -> View<A> {
    let bars = column((
        bar_row("toolbar bar", props.bar),
        shown_when(props.menu.map(Option::is_some), MORE_MENU, props, more_menu)
            .named("toolbar menu")
            .style(OVER_THE_APP_AREA),
    ))
    .named("toolbar rows")
    .style(OVER_THE_APP_AREA);
    column((
        animation_with(
            props.coming_progress.come(),
            props.coming_motion,
            toolbar_numbers,
            bars,
        )
        .named("toolbar animation")
        .style(OVER_THE_APP_AREA),
        paste_control_slot(props.paste_control),
        shown_when(props.takes_pointer, "toolbar input", props, toolbar_input)
            .style(OVER_THE_APP_AREA)
            .described_before_siblings(),
    ))
    .style(OVER_THE_APP_AREA)
    .timed()
}

fn toolbar_input<A: 'static>(props: ToolbarProps<A>) -> View<A> {
    let bar_input = column(())
        .named("toolbar bar input")
        .style_from(props.input_bar, over_row)
        .on_pointer(props.pointer)
        .hit_kind(HitKind::Toolbar);
    column((bar_input,))
        .describe_from(props.described)
        .style(OVER_THE_APP_AREA)
}

fn more_menu<A: Clone + 'static>(props: ToolbarProps<A>) -> View<A> {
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
        .out_of_reach_while(props.takes_pointer.map(|takes_pointer| !takes_pointer))
}

fn over_row(placed: &PlacedRow) -> Style {
    let size = placed
        .row
        .as_ref()
        .map_or_else(|| geometry::Size::new(0.0, 0.0), interface_kit::Row::size);
    Style {
        width: Length::Fixed(size.width),
        height: Length::Fixed(size.height),
        placing: Placing::At(placed.top_left),
        ..Style::COLUMN
    }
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

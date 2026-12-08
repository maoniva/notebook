use geometry::Point;
use host_contract::{HitKind, HostTime, PlatformPasteControl, PointerEvent};
use interface_kit::{
    BarComing, BarMotion, ControlDescriptions, GroupNumbers, Length, PlacedRow, Placing, Style,
    View, animation_with, bar_group_numbers, bar_row, column, paste_control_slot, shown_when,
};
use reactive_values::Reactive;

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
    /// The more control's menu, while it is open and the toolbar is drawn.
    pub menu: Reactive<PlacedRow>,
    /// How far the toolbar has come.
    pub coming_progress: BarComing,
    /// How it comes and goes, and the point it grows from.
    pub coming_motion: Reactive<ToolbarComingAndGoing>,
    /// Where the platform's paste control goes, while the platform draws it over the Paste control.
    pub paste_control: Reactive<Option<PlatformPasteControl>>,
    /// Whether it is placed beside the selection, when it takes the pointer over its bar and its open menu.
    pub takes_pointer: Reactive<bool>,
    /// The bar where it takes the pointer, while it is placed, drawn or not.
    pub input_bar: Reactive<PlacedRow>,
    /// The open menu where it takes the pointer, while it is placed, drawn or not.
    pub input_menu: Reactive<PlacedRow>,
    /// Its controls and its open menu's, as it describes them while it takes the pointer.
    pub described: Reactive<ControlDescriptions>,
    /// What it sends for each of the pointer's events it follows, in the app area.
    pub pointer: fn(PointerEvent, HostTime) -> A,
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

const AT_THE_APP_AREA_ORIGIN: Style = Style {
    width: Length::Fixed(0.0),
    height: Length::Fixed(0.0),
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// The toolbar as views (`docs/design/toolbar.md`, "The toolbar's views").
///
/// Its bar, named `toolbar bar`, and its open menu, named `toolbar menu`, are each the kit's row of controls at its
/// place in the app area, inside an animation view that fades and grows them as one by its group's opacity and
/// scaling, with a layer of the kind "animation" while it runs; beside them is the paste control's place. While it is
/// placed, a view over each, named `toolbar bar input` and `toolbar menu input`, follows the pointer
/// ([`View::on_pointer`]), says the toolbar lies there and describes the toolbar's controls. Its visits in each pass of
/// the layout and in drawing are timed ([`View::timed`]), with part timing on.
#[must_use]
pub fn toolbar_views<A: 'static>(props: ToolbarProps<A>) -> View<A> {
    let bars = column((
        bar_row("toolbar bar", props.bar),
        bar_row("toolbar menu", props.menu),
    ))
    .named("toolbar rows")
    .style(AT_THE_APP_AREA_ORIGIN);
    column((
        animation_with(
            props.coming_progress.come(),
            props.coming_motion,
            toolbar_numbers,
            bars,
        )
        .named("toolbar animation")
        .style(AT_THE_APP_AREA_ORIGIN),
        paste_control_slot(props.paste_control),
        shown_when(props.takes_pointer, "toolbar input", props, toolbar_input)
            .style(OVER_THE_APP_AREA),
    ))
    .style(OVER_THE_APP_AREA)
    .timed()
}

fn toolbar_input<A: 'static>(props: ToolbarProps<A>) -> View<A> {
    column((
        input_over("toolbar bar input", props.input_bar, props.pointer),
        input_over("toolbar menu input", props.input_menu, props.pointer),
    ))
    .describe_from(props.described)
    .style(OVER_THE_APP_AREA)
}

fn input_over<A: 'static>(
    name: &'static str,
    placed: Reactive<PlacedRow>,
    pointer: fn(PointerEvent, HostTime) -> A,
) -> View<A> {
    column(())
        .named(name)
        .style_from(placed, over_row)
        .on_pointer(pointer)
        .hit_kind(HitKind::Toolbar)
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

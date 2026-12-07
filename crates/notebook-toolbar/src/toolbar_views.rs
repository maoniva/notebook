use geometry::Point;
use host_contract::PlatformPasteControl;
use interface_kit::{
    BarComing, BarMotion, GroupNumbers, Length, PlacedRow, Placing, Style, View, animation_with,
    bar_group_numbers, bar_row, column, paste_control_place,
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

/// What the toolbar's views read: its bar and its open menu as the toolbar last looked, how it comes and goes, and where
/// the platform's paste control goes over it.
#[derive(Clone, Copy, Debug)]
pub struct ToolbarProps {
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
}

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
/// scaling, with a layer of the kind "animation" while it runs; beside them is the paste control's place.
#[must_use]
pub fn toolbar_views<A: 'static>(props: ToolbarProps) -> View<A> {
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
        paste_control_place(props.paste_control),
    ))
    .style(AT_THE_APP_AREA_ORIGIN)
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

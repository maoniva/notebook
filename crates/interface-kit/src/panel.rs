use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{HitKind, ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::describing::Role;
use crate::dialog::draw_panel_surface;
use crate::view_tree::{
    DrawContext, Length, Placing, ScrollViewOptions, Style, View, animation, column,
    component_set_up_by, component_set_up_later, leaf, scroll_view, shown_when_set_up_by,
};

mod motion;
mod placing;
mod sheet_parts;

use motion::{PanelHostFollower, PanelMotion, faded, moved_down};
use placing::{
    FILLING_ITS_ROOM, PanelHost, behind_sheet_style, moved_style, panel_parts_style, room_style,
    scrolled_body_style,
};
use sheet_parts::{dragging_the_sheet, pulling_the_sheet, sheet_foot, sheet_header};

/// What a [`panel`] holds and is called.
#[derive(Debug)]
pub struct PanelContent<A> {
    /// The name of its view, and so of the control it is described as.
    pub name: &'static str,
    /// Its title, which labels it, and which a sheet shows in its header.
    pub title: &'static str,
    /// The scroller its body scrolls in, on a host with scrollers.
    pub scroller: ScrollerName,
    /// How far one line of a wheel that clicks scrolls its body, in pixels.
    pub line_length: f32,
    /// The action a sheet's Done and a drag that closes it send: the one its user gives [`crate::OverlayOfViews`] as
    /// `close`.
    pub close: A,
    /// What it holds, laid out at the panel's width.
    pub body: View<A>,
    /// What a sheet shows under its body, in place while the body scrolls. A floating panel never sets it up.
    pub foot: Option<PanelFoot<A>>,
}

/// The foot of a [`panel`] that is a sheet: a component set up while the panel is one.
pub struct PanelFoot<A> {
    set_up: Box<dyn Fn() -> View<A>>,
}

impl<A> std::fmt::Debug for PanelFoot<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PanelFoot").finish_non_exhaustive()
    }
}

impl<A: 'static> PanelFoot<A> {
    /// The foot that `set_up` sets up, given `props`, as [`crate::component`] does.
    #[must_use]
    pub fn new<P: Copy + 'static>(name: &'static str, props: P, set_up: fn(P) -> View<A>) -> Self {
        Self {
            set_up: component_set_up_later(name, props, set_up),
        }
    }
}

fn draw_panel(host: &PanelHost, context: &DrawContext, display_list: &mut DisplayList) {
    let size = context.size();
    let surface = if host.is_sheet() {
        let past_sides = f32::from(host.theme.sizes.row_edge_width);
        let past_bottom = f32::from(host.theme.sizes.dialog_corner_radius);
        Rect::new(
            Point::new(-past_sides, 0.0),
            Size::new(
                past_sides.mul_add(2.0, size.width),
                size.height + past_bottom,
            ),
        )
    } else {
        Rect::new(Point::new(0.0, 0.0), size)
    };
    draw_panel_surface(surface, &host.theme, display_list);
}

/// A panel over the app area that holds what its user lays on it, for the set-up of an [`crate::OverlayOfViews`],
/// whose action closes it.
///
/// Under a mouse it floats at the top right, clear of the window's edges, of what the platform covers and of the
/// button that opens the right sidebar, [`crate::ControlSizes::panel_width`] wide or as wide as the room, as tall as
/// its body and at most the room, where its body scrolls inside it. Nothing dims behind it, and the views behind it go
/// on scrolling. It fades in and out as a dialog does.
///
/// With a finger it is a sheet over the whole app area below what the platform covers at the top, with a header that
/// holds its title and Done, its body, which scrolls, and its foot, all clear of what the platform and an on-screen
/// keyboard cover. It rises as it opens and falls as it closes on the theme's spring. A drag down from its header,
/// or from its body scrolled to the top, moves it with the finger, and closes it when let go past a third of its height
/// or moving down faster than 600 pixels a second.
///
/// Either way it is described as a dialog labelled by its title, and has the keyboard's focus as it opens, so it keeps
/// every key (`docs/design/components.md`, "The panel").
#[must_use]
pub fn panel<A: Clone + 'static>(content: PanelContent<A>) -> View<A> {
    let PanelContent {
        name,
        title,
        scroller,
        line_length,
        close,
        body,
        foot,
    } = content;
    let host = Reactive::new_for_kit("panel host", PanelHost::BEFORE_THE_HOST_IS_KNOWN);
    let theme = derived_for_kit("panel theme", move || host.with(|host| host.theme));
    let is_sheet = derived_for_kit("panel is a sheet", move || host.with(PanelHost::is_sheet));
    let motion = PanelMotion::not_yet_shown();
    let options = ScrollViewOptions {
        scroller,
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length,
    };
    let scrolled_body = pulling_the_sheet(scroll_view(options, body), close.clone(), host, motion)
        .style_from(host, scrolled_body_style);
    let header = shown_when_set_up_by(is_sheet, move || {
        component_set_up_by("panel header", || {
            let header = sheet_header(title, close.clone(), theme);
            dragging_the_sheet(header, close.clone(), host, motion)
        })
    });
    let mut parts = vec![header, scrolled_body];
    parts.extend(
        foot.map(|foot| shown_when_set_up_by(is_sheet, move || sheet_foot((foot.set_up)(), theme))),
    );
    let shown_panel = animation(
        motion.come(),
        |come| faded(*come),
        column(parts).style_from(host, panel_parts_style),
    )
    .named(name)
    .style(FILLING_ITS_ROOM)
    .draw_from(host, draw_panel)
    .hit_kind(HitKind::Control)
    .describe(Role::Dialog, title)
    .focused_at_start();
    let follower = leaf("panel host follower", PanelHostFollower::new(host, motion)).style(Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        width: Length::Fixed(0.0),
        height: Length::Fixed(0.0),
        ..Style::COLUMN
    });
    let behind_sheet = column(())
        .named("behind the sheet")
        .style_from(host, behind_sheet_style)
        .hit_kind(HitKind::KeepsPans);
    let moved_panel = animation(
        motion.lowered(),
        |lowered| moved_down(*lowered),
        shown_panel,
    )
    .style_from(host, moved_style);
    column((follower, behind_sheet, moved_panel)).style_from(host, room_style)
}

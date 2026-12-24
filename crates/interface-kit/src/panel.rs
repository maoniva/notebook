use drawing::DisplayList;
use geometry::{Insets, Point, Rect, Size};
use host_contract::{HitKind, HostState, HostTime, ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::Reactive;

use crate::bar_coming::{BarComing, bar_coming};
use crate::bar_motion::BarMotion;
use crate::describing::Role;
use crate::dialog::draw_panel_surface;
use crate::side_panels::right_sidebar_button_place;
use crate::theme::Theme;
use crate::view_tree::{
    Alignment, DrawContext, GroupNumbers, Leaf, Length, Placing, ScrollViewOptions, Style, View,
    animation, column, leaf, scroll_view,
};

/// What a [`panel`] holds and is called.
#[derive(Debug)]
pub struct PanelContent<A> {
    /// The name of its view, and so of the control it is described as.
    pub name: &'static str,
    /// Its title, which labels it.
    pub title: &'static str,
    /// The scroller its body scrolls in, on a host with scrollers.
    pub scroller: ScrollerName,
    /// How far one line of a wheel that clicks scrolls its body, in pixels.
    pub line_length: f32,
    /// What it holds, laid out at the panel's width.
    pub body: View<A>,
}

#[derive(Clone, Copy, PartialEq)]
struct PanelHost {
    theme: Theme,
    room: Insets,
    width: f32,
}

impl PanelHost {
    const BEFORE_THE_HOST_IS_KNOWN: Self = Self {
        theme: Theme::LIGHT,
        room: Insets::ZERO,
        width: 0.0,
    };

    fn of(state: &HostState) -> Self {
        let theme = Theme::for_host(state);
        let sizes = &theme.sizes;
        let area = &state.area;
        let edge_room = f32::from(sizes.sidebar_button_inset);
        let button = right_sidebar_button_place(area.size, area.window_buttons, sizes);
        let below_button =
            button.origin.y + button.size.height + f32::from(sizes.sidebar_button_gap);
        let under_keyboard = area.keyboard.map_or(0.0, |keyboard| {
            (area.size.height - keyboard.origin.y).max(0.0)
        });
        let room = Insets::new(
            below_button.max(area.covered.top),
            area.covered.right + edge_room,
            area.covered.bottom.max(under_keyboard) + edge_room,
            area.covered.left + edge_room,
        );
        Self {
            theme,
            room,
            width: f32::from(sizes.panel_width)
                .min(area.size.width - room.left - room.right)
                .max(0.0),
        }
    }
}

struct PanelHostFollower {
    host: Reactive<PanelHost>,
    coming: BarComing,
}

impl PanelHostFollower {
    fn show(&self, shown: bool) {
        let fade = self.host.get_untracked_for_kit().theme.control_fade;
        self.coming.show(shown, BarMotion::Fade(fade));
    }
}

impl<A> Leaf<A> for PanelHostFollower {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        self.host.set(PanelHost::of(state));
    }

    fn close(&self, _: HostTime) {
        self.show(false);
    }
}

const fn room_style(host: &PanelHost) -> Style {
    Style {
        padding: host.room,
        align_children: Alignment::End,
        ..Style::COLUMN
    }
}

const fn floating_style(host: &PanelHost) -> Style {
    Style {
        width: Length::Fixed(host.width),
        shrinks_past_content: true,
        ..Style::COLUMN
    }
}

fn faded(come: f64) -> GroupNumbers {
    GroupNumbers {
        opacity: geometry::opacity_nearest(come * 255.0),
        ..GroupNumbers::NONE
    }
}

fn draw_panel(host: &PanelHost, context: &DrawContext, display_list: &mut DisplayList) {
    let whole = Rect::new(Point::new(0.0, 0.0), context.size());
    draw_panel_surface(whole, &host.theme, display_list);
}

/// A panel floating over the app area that holds what its user lays on it, for the set-up of an
/// [`crate::OverlayOfViews`], whose action closes it.
///
/// It lies at the top right, clear of the window's edges, of what the platform covers and of the button that opens
/// the right sidebar, [`crate::ControlSizes::panel_width`] wide or as wide as the room, as tall as its body and at
/// most the room, where its body scrolls inside it. Nothing dims behind it, and the views behind it go on scrolling.
/// It fades in and out as a dialog does. It is described as a dialog labelled by its title, and has the keyboard's
/// focus as it opens, so it keeps every key (`docs/design/components.md`, "The panel").
#[must_use]
pub fn panel<A: 'static>(content: PanelContent<A>) -> View<A> {
    let PanelContent {
        name,
        title,
        scroller,
        line_length,
        body,
    } = content;
    let host = Reactive::new_for_kit("panel host", PanelHost::BEFORE_THE_HOST_IS_KNOWN);
    let coming = bar_coming("panel come");
    let follower = PanelHostFollower { host, coming };
    coming.start_afresh();
    follower.show(true);
    let options = ScrollViewOptions {
        scroller,
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length,
    };
    let scrolled_body = scroll_view(options, body).style(Style {
        shrinks_past_content: true,
        ..Style::COLUMN
    });
    let floating = animation(coming.come(), |come| faded(*come), scrolled_body)
        .named(name)
        .style_from(host, floating_style)
        .draw_from(host, draw_panel)
        .hit_kind(HitKind::Control)
        .describe(Role::Dialog, title)
        .focused_at_start();
    let follower = leaf("panel host follower", follower).style(Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        width: Length::Fixed(0.0),
        height: Length::Fixed(0.0),
        ..Style::COLUMN
    });
    column((follower, floating)).style_from(host, room_style)
}

use geometry::{Insets, Point};
use host_contract::{HitKind, ScrollAxis, ScrollBar};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::describing::Role;
use crate::floating_control::FloatingControlDrawing;
use crate::form::host_theme;
use crate::keyboard_focus::presses_button;
use crate::panel::{PanelContent, panel_title};
use crate::picture::{Picture, PictureStep};
use crate::theme::Theme;
use crate::view_tree::{
    Alignment, Length, Placing, ScrollViewOptions, Style, View, column, scroll_view,
};

const TICK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(5.0, 12.8),
        PictureStep::LineTo(10.0, 17.8),
        PictureStep::LineTo(19.5, 6.8),
    ],
};

const AS_TALL_AS_ITS_CONTENT: Style = Style {
    width: Length::Fill,
    shrink: 0.0,
    ..Style::COLUMN
};

/// `content` as the platform's sheet holds it: its title and its body, which scroll under a tick at the top right that
/// closes the sheet.
pub fn in_platform_sheet<A: Clone + 'static>(content: PanelContent<A>) -> View<A> {
    let PanelContent {
        name,
        title,
        scroller,
        line_length,
        close,
        body,
    } = content;
    let (host_theme, follower) = host_theme("platform sheet theme");
    let theme = derived_for_kit("platform sheet theme read", move || host_theme.get());
    let page = scroll_view(
        ScrollViewOptions {
            scroller,
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length,
        },
        column((title_on_the_ticks_line(title, theme), body)).style(AS_TALL_AS_ITS_CONTENT),
    )
    .style(Style::WHOLE_AREA);
    column((follower, page, tick(close, theme)))
        .named(name)
        .style(Style::WHOLE_AREA)
        .hit_kind(HitKind::Control)
        .describe(Role::Dialog, title)
        .focused_at_start()
}

fn tick<A: Clone + 'static>(close: A, theme: Derived<Theme>) -> View<A> {
    let button = column(())
        .named("sheet done")
        .style_from(theme, |theme| {
            let size = Length::Fixed(f32::from(theme.sizes.control_size));
            Style {
                width: size,
                height: size,
                ..Style::COLUMN
            }
        })
        .draw_from(theme, |theme, context, display_list| {
            FloatingControlDrawing {
                size: context.size(),
                picture: TICK,
                picture_turned: 0.0,
                on: false,
                held: context.held(),
            }
            .draw_with_hairline(theme, display_list);
        })
        .hit_kind(HitKind::Control)
        .on_release(close.clone())
        .on_keys(presses_button, close)
        .describe(Role::Button, "Done");
    column((button,)).style_from(theme, |theme| {
        let room_around = f32::from(theme.sizes.panel_header_side_room);
        Style {
            width: Length::Fill,
            placing: Placing::At(Point::new(0.0, 0.0)),
            padding: Insets::new(room_around, room_around, 0.0, 0.0),
            align_children: Alignment::End,
            ..Style::COLUMN
        }
    })
}

fn title_on_the_ticks_line<A: 'static>(title: &'static str, theme: Derived<Theme>) -> View<A> {
    let ticks_line = column((panel_title(title, theme),)).style_from(theme, |theme| Style {
        height: Length::Fixed(f32::from(theme.sizes.control_size)),
        justify_children: Alignment::Centre,
        align_children: Alignment::Start,
        ..Style::COLUMN
    });
    column((ticks_line,)).style_from(theme, |theme| Style {
        height: Length::Fixed(f32::from(theme.sizes.panel_header_height)),
        shrink: 0.0,
        padding: Insets::new(
            f32::from(theme.sizes.panel_header_side_room),
            0.0,
            0.0,
            f32::from(theme.sizes.form_side_room),
        ),
        ..Style::COLUMN
    })
}

use geometry::{Insets, Point};
use host_contract::{HitKind, ScrollAxis, ScrollBar};
use interface_kit::{
    Alignment, ControlSizes, FloatingControlDrawing, Length, Picture, PictureStep, Placing, Role,
    ScrollViewOptions, Style, View, column, presses_button, scroll_view,
};

use crate::appearance_page::appearance_page;
use crate::settings_pane::{
    SETTINGS_PANE, SETTINGS_PANE_SCROLLER, SETTINGS_PANE_TITLE, SettingsPaneAction,
    SettingsPaneProps,
};

const TICK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(5.0, 12.8),
        PictureStep::LineTo(10.0, 17.8),
        PictureStep::LineTo(19.5, 6.8),
    ],
};

const FILLING: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

const WHOLE_SHEET: Style = Style {
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..FILLING
};

/// The settings pane in a sheet of the platform's: a tick at the top right that closes it, over the page of settings.
///
/// The page scrolls out of sight below the header the tick lies in, so no row goes under the tick. The pane draws no
/// background, which is the platform's.
///
/// Its user opens it as a platform sheet [`SETTINGS_PANE_HEIGHT_IN_SHEET`](crate::SETTINGS_PANE_HEIGHT_IN_SHEET) tall, and turns each
/// [`SettingsPaneAction`] into an action of its own.
#[must_use]
pub fn settings_pane_in_sheet<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let page = column((scroll_view(
        ScrollViewOptions {
            scroller: SETTINGS_PANE_SCROLLER,
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: f32::from(ControlSizes::MOUSE.form_row_height),
        },
        appearance_page(props),
    )
    .style(FILLING),))
    .style_from(props.theme, |theme| Style {
        padding: Insets::new(f32::from(theme.sizes.panel_header_height), 0.0, 0.0, 0.0),
        ..WHOLE_SHEET
    });
    column((page, header_with_tick(props)))
        .named(SETTINGS_PANE)
        .style(WHOLE_SHEET)
        .hit_kind(HitKind::Control)
        .describe(Role::Dialog, SETTINGS_PANE_TITLE)
        .focused_at_start()
}

fn header_with_tick<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let button = column(())
        .named("settings pane done")
        .style_from(props.theme, |theme| {
            let size = Length::Fixed(f32::from(theme.sizes.control_size));
            Style {
                width: size,
                height: size,
                ..Style::COLUMN
            }
        })
        .draw_from(props.theme, |theme, context, display_list| {
            FloatingControlDrawing {
                size: context.size(),
                picture: TICK,
                picture_turned: 0.0,
                on: false,
                held: context.held(),
            }
            .draw(theme, display_list);
        })
        .hit_kind(HitKind::Control)
        .on_release(SettingsPaneAction::Close.into())
        .on_keys(presses_button, SettingsPaneAction::Close.into())
        .describe(Role::Button, "Done");
    column((button,))
        .hit_kind(HitKind::Background)
        .style_from(props.theme, |theme| {
            let room_around = f32::from(theme.sizes.panel_header_side_room);
            Style {
                width: Length::Fill,
                height: Length::Fixed(f32::from(theme.sizes.panel_header_height)),
                placing: Placing::At(Point::new(0.0, 0.0)),
                padding: Insets::new(room_around, room_around, 0.0, 0.0),
                align_children: Alignment::End,
                ..Style::COLUMN
            }
        })
}

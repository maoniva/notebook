use geometry::{Insets, Point};
use host_contract::{HitKind, ScrollAxis, ScrollBar};
use interface_kit::{
    Alignment, ControlSizes, FloatingControlDrawing, Length, Picture, PictureStep, Placing, Role,
    ScrollViewOptions, Style, Theme, View, column, panel_title, presses_button, scroll_view,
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

const WHOLE_SHEET: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

const AS_TALL_AS_ITS_SETTINGS: Style = Style {
    width: Length::Fill,
    shrink: 0.0,
    ..Style::COLUMN
};

/// The settings pane in a sheet of the platform's: its title and the page of settings, which scroll under a tick at the
/// top right that closes it.
///
/// The pane draws no background, which is the platform's.
///
/// Its user opens it as a platform sheet [`SETTINGS_PANE_HEIGHT_IN_SHEET`](crate::SETTINGS_PANE_HEIGHT_IN_SHEET) tall,
/// and turns each [`SettingsPaneAction`] into an action of its own.
#[must_use]
pub fn settings_pane_in_sheet<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let page = scroll_view(
        ScrollViewOptions {
            scroller: SETTINGS_PANE_SCROLLER,
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: f32::from(ControlSizes::MOUSE.form_row_height),
        },
        column((title_on_the_ticks_line(props), appearance_page(props)))
            .style(AS_TALL_AS_ITS_SETTINGS),
    )
    .style(WHOLE_SHEET);
    column((page, tick(props)))
        .named(SETTINGS_PANE)
        .style(WHOLE_SHEET)
        .hit_kind(HitKind::Control)
        .describe(Role::Dialog, SETTINGS_PANE_TITLE)
        .focused_at_start()
}

const fn with_a_hairline(theme: &Theme) -> Theme {
    Theme {
        floating_control_has_hairline: true,
        ..*theme
    }
}

fn tick<A: Clone + From<SettingsPaneAction> + 'static>(props: SettingsPaneProps) -> View<A> {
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
            .draw(&with_a_hairline(theme), display_list);
        })
        .hit_kind(HitKind::Control)
        .on_release(SettingsPaneAction::Close.into())
        .on_keys(presses_button, SettingsPaneAction::Close.into())
        .describe(Role::Button, "Done");
    column((button,)).style_from(props.theme, |theme| {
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

fn title_on_the_ticks_line<A: 'static>(props: SettingsPaneProps) -> View<A> {
    let ticks_line =
        column((panel_title(SETTINGS_PANE_TITLE, props.theme),)).style_from(props.theme, |theme| {
            Style {
                height: Length::Fixed(f32::from(theme.sizes.control_size)),
                justify_children: Alignment::Centre,
                align_children: Alignment::Start,
                ..Style::COLUMN
            }
        });
    column((ticks_line,)).style_from(props.theme, |theme| Style {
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

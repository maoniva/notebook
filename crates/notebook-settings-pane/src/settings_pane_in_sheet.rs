use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect};
use host_contract::{HitKind, ScrollAxis, ScrollBar};
use interface_kit::{
    Alignment, ControlSizes, DrawContext, FloatingControlDrawing, Length, Picture, PictureStep,
    Placing, Role, ScrollViewOptions, Style, Theme, View, column, presses_button, scroll_view,
};

use crate::appearance_page::appearance_page;
use crate::settings_pane::{
    APPEARANCE, SETTINGS_PANE, SETTINGS_PANE_SCROLLER, SettingsPaneAction, SettingsPaneProps,
};

/// How tall the settings pane is in a platform sheet, in pixels, without what the platform adds: about as tall as the
/// iPhone's keyboard.
pub const SETTINGS_PANE_HEIGHT_IN_SHEET: f32 = 300.0;

const TICK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(5.0, 12.8),
        PictureStep::LineTo(10.0, 17.8),
        PictureStep::LineTo(19.5, 6.8),
    ],
};
const ROOM_AROUND_THE_TICK: f32 = 10.0;

const WHOLE_SHEET: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// The settings pane in a sheet of the platform's: the page of theme settings, which scrolls, under a tick at the top
/// right that closes it, with no title in sight.
///
/// Its user opens it as a platform sheet [`SETTINGS_PANE_HEIGHT_IN_SHEET`] tall, and turns each
/// [`SettingsPaneAction`] into an action of its own.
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
        appearance_page(props),
    )
    .style(WHOLE_SHEET);
    column((page, tick(props)))
        .named(SETTINGS_PANE)
        .style(WHOLE_SHEET)
        .draw_from(props.theme, fill_with_the_panels_colour)
        .hit_kind(HitKind::Control)
        .describe(Role::Dialog, APPEARANCE)
        .focused_at_start()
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
            .draw(theme, display_list);
        })
        .hit_kind(HitKind::Control)
        .on_release(SettingsPaneAction::Close.into())
        .on_keys(presses_button, SettingsPaneAction::Close.into())
        .describe(Role::Button, "Done");
    column((button,)).style(Style {
        width: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        padding: Insets::new(ROOM_AROUND_THE_TICK, ROOM_AROUND_THE_TICK, 0.0, 0.0),
        align_children: Alignment::End,
        ..Style::COLUMN
    })
}

fn fill_with_the_panels_colour(
    theme: &Theme,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: theme.panel_fill,
    });
}

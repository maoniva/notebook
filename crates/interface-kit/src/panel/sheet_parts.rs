use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::HitKind;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::motion::PanelMotion;
use super::placing::PanelHost;
use crate::animation::{DragAxis, DragRelease};
use crate::bar_button_content::BarButtonContent;
use crate::bar_views::bar_button;
use crate::theme::Theme;
use crate::themed_words::themed_words;
use crate::view_tree::{
    Alignment, DrawContext, Length, Placing, Style, TextLook, View, column, row, with_kit_fonts,
};

const DONE: &str = "Done";

const fn title_look(theme: &Theme) -> TextLook {
    TextLook {
        paragraph: theme.sizes.dialog_title,
        ink: theme.ink,
    }
}

fn header_style(theme: &Theme) -> Style {
    let side_room = f32::from(theme.sizes.panel_header_side_room);
    Style {
        height: Length::Fixed(f32::from(theme.sizes.panel_header_height)),
        padding: Insets::new(0.0, side_room, 0.0, side_room),
        shrink: 0.0,
        align_children: Alignment::Centre,
        justify_children: Alignment::End,
        ..Style::ROW
    }
}

const TITLE_STYLE: Style = Style {
    placing: Placing::At(Point::new(0.0, 0.0)),
    width: Length::Fill,
    height: Length::Fill,
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::COLUMN
};

fn draw_line_at(top: f32, theme: &Theme, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, top),
            Size::new(context.size().width, f32::from(theme.sizes.row_edge_width)),
        ),
        colour: theme.row_edge,
    });
}

/// A sheet's header: `title` in its middle and Done at its trailing end, which sends `close` as it is let go, over a
/// hairline.
pub fn sheet_header<A: 'static>(title: &'static str, close: A, theme: Derived<Theme>) -> View<A> {
    let done_content = derived_for_kit("panel done content", move || {
        theme.with(|theme| with_kit_fonts(|fonts| BarButtonContent::worded(fonts, DONE, theme)))
    });
    row((
        column((themed_words(title, title_look, theme),)).style(TITLE_STYLE),
        bar_button("panel done", theme, done_content, false, true).on_release(close),
    ))
    .style_from(theme, header_style)
    .draw_from(theme, |theme, context, display_list| {
        let top = context.size().height - f32::from(theme.sizes.row_edge_width);
        draw_line_at(top, theme, context, display_list);
    })
    .hit_kind(HitKind::KeepsPans)
    .hit_kind_throughout(HitKind::KeepsPans)
}

/// `header` as the handle that a finger drags its sheet down by, which sends `close` when it lets the sheet go far
/// enough down or fast enough.
pub fn dragging_the_sheet<A: Clone + 'static>(
    header: View<A>,
    close: A,
    host: Reactive<PanelHost>,
    motion: PanelMotion,
) -> View<A> {
    header.drag_once_moved(
        motion.lowered(),
        DragAxis::Y,
        0.0,
        closing_when_let_go(close, host),
    )
}

/// `scrolled_body`, the scroll view of a panel's body, as the handle that a finger drags its sheet down by while the
/// body lies at its top, which sends `close` as the header's drag does. A floating panel is dragged by nothing.
pub fn pulling_the_sheet<A: Clone + 'static>(
    scrolled_body: View<A>,
    close: A,
    host: Reactive<PanelHost>,
    motion: PanelMotion,
) -> View<A> {
    scrolled_body.drag_once_pulled_from_start(
        motion.lowered(),
        move || host.get_untracked_for_kit().is_sheet(),
        closing_when_let_go(close, host),
    )
}

fn closing_when_let_go<A: Clone>(
    close: A,
    host: Reactive<PanelHost>,
) -> impl Fn(DragRelease) -> Option<A> {
    move |release| {
        host.get_untracked_for_kit()
            .sheet_closes_when_let_go(release)
            .then(|| close.clone())
    }
}

/// A sheet's foot: its user's `foot`, under a hairline. It keeps every pan that starts on it from scrollers, so `foot`
/// holds no scroll view and no text field.
pub fn sheet_foot<A>(foot: View<A>, theme: Derived<Theme>) -> View<A> {
    column((foot,))
        .style(Style {
            shrink: 0.0,
            ..Style::COLUMN
        })
        .draw_from(theme, |theme, context, display_list| {
            draw_line_at(0.0, theme, context, display_list);
        })
        .hit_kind(HitKind::KeepsPans)
        .hit_kind_throughout(HitKind::KeepsPans)
}

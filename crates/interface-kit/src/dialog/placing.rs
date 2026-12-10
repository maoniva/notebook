use geometry::{Point, Rect, Size, pixels_from_whole_u32, whole_pixels_at_most};
use text_layout::{Fonts, Paragraph};

use crate::calendar::Calendar;

use super::{Dialog, Placed, PlacedButton};

fn width_for_layout(width: f32) -> u16 {
    u16::try_from(whole_pixels_at_most(width).max(1)).unwrap_or(1)
}

pub fn place(dialog: &mut Dialog, area: Rect, room: Rect, fonts: &mut Fonts) {
    let theme = dialog.theme;
    let sizes = &theme.sizes;
    let padding = f32::from(sizes.dialog_padding);
    let width = dialog.panel_size(room).width;
    let inner_width = padding.mul_add(-2.0, width).max(1.0);
    let layout_width = width_for_layout(inner_width);
    let title = fonts.lay_out_paragraph(
        Paragraph::plain(&dialog.title, sizes.dialog_title),
        layout_width,
    );
    let message = dialog.message.as_ref().map(|message| {
        fonts.lay_out_paragraph(
            Paragraph::plain(message, sizes.dialog_message),
            layout_width,
        )
    });
    let mut height = padding + pixels_from_whole_u32(title.height());
    let message_top = height + f32::from(sizes.dialog_title_gap);
    if let Some(message) = message.as_ref() {
        height = message_top + pixels_from_whole_u32(message.height());
    }
    let field_top = height + f32::from(sizes.dialog_message_gap);
    let field_height = f32::from(sizes.text_field_height);
    let problem_top = field_top + field_height + f32::from(sizes.dialog_problem_gap);
    if let Some(body_bottom) = body_bottom(dialog, problem_top, field_top) {
        height = body_bottom;
    }
    let buttons_top = height + f32::from(sizes.dialog_buttons_gap);
    let button_height = f32::from(sizes.dialog_button_height);
    height = buttons_top + button_height + padding;
    let panel = centred_in(room, Size::new(width, height));
    let inner_left = panel.origin.x + padding;
    let body = Rect::new(
        Point::new(inner_left, panel.origin.y + field_top),
        Size::new(inner_width, field_height),
    );
    if let Some(field) = dialog.field.as_mut() {
        field.place(body);
        field.lay_out(fonts);
    }
    place_calendar(dialog, fonts, body);
    place_buttons(dialog, fonts, panel, panel.origin.y + buttons_top);
    lay_out_problem(dialog, fonts, layout_width);
    dialog.placed = Some(Placed {
        area,
        panel,
        title: (title, Point::new(inner_left, panel.origin.y + padding)),
        message: message.map(|message| {
            (
                message,
                Point::new(inner_left, panel.origin.y + message_top),
            )
        }),
        problem_top: panel.origin.y + problem_top,
    });
}

fn body_bottom(dialog: &Dialog, problem_top: f32, field_top: f32) -> Option<f32> {
    let sizes = &dialog.theme.sizes;
    if dialog.field.is_some() {
        return Some(problem_top + f32::from(sizes.problem_line.line_height));
    }
    dialog
        .calendar
        .as_ref()
        .map(|_| field_top + Calendar::size(&dialog.theme).height)
}

fn place_calendar(dialog: &mut Dialog, fonts: &mut Fonts, body: Rect) {
    let theme = dialog.theme;
    if let Some(calendar) = dialog.calendar.as_mut() {
        let width = Calendar::size(&theme).width;
        calendar.place(Point::new(
            crate::centring::centred_start(body.origin.x, body.size.width, width),
            body.origin.y,
        ));
        calendar.lay_out_words(fonts);
    }
}

fn centred_in(room: Rect, size: Size) -> Rect {
    Rect::new(
        Point::new(
            crate::centring::centred_start(room.origin.x, room.size.width, size.width),
            (room.origin.y + (room.size.height - size.height) / 2.0)
                .round()
                .max(room.origin.y),
        ),
        size,
    )
}

fn lay_out_problem(dialog: &mut Dialog, fonts: &mut Fonts, layout_width: u16) {
    let problem_text = dialog.problem.clone().unwrap_or_default();
    let laid_out_already = dialog
        .problem_layout
        .as_ref()
        .is_some_and(|(text, _)| *text == problem_text);
    if !laid_out_already {
        let layout = fonts.lay_out_paragraph(
            Paragraph::plain(&problem_text, dialog.theme.sizes.problem_line),
            layout_width,
        );
        dialog.problem_layout = Some((problem_text, layout));
    }
}

fn place_buttons(dialog: &mut Dialog, fonts: &mut Fonts, panel: Rect, top: f32) {
    let sizes = dialog.theme.sizes;
    let side = f32::from(sizes.dialog_button_side_padding);
    let gap = f32::from(sizes.dialog_button_gap);
    let height = f32::from(sizes.dialog_button_height);
    let laid: Vec<_> = dialog
        .buttons
        .iter()
        .map(|button| {
            let words = fonts.lay_out_paragraph(
                Paragraph::plain(&button.label, sizes.dialog_button),
                u16::MAX,
            );
            let width = side.mul_add(2.0, words.width().ceil());
            (button.clone(), words, width)
        })
        .collect();
    let gaps = f32::from(u16::try_from(laid.len().saturating_sub(1)).unwrap_or(u16::MAX));
    let total = gap.mul_add(gaps, laid.iter().map(|(_, _, width)| width).sum::<f32>());
    let mut left = panel.origin.x + panel.size.width - f32::from(sizes.dialog_padding) - total;
    dialog.placed_buttons = laid
        .into_iter()
        .map(|(button, words, width)| {
            let rect = Rect::new(Point::new(left, top), Size::new(width, height));
            left += width + gap;
            PlacedButton {
                button,
                words,
                rect,
            }
        })
        .collect();
}

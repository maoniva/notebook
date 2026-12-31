use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use text_layout::{ParagraphLayout, TextColours};

use crate::continuous_corner::continuous_corner_path;
use crate::one_line::cut_to_width;
use crate::theme::Theme;
use crate::view_tree::{lay_out_line, with_kit_fonts};

pub(super) struct SliderShown<'a> {
    pub label: &'a str,
    pub amount_words: &'a str,
    pub filled: f32,
}

pub(super) fn draw_slider(
    shown: &SliderShown<'_>,
    size: Size,
    theme: &Theme,
    display_list: &mut DisplayList,
) {
    let bar = Rect::new(Point::new(0.0, 0.0), size);
    let path = continuous_corner_path(bar, f32::from(theme.sizes.slider_corner_radius));
    display_list.push(DisplayItem::FillPath {
        path: path.clone(),
        colour: theme.form_control_track,
    });
    let mut fill = DisplayList::new();
    fill.push(DisplayItem::FillPath {
        path,
        colour: theme.form_control_fill,
    });
    display_list.push(DisplayItem::Clip {
        rect: Rect::new(bar.origin, Size::new(shown.filled, size.height)),
        corner_radius: 0.0,
        items: fill,
    });
    draw_words(shown, size, theme, display_list);
}

fn draw_words(shown: &SliderShown<'_>, size: Size, theme: &Theme, display_list: &mut DisplayList) {
    let style = theme.sizes.words;
    let side_room = f32::from(theme.sizes.slider_side_room);
    let amount = lay_out_line(shown.amount_words, style);
    let amount_left = size.width - side_room - amount.width();
    let label_room = amount_left - f32::from(theme.sizes.slider_words_gap) - side_room;
    let label_room = u16::try_from(whole_pixels_at_most(label_room).max(0)).unwrap_or(u16::MAX);
    let label = with_kit_fonts(|fonts| cut_to_width(fonts, shown.label, style, label_room));
    let top = (size.height - f32::from(style.line_height)) / 2.0;
    let mut draw = |words: &ParagraphLayout, left| {
        let colours = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        words.draw(Point::new(left, top), colours, display_list);
    };
    draw(&label, side_room);
    draw(&amount, amount_left);
}

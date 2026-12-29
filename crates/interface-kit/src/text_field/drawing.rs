use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use geometry::{Point, Rect, Size};
use text_layout::TextColours;

use super::{TextField, TextFieldShape};
use crate::bar_drawing::draw_floating_glass;
use crate::outline::{inset, rounded_path};

impl TextField {
    /// Adds it to a display list: its look, its leading picture, its text or placeholder with the selection behind
    /// it and the caret while it has the focus, both only where the host draws neither, and its clear button.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.draw_look(display_list);
        let theme = &self.theme;
        let sizes = &theme.sizes;
        if let Some(picture) = self.look.leading {
            let size = f32::from(sizes.text_field_picture_size);
            let rect = Rect::new(
                Point::new(
                    self.rect.origin.x + f32::from(sizes.text_field_inset),
                    self.rect.origin.y + (self.rect.size.height - size) / 2.0,
                ),
                Size::new(size, size),
            );
            picture.draw(rect, theme.secondary_ink, display_list);
        }
        let mut text_items = DisplayList::new();
        self.draw_text(&mut text_items);
        display_list.push(DisplayItem::Clip {
            rect: self.text_room(),
            corner_radius: 0.0,
            items: text_items,
        });
        if let Some(clear) = self.clear_rect() {
            self.draw_clear_button(clear, display_list);
        }
    }

    fn draw_look(&self, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let radius = match self.look.shape {
            TextFieldShape::Capsule => {
                draw_floating_glass(theme, self.rect, display_list);
                self.rect.size.height / 2.0
            }
            TextFieldShape::Rounded => {
                let radius = f32::from(theme.sizes.text_field_corner_radius);
                display_list.push(DisplayItem::FillRoundedRect {
                    rect: self.rect,
                    corner_radius: radius,
                    colour: theme.field_fill,
                });
                radius
            }
        };
        match (self.has_problem, self.look.shape) {
            (true, _) => self.draw_edge(radius, theme.destructive, display_list),
            (false, TextFieldShape::Rounded) => {
                self.draw_edge(radius, theme.row_edge, display_list);
            }
            (false, TextFieldShape::Capsule) => {}
        }
    }

    fn draw_edge(&self, corner_radius: f32, colour: Colour, display_list: &mut DisplayList) {
        let width = f32::from(self.theme.sizes.row_edge_width);
        display_list.push(DisplayItem::StrokePath {
            path: rounded_path(inset(self.rect, width / 2.0), corner_radius - width / 2.0),
            width,
            colour,
        });
    }

    fn draw_text(&self, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let origin = self.text_origin();
        let draws_caret = self.host.is_some_and(|host| host.draws_caret);
        let draws_selection = self.host.is_some_and(|host| host.draws_selection);
        if self.text.is_empty() {
            if let Some(placeholder) = self.placeholder.as_ref() {
                placeholder.draw(
                    origin,
                    colours(theme.secondary_ink, theme.label_highlight),
                    display_list,
                );
            }
        } else if let Some(laid) = self.laid.as_ref() {
            let range = self.selection.range();
            if self.focused && !draws_selection && range.start != range.end {
                let selected = self.line_rect(range.start, range.end);
                display_list.push(DisplayItem::FillRect {
                    rect: selected,
                    colour: theme.text_selection,
                });
            }
            laid.layout.draw(
                origin,
                colours(theme.ink, theme.label_highlight),
                display_list,
            );
        }
        let range = self.selection.range();
        if self.focused && !draws_caret && range.start == range.end {
            let width = f32::from(theme.sizes.text_field_caret_width);
            let x = self.x_at(self.selection.head);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(x - width / 2.0, origin.y),
                    Size::new(width, f32::from(theme.sizes.text_field.line_height)),
                ),
                colour: theme.ink,
            });
        }
    }

    fn draw_clear_button(&self, clear: Rect, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let circle = f32::from(theme.sizes.text_field_clear_circle);
        let middle = Point::new(
            clear.origin.x + clear.size.width / 2.0,
            clear.origin.y + clear.size.height / 2.0,
        );
        let fill = if self.clear_held {
            theme.ink
        } else {
            theme.secondary_ink
        };
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(
                Point::new(middle.x - circle / 2.0, middle.y - circle / 2.0),
                Size::new(circle, circle),
            ),
            corner_radius: circle / 2.0,
            colour: fill,
        });
        let arm = circle * 0.18;
        display_list.push(DisplayItem::StrokePath {
            path: Path::new(vec![
                PathStep::MoveTo(Point::new(middle.x - arm, middle.y - arm)),
                PathStep::LineTo(Point::new(middle.x + arm, middle.y + arm)),
                PathStep::MoveTo(Point::new(middle.x + arm, middle.y - arm)),
                PathStep::LineTo(Point::new(middle.x - arm, middle.y + arm)),
            ]),
            width: 1.5,
            colour: theme.panel_fill,
        });
    }
}

const fn colours(ink: Colour, highlight: Colour) -> TextColours {
    TextColours { ink, highlight }
}

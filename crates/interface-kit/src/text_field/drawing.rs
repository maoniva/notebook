use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep, RoundedRectShadow};
use geometry::{Point, Rect, Size};
use text_layout::TextColours;

use super::{TextField, TextFieldShape};
use crate::outline::rounded_path;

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
        let sizes = &theme.sizes;
        let rect = self.rect;
        let (radius, fill) = match self.look.shape {
            TextFieldShape::Capsule => {
                let radius = rect.size.height / 2.0;
                display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
                    rect,
                    corner_radius: radius,
                    drop: f32::from(sizes.row_shadow_drop),
                    blur_deviation: f32::from(sizes.row_shadow_blur_deviation),
                    colour: theme.row_shadow,
                }));
                (radius, theme.floating_control_fill)
            }
            TextFieldShape::Rounded => {
                (f32::from(sizes.text_field_corner_radius), theme.field_fill)
            }
        };
        display_list.push(DisplayItem::FillRoundedRect {
            rect,
            corner_radius: radius,
            colour: fill,
        });
        let Some(edge_colour) = self.edge_colour() else {
            return;
        };
        let edge = f32::from(sizes.row_edge_width);
        let inset = Rect::new(
            Point::new(rect.origin.x + edge / 2.0, rect.origin.y + edge / 2.0),
            Size::new(rect.size.width - edge, rect.size.height - edge),
        );
        display_list.push(DisplayItem::StrokePath {
            path: rounded_path(inset, radius - edge / 2.0),
            width: edge,
            colour: edge_colour,
        });
    }

    fn edge_colour(&self) -> Option<Colour> {
        let theme = &self.theme;
        let has_hairline = match self.look.shape {
            TextFieldShape::Capsule => theme.floating_control_has_hairline,
            TextFieldShape::Rounded => true,
        };
        if self.has_problem {
            Some(theme.destructive)
        } else {
            has_hairline.then_some(theme.row_edge)
        }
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

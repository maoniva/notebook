use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Size};
use host_contract::HostTime;
use text_layout::TextColours;

use super::{Dialog, DialogButtonKind, DialogPart, PlacedButton};
use crate::list::drawing::rounded_path;

const DISABLED_OPACITY: u8 = 102;

impl Dialog {
    /// Adds it to a display list as it looks at `time`: the scrim over the app area, the panel and what it holds, and
    /// the focus ring on its focused button. It draws nothing until it is placed.
    pub fn draw(&self, time: HostTime, display_list: &mut DisplayList) {
        let Some(placed) = self.placed.as_ref() else {
            return;
        };
        let opacity = self.fade.opacity(time, self.theme.control_fade);
        if opacity == 0 {
            return;
        }
        let mut items = DisplayList::new();
        let theme = &self.theme;
        let sizes = &theme.sizes;
        items.push(DisplayItem::FillRect {
            rect: placed.area,
            colour: theme.scrim,
        });
        let panel = placed.panel;
        let radius = f32::from(sizes.dialog_corner_radius);
        items.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect: panel,
            corner_radius: radius,
            drop: 0.0,
            blur_deviation: f32::from(sizes.dialog_shadow_blur_deviation),
            colour: theme.panel_shadow,
        }));
        items.push(DisplayItem::FillRoundedRect {
            rect: panel,
            corner_radius: radius,
            colour: theme.panel_fill,
        });
        let edge = f32::from(sizes.row_edge_width);
        items.push(DisplayItem::StrokePath {
            path: rounded_path(inset(panel, edge / 2.0), radius - edge / 2.0),
            width: edge,
            colour: theme.row_edge,
        });
        let (title, title_at) = &placed.title;
        title.draw(*title_at, colours(theme.ink, theme), &mut items);
        if let Some((message, message_at)) = placed.message.as_ref() {
            message.draw(*message_at, colours(theme.secondary_ink, theme), &mut items);
        }
        self.draw_body(placed.problem_top, &mut items);
        for (index, placed_button) in self.placed_buttons.iter().enumerate() {
            self.draw_button(index, placed_button, &mut items);
        }
        if opacity == u8::MAX {
            for item in items.items() {
                display_list.push(item.clone());
            }
        } else {
            display_list.push(DisplayItem::Faded { opacity, items });
        }
    }

    fn draw_body(&self, problem_top: f32, items: &mut DisplayList) {
        let theme = &self.theme;
        if let Some(field) = self.field.as_ref() {
            field.draw(items);
            if let Some((_, problem)) = self.problem_layout.as_ref() {
                problem.draw(
                    Point::new(field.rect().origin.x, problem_top),
                    colours(theme.destructive, theme),
                    items,
                );
            }
        }
        if let Some(calendar) = self.calendar.as_ref() {
            calendar.draw(items);
        }
    }

    fn draw_button(&self, index: usize, placed: &PlacedButton, items: &mut DisplayList) {
        let theme = &self.theme;
        let sizes = &theme.sizes;
        let radius = f32::from(sizes.dialog_button_corner_radius);
        let held = self.held == Some(index);
        let (fill, ink) = match placed.button.kind {
            DialogButtonKind::Cancel => (
                if held { theme.held_fill } else { theme.on_fill },
                theme.ink,
            ),
            DialogButtonKind::Default => (theme.ink, theme.panel_fill),
            DialogButtonKind::Destructive => (theme.destructive, theme.on_destructive),
        };
        let mut button_items = DisplayList::new();
        button_items.push(DisplayItem::FillRoundedRect {
            rect: placed.rect,
            corner_radius: radius,
            colour: fill,
        });
        let words = &placed.words;
        let at = Point::new(
            (placed.rect.origin.x + (placed.rect.size.width - words.width()) / 2.0).round(),
            (placed.rect.origin.y
                + (placed.rect.size.height - f32::from(sizes.dialog_button.line_height)) / 2.0)
                .round(),
        );
        words.draw(at, colours(ink, theme), &mut button_items);
        if self.button_enabled(index) {
            for item in button_items.items() {
                items.push(item.clone());
            }
        } else {
            items.push(DisplayItem::Faded {
                opacity: DISABLED_OPACITY,
                items: button_items,
            });
        }
        if self.focused == DialogPart::Button(index) {
            let width = f32::from(sizes.focus_ring_width);
            items.push(DisplayItem::StrokePath {
                path: rounded_path(inset(placed.rect, -width / 2.0), radius + width / 2.0),
                width,
                colour: theme.focus_ring,
            });
        }
    }
}

fn inset(rect: Rect, by: f32) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + by, rect.origin.y + by),
        Size::new(
            by.mul_add(-2.0, rect.size.width),
            by.mul_add(-2.0, rect.size.height),
        ),
    )
}

const fn colours(ink: Colour, theme: &crate::Theme) -> TextColours {
    TextColours {
        ink,
        highlight: theme.label_highlight,
    }
}

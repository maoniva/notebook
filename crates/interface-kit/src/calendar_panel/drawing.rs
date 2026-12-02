use drawing::{DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::HostTime;
use text_layout::TextColours;

use super::{CANCEL, CalendarPanel, PanelStop};
use crate::outline::{inset, rounded_path};

impl CalendarPanel {
    /// Adds it to a display list as it looks at `time`, over everything else: the paper's colour, opaque, with a
    /// hairline and a shadow, the calendar, Cancel in the fill of a control that is on and Set filled with the ink,
    /// and the focus ring once a key moved the focus. While it comes or goes it is faded, or scaled about its top.
    pub fn draw(&self, time: HostTime, display_list: &mut DisplayList) {
        let look = self.appearance.look(time, self.theme.bar_motion);
        if look.opacity == 0 {
            return;
        }
        let whole = (look.scale - 1.0).abs() <= f32::EPSILON;
        if whole && look.opacity == u8::MAX {
            self.draw_panel(display_list);
            return;
        }
        let mut items = DisplayList::new();
        self.draw_panel(&mut items);
        if !whole {
            let mut scaled = DisplayList::new();
            scaled.push(DisplayItem::Scaled {
                scaling: Scaling {
                    about: self.grows_from,
                    factor: look.scale,
                },
                items,
            });
            items = scaled;
        }
        display_list.push(DisplayItem::Faded {
            opacity: look.opacity,
            items,
        });
    }

    fn draw_panel(&self, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let radius = f32::from(theme.sizes.calendar_panel_corner_radius);
        display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect: self.rect,
            corner_radius: radius,
            drop: f32::from(theme.sizes.row_shadow_drop),
            blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
            colour: theme.row_shadow,
        }));
        display_list.push(DisplayItem::FillRoundedRect {
            rect: self.rect,
            corner_radius: radius,
            colour: theme.panel_fill,
        });
        let edge = f32::from(theme.sizes.row_edge_width);
        display_list.push(DisplayItem::StrokePath {
            path: rounded_path(inset(self.rect, edge / 2.0), radius - edge / 2.0),
            width: edge,
            colour: theme.row_edge,
        });
        self.calendar.draw(display_list);
        self.draw_buttons(display_list);
        self.draw_focus_ring(display_list);
    }

    fn draw_buttons(&self, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let sizes = theme.sizes;
        for (index, button) in self.buttons.iter().enumerate() {
            let (fill, ink) = if index == CANCEL {
                let fill = if self.held == Some(index) {
                    theme.held_fill
                } else {
                    theme.on_fill
                };
                (fill, theme.ink)
            } else {
                (theme.ink, theme.panel_fill)
            };
            display_list.push(DisplayItem::FillRoundedRect {
                rect: button.rect,
                corner_radius: f32::from(sizes.dialog_button_corner_radius),
                colour: fill,
            });
            let line = f32::from(sizes.dialog_button.line_height);
            button.words.draw(
                Point::new(
                    (button.rect.origin.x + (button.rect.size.width - button.words.width()) / 2.0)
                        .round(),
                    crate::centring::centred_start(
                        button.rect.origin.y,
                        button.rect.size.height,
                        line,
                    ),
                ),
                TextColours {
                    ink,
                    highlight: theme.label_highlight,
                },
                display_list,
            );
        }
    }

    fn draw_focus_ring(&self, display_list: &mut DisplayList) {
        if !self.focus_shows {
            return;
        }
        let sizes = self.theme.sizes;
        let rect = match self.stop {
            PanelStop::Calendar => self.calendar.rect(),
            PanelStop::Button(button) => self.buttons[button].rect,
        };
        let width = f32::from(sizes.focus_ring_width);
        let ring = Rect::new(
            Point::new(rect.origin.x - width / 2.0, rect.origin.y - width / 2.0),
            Size::new(rect.size.width + width, rect.size.height + width),
        );
        let radius = f32::from(sizes.focus_ring_corner_radius).min(ring.size.height / 2.0);
        display_list.push(DisplayItem::StrokePath {
            path: rounded_path(ring, radius),
            width,
            colour: self.theme.focus_ring,
        });
    }
}

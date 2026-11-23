use drawing::{DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::HostTime;
use text_layout::TextColours;

use super::{ItemPlace, LaidOutItem, Menu, MenuItem, MenuItemKey, Panel};
use crate::outline::{inset, rounded_path};
use crate::{Picture, PictureStep};

const CHECK_MARK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(5.0, 12.5),
        PictureStep::LineTo(10.0, 17.5),
        PictureStep::LineTo(19.0, 7.0),
    ],
};

const CHEVRON: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(9.0, 6.0),
        PictureStep::LineTo(15.0, 12.0),
        PictureStep::LineTo(9.0, 18.0),
    ],
};

impl<K: MenuItemKey> Menu<K> {
    /// Adds its open panels to a display list as they look at `time`, a submenu over its parent: each the paper's
    /// colour, opaque, with a hairline and a shadow, its highlighted item filled, check marks, second lines and the
    /// chevrons of items that open a submenu. While it comes or goes it is faded, or scaled about the point of its
    /// edge nearest what it opened from.
    pub fn draw(&self, time: HostTime, display_list: &mut DisplayList) {
        let look = self.appearance.look(time, self.theme.bar_motion);
        if look.opacity == 0 {
            return;
        }
        let whole = (look.scale - 1.0).abs() <= f32::EPSILON;
        if whole && look.opacity == u8::MAX {
            self.draw_panels(display_list);
            return;
        }
        let mut items = DisplayList::new();
        self.draw_panels(&mut items);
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

    fn draw_panels(&self, display_list: &mut DisplayList) {
        for (index, panel) in self.panels.iter().enumerate() {
            self.draw_panel(index, panel, display_list);
        }
    }

    fn draw_panel(&self, index: usize, panel: &Panel<K>, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let radius = f32::from(theme.sizes.menu_corner_radius);
        display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect: panel.rect,
            corner_radius: radius,
            drop: f32::from(theme.sizes.row_shadow_drop),
            blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
            colour: theme.row_shadow,
        }));
        display_list.push(DisplayItem::FillRoundedRect {
            rect: panel.rect,
            corner_radius: radius,
            colour: theme.panel_fill,
        });
        let mut inside = DisplayList::new();
        for item in 0..panel.items.len() {
            self.draw_item(panel, ItemPlace { panel: index, item }, &mut inside);
        }
        display_list.push(DisplayItem::Clip {
            rect: panel.rect,
            corner_radius: radius,
            items: inside,
        });
        let edge = f32::from(theme.sizes.row_edge_width);
        display_list.push(DisplayItem::StrokePath {
            path: rounded_path(inset(panel.rect, edge / 2.0), radius - edge / 2.0),
            width: edge,
            colour: theme.row_edge,
        });
    }

    fn item_rect(panel: &Panel<K>, laid_out: &LaidOutItem<K>, padding: f32) -> Rect {
        Rect::new(
            Point::new(
                panel.rect.origin.x + padding,
                panel.rect.origin.y + laid_out.top,
            ),
            Size::new(
                padding.mul_add(-2.0, panel.rect.size.width),
                laid_out.height,
            ),
        )
    }

    fn draw_item(&self, panel: &Panel<K>, place: ItemPlace, display_list: &mut DisplayList) {
        let laid_out = &panel.items[place.item];
        let theme = &self.theme;
        let sizes = theme.sizes;
        let rect = Self::item_rect(panel, laid_out, f32::from(sizes.menu_padding));
        if laid_out.item == MenuItem::Section {
            let inset_by = f32::from(sizes.menu_item_inset) - f32::from(sizes.menu_padding);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(
                        rect.origin.x + inset_by,
                        rect.origin.y + f32::from(sizes.menu_section_room),
                    ),
                    Size::new(inset_by.mul_add(-2.0, rect.size.width), 1.0),
                ),
                colour: theme.row_edge,
            });
            return;
        }
        if panel.highlighted == Some(place.item) {
            let fill = if self.held == Some(place) {
                theme.held_fill
            } else {
                theme.hovered_fill
            };
            display_list.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: f32::from(sizes.menu_highlight_corner_radius),
                colour: fill,
            });
        }
        self.draw_words(panel, place.item, display_list);
    }

    fn draw_words(&self, panel: &Panel<K>, item: usize, display_list: &mut DisplayList) {
        let laid_out = &panel.items[item];
        let theme = &self.theme;
        let sizes = theme.sizes;
        let rect = Self::item_rect(panel, laid_out, f32::from(sizes.menu_padding));
        let (ink, checked) = match &laid_out.item {
            MenuItem::Item {
                enabled: false,
                checked,
                ..
            } => (theme.disabled_ink, *checked),
            MenuItem::Item {
                destructive: true,
                checked,
                ..
            } => (theme.destructive, *checked),
            MenuItem::Item { checked, .. } => (theme.ink, *checked),
            MenuItem::Submenu { .. } | MenuItem::Section => (theme.ink, false),
        };
        let inner_inset = f32::from(sizes.menu_item_inset) - f32::from(sizes.menu_padding);
        let mut left = rect.origin.x + inner_inset;
        if panel.checks {
            let check = f32::from(sizes.menu_check_width);
            if checked {
                let mark = Rect::new(
                    Point::new(left, rect.origin.y + (rect.size.height - check) / 2.0),
                    Size::new(check, check),
                );
                CHECK_MARK.draw(mark, ink, display_list);
            }
            left += check + f32::from(sizes.menu_check_gap);
        }
        let label_height = f32::from(sizes.menu_item.line_height);
        let words_height = laid_out.second_line.as_ref().map_or(label_height, |_| {
            label_height + f32::from(sizes.menu_second_line.line_height)
        });
        let top = crate::centring::centred_start(rect.origin.y, rect.size.height, words_height);
        let colours = TextColours {
            ink,
            highlight: theme.label_highlight,
        };
        if let Some(label) = &laid_out.label {
            label.draw(Point::new(left, top), colours, display_list);
        }
        if let Some(second_line) = &laid_out.second_line {
            let secondary = TextColours {
                ink: theme.secondary_ink,
                highlight: theme.label_highlight,
            };
            second_line.draw(
                Point::new(left, top + label_height),
                secondary,
                display_list,
            );
        }
        if matches!(laid_out.item, MenuItem::Submenu { .. }) {
            self.draw_chevron(rect, display_list);
        }
    }

    fn draw_chevron(&self, rect: Rect, display_list: &mut DisplayList) {
        let sizes = self.theme.sizes;
        let inner_inset = f32::from(sizes.menu_item_inset) - f32::from(sizes.menu_padding);
        let chevron = f32::from(sizes.menu_chevron_width);
        let at = Rect::new(
            Point::new(
                rect.origin.x + rect.size.width - inner_inset - chevron,
                rect.origin.y + (rect.size.height - chevron) / 2.0,
            ),
            Size::new(chevron, chevron),
        );
        CHEVRON.draw(at, self.theme.secondary_ink, display_list);
    }
}

use geometry::{Point, Rect, Size, whole_pixels_at_most};
use text_layout::Fonts;

use super::{LaidOutItem, MenuFrom, MenuItem, MenuItemKey, Panel};
use crate::Theme;
use crate::one_line::{cut_to_width, width_of};

pub fn room_inside(within: Rect, theme: &Theme) -> Rect {
    let edge = f32::from(theme.sizes.menu_edge_room);
    Rect::new(
        Point::new(within.origin.x + edge, within.origin.y + edge),
        Size::new(
            edge.mul_add(-2.0, within.size.width).max(0.0),
            edge.mul_add(-2.0, within.size.height).max(0.0),
        ),
    )
}

fn item_height<K: MenuItemKey>(item: &MenuItem<K>, theme: &Theme) -> f32 {
    let sizes = theme.sizes;
    match item {
        MenuItem::Item {
            second_line: Some(_),
            ..
        } => f32::from(sizes.menu_item_with_second_line_height),
        MenuItem::Item { .. } | MenuItem::Submenu { .. } => f32::from(sizes.menu_item_height),
        MenuItem::Section => f32::from(sizes.menu_section_room * 2 + 1),
    }
}

struct Columns {
    leading: f32,
    trailing: f32,
}

fn columns<K: MenuItemKey>(items: &[MenuItem<K>], theme: &Theme) -> (bool, Columns) {
    let sizes = theme.sizes;
    let checks = items
        .iter()
        .any(|item| matches!(item, MenuItem::Item { checked: true, .. }));
    let submenus = items
        .iter()
        .any(|item| matches!(item, MenuItem::Submenu { .. }));
    let leading = f32::from(sizes.menu_item_inset)
        + if checks {
            f32::from(sizes.menu_check_width + sizes.menu_check_gap)
        } else {
            0.0
        };
    let trailing = f32::from(sizes.menu_item_inset)
        + if submenus {
            f32::from(sizes.menu_chevron_width + sizes.menu_check_gap)
        } else {
            0.0
        };
    (checks, Columns { leading, trailing })
}

fn widest_words<K: MenuItemKey>(items: &[MenuItem<K>], theme: &Theme, fonts: &mut Fonts) -> f32 {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Item {
                label, second_line, ..
            } => {
                let label = width_of(fonts, label, theme.sizes.menu_item);
                let second = second_line.as_deref().map_or(0.0, |second| {
                    width_of(fonts, second, theme.sizes.menu_second_line)
                });
                label.max(second)
            }
            MenuItem::Submenu { label, .. } => width_of(fonts, label, theme.sizes.menu_item),
            MenuItem::Section => 0.0,
        })
        .fold(0.0, f32::max)
}

/// Lays out a panel of those of `items` a list holds, at the width its widest item asks, within its limits and `room`,
/// and as tall as its items or `room`, with its corner at the room's corner until it is placed.
pub fn lay_out_panel<K: MenuItemKey>(
    items: Vec<MenuItem<K>>,
    theme: &Theme,
    fonts: &mut Fonts,
    room: Rect,
) -> Panel<K> {
    let items: Vec<_> = items.into_iter().filter(MenuItem::is_in_a_list).collect();
    let sizes = theme.sizes;
    let padding = f32::from(sizes.menu_padding);
    let (checks, columns) = columns(&items, theme);
    let asked = padding.mul_add(
        2.0,
        widest_words(&items, theme, fonts) + columns.leading + columns.trailing,
    );
    let width = asked
        .ceil()
        .clamp(
            f32::from(sizes.menu_least_width),
            f32::from(sizes.menu_most_width),
        )
        .min(room.size.width);
    let words_room = padding.mul_add(-2.0, width) - columns.leading - columns.trailing;
    let words_width = u16::try_from(whole_pixels_at_most(words_room).max(1)).unwrap_or(1);
    let mut top = padding;
    let laid_out = items
        .into_iter()
        .map(|item| {
            let height = item_height(&item, theme);
            let label = item
                .label()
                .map(|label| cut_to_width(fonts, label, sizes.menu_item, words_width));
            let second_line = match &item {
                MenuItem::Item {
                    second_line: Some(second),
                    ..
                } => Some(cut_to_width(
                    fonts,
                    second,
                    sizes.menu_second_line,
                    words_width,
                )),
                _ => None,
            };
            let laid_out = LaidOutItem {
                item,
                top,
                height,
                label,
                second_line,
            };
            top += height;
            laid_out
        })
        .collect();
    let height = (top + padding).min(room.size.height);
    Panel {
        items: laid_out,
        rect: Rect::new(room.origin, Size::new(width, height)),
        checks,
        padding,
        highlighted: None,
        opened_from: None,
    }
}

fn kept_inside(rect: Rect, room: Rect) -> Rect {
    let x = rect
        .origin
        .x
        .min(room.origin.x + room.size.width - rect.size.width)
        .max(room.origin.x);
    let y = rect
        .origin
        .y
        .min(room.origin.y + room.size.height - rect.size.height)
        .max(room.origin.y);
    Rect::new(Point::new(x, y), rect.size)
}

fn bottom(rect: Rect) -> f32 {
    rect.origin.y + rect.size.height
}

/// Places a panel below its control, or above where it fits only there, or on the side with more room, as tall as
/// that room; or at a point, with its corner there, or its bottom corner where it does not fit below; then inside
/// the room.
pub fn place_panel<K: MenuItemKey>(
    panel: &mut Panel<K>,
    from: MenuFrom,
    room: Rect,
    theme: &Theme,
) {
    let size = panel.rect.size;
    let room_bottom = bottom(room);
    let origin = match from {
        MenuFrom::Control(opened_from)
        | MenuFrom::PointOverWord {
            word: opened_from, ..
        } => {
            let gap = f32::from(theme.sizes.menu_gap);
            let below = bottom(opened_from) + gap;
            let above = opened_from.origin.y - gap - size.height;
            let room_below = room_bottom - below;
            let room_above = opened_from.origin.y - gap - room.origin.y;
            if size.height <= room_below {
                Point::new(opened_from.origin.x, below)
            } else if size.height <= room_above {
                Point::new(opened_from.origin.x, above)
            } else if room_below >= room_above {
                panel.rect.size.height = room_below.max(0.0);
                Point::new(opened_from.origin.x, below)
            } else {
                panel.rect.size.height = room_above.max(0.0);
                Point::new(opened_from.origin.x, room.origin.y)
            }
        }
        MenuFrom::Point(point) | MenuFrom::PointOverText(point)
            if point.y + size.height <= room_bottom =>
        {
            point
        }
        MenuFrom::Point(point) | MenuFrom::PointOverText(point) => {
            Point::new(point.x, point.y - size.height)
        }
    };
    panel.rect = kept_inside(Rect::new(origin, panel.rect.size), room);
}

/// Places a submenu beside `item` of `parent` on its trailing side, lapping over the parent, with its first item
/// level with the item; on the leading side where it does not fit; and over the parent where it fits on neither.
pub fn place_submenu<K: MenuItemKey>(
    panel: &mut Panel<K>,
    (parent, item): (&Panel<K>, usize),
    room: Rect,
    theme: &Theme,
) {
    let overlap = f32::from(theme.sizes.submenu_overlap);
    let width = panel.rect.size.width;
    let item_top = parent.rect.origin.y + parent.items[item].top;
    let y = item_top - f32::from(theme.sizes.menu_padding);
    let trailing = parent.rect.origin.x + parent.rect.size.width - overlap;
    let leading = parent.rect.origin.x - width + overlap;
    let room_right = room.origin.x + room.size.width;
    let x = if trailing + width <= room_right {
        trailing
    } else if leading >= room.origin.x {
        leading
    } else {
        parent.rect.origin.x
    };
    panel.rect = kept_inside(Rect::new(Point::new(x, y), panel.rect.size), room);
}

/// The point of `rect`'s edge nearest what it opened from, which a finger's menu grows from.
pub fn nearest_edge_point(rect: Rect, from: MenuFrom) -> Point {
    let toward = match from {
        MenuFrom::Control(opened_from)
        | MenuFrom::PointOverWord {
            word: opened_from, ..
        } => Point::new(
            opened_from.origin.x + opened_from.size.width / 2.0,
            opened_from.origin.y + opened_from.size.height / 2.0,
        ),
        MenuFrom::Point(point) | MenuFrom::PointOverText(point) => point,
    };
    Point::new(
        toward
            .x
            .clamp(rect.origin.x, rect.origin.x + rect.size.width),
        toward.y.clamp(rect.origin.y, bottom(rect)),
    )
}

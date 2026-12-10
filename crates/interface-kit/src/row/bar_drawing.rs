use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep, RoundedRectShadow};
use geometry::{Point, Rect, Size};

use super::{ControlLook, PointerLook, Row, RowItem};
use crate::button::Face;
use crate::outline::{QUARTER_CIRCLE_CONTROL, inset};
use crate::plus::{ControlPlace, draw_plus};
use crate::{Button, ButtonShape, Theme};

impl Row {
    pub(super) fn draw_in(&self, theme: &Theme, display_list: &mut DisplayList) {
        let rect = self.rect();
        let radius = rect.size.height / 2.0;
        draw_glass(theme, rect, display_list);
        let mut inside = DisplayList::new();
        self.draw_segment_tracks(theme, &mut inside);
        for rect in self.segment_choice_rects() {
            rounded(
                &mut inside,
                rect,
                rect.size.width.min(rect.size.height) / 2.0,
                theme.segment_on_fill,
            );
        }
        let mut control = 0;
        for (index, item) in self.items.iter().enumerate() {
            if *item == RowItem::Divider {
                self.draw_divider(theme, index, &mut inside);
            } else {
                self.draw_control_at(theme, control, &mut inside);
                control += 1;
            }
        }
        display_list.push(DisplayItem::Clip {
            rect,
            corner_radius: radius,
            items: inside,
        });
    }

    fn draw_divider(&self, theme: &Theme, item: usize, display_list: &mut DisplayList) {
        let (start, _) = self.item_spans()[item];
        let middle = self.rect().origin.y + self.rect().size.height / 2.0;
        draw_divider_line(
            theme,
            Point::new(self.content_left() + start, middle),
            display_list,
        );
    }

    fn draw_segment_tracks(&self, theme: &Theme, display_list: &mut DisplayList) {
        let mut run: Option<(Rect, Rect)> = None;
        for index in 0..=self.control_count() {
            let segment = self
                .button(index)
                .filter(|button| button.shape == ButtonShape::Segment)
                .and_then(|_| self.segment_rect(theme, index));
            run = match (run, segment) {
                (Some((first, _)), Some(rect)) => Some((first, rect)),
                (None, Some(rect)) => Some((rect, rect)),
                (Some((first, last)), None) => {
                    let track = Rect::new(
                        first.origin,
                        Size::new(
                            last.origin.x + last.size.width - first.origin.x,
                            first.size.height,
                        ),
                    );
                    rounded(
                        display_list,
                        track,
                        track.size.height / 2.0,
                        theme.segment_track,
                    );
                    None
                }
                (None, None) => None,
            };
        }
    }

    pub(super) fn segment_rect(&self, theme: &Theme, index: usize) -> Option<Rect> {
        let rect = self.control_rect(index)?;
        let height = f32::from(theme.sizes.segment_track_height);
        Some(Rect::new(
            Point::new(
                rect.origin.x,
                rect.origin.y + (rect.size.height - height) / 2.0,
            ),
            Size::new(rect.size.width, height),
        ))
    }

    fn draw_control_at(&self, theme: &Theme, index: usize, display_list: &mut DisplayList) {
        let (Some(button), Some(rect), Some(look)) = (
            self.button(index),
            self.control_rect(index),
            self.control_look(index),
        ) else {
            return;
        };
        let fill_rect = if button.shape == ButtonShape::Segment {
            self.segment_rect(theme, index).map_or(rect, |segment| {
                inset(segment, f32::from(theme.sizes.segment_on_inset))
            })
        } else {
            rect
        };
        let place = ControlPlace {
            rect,
            device_scale: self.device_scale,
        };
        let control = ShownControl {
            button,
            place,
            fill_rect,
            look,
        };
        draw_control(theme, control, display_list);
    }
}

/// Adds a bar's glass to a display list: its shadow, see-through fill and hairline edge, rounded to a capsule.
pub fn draw_glass(theme: &Theme, rect: Rect, display_list: &mut DisplayList) {
    let radius = rect.size.height / 2.0;
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect,
        corner_radius: radius,
        drop: f32::from(theme.sizes.row_shadow_drop),
        blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
        colour: theme.row_shadow,
    }));
    rounded(display_list, rect, radius, theme.row_fill);
    let edge_width = f32::from(theme.sizes.row_edge_width);
    display_list.push(DisplayItem::StrokePath {
        path: capsule_path(inset(rect, edge_width / 2.0)),
        width: edge_width,
        colour: theme.row_edge,
    });
}

/// Adds a divider's line to a display list, for a divider whose room starts at `start_and_middle`'s x, centred on its
/// y.
pub fn draw_divider_line(theme: &Theme, start_and_middle: Point, display_list: &mut DisplayList) {
    let sizes = &theme.sizes;
    let height = f32::from(sizes.divider_height);
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(
                start_and_middle.x + f32::from(sizes.divider_side_room),
                start_and_middle.y - height / 2.0,
            ),
            Size::new(f32::from(sizes.divider_width), height),
        ),
        colour: theme.divider,
    });
}

/// A control of a bar as it is drawn: its button, its place, where its fill goes and how it looks.
#[derive(Clone, Copy, Debug)]
pub struct ShownControl<'button> {
    /// Its button.
    pub button: &'button Button,
    /// Where it is, and the device scale it is drawn for.
    pub place: ControlPlace,
    /// Where its fill goes: its place, or a segment's raised fill.
    pub fill_rect: Rect,
    /// How it looks.
    pub look: ControlLook,
}

/// Adds a control of a bar to a display list: its fill for how it looks, a ring if it is focused, and its label or
/// picture in the middle of its place.
pub fn draw_control(theme: &Theme, control: ShownControl<'_>, display_list: &mut DisplayList) {
    let ShownControl {
        button,
        place,
        fill_rect,
        look,
    } = control;
    let radius = fill_rect.size.width.min(fill_rect.size.height) / 2.0;
    let fill = match (look.pointer, look.on, button.shape) {
        (PointerLook::Held, _, _) => Some(theme.held_fill),
        (_, true, ButtonShape::Square | ButtonShape::Worded) => Some(theme.on_fill),
        (PointerLook::Hovered, false, _) => Some(theme.hovered_fill),
        (_, true, ButtonShape::Segment) | (PointerLook::Away, false, _) => None,
    };
    if let Some(fill) = fill {
        rounded(display_list, fill_rect, radius, fill);
    }
    if look.focused {
        let ring = f32::from(theme.sizes.focus_ring_width);
        display_list.push(DisplayItem::StrokePath {
            path: capsule_path(inset(place.rect, ring / 2.0)),
            width: ring,
            colour: theme.focus_ring,
        });
    }
    let face = ControlFace {
        face: &button.face,
        enabled: look.enabled,
    };
    draw_face(theme, face, place, display_list);
}

#[derive(Clone, Copy)]
struct ControlFace<'button> {
    face: &'button Face,
    enabled: bool,
}

fn draw_face(
    theme: &Theme,
    ControlFace { face, enabled }: ControlFace<'_>,
    place: ControlPlace,
    display_list: &mut DisplayList,
) {
    let rect = place.rect;
    match face {
        Face::Text(label) => {
            let left = crate::centring::centred_start(0.0, rect.size.width, label.width());
            let top =
                (rect.size.height - f32::from(u16::try_from(label.height()).unwrap_or(0))) / 2.0;
            label.draw(
                Point::new(rect.origin.x + left, rect.origin.y + top.round()),
                theme.label_colours(enabled),
                display_list,
            );
        }
        Face::Room(_) => {}
        Face::Plus => draw_plus(
            place,
            theme.sizes.plus_length,
            theme.ink_for(enabled),
            display_list,
        ),
        Face::Picture(picture) => {
            let size = f32::from(theme.sizes.picture_size);
            let picture_rect = Rect::new(
                Point::new(
                    rect.origin.x + (rect.size.width - size) / 2.0,
                    rect.origin.y + (rect.size.height - size) / 2.0,
                ),
                Size::new(size, size),
            );
            picture.draw(picture_rect, theme.ink_for(enabled), display_list);
        }
    }
}

fn rounded(display_list: &mut DisplayList, rect: Rect, corner_radius: f32, colour: Colour) {
    display_list.push(DisplayItem::FillRoundedRect {
        rect,
        corner_radius,
        colour,
    });
}

fn capsule_path(rect: Rect) -> Path {
    let radius = rect.size.width.min(rect.size.height) / 2.0;
    let pull = radius * QUARTER_CIRCLE_CONTROL;
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let point = Point::new;
    Path::new(vec![
        PathStep::MoveTo(point(left + radius, top)),
        PathStep::LineTo(point(right - radius, top)),
        PathStep::CubicTo(
            point(right - radius + pull, top),
            point(right, top + radius - pull),
            point(right, top + radius),
        ),
        PathStep::LineTo(point(right, bottom - radius)),
        PathStep::CubicTo(
            point(right, bottom - radius + pull),
            point(right - radius + pull, bottom),
            point(right - radius, bottom),
        ),
        PathStep::LineTo(point(left + radius, bottom)),
        PathStep::CubicTo(
            point(left + radius - pull, bottom),
            point(left, bottom - radius + pull),
            point(left, bottom - radius),
        ),
        PathStep::LineTo(point(left, top + radius)),
        PathStep::CubicTo(
            point(left, top + radius - pull),
            point(left + radius - pull, top),
            point(left + radius, top),
        ),
    ])
}

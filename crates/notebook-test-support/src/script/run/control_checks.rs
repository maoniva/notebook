use drawing_vello::Image;
use geometry::{Rect, whole_pixels_at_most};
use interface_kit::{ControlDescription, DescribesControls};
use notebook_toolbar::{FINGER_CONTROLS, MOUSE_CONTROLS, OPEN_EDIT_MENU};

use crate::script::expectations::DevicePixelRect;

use super::ScriptRun;

const NEW_NOTE_CONTROL: &str = "new note";
const TOOLBAR_CONTROL: &str = "toolbar";
const MORE_MENU_CONTROL: &str = "more menu";

impl ScriptRun {
    pub(super) fn described_control_rect(&self, name: &str) -> Option<Rect> {
        self.control_rect_in_descriptions(name).or_else(|| {
            (name == NEW_NOTE_CONTROL)
                .then(|| self.host.app().drawn_controls())
                .into_iter()
                .flatten()
                .find(|(action_name, _)| *action_name == name)
                .map(|(_, rect)| rect)
        })
    }

    fn control_rect_in_descriptions(&self, name: &str) -> Option<Rect> {
        let toolbar_label = FINGER_CONTROLS
            .iter()
            .chain(MOUSE_CONTROLS)
            .find(|control| control.name == name)
            .map(|control| control.label);
        let parent_is = |description: &ControlDescription, parent: &str| {
            description
                .parent
                .is_some_and(|id| id.control == parent && id.part == 0)
        };
        self.host
            .app()
            .control_descriptions()
            .as_slice()
            .iter()
            .find(|description| match name {
                NEW_NOTE_CONTROL => description.id.control == NEW_NOTE_CONTROL,
                OPEN_EDIT_MENU => parent_is(description, MORE_MENU_CONTROL),
                _ => {
                    parent_is(description, TOOLBAR_CONTROL)
                        && Some(description.label.as_str()) == toolbar_label
                }
            })
            .map(|description| description.rect)
            .filter(|rect| rect.size.width > 0.0 && rect.size.height > 0.0)
    }

    pub(super) fn check_control(&self, name: &str, expected: Option<Rect>) -> Result<(), String> {
        let expected_text = expected.map_or_else(
            || format!("no control for \"{name}\""),
            |rect| format!("the control for \"{name}\" at {}", rect_words(rect)),
        );
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected {expected_text}, but no frame has been drawn"
            ));
        }
        let drawn = self.described_control_rect(name);
        match (drawn, expected) {
            (None, None) => Ok(()),
            (Some(drawn), Some(expected)) if drawn == expected => Ok(()),
            (None, Some(_)) => Err(format!(
                "expected {expected_text}, but the last frame drew none"
            )),
            (Some(drawn), _) => Err(format!(
                "expected {expected_text}, but the last frame drew it at {}",
                rect_words(drawn)
            )),
        }
    }

    pub(super) fn check_notebook_height(&self, expected: u64) -> Result<(), String> {
        match self.host.app().notebook_height() {
            None => Err(format!(
                "expected the notebook height {expected}, but the notebook view is not open"
            )),
            Some(height) if height == expected => Ok(()),
            Some(height) => Err(format!(
                "expected the notebook height {expected}, but it is {height}"
            )),
        }
    }
}

fn rect_words(rect: Rect) -> String {
    format!(
        "{} {}, {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}

impl ScriptRun {
    pub(super) fn check_control_ink(
        &self,
        name: &str,
        expected: DevicePixelRect,
    ) -> Result<(), String> {
        let expected_text = format!(
            "the ink of the control for \"{name}\" at {} device pixels",
            device_rect_words(expected)
        );
        let control = self.described_control_rect(name).ok_or_else(|| {
            format!("expected {expected_text}, but the last frame drew no such control")
        })?;
        let image = self
            .host
            .last_frame_device_image()?
            .ok_or_else(|| format!("expected {expected_text}, but no frame has been drawn"))?;
        let scale = self.host.state().area.scale.0;
        let drawn = ink_inside(&image, device_rect_of(control, scale));
        match drawn {
            Some(drawn) if drawn == expected => Ok(()),
            Some(drawn) => Err(format!(
                "expected {expected_text}, but its ink is at {} device pixels",
                device_rect_words(drawn)
            )),
            None => Err(format!(
                "expected {expected_text}, but the control has no ink"
            )),
        }
    }
}

impl ScriptRun {
    pub(super) fn check_device_pixels(
        &self,
        x: u32,
        y: u32,
        expected: &[[u8; 3]],
    ) -> Result<(), String> {
        let expected_text = format!(
            "the device pixels at {x} {y} to be {}",
            colours_words(expected)
        );
        let image = self
            .host
            .last_frame_device_image()?
            .ok_or_else(|| format!("expected {expected_text}, but no frame has been drawn"))?;
        let drawn: Vec<[u8; 3]> = (x..)
            .take(expected.len())
            .map(|column| device_colour_at(&image, column, y))
            .collect::<Option<_>>()
            .ok_or_else(|| format!("expected {expected_text}, but they lie outside the frame"))?;
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {expected_text}, but they are {}",
            colours_words(&drawn)
        ))
    }
}

fn device_colour_at(image: &Image, x: u32, y: u32) -> Option<[u8; 3]> {
    if x >= u32::from(image.width()) {
        return None;
    }
    let row_length = usize::from(image.width());
    let start = (usize::try_from(y).ok()? * row_length + usize::try_from(x).ok()?) * 4;
    let pixel = image.premultiplied_rgba().get(start..start + 3)?;
    pixel.try_into().ok()
}

fn colours_words(colours: &[[u8; 3]]) -> String {
    colours
        .iter()
        .map(|[red, green, blue]| format!("{red} {green} {blue}"))
        .collect::<Vec<_>>()
        .join(", ")
}

const INK_CHANNEL_DIFFERENCE: u8 = 16;

fn device_rect_of(rect: Rect, scale: f32) -> DevicePixelRect {
    let whole = |length: f32| u32::try_from(whole_pixels_at_most(length * scale)).unwrap_or(0);
    let x = whole(rect.origin.x);
    let y = whole(rect.origin.y);
    DevicePixelRect {
        x,
        y,
        width: whole(rect.origin.x + rect.size.width) - x,
        height: whole(rect.origin.y + rect.size.height) - y,
    }
}

fn ink_inside(image: &Image, rect: DevicePixelRect) -> Option<DevicePixelRect> {
    let pixels = image.premultiplied_rgba();
    let row_length = usize::from(image.width());
    let pixel_at = |x: u32, y: u32| -> Option<[u8; 4]> {
        let start = (usize::try_from(y).ok()? * row_length + usize::try_from(x).ok()?) * 4;
        pixels.get(start..start + 4)?.try_into().ok()
    };
    let inside = inside_round_control(rect);
    let control_pixels: Vec<(u32, u32, [u8; 4])> = inside
        .filter_map(|(x, y)| pixel_at(x, y).map(|pixel| (x, y, pixel)))
        .collect();
    let behind = most_common(control_pixels.iter().map(|(_, _, pixel)| *pixel))?;
    let is_ink = |pixel: &[u8; 4]| {
        pixel
            .iter()
            .zip(behind)
            .any(|(channel, behind)| channel.abs_diff(behind) > INK_CHANNEL_DIFFERENCE)
    };
    let (left, top, right, bottom) = control_pixels
        .iter()
        .filter(|(_, _, pixel)| is_ink(pixel))
        .fold(None, |ink: Option<(u32, u32, u32, u32)>, &(x, y, _)| {
            Some(ink.map_or((x, y, x, y), |(left, top, right, bottom)| {
                (left.min(x), top.min(y), right.max(x), bottom.max(y))
            }))
        })?;
    Some(DevicePixelRect {
        x: left,
        y: top,
        width: right + 1 - left,
        height: bottom + 1 - top,
    })
}

fn inside_round_control(rect: DevicePixelRect) -> impl Iterator<Item = (u32, u32)> {
    let radius = f64::from(rect.width.min(rect.height)) / 2.0 - 1.0;
    let middle_x = f64::from(rect.x) + f64::from(rect.width) / 2.0;
    let middle_y = f64::from(rect.y) + f64::from(rect.height) / 2.0;
    (rect.y..rect.y + rect.height)
        .flat_map(move |y| (rect.x..rect.x + rect.width).map(move |x| (x, y)))
        .filter(move |&(x, y)| {
            let across = f64::from(x) + 0.5 - middle_x;
            let down = f64::from(y) + 0.5 - middle_y;
            across.hypot(down) <= radius
        })
}

fn most_common(pixels: impl Iterator<Item = [u8; 4]>) -> Option<[u8; 4]> {
    let mut counts = std::collections::HashMap::new();
    for pixel in pixels {
        *counts.entry(pixel).or_insert(0_u32) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|&(pixel, count)| (count, pixel))
        .map(|(pixel, _)| pixel)
}

fn device_rect_words(rect: DevicePixelRect) -> String {
    format!("{} {}, {} by {}", rect.x, rect.y, rect.width, rect.height)
}

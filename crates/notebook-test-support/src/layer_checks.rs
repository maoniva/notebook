mod straight_through;

use std::collections::HashMap;

use drawing::{DisplayItem, DisplayList, FrameRenderer, Group, Layer};
use drawing_skia::{Image, ImageSize, LayerGroupDrawing, ProcessorRenderer};
use geometry::{
    Point, Rect, Scale, Scaling, Size, Turn, Vector, pixels_from_whole_u32, whole_pixels_covering,
    whole_pixels_u16,
};
use host_contract::Frame;
use reactive_values::{CheckSwitch, check_switch};
use stored_images::{COUNTED_CHANNEL_DIFFERENCE, DrawnOn, compare_pixels};
use straight_through::StraightThrough;

/// How many pixels of a frame may differ between its two drawings while a layer group in it is scaled or turned.
///
/// Its kept image is enlarged and a little soft then. `docs/design/frame-layers.md` says which frame needed it.
pub const PIXELS_DIFFERING_WITH_A_SCALED_LAYER_GROUP: usize = 2_705;

/// Checks each frame of one app against what a renderer that keeps layers does with it.
///
/// - A layer group with the key and the content number it had in the frame before draws the same pixels, wherever the
///   rectangles it covers in the two frames overlap.
/// - The frame drawn from kept images is like the frame drawn straight through, by the counted pixel rule.
///
/// It keeps layers from frame to frame as a host's renderer does, so it is made anew when the app is launched again.
#[derive(Debug)]
pub struct LayerChecks {
    straight_through: StraightThrough,
    from_kept_images: ProcessorRenderer,
    layers_before: HashMap<u64, DrawnLayer>,
    frames_checked: usize,
}

#[derive(Debug)]
struct DrawnLayer {
    layer: Layer,
    stretch: usize,
    own_items: DisplayList,
}

struct FrameToCheck<'frame> {
    number: usize,
    stretches: Vec<DisplayList>,
    size: Size,
    scale: Scale,
    name_of_layer: &'frame dyn Fn(u64) -> Option<String>,
}

impl Default for LayerChecks {
    fn default() -> Self {
        let mut from_kept_images = ProcessorRenderer::new();
        from_kept_images.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
        Self {
            straight_through: StraightThrough::default(),
            from_kept_images,
            layers_before: HashMap::new(),
            frames_checked: 0,
        }
    }
}

impl LayerChecks {
    /// Checks `frame` as [`Self::check`] does while the check switch of the reactive values is on, as it is in every
    /// script but one that counts instructions.
    ///
    /// # Errors
    ///
    /// As [`Self::check`].
    pub fn check_while_switched_on(
        &mut self,
        frame: Option<&Frame>,
        name_of_layer: &dyn Fn(u64) -> Option<String>,
    ) -> Result<(), String> {
        frame
            .filter(|_| check_switch() == CheckSwitch::On)
            .map_or(Ok(()), |frame| self.check(frame, name_of_layer))
    }

    /// Checks `frame`, the next the app drew, whose layer groups `name_of_layer` names by their keys, each after the
    /// view that declared it.
    ///
    /// # Errors
    ///
    /// The layer group whose content number should have changed, or where the frame's two drawings differ.
    pub fn check(
        &mut self,
        frame: &Frame,
        name_of_layer: &dyn Fn(u64) -> Option<String>,
    ) -> Result<(), String> {
        self.frames_checked += 1;
        let frame = FrameToCheck {
            number: self.frames_checked,
            stretches: frame.display_list.split_at_slots().stretches,
            size: frame.size,
            scale: frame.scale,
            name_of_layer,
        };
        let layers = frame.layers();
        let checked = self
            .check_content_numbers(&frame, &layers)
            .and_then(|()| self.check_both_ways(&frame));
        self.layers_before = layers;
        checked
    }

    fn check_content_numbers(
        &self,
        frame: &FrameToCheck<'_>,
        layers: &HashMap<u64, DrawnLayer>,
    ) -> Result<(), String> {
        for (key, now) in layers {
            let Some(before) = self.layers_before.get(key).filter(|before| {
                before.layer.content_number == now.layer.content_number
                    && before.own_items != now.own_items
            }) else {
                continue;
            };
            let Some(covered) = before.layer.covered.overlap(now.layer.covered) else {
                continue;
            };
            let lists = [before, now].map(|drawn| {
                let from_corner = Vector::new(-covered.origin.x, -covered.origin.y);
                let mut list = DisplayList::new();
                list.push(DisplayItem::Clip {
                    rect: Rect::new(Point::new(0.0, 0.0), covered.size),
                    corner_radius: 0.0,
                    items: list_of(DisplayItem::Group(
                        Group::new(drawn.own_items.clone()).moved(from_corner),
                    )),
                });
                list
            });
            let drawings = (self.straight_through).start(lists.to_vec(), covered.size, frame.scale);
            if drawings.images().windows(2).any(|pair| pair[0] != pair[1]) {
                return Err(format!(
                    "the layer `{}` draws other pixels in frame {} than in the frame before, inside what it covers in \
                     both, and its content number did not change",
                    frame.name_of(*key, now.stretch),
                    frame.number,
                ));
            }
        }
        Ok(())
    }

    fn check_both_ways(&mut self, frame: &FrameToCheck<'_>) -> Result<(), String> {
        let straight_through =
            (self.straight_through).start(frame.stretches.clone(), frame.size, frame.scale);
        let from_kept_images: Vec<Image> = (frame.stretches.iter())
            .map(|stretch| draw(&mut self.from_kept_images, stretch, frame.size, frame.scale))
            .collect();
        let drawings: Vec<[Image; 2]> = (straight_through.images().into_iter())
            .zip(from_kept_images)
            .map(<[Image; 2]>::from)
            .collect();
        let differing: usize = (drawings.iter())
            .map(|[straight_through, from_kept_images]| {
                compare_pixels(
                    straight_through.premultiplied_rgba(),
                    from_kept_images.premultiplied_rgba(),
                    DrawnOn::GraphicsCard,
                )
                .differing
            })
            .sum();
        let allowed = if frame.stretches.iter().any(holds_scaled_layer_group) {
            PIXELS_DIFFERING_WITH_A_SCALED_LAYER_GROUP
        } else {
            DrawnOn::GraphicsCard.pixels_differing()
        };
        if differing <= allowed {
            return Ok(());
        }
        Err(format!(
            "frame {} drawn from kept images differs from the same frame drawn straight through in {differing} pixels, \
             more than the {allowed} allowed, most of them in {}",
            frame.number,
            frame.topmost_layer_nearest_to_most_differing_pixels(&drawings),
        ))
    }
}

impl FrameToCheck<'_> {
    fn layers(&self) -> HashMap<u64, DrawnLayer> {
        let mut layers = HashMap::new();
        for (stretch, list) in self.stretches.iter().enumerate() {
            visit_layer_groups(list, Vector::new(0.0, 0.0), &mut |group, layer, _| {
                let own_items = without_layer_groups(&group.items);
                layers.insert(
                    layer.key,
                    DrawnLayer {
                        layer,
                        stretch,
                        own_items,
                    },
                );
            });
        }
        layers
    }

    fn name_of(&self, key: u64, stretch: usize) -> String {
        (self.name_of_layer)(key).unwrap_or_else(|| format!("root, stretch {}", stretch + 1))
    }

    fn topmost_layer_nearest_to_most_differing_pixels(&self, drawings: &[[Image; 2]]) -> String {
        let mut counts: HashMap<Option<String>, usize> = HashMap::new();
        for ((stretch, list), [straight_through, from_kept_images]) in
            self.stretches.iter().enumerate().zip(drawings)
        {
            let mut places = Vec::new();
            visit_layer_groups(list, Vector::new(0.0, 0.0), &mut |_, layer, offset| {
                places.push((layer.key, layer.covered.moved_by(offset)));
            });
            for at in places_differing(straight_through, from_kept_images, self.scale) {
                let topmost = (places.iter().rev()).min_by(|(_, one), (_, other)| {
                    distance_outside(*one, at).total_cmp(&distance_outside(*other, at))
                });
                let name = topmost.map(|(key, _)| self.name_of(*key, stretch));
                *counts.entry(name).or_default() += 1;
            }
        }
        (counts.into_iter())
            .max_by_key(|(_, count)| *count)
            .and_then(|(name, _)| name)
            .map_or_else(
                || "no layer".to_owned(),
                |name| format!("the layer `{name}`"),
            )
    }
}

fn distance_outside(place: Rect, at: Point) -> f32 {
    let right = place.origin.x + place.size.width;
    let bottom = place.origin.y + place.size.height;
    let across = (place.origin.x - at.x).max(at.x - right).max(0.0);
    let down = (place.origin.y - at.y).max(at.y - bottom).max(0.0);
    across.hypot(down)
}

fn places_differing(
    straight_through: &Image,
    from_kept_images: &Image,
    scale: Scale,
) -> impl Iterator<Item = Point> {
    let width = u32::from(straight_through.width().max(1));
    let pixels = |image: &'_ Image| image.premultiplied_rgba().as_chunks::<4>().0.to_vec();
    (0..)
        .zip(pixels(straight_through))
        .zip(pixels(from_kept_images))
        .filter(|((_, one), other)| {
            (one.iter().zip(other))
                .any(|(one, other)| one.abs_diff(*other) > COUNTED_CHANNEL_DIFFERENCE)
        })
        .map(move |((index, _), _): ((u32, _), _)| {
            let middle = |whole: u32| (pixels_from_whole_u32(whole) + 0.5) / scale.0;
            Point::new(middle(index % width), middle(index / width))
        })
}

fn visit_layer_groups(
    list: &DisplayList,
    offset: Vector,
    visit: &mut impl FnMut(&Group, Layer, Vector),
) {
    if !list.holds_layer_group() {
        return;
    }
    for item in list.items() {
        match item {
            DisplayItem::Group(group) => {
                let offset = offset.plus(group.offset);
                if let Some(layer) = group.layer {
                    visit(group, layer, offset);
                }
                visit_layer_groups(&group.items, offset, visit);
            }
            DisplayItem::Clip { items, .. } => visit_layer_groups(items, offset, visit),
            _ => {}
        }
    }
}

fn holds_scaled_layer_group(list: &DisplayList) -> bool {
    list.holds_layer_group()
        && list.items().iter().any(|item| match item {
            DisplayItem::Group(group) => {
                let scaled = group.scaling != Scaling::NONE || group.turn != Turn::NONE;
                (scaled && (group.layer.is_some() || group.items.holds_layer_group()))
                    || holds_scaled_layer_group(&group.items)
            }
            DisplayItem::Clip { items, .. } => holds_scaled_layer_group(items),
            _ => false,
        })
}

fn without_layer_groups(list: &DisplayList) -> DisplayList {
    if !list.holds_layer_group() {
        return list.clone();
    }
    let mut own = DisplayList::new();
    for item in list.items() {
        match item {
            DisplayItem::Group(group) if group.layer.is_some() => {}
            DisplayItem::Group(group) => own.push(DisplayItem::Group(Group {
                items: without_layer_groups(&group.items),
                ..group.clone()
            })),
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => own.push(DisplayItem::Clip {
                rect: *rect,
                corner_radius: *corner_radius,
                items: without_layer_groups(items),
            }),
            item => own.push(item.clone()),
        }
    }
    own
}

fn list_of(item: DisplayItem) -> DisplayList {
    let mut list = DisplayList::new();
    list.push(item);
    list
}

fn draw(renderer: &mut ProcessorRenderer, list: &DisplayList, size: Size, scale: Scale) -> Image {
    let mut image = Image::blank(ImageSize {
        width: whole_pixels_u16(whole_pixels_covering(size.width * scale.0)),
        height: whole_pixels_u16(whole_pixels_covering(size.height * scale.0)),
    });
    let drawn = renderer.draw_frame(list, scale, &mut image);
    assert!(
        drawn.is_ok() || image.premultiplied_rgba().is_empty(),
        "an image of {} by {} pixels must be drawable",
        image.width(),
        image.height()
    );
    image
}

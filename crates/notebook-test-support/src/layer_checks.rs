mod straight_through;

use std::collections::HashMap;

use drawing::{DisplayItem, DisplayList, FrameRenderer, Group, KeptImagesToLetGo, Layer};
use drawing_skia::{Image, KeptImageName, LayerGroupDrawing, MemoryLimit, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Scaling, Size, Turn, Vector, pixels_from_whole_usize};
use host_contract::Frame;
use reactive_values::{CheckSwitch, check_switch};
use stored_images::{DrawnOn, compare_pixels, places_of_pixels_differing};
use straight_through::StraightThrough;

const COUNTED_PIXEL_RULE_OF_THE_GRAPHICS_CARD: DrawnOn = DrawnOn::GraphicsCard;

const PIXELS_DIFFERING_WITH_A_SCALED_LAYER_GROUP: usize = 2_705;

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
    kept_images_drawn_or_let_go: Option<KeptImagesDrawnOrLetGo>,
    memory_limit: MemoryLimit,
    names_of_layers: HashMap<u64, String>,
    layers_before: Vec<DrawnLayer>,
    frames_checked: usize,
}

/// A kept image: a layer piece, by its number from 0, of the layer of this name, or a band of it by its own number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptImageOfLayer {
    pub layer: String,
    pub piece: usize,
    pub band: Option<i32>,
}

/// The kept images a frame drew, those it drew again to show them and the bands it drew ahead of layers that moved, and
/// those let go of in it or by a memory warning since.
#[derive(Debug, Default)]
pub struct KeptImagesDrawnOrLetGo {
    pub again: Vec<KeptImageOfLayer>,
    pub ahead: Vec<KeptImageOfLayer>,
    pub let_go: Vec<KeptImageOfLayer>,
}

#[derive(Debug)]
struct DrawnLayer {
    layer: Layer,
    stretch: usize,
    own_items: DisplayList,
}

struct LayerDiffering {
    key: u64,
    stretch: usize,
    place: Rect,
    pixels: usize,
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
        Self::within(MemoryLimit::default())
    }
}

impl LayerChecks {
    /// Checks that keep images within `memory_limit`.
    #[must_use]
    pub fn within(memory_limit: MemoryLimit) -> Self {
        let mut from_kept_images = ProcessorRenderer::new();
        from_kept_images.set_layer_group_drawing(LayerGroupDrawing::FromKeptImages);
        from_kept_images.set_memory_limit(memory_limit);
        Self {
            straight_through: StraightThrough::default(),
            from_kept_images,
            kept_images_drawn_or_let_go: None,
            memory_limit,
            names_of_layers: HashMap::new(),
            layers_before: Vec::new(),
            frames_checked: 0,
        }
    }

    pub(crate) fn launched_again(&self) -> Self {
        Self::within(self.memory_limit)
    }

    pub(crate) fn take_memory_warning(&mut self) {
        (self.from_kept_images).let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame);
        let let_go = self.kept_images_let_go();
        if let Some(drawn) = &mut self.kept_images_drawn_or_let_go {
            drawn.let_go = let_go;
        }
    }

    fn kept_images_let_go(&self) -> Vec<KeptImageOfLayer> {
        let named = |image: &KeptImageName| {
            let name = self.names_of_layers.get(&image.layer_key).cloned();
            kept_image_of_layer(*image, name)
        };
        (self.from_kept_images.frame_layers().let_go().iter())
            .map(named)
            .collect()
    }

    pub(crate) const fn kept_images_drawn_or_let_go(&self) -> Option<&KeptImagesDrawnOrLetGo> {
        self.kept_images_drawn_or_let_go.as_ref()
    }

    /// Checks `frame` as [`Self::check`] does while the check switch of the reactive values is on, as it is in every
    /// script but one that counts instructions. While it is off no thread is started to draw on either, as every
    /// allocation of the app takes more instructions in a process that has had a second thread.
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
        self.names_of_layers
            .extend(layers.iter().filter_map(|drawn| {
                let key = drawn.layer.key;
                Some((key, frame.layer_name_in_stretch(key, drawn.stretch)?))
            }));
        let checked = self
            .check_content_numbers(&frame, &layers)
            .and_then(|()| self.check_both_ways(&frame));
        self.layers_before = layers;
        checked
    }

    fn check_content_numbers(
        &self,
        frame: &FrameToCheck<'_>,
        layers: &[DrawnLayer],
    ) -> Result<(), String> {
        for now in layers {
            let same_key =
                (self.layers_before.iter()).find(|before| before.layer.key == now.layer.key);
            let Some(before) = same_key.filter(|before| {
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
                    "{} draws other pixels in frame {} than in the frame before, inside what it covers in \
                     both, and its content number did not change",
                    frame.said_layer(now.layer.key, now.stretch),
                    frame.number,
                ));
            }
        }
        Ok(())
    }

    fn check_both_ways(&mut self, frame: &FrameToCheck<'_>) -> Result<(), String> {
        let straight_through =
            (self.straight_through).start(frame.stretches.clone(), frame.size, frame.scale);
        let from_kept_images = self.draw_from_kept_images(frame);
        let drawings: Vec<[Image; 2]> = (straight_through.images().into_iter())
            .zip(from_kept_images)
            .map(<[Image; 2]>::from)
            .collect();
        let differing: usize = (drawings.iter())
            .map(|[straight_through, from_kept_images]| {
                compare_pixels(
                    straight_through.premultiplied_rgba(),
                    from_kept_images.premultiplied_rgba(),
                    COUNTED_PIXEL_RULE_OF_THE_GRAPHICS_CARD,
                )
                .differing
            })
            .sum();
        let allowed = if frame.stretches.iter().any(holds_scaled_layer_group) {
            PIXELS_DIFFERING_WITH_A_SCALED_LAYER_GROUP
        } else {
            COUNTED_PIXEL_RULE_OF_THE_GRAPHICS_CARD.pixels_differing()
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

    fn draw_from_kept_images(&mut self, frame: &FrameToCheck<'_>) -> Vec<Image> {
        let mut drawn = KeptImagesDrawnOrLetGo::default();
        let mut images = Vec::new();
        (self.from_kept_images).start_frame_in_stretches(frame.stretches.len());
        for (stretch, list) in frame.stretches.iter().enumerate() {
            images.push((self.from_kept_images).draw_new_image(list, frame.size, frame.scale));
            let in_stretch = self.from_kept_images.frame_layers();
            let named = |image| frame.kept_image_of_layer(image, stretch);
            (drawn.again).extend(in_stretch.drawn_again().into_iter().map(named));
            (drawn.ahead).extend(in_stretch.drawn_ahead().map(named));
            drawn.let_go.extend(self.kept_images_let_go());
        }
        self.kept_images_drawn_or_let_go = Some(drawn);
        images
    }
}

impl FrameToCheck<'_> {
    fn layers(&self) -> Vec<DrawnLayer> {
        let mut layers = Vec::new();
        for (stretch, list) in self.stretches.iter().enumerate() {
            visit_layer_groups(list, Vector::new(0.0, 0.0), &mut |group, layer, _| {
                let own_items = without_layer_groups(&group.items);
                layers.push(DrawnLayer {
                    layer,
                    stretch,
                    own_items,
                });
            });
        }
        layers
    }

    fn said_layer(&self, key: u64, stretch: usize) -> String {
        self.layer_name_in_stretch(key, stretch).map_or_else(
            || format!("the layer of {}", no_view_with_key(key)),
            |name| format!("the layer `{name}`"),
        )
    }

    fn kept_image_of_layer(&self, image: KeptImageName, stretch: usize) -> KeptImageOfLayer {
        kept_image_of_layer(image, self.layer_name_in_stretch(image.layer_key, stretch))
    }

    fn layer_name_in_stretch(&self, key: u64, stretch: usize) -> Option<String> {
        (self.name_of_layer)(key).or_else(|| {
            (self.is_later_part_of_the_root(key, stretch))
                .then(|| format!("root, stretch {}", stretch + 1))
        })
    }

    fn is_later_part_of_the_root(&self, key: u64, stretch: usize) -> bool {
        let first_group = self.stretches[stretch]
            .items()
            .iter()
            .find_map(|item| match item {
                DisplayItem::Group(group) => Some(group),
                _ => None,
            });
        stretch > 0
            && first_group
                .and_then(|group| group.layer)
                .is_some_and(|layer| layer.key == key)
    }

    fn topmost_layer_nearest_to_most_differing_pixels(&self, drawings: &[[Image; 2]]) -> String {
        let mut layers = Vec::new();
        for (stretch, (list, drawn)) in self.stretches.iter().zip(drawings).enumerate() {
            let first_in_stretch = layers.len();
            visit_layer_groups(list, Vector::new(0.0, 0.0), &mut |_, layer, offset| {
                layers.push(LayerDiffering {
                    key: layer.key,
                    stretch,
                    place: layer.covered.moved_by(offset),
                    pixels: 0,
                });
            });
            let in_stretch = &mut layers[first_in_stretch..];
            for at in points_differing(drawn, self.scale) {
                let topmost = (in_stretch.iter_mut().rev()).min_by(|one, other| {
                    distance_outside(one.place, at).total_cmp(&distance_outside(other.place, at))
                });
                if let Some(layer) = topmost {
                    layer.pixels += 1;
                }
            }
        }
        (layers.iter().rev())
            .max_by_key(|layer| layer.pixels)
            .filter(|layer| layer.pixels > 0)
            .map_or_else(
                || "no layer".to_owned(),
                |layer| self.said_layer(layer.key, layer.stretch),
            )
    }
}

fn kept_image_of_layer(image: KeptImageName, name_of_layer: Option<String>) -> KeptImageOfLayer {
    KeptImageOfLayer {
        layer: name_of_layer.unwrap_or_else(|| no_view_with_key(image.layer_key)),
        piece: image.piece,
        band: image.band,
    }
}

fn no_view_with_key(key: u64) -> String {
    format!("no view (key {key})")
}

fn distance_outside(place: Rect, at: Point) -> f32 {
    let right = place.origin.x + place.size.width;
    let bottom = place.origin.y + place.size.height;
    let across = (place.origin.x - at.x).max(at.x - right).max(0.0);
    let down = (place.origin.y - at.y).max(at.y - bottom).max(0.0);
    across.hypot(down)
}

fn points_differing(
    [straight_through, from_kept_images]: &[Image; 2],
    scale: Scale,
) -> impl Iterator<Item = Point> {
    let width = usize::from(straight_through.width().max(1));
    places_of_pixels_differing(
        straight_through.premultiplied_rgba(),
        from_kept_images.premultiplied_rgba(),
        COUNTED_PIXEL_RULE_OF_THE_GRAPHICS_CARD,
    )
    .into_iter()
    .map(move |pixel| {
        let middle = |whole: usize| (pixels_from_whole_usize(whole) + 0.5) / scale.0;
        Point::new(middle(pixel % width), middle(pixel / width))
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

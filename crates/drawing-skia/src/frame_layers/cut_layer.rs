use std::rc::Rc;

use drawing::{DisplayItem, DisplayList, Group, Layer};
use geometry::Rect;
use skia_safe::Canvas;

use crate::display_list_drawing::{clip_to, enter_coordinates_of};

/// A clip or a plain group around something inside a layer group.
#[derive(Clone, Copy)]
pub enum Around<'list> {
    Clip { rect: Rect, corner_radius: f32 },
    Coordinates(&'list Group),
}

/// An item of a layer piece, with the clips and plain groups around it inside the layer group, the outermost first.
pub struct PlacedItem<'list> {
    pub around: Rc<[Around<'list>]>,
    pub item: &'list DisplayItem,
}

/// One of the parts a layer group is composed of, from back to front.
pub enum Part<'list> {
    /// The layer piece of this number.
    Piece(usize),
    /// An inner layer group.
    Layer {
        around: Rc<[Around<'list>]>,
        group: &'list Group,
        layer: Layer,
    },
    /// A plain group that holds an inner layer group and fades, whose parts are faded as one picture.
    Faded {
        around: Rc<[Around<'list>]>,
        opacity: u8,
        parts: Vec<Self>,
    },
}

/// What cuts a layer group's items into pieces, in drawing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutBy {
    /// The inner layer group of this key.
    Layer(u64),
    /// The start of a plain group that holds an inner layer group and fades.
    FadeStart,
    /// The end of that group.
    FadeEnd,
}

/// A display list cut around the layer groups in it: its layer pieces, and the order they and the layer groups are
/// composed in.
pub struct CutLayer<'list> {
    pub pieces: Vec<Vec<PlacedItem<'list>>>,
    pub parts: Vec<Part<'list>>,
}

impl<'list> CutLayer<'list> {
    pub fn new(display_list: &'list DisplayList) -> Self {
        let mut pieces = Vec::new();
        let parts = parts_of(display_list, &Rc::from([]), &mut pieces);
        Self { pieces, parts }
    }

    /// What cuts the pieces, which two lists share when their pieces are the same parts of the layer's items.
    pub fn cuts(&self) -> Vec<CutBy> {
        let mut cuts = Vec::new();
        gather_cuts(&self.parts, &mut cuts);
        cuts
    }
}

fn gather_cuts(parts: &[Part<'_>], cuts: &mut Vec<CutBy>) {
    for part in parts {
        match part {
            Part::Piece(_) => {}
            Part::Layer { layer, .. } => cuts.push(CutBy::Layer(layer.key)),
            Part::Faded { parts, .. } => {
                cuts.push(CutBy::FadeStart);
                gather_cuts(parts, cuts);
                cuts.push(CutBy::FadeEnd);
            }
        }
    }
}

type Pieces<'list> = Vec<Vec<PlacedItem<'list>>>;

fn parts_of<'list>(
    display_list: &'list DisplayList,
    around: &Rc<[Around<'list>]>,
    pieces: &mut Pieces<'list>,
) -> Vec<Part<'list>> {
    let mut parts = Vec::new();
    start_piece(&mut parts, pieces);
    cut(display_list, around, &mut parts, pieces);
    parts
}

fn start_piece<'list>(parts: &mut Vec<Part<'list>>, pieces: &mut Pieces<'list>) {
    parts.push(Part::Piece(pieces.len()));
    pieces.push(Vec::new());
}

fn cut<'list>(
    display_list: &'list DisplayList,
    around: &Rc<[Around<'list>]>,
    parts: &mut Vec<Part<'list>>,
    pieces: &mut Pieces<'list>,
) {
    for item in display_list.items() {
        match item {
            DisplayItem::Group(
                group @ Group {
                    layer: Some(layer), ..
                },
            ) => {
                parts.push(Part::Layer {
                    around: Rc::clone(around),
                    group,
                    layer: *layer,
                });
                start_piece(parts, pieces);
            }
            DisplayItem::Group(group) if group.opacity == 0 && group.items.holds_layer_group() => {}
            DisplayItem::Group(group) if group.items.holds_layer_group() => {
                if group.opacity == u8::MAX {
                    let inside = with(around.iter().copied(), Around::Coordinates(group));
                    cut(&group.items, &inside, parts, pieces);
                } else {
                    let coordinates_without_clips = around
                        .iter()
                        .copied()
                        .filter(|around| matches!(around, Around::Coordinates(_)));
                    let inside = with(coordinates_without_clips, Around::Coordinates(group));
                    parts.push(Part::Faded {
                        around: Rc::clone(around),
                        opacity: group.opacity,
                        parts: parts_of(&group.items, &inside, pieces),
                    });
                    start_piece(parts, pieces);
                }
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } if items.holds_layer_group() => {
                let clip = Around::Clip {
                    rect: *rect,
                    corner_radius: *corner_radius,
                };
                cut(items, &with(around.iter().copied(), clip), parts, pieces);
            }
            item => {
                if let Some(piece) = pieces.last_mut() {
                    piece.push(PlacedItem {
                        around: Rc::clone(around),
                        item,
                    });
                }
            }
        }
    }
}

fn with<'list>(
    around: impl Iterator<Item = Around<'list>>,
    innermost: Around<'list>,
) -> Rc<[Around<'list>]> {
    around.chain([innermost]).collect()
}

/// Puts what is drawn on `canvas` next inside the clips and groups `around` it.
pub fn enter(canvas: &Canvas, around: &[Around<'_>]) {
    for around in around {
        match around {
            Around::Clip {
                rect,
                corner_radius,
            } => clip_to(canvas, *rect, *corner_radius),
            Around::Coordinates(group) => enter_coordinates_of(canvas, group),
        }
    }
}

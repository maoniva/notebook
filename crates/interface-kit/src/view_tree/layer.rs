use std::collections::BTreeSet;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};

/// Which kind of part a view's layer is, named on the layer as the view declares it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    /// The whole tree, declared by the kit's app: the one layer group that may hold slots.
    Root,
    /// The content of a scrolled list or of a scroll view.
    ScrolledContent,
    /// The content of a leaf that draws a long surface of its own.
    LeafContent,
    /// One of the panes panned between.
    Pane,
    /// Whatever is inside a running animation.
    Animation,
}

/// How a view's group is moved, scaled, turned and faded, worked out apart from its drawing, so that a move, a fade
/// or a scroll changes the group and never the content number of the layer the view is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupNumbers {
    /// How far the view is moved from its laid-out place, its children and where it takes the pointer with it.
    pub offset: Vector,
    /// The point its items are scaled about, and by how much.
    pub scaling: Scaling,
    /// The point its items are turned about, and how far.
    pub turn: Turn,
    /// How much of it shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
}

impl GroupNumbers {
    /// A group drawn at its laid-out place, at its size, unturned and unfaded.
    pub const NONE: Self = Self {
        offset: Vector::new(0.0, 0.0),
        scaling: Scaling::NONE,
        turn: Turn::NONE,
        opacity: u8::MAX,
    };
}

const PATH_START: u64 = 0xcbf2_9ce4_8422_2325;
const PATH_PRIME: u64 = 0x0100_0000_01b3;

/// The path of the child at `place` among the children of the view at `parent_path`, as an FNV-1a hash of every
/// step from the root, so that a view made again in the same place has the same path.
pub fn child_path(parent_path: u64, place: usize) -> u64 {
    let place = u64::try_from(place).expect("a view has fewer children than u64 counts");
    place.to_le_bytes().iter().fold(parent_path, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PATH_PRIME)
    })
}

pub const ROOT_PATH: u64 = PATH_START;

/// What one layer's views add up to while the frame is drawn: the newest stamp they read and what their items cover,
/// in the layer's own coordinates.
pub struct LayerContent {
    pub place: Point,
    pub laid_out_origin: Point,
    pub newest_stamp: u64,
    pub covered: Option<Rect>,
    pub holds_wrapped: bool,
}

impl LayerContent {
    pub const fn new(place: Point, laid_out_origin: Point) -> Self {
        Self {
            place,
            laid_out_origin,
            newest_stamp: 0,
            covered: None,
            holds_wrapped: false,
        }
    }

    /// Where a view laid out at `origin` is drawn in the app area: its place in the layer rounded to whole device
    /// pixels, so that moving the layer by a part of a pixel moves no view inside it against the others.
    pub fn rounded_place(&self, origin: Point, scale: f32) -> Point {
        let round = |length: f32| (length * scale).round() / scale;
        Point::new(
            self.place.x + round(origin.x - self.laid_out_origin.x),
            self.place.y + round(origin.y - self.laid_out_origin.y),
        )
    }

    pub fn note_stamp(&mut self, stamp: u64) {
        self.newest_stamp = self.newest_stamp.max(stamp);
    }

    pub fn cover(&mut self, place: Point, size: Size) {
        let rect = Rect::new(
            Point::new(place.x - self.place.x, place.y - self.place.y),
            size,
        );
        self.covered = Some(self.covered.map_or(rect, |covered| covered.union(rect)));
    }

    /// The content number after `last`: the newest stamp read, or, for a layer holding a wrapped control, which draws
    /// again in every frame, a number above the last.
    pub fn content_number(&self, last: Option<u64>) -> u64 {
        match last {
            Some(last) if self.holds_wrapped => self.newest_stamp.max(last + 1),
            _ => self.newest_stamp,
        }
    }

    pub fn covered_rect(&self) -> Rect {
        self.covered
            .unwrap_or_else(|| Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)))
    }
}

fn gather_keys(items: &DisplayList, keys: &mut BTreeSet<u64>) -> Result<(), u64> {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                if let Some(layer) = group.layer
                    && !keys.insert(layer.key)
                {
                    return Err(layer.key);
                }
                gather_keys(&group.items, keys)?;
            }
            DisplayItem::Clip { items, .. } => {
                gather_keys(items, keys)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Checks that no two layer groups of `display_list` have one key.
///
/// # Errors
///
/// The first key a second layer group has, as the failure's message.
pub fn check_layer_keys(display_list: &DisplayList) -> Result<(), String> {
    gather_keys(display_list, &mut BTreeSet::new())
        .map_err(|key| format!("two layer groups of the frame have the key {key}"))
}

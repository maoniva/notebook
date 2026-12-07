use std::collections::BTreeSet;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};

/// Which kind of part a view's layer is. The kit keeps it on the view that declares it; nothing reads which kind it
/// is yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    /// The whole tree, declared by the kit's app.
    Root,
    /// The content of a scrolled list or of a scroll view.
    ScrolledContent,
    /// The content of a leaf that draws a long surface of its own.
    LeafContent,
    /// One of the panes panned between, or a side panel or the middle part beside it.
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

/// The path of the child at `child_index` among the children of the view at `parent_path`, as an FNV-1a hash of every
/// step from the root, so that a view made again in the same place has the same path.
pub fn child_path(parent_path: u64, child_index: usize) -> u64 {
    let child_index =
        u64::try_from(child_index).expect("a view has fewer children than u64 counts");
    child_index
        .to_le_bytes()
        .iter()
        .fold(parent_path, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(PATH_PRIME)
        })
}

pub const ROOT_PATH: u64 = PATH_START;

const ROW_STEP: u8 = 0xff;

/// The path of the list's row of `key` among the rows of the view at `parent_path`: a step of the row's key, marked
/// apart from a child's place.
pub fn row_path(parent_path: u64, key: u64) -> u64 {
    std::iter::once(ROW_STEP)
        .chain(key.to_le_bytes())
        .fold(parent_path, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PATH_PRIME)
        })
}

/// What every view's group is drawn with in one frame: the device pixels' scale, the stamp of its last change, and
/// the part of the app area that shows, which a scroll view narrows to its own rectangle for its content.
#[derive(Clone, Copy)]
pub struct FrameDrawing {
    pub scale: f32,
    pub scale_stamp: u64,
    pub shown_area: Rect,
}

/// What one layer's views add up to while the frame is drawn: the newest stamp they read, what their items cover, in
/// the layer's own coordinates, and what the wrapped controls in it drew, in tree order.
pub struct LayerContent {
    pub place: Point,
    pub newest_stamp: u64,
    pub covered: Option<Rect>,
    pub wrapped_drawn: Option<Vec<DisplayList>>,
}

/// The newest stamp a layer's views read in the last frame and what the wrapped controls in it drew then.
pub struct LastDrawn {
    newest_stamp: u64,
    wrapped_drawn: Option<Vec<DisplayList>>,
}

impl LayerContent {
    pub const fn new(place: Point) -> Self {
        Self {
            place,
            newest_stamp: 0,
            covered: None,
            wrapped_drawn: None,
        }
    }

    pub fn note_stamp(&mut self, stamp: u64) {
        self.newest_stamp = self.newest_stamp.max(stamp);
    }

    pub fn cover(&mut self, rect: Rect) {
        self.covered = Some(self.covered.map_or(rect, |covered| covered.union(rect)));
    }

    /// Notes what a wrapped control in the layer drew, which no stamp tracks.
    pub fn note_wrapped_drawn(&mut self, drawn: &DisplayList) {
        self.wrapped_drawn
            .get_or_insert_with(Vec::new)
            .push(drawn.clone());
    }

    /// The content number after `last`, the layer's number in the last frame, which `last_drawn` drew: the newest
    /// stamp read; or, for a layer holding a wrapped control, whose number runs ahead of the stamps since no stamp
    /// tracks what such a control draws, the last number again, or one above it once a newer stamp is read or a
    /// wrapped control draws other items.
    pub fn content_number(&self, last: Option<u64>, last_drawn: Option<&LastDrawn>) -> u64 {
        match (last, last_drawn) {
            (Some(last), Some(last_drawn)) if self.wrapped_drawn.is_some() => {
                if last_drawn.newest_stamp == self.newest_stamp
                    && last_drawn.wrapped_drawn == self.wrapped_drawn
                {
                    last
                } else {
                    self.newest_stamp.max(last + 1)
                }
            }
            _ => self.newest_stamp,
        }
    }

    /// What the layer drew this frame, for the next frame's content number.
    pub fn into_last_drawn(self) -> LastDrawn {
        LastDrawn {
            newest_stamp: self.newest_stamp,
            wrapped_drawn: self.wrapped_drawn,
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

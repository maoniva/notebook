use std::collections::BTreeSet;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};
use host_contract::{HostAbilities, PasteControl, SegmentedControls};

use crate::view_tree::leaf::LeafIdentity;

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
    /// A view mounted away from the view that opened it, laid out on top of everything, such as a menu or a dialog.
    Overlay,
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

/// A view's group numbers now, and how far its motion or a drag has it from where it comes to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovingGroupNumbers {
    pub now: GroupNumbers,
    pub offset_from_rest: Vector,
}

impl MovingGroupNumbers {
    /// The numbers of a group drawn at its laid-out place, at rest.
    pub const NONE: Self = Self::at_rest(GroupNumbers::NONE);

    /// Numbers that no motion takes anywhere.
    pub const fn at_rest(now: GroupNumbers) -> Self {
        Self {
            now,
            offset_from_rest: Vector::new(0.0, 0.0),
        }
    }

    /// The numbers `now` of a group on its way to `rest`.
    pub const fn on_the_way_to(rest: GroupNumbers, now: GroupNumbers) -> Self {
        Self {
            now,
            offset_from_rest: now.offset.plus(rest.offset.reversed()),
        }
    }

    /// The numbers with the group moved by `offset` too, by a motion that comes to rest at no offset.
    pub const fn moved_by_a_motion(mut self, offset: Vector) -> Self {
        self.now.offset = self.now.offset.plus(offset);
        self.offset_from_rest = self.offset_from_rest.plus(offset);
        self
    }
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

/// What every view's group is drawn with in one frame: the device pixels' scale, the stamp of its last change, the
/// part of the app area that shows, which a scroll view narrows to its own rectangle for its content, the address
/// of the leaf whose view the slot of the platform's selection views follows, on a host that draws the selection,
/// which views of the platform's the host lays in place, and whether a view around is out of the person's reach.
#[derive(Clone, Copy)]
pub struct FrameDrawing {
    pub scale: f32,
    pub scale_stamp: u64,
    pub shown_area: Rect,
    pub selection_views_leaf: Option<LeafIdentity>,
    pub host_lays: ViewsHostLays,
    pub out_of_reach: bool,
}

/// Which of the platform's views a host lays in the place of a view of the app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewsHostLays {
    pub paste_control: bool,
    pub segmented_controls: bool,
}

impl ViewsHostLays {
    pub const NONE: Self = Self {
        paste_control: false,
        segmented_controls: false,
    };

    pub fn with(abilities: &HostAbilities) -> Self {
        Self {
            paste_control: abilities.paste_control == PasteControl::Platform,
            segmented_controls: abilities.segmented_controls == SegmentedControls::Platform,
        }
    }
}

/// What one layer's views add up to while the frame is drawn: the newest stamp they read, which is its content
/// number, and what their items cover, in the layer's own coordinates.
pub struct LayerContent {
    pub place: Point,
    pub newest_stamp: u64,
    pub covered: Option<Rect>,
}

impl LayerContent {
    pub const fn new(place: Point) -> Self {
        Self {
            place,
            newest_stamp: 0,
            covered: None,
        }
    }

    pub fn note_stamp(&mut self, stamp: u64) {
        self.newest_stamp = self.newest_stamp.max(stamp);
    }

    pub fn cover(&mut self, rect: Rect) {
        self.covered = Some(self.covered.map_or(rect, |covered| covered.union(rect)));
    }

    /// Adds the stamps and the covered rectangle that some views drawn as part of this layer added up to on their own,
    /// from `place` in this one: a branch of the view tree, or a layer declared inside this one that holds a platform
    /// view slot.
    pub fn take_in(&mut self, inner: &Self, place: Point) {
        self.note_stamp(inner.newest_stamp);
        if let Some(covered) = inner.covered {
            self.cover(covered.moved_by(Vector::new(place.x, place.y)));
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

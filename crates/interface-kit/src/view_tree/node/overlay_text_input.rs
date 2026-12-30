use std::rc::Rc;

use geometry::Point;

use crate::describing::ControlId;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::Node;
use crate::view_tree::views_seen::TextInputUnderOverlay;

const OVERLAY_INPUT_PART: u64 = u64::MAX;

/// What the topmost open overlay makes of the host's text input.
pub enum OverlayTextInput<A> {
    /// It leaves it to the focused field.
    NotHeld,
    /// Its one leaf holds a text input document, with the control id the kit follows the host's text input by.
    Held(ControlId, Rc<dyn Leaf<A>>, Point),
    /// Its one leaf keeps the focused field under it from holding any ([`Leaf::stops_text_input_under_it`]). It holds the
    /// overlay's name.
    StoppedUnderIt(&'static str),
}

impl<A> OverlayTextInput<A> {
    /// What a leaf under the overlay that follows the views is told of it.
    pub const fn seen_under_it(&self) -> TextInputUnderOverlay {
        match self {
            Self::NotHeld => TextInputUnderOverlay::LeftAsItIs,
            Self::Held(..) => TextInputUnderOverlay::HeldByItsField,
            Self::StoppedUnderIt(by) => TextInputUnderOverlay::Stopped { by },
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The leaf of the topmost open overlay when it is one leaf that holds a text input document, with the control id
    /// the kit follows the host's text input by.
    pub fn overlay_text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        match self.text_input_of_topmost_overlay() {
            OverlayTextInput::Held(control, leaf, place) => Some((control, leaf, place)),
            OverlayTextInput::NotHeld | OverlayTextInput::StoppedUnderIt(_) => None,
        }
    }

    /// What the topmost open overlay makes of the host's text input, found in one walk of the tree.
    pub fn text_input_of_topmost_overlay(&self) -> OverlayTextInput<A> {
        let Some(overlay) = self.topmost_open_overlay() else {
            return OverlayTextInput::NotHeld;
        };
        let Some((leaf, place)) = overlay.own_leaf() else {
            return OverlayTextInput::NotHeld;
        };
        if leaf.text_input_content_type().is_some() {
            let control = ControlId::new(overlay.name, OVERLAY_INPUT_PART);
            OverlayTextInput::Held(control, leaf, place)
        } else if leaf.stops_text_input_under_it() {
            OverlayTextInput::StoppedUnderIt(overlay.name)
        } else {
            OverlayTextInput::NotHeld
        }
    }
}

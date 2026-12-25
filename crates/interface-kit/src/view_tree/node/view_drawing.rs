use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect};
use reactive_values::{Reactive, Readable};

use crate::keyboard_focus::draw_focus_ring;
use crate::view_tree::leaf::{DrawContext, DrawnContent, Leaf};
use crate::view_tree::node::ShownFocusRing;
use crate::view_tree::view::Look;

/// What one run of a view's drawing gave: its items, and what its leaf said of them, if it did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewDrawing {
    pub items: DisplayList,
    pub leaf_content: Option<Box<SaidLeafContent>>,
}

/// What a leaf said of the content it drew, and the items its view drew around it: its looks and the focus ring.
#[derive(Clone, Debug, PartialEq)]
pub struct SaidLeafContent {
    pub drawn: DrawnContent,
    pub around_the_leaf: DisplayList,
}

impl SaidLeafContent {
    /// Whether what the view drew is, inside what it covered both times, what it drew when it said `other`.
    pub fn is_the_content_of(&self, other: &Self) -> bool {
        self.drawn.content_identity == other.drawn.content_identity
            && self.around_the_leaf == other.around_the_leaf
    }
}

fn draw_looks(looks: &[Look], context: &DrawContext, display_list: &mut DisplayList) {
    for look in looks {
        look(context, display_list);
    }
}

fn draw_shown_focus_ring(
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    if let Some(ring) = shown_focus_ring.get() {
        draw_focus_ring(
            ring.around
                .unwrap_or_else(|| Rect::new(Point::new(0.0, 0.0), context.size())),
            &ring.theme,
            display_list,
        );
    }
}

pub fn draw_view<A: 'static>(
    looks: &[Look],
    leaf: Option<&Rc<dyn Leaf<A>>>,
    context: &DrawContext,
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
) -> ViewDrawing {
    let mut items = DisplayList::new();
    draw_looks(looks, context, &mut items);
    let drawn_content = leaf.and_then(|leaf| {
        leaf.draw(context, &mut items);
        leaf.drawn_content(context)
    });
    draw_shown_focus_ring(shown_focus_ring, context, &mut items);
    let leaf_content = drawn_content.map(|drawn| {
        let mut around_the_leaf = DisplayList::new();
        draw_looks(looks, context, &mut around_the_leaf);
        draw_shown_focus_ring(shown_focus_ring, context, &mut around_the_leaf);
        Box::new(SaidLeafContent {
            drawn,
            around_the_leaf,
        })
    });
    ViewDrawing {
        items,
        leaf_content,
    }
}

use geometry::Point;
use reactive_values::Readable;

use crate::view_tree::leaf::DrawContext;
use crate::view_tree::node::Node;
use crate::view_tree::node::view_drawing::{ViewDrawing, draw_view};

/// The layer a view is checked in: its name, whether its content number is the last frame's, and whether the view is in
/// a branch the frame left out.
#[derive(Clone, Copy)]
pub struct CheckedLayer {
    name: &'static str,
    unchanged: bool,
    left_out_of_frame: bool,
}

pub(super) struct CheckedItems {
    place_in_layer: Option<Point>,
    drawing: ViewDrawing,
    drawing_runs: u64,
}

impl CheckedItems {
    const fn should_equal(&self, last: &Self) -> bool {
        self.drawing_runs == last.drawing_runs || self.drawing.leaf_content.is_none()
    }

    fn differs_from(&self, last: &Self) -> bool {
        if self.should_equal(last) {
            return self.place_in_layer != last.place_in_layer || self.drawing != last.drawing;
        }
        if (self.place_in_layer.zip(last.place_in_layer)).is_some_and(|(now, before)| now != before)
        {
            return true;
        }
        let said = (self.drawing.leaf_content.as_ref()).zip(last.drawing.leaf_content.as_ref());
        said.is_none_or(|(now, before)| !now.is_the_content_of(before))
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The item check: for each view that shows inside a layer whose content number is the last frame's, its items,
    /// drawn again, and its place in the layer, as rounded for its group, must equal the last frame's. So must those of
    /// each view of a branch the frame left out, whatever its layer's content number. A view that
    /// came into sight or left it is not compared, nor is the place of one that neither draws nor clips. A leaf that
    /// says what it drew ([`crate::Leaf::drawn_content`]) may draw another part of its content under the same number, so
    /// once its drawing ran again only its place, the content it says it drew and what its view draws around it are
    /// compared, and the script runner's check of the content number compares the pixels.
    ///
    /// # Errors
    ///
    /// The first view, in tree order, whose items or place differ, named with its layer.
    pub fn check_layer_items(&mut self, layer: Option<CheckedLayer>) -> Result<(), String> {
        let left_out_of_frame =
            self.last_frame_left_branch_out() || layer.is_some_and(|layer| layer.left_out_of_frame);
        if left_out_of_frame {
            self.bring_layout_values_up_to_date();
        }
        let layer = if self.layering.has_layer() {
            Some(CheckedLayer {
                name: self.name,
                unchanged: left_out_of_frame || self.layering.content_number_unchanged(),
                left_out_of_frame,
            })
        } else {
            layer.map(|layer| CheckedLayer {
                left_out_of_frame,
                ..layer
            })
        };
        match layer {
            Some(layer) if self.layering.in_drawn_area => {
                let drawn = self.items_to_check();
                if (layer.unchanged || layer.left_out_of_frame)
                    && let Some(last) = &self.layering.checked
                    && drawn.differs_from(last)
                {
                    let drew_other_items = format!(
                        "the view `{}` drew other items, or moved, in the layer `{}`",
                        self.name, layer.name
                    );
                    let why_it_should_not = if layer.unchanged {
                        "whose content number did not change"
                    } else {
                        "in a branch of the view tree the frame left out"
                    };
                    return Err(format!(
                        "{drew_other_items}, {why_it_should_not}: a read went untracked"
                    ));
                }
                self.layering.checked = Some(drawn);
            }
            _ => self.layering.checked = None,
        }
        for child in &mut self.children {
            child.check_layer_items(layer)?;
        }
        Ok(())
    }

    fn items_to_check(&self) -> CheckedItems {
        let context = DrawContext {
            size: self.size.get(),
            held: self.held,
            focused: self.focused,
            frame: self.frame,
        };
        let drawing = draw_view(
            &self.looks,
            self.leaf.as_ref(),
            &context,
            self.shown_focus_ring,
        );
        let shows_its_place = !drawing.items.items().is_empty() || self.clips_children();
        CheckedItems {
            place_in_layer: shows_its_place.then_some(self.layering.place_in_content),
            drawing,
            drawing_runs: self.drawing.runs(),
        }
    }
}

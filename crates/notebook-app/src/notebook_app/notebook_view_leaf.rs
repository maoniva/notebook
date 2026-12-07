use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Size, Vector};
use host_contract::HitKind;
use interface_kit::{
    DrawContext, GroupNumbers, LayerKind, Leaf, Length, Style, View, WrappedShared, component,
    leaf,
};
use reactive_values::{Reactive, Readable};

use super::AppNews;
use crate::shell::NotebookShell;

/// What the notebook view's leaf reads: the shell that draws it, the number that changes with its drawing, and how far
/// its own coordinates lie from the app area's, which moves its group.
#[derive(Clone, Copy, Debug)]
pub(super) struct NotebookViewProps {
    pub(super) shell: WrappedShared<NotebookShell>,
    pub(super) drawing_number: Reactive<u64>,
    pub(super) place: Reactive<Vector>,
}

/// The notebook view as a leaf of the view tree: it draws the shell's drawing of it in its own coordinates, its
/// content a layer of its own, and says what lies under a point of it (`docs/design/components.md`, "The notebook
/// view's leaf").
struct NotebookViewLeaf {
    shell: Rc<RefCell<NotebookShell>>,
    drawing_number: Reactive<u64>,
}

impl Leaf<AppNews> for NotebookViewLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let _ = self.drawing_number.get();
        for item in self.shell.borrow().notebook_view_items().items() {
            display_list.push(item.clone());
        }
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        let shell = self.shell.borrow();
        let place = shell.notebook_view_place();
        Some(shell.kind_of_hit_on_notebook_view(Point::new(point.x + place.x, point.y + place.y)))
    }
}

fn notebook_view_leaf(props: NotebookViewProps) -> View<AppNews> {
    let NotebookViewProps {
        shell,
        drawing_number,
        place,
    } = props;
    leaf(
        "notebook view",
        NotebookViewLeaf {
            shell: shell.get(),
            drawing_number,
        },
    )
    .layer(LayerKind::LeafContent)
    .group_numbers_from(place, |place| GroupNumbers {
        offset: *place,
        ..GroupNumbers::NONE
    })
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

/// The notebook view, set up in a scope of its own.
pub(super) fn notebook_view(props: NotebookViewProps) -> View<AppNews> {
    component("notebook view", props, notebook_view_leaf)
}

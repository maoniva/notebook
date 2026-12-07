use std::cell::RefCell;
use std::rc::Rc;

use drawing::{Colour, DisplayList};
use geometry::{Point, Size, Vector};
use host_contract::HitKind;
use interface_kit::{
    DrawContext, GroupNumbers, LayerKind, Leaf, Length, Style, View, WrappedShared, column,
    component, leaf,
};
use reactive_values::{Reactive, Readable};

use super::{AppNews, WHOLE_AREA};
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
struct NotebookViewProps {
    shell: WrappedShared<NotebookShell>,
    drawing_number: Reactive<u64>,
    place_in_area: Reactive<Vector>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NotebookViewValues {
    leaf_props: NotebookViewProps,
    paper: Reactive<Option<Colour>>,
}

impl NotebookViewValues {
    pub(super) fn of(shared: &Rc<RefCell<NotebookShell>>) -> Self {
        let shell = shared.borrow();
        Self {
            leaf_props: NotebookViewProps {
                shell: WrappedShared::new("notebook view's shell", Rc::clone(shared)),
                drawing_number: Reactive::new(
                    "notebook view drawing number",
                    shell.notebook_view_drawing_number(),
                ),
                place_in_area: Reactive::new("notebook view place", shell.notebook_view_place()),
            },
            paper: Reactive::new("paper", shell.paper()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.paper.set(shell.paper());
        self.leaf_props
            .drawing_number
            .set(shell.notebook_view_drawing_number());
        self.leaf_props
            .place_in_area
            .set(shell.notebook_view_place());
    }

    pub(super) fn paper_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("paper")
            .fill_from(self.paper, |paper, _| *paper)
            .style(WHOLE_AREA)
    }

    pub(super) fn notebook_view(self) -> View<AppNews> {
        component("notebook view", self.leaf_props, notebook_view_leaf).style(WHOLE_AREA)
    }
}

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
        place_in_area,
    } = props;
    leaf(
        "notebook view",
        NotebookViewLeaf {
            shell: shell.get(),
            drawing_number,
        },
    )
    .layer(LayerKind::LeafContent)
    .group_numbers_from(place_in_area, |place| GroupNumbers {
        offset: *place,
        ..GroupNumbers::NONE
    })
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

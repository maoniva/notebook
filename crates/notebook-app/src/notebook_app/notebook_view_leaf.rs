use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use drawing::{Colour, DisplayList};
use geometry::{Point, Size, Vector};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostRequest, HostTime, KeyEvent, PointerEvent, RequestId,
    ScrollEvent, ServiceResult, TextCommand, TextInputDocument,
};
use interface_kit::{
    DrawContext, DrawnContent, FocusRequest, GroupNumbers, LayerKind, Leaf, LeafContext,
    LeafSharedState, Length, Role, Style, View, ViewsSeen, column, component, current_event_time,
    leaf, shown_when,
};
use reactive_values::{Derived, Reactive, Readable};

use super::host_values::HostValues;
use super::settings_values::{LayoutSettings, SettingsValues};
use super::{AppNews, SharedShell, WHOLE_AREA};
use crate::shell::{NOTEBOOK_VIEW, NotebookShell};
use document::NotebookViewDocument;

mod document;

#[derive(Clone, Copy, Debug)]
struct NotebookViewProps {
    shell: LeafSharedState<NotebookShell>,
    drawing_number: Reactive<u64>,
    layout_settings: Derived<Option<LayoutSettings>>,
    content_offset: Reactive<f32>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NotebookViewValues {
    leaf_props: NotebookViewProps,
    paper: Derived<Option<Colour>>,
    at_root: Reactive<bool>,
}

impl NotebookViewValues {
    pub(super) fn of(shared: &SharedShell, host: HostValues, settings: SettingsValues) -> Self {
        let shell = shared.borrow();
        Self {
            leaf_props: NotebookViewProps {
                shell: LeafSharedState::new("notebook view's shell", Rc::clone(shared)),
                drawing_number: Reactive::new(
                    "notebook view drawing number",
                    shell.notebook_view_content().drawing_number(),
                ),
                layout_settings: settings.layout_settings,
                content_offset: Reactive::new(
                    "notebook view content offset",
                    shell.notebook_view_content_offset(),
                ),
            },
            paper: host.paper,
            at_root: Reactive::new("notebook view at root", !shell.sidebars_on_strip()),
        }
    }

    pub(super) const fn shell(self) -> LeafSharedState<NotebookShell> {
        self.leaf_props.shell
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.at_root.set(!shell.sidebars_on_strip());
        self.leaf_props
            .drawing_number
            .set(shell.notebook_view_content().drawing_number());
        self.leaf_props
            .content_offset
            .set(shell.notebook_view_content_offset());
    }

    pub(super) fn paper_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("paper")
            .fill_from(self.paper, |paper, _| *paper)
            .style(WHOLE_AREA)
    }

    pub(super) fn view_at_root(self) -> View<AppNews> {
        shown_when(
            self.at_root,
            "notebook view at root",
            self.leaf_props,
            notebook_view,
        )
        .style(WHOLE_AREA)
    }

    pub(super) fn view_in_pane(self) -> View<AppNews> {
        notebook_view(self.leaf_props)
    }

    pub(super) fn scroll_around_the_notebook_view(self) -> View<AppNews> {
        leaf(
            SCROLL_AROUND_THE_NOTEBOOK_VIEW,
            ScrollAroundTheNotebookViewLeaf {
                shell: self.leaf_props.shell.get(),
            },
        )
        .style(WHOLE_AREA)
    }
}

const SCROLL_AROUND_THE_NOTEBOOK_VIEW: &str = "scroll around the notebook view";

struct ScrollAroundTheNotebookViewLeaf {
    shell: Rc<RefCell<NotebookShell>>,
}

impl Leaf<AppNews> for ScrollAroundTheNotebookViewLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn scroll(&self, scroll: &ScrollEvent, _: &mut LeafContext<'_, AppNews>) -> EventOutcome {
        self.shell
            .borrow_mut()
            .take_notebook_view_scroll(*scroll, current_event_time())
    }

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        _: &mut LeafContext<'_, AppNews>,
    ) -> EventOutcome {
        self.shell
            .borrow_mut()
            .take_notebook_view_pointer(*pointer, time)
    }
}

const FILLS_ITS_PLACE: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

struct NotebookViewLeaf {
    shell: Rc<RefCell<NotebookShell>>,
    drawing_number: Reactive<u64>,
    layout_settings: Derived<Option<LayoutSettings>>,
    document: RefCell<NotebookViewDocument>,
}

impl NotebookViewLeaf {
    fn follow_drawing(&self) {
        self.drawing_number.with(|_| ());
        self.layout_settings.with(|_| ());
    }
}

impl Leaf<AppNews> for NotebookViewLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        self.follow_drawing();
        self.shell
            .borrow()
            .notebook_view_content()
            .draw(display_list);
    }

    fn drawn_content(&self, context: &DrawContext) -> Option<DrawnContent> {
        let shell = self.shell.borrow();
        Some(
            shell
                .notebook_view_content()
                .drawn_content(context.size().width),
        )
    }

    fn advance(&self, time: HostTime) {
        self.shell.borrow_mut().advance_frame(time);
    }

    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        self.shell.borrow_mut().drain_requests(requests);
    }

    fn key(&self, key: &KeyEvent, _: &mut LeafContext<'_, AppNews>) -> EventOutcome {
        self.shell
            .borrow_mut()
            .take_notebook_view_key(key, current_event_time())
    }

    fn scroll(&self, scroll: &ScrollEvent, _: &mut LeafContext<'_, AppNews>) -> EventOutcome {
        let mut shell = self.shell.borrow_mut();
        let scroll_in_app_area = ScrollEvent {
            position: scroll.position.moved_by(shell.notebook_view_place()),
            ..*scroll
        };
        shell.take_notebook_view_scroll(scroll_in_app_area, current_event_time())
    }

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        _: &mut LeafContext<'_, AppNews>,
    ) -> EventOutcome {
        let mut shell = self.shell.borrow_mut();
        let pointer_in_app_area = PointerEvent {
            position: pointer.position.moved_by(shell.notebook_view_place()),
            ..*pointer
        };
        shell.take_notebook_view_pointer(pointer_in_app_area, time)
    }

    fn text_command(&self, command: TextCommand, _: &mut LeafContext<'_, AppNews>) -> EventOutcome {
        self.shell
            .borrow_mut()
            .take_notebook_view_text_command(command, current_event_time())
    }

    fn platform_event(&self, event: &HostEvent, _: &mut LeafContext<'_, AppNews>) -> EventOutcome {
        self.shell.borrow_mut().take_platform_editing_event(event)
    }

    fn reply_to_drained(
        &self,
        id: RequestId,
        result: &ServiceResult,
        _: &mut LeafContext<'_, AppNews>,
    ) -> EventOutcome {
        self.shell
            .borrow_mut()
            .take_drained_service_reply(id, result, current_event_time())
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        let shell = self.shell.borrow();
        let in_area = point.moved_by(shell.notebook_view_place());
        Some(shell.kind_of_hit_on_notebook_view(in_area))
    }

    fn is_bare_paper(&self, point: Point) -> Option<bool> {
        let shell = self.shell.borrow();
        let in_area = point.moved_by(shell.notebook_view_place());
        Some(shell.notebook_view_is_bare_at(in_area))
    }

    fn holds_own_text_input(&self) -> bool {
        self.shell.borrow().notebook_view_holds_text_input()
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.document.borrow_mut(), |document| {
            document as &mut dyn TextInputDocument
        }))
    }

    fn follows_views(&self) -> bool {
        true
    }

    fn follow_views(&self, views: &ViewsSeen) {
        self.shell.borrow_mut().follow_kit_focus(views);
    }

    fn take_focus_request(&self) -> Option<FocusRequest> {
        self.shell.borrow_mut().take_focus_request()
    }
}

fn notebook_view(props: NotebookViewProps) -> View<AppNews> {
    column((component("notebook view", props, notebook_view_leaf).style(FILLS_ITS_PLACE),))
        .named(NOTEBOOK_VIEW.control)
        .describe(Role::TextArea, "Notebook")
        .focused_at_start()
        .described_focused_with_window()
        .style(FILLS_ITS_PLACE)
}

fn notebook_view_leaf(props: NotebookViewProps) -> View<AppNews> {
    let NotebookViewProps {
        shell,
        drawing_number,
        layout_settings,
        content_offset,
    } = props;
    let shell = shell.get();
    leaf(
        "notebook view",
        NotebookViewLeaf {
            document: RefCell::new(NotebookViewDocument::of(Rc::clone(&shell))),
            shell,
            drawing_number,
            layout_settings,
        },
    )
    .layer(LayerKind::LeafContent)
    .group_numbers_from(content_offset, |offset| GroupNumbers {
        content_offset: Vector::new(0.0, *offset),
        ..GroupNumbers::NONE
    })
    .style(FILLS_ITS_PLACE)
}

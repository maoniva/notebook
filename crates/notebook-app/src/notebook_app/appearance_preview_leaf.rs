use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::HostState;
use interface_kit::{
    DrawContext, Leaf, LeafSharedState, Length, PanelFoot, Role, Style, View, column, leaf,
    uncovered_room,
};
use notebook_drawing::Theme;
use notebook_settings_pane::{SettingsPaneProps, ShownSettings, settings_pane};
use reactive_values::{Derived, Reactive, Readable};

use super::AppNews;
use crate::appearance_preview::{AppearancePreview, PreviewLook, PreviewPart};
use crate::environment::theme;
use crate::shell::NotebookShell;

const SHARE_OF_THE_SHEET: f32 = 1.0 / 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AppearancePreviewRoom {
    height: f32,
    hairline: f32,
    covered_below: f32,
    app_area_height: f32,
    theme: Theme,
}

impl AppearancePreviewRoom {
    pub(super) const NONE: Self = Self {
        height: 0.0,
        hairline: 0.0,
        covered_below: 0.0,
        app_area_height: 0.0,
        theme: Theme::LIGHT,
    };

    pub(super) fn of(state: &HostState) -> Self {
        let uncovered = uncovered_room(&state.area);
        let sizes = interface_kit::Theme::for_host(state).sizes;
        Self {
            height: (uncovered.size.height * SHARE_OF_THE_SHEET).floor(),
            hairline: f32::from(sizes.row_edge_width),
            covered_below: (state.area.size.height - uncovered.origin.y - uncovered.size.height)
                .max(0.0),
            app_area_height: state.area.size.height,
            theme: theme(state),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AppearancePreviewProps {
    pub(super) shell: LeafSharedState<NotebookShell>,
    pub(super) settings: Reactive<Option<Arc<ShownSettings>>>,
    pub(super) part: Reactive<PreviewPart>,
    pub(super) room: Derived<AppearancePreviewRoom>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SettingsPaneWithPreviewProps {
    pub(super) pane: SettingsPaneProps,
    pub(super) preview: AppearancePreviewProps,
}

pub(super) fn settings_pane_with_preview(props: SettingsPaneWithPreviewProps) -> View<AppNews> {
    settings_pane(
        props.pane,
        PanelFoot::new("appearance preview", props.preview, appearance_preview),
    )
}

fn appearance_preview(props: AppearancePreviewProps) -> View<AppNews> {
    let preview = leaf(
        "appearance preview",
        AppearancePreviewLeaf {
            shell: props.shell.get(),
            settings: props.settings,
            part: props.part,
            room: props.room,
            preview: RefCell::new(AppearancePreview::new()),
        },
    )
    .style(Style {
        grow: 1.0,
        ..Style::COLUMN
    });
    let clipped = column((preview,))
        .clips()
        .describe(Role::Group, "Preview")
        .style_from(props.room, |room| Style {
            height: Length::Fixed(room.height),
            ..Style::COLUMN
        });
    column((clipped,))
        .style_from(props.room, |room| Style {
            padding: Insets::new(room.hairline, 0.0, 0.0, 0.0),
            ..Style::COLUMN
        })
        .draw_from(props.room, draw_paper_below)
}

fn draw_paper_below(
    room: &AppearancePreviewRoom,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, context.size().height),
            Size::new(context.size().width, room.covered_below),
        ),
        colour: room.theme.paper,
    });
}

struct AppearancePreviewLeaf {
    shell: Rc<RefCell<NotebookShell>>,
    settings: Reactive<Option<Arc<ShownSettings>>>,
    part: Reactive<PreviewPart>,
    room: Derived<AppearancePreviewRoom>,
    preview: RefCell<AppearancePreview>,
}

impl Leaf<AppNews> for AppearancePreviewLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        let Some(settings) = self.settings.get() else {
            return;
        };
        let room = self.room.get();
        let look = PreviewLook {
            settings: &settings.library,
            part: self.part.get(),
            theme: room.theme,
            size: context.size(),
            app_area_height: room.app_area_height,
        };
        self.shell.borrow_mut().draw_with_fonts(|fonts| {
            self.preview.borrow_mut().draw(fonts, look, display_list);
        });
    }
}

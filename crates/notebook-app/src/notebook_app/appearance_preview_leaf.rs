use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size, whole_pixels_at_most};
use host_contract::HostState;
use interface_kit::{
    DrawContext, Leaf, LeafSharedState, Length, PanelFoot, Role, Style, View, column, leaf,
    uncovered_room,
};
use notebook_drawing::{
    APPEARANCE_PREVIEW_SHARE_OF_HEIGHT, DEFAULT_TEXT_WIDTH, TextLayoutEnvironment, Theme,
    ViewportPicture,
};
use notebook_settings_pane::{
    AppearancePreview, AppearancePreviewLook, AppearancePreviewPart, SettingsPaneProps,
    ShownSettings, settings_pane,
};
use reactive_values::{Derived, Reactive, Readable};

use super::AppNews;
use crate::environment::{TextColumn, theme};
use crate::shell::{NotebookShell, note_separator_look_in, note_spacing_in, type_settings_in};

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
            height: (uncovered.size.height * APPEARANCE_PREVIEW_SHARE_OF_HEIGHT).floor(),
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
    pub(super) part: Reactive<AppearancePreviewPart>,
    pub(super) room: Derived<AppearancePreviewRoom>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SettingsPaneWithAppearancePreviewProps {
    pub(super) pane: SettingsPaneProps,
    pub(super) appearance_preview: AppearancePreviewProps,
}

pub(super) fn settings_pane_with_appearance_preview(
    props: SettingsPaneWithAppearancePreviewProps,
) -> View<AppNews> {
    settings_pane(
        props.pane,
        PanelFoot::new(
            "appearance preview",
            props.appearance_preview,
            appearance_preview,
        ),
    )
}

fn appearance_preview(props: AppearancePreviewProps) -> View<AppNews> {
    let sample_notes = leaf(
        "appearance preview",
        AppearancePreviewLeaf {
            shell: props.shell.get(),
            settings: props.settings,
            part: props.part,
            room: props.room,
            appearance_preview: RefCell::new(AppearancePreview::default()),
        },
    )
    .style(Style {
        grow: 1.0,
        ..Style::COLUMN
    });
    let clipped = column((sample_notes,))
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
    part: Reactive<AppearancePreviewPart>,
    room: Derived<AppearancePreviewRoom>,
    appearance_preview: RefCell<AppearancePreview>,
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
        let in_effect = &settings.library;
        let size = context.size();
        let text_column = TextColumn {
            left: 0.0,
            width: u16::try_from(whole_pixels_at_most(size.width)).unwrap_or(0),
            widest_text: DEFAULT_TEXT_WIDTH,
        };
        let look = AppearancePreviewLook {
            settings: in_effect,
            environment: TextLayoutEnvironment {
                text_width: text_column.text_width(),
                type_settings: type_settings_in(in_effect),
            },
            note_spacing: note_spacing_in(in_effect),
            picture: ViewportPicture {
                area: size,
                text_left: text_column.text_left(),
                text_width: text_column.text_width(),
                theme: room.theme,
                bounce: 0,
                scroller_fraction: 0.0,
                note_separator: note_separator_look_in(in_effect),
            },
            part: self.part.get(),
            app_area_height: room.app_area_height,
        };
        self.shell.borrow_mut().lend_fonts(|fonts| {
            self.appearance_preview
                .borrow_mut()
                .draw(fonts, look, display_list);
        });
    }
}

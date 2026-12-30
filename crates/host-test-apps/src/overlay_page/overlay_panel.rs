use drawing::{Colour, DisplayItem, DisplayList, PasteControlColours};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{HitKind, HostTime, PointerEvent, ScrollAxis, ScrollBar, ScrollerName};
use interface_kit::{
    Alignment, DragAxis, DrawContext, Goal, Length, PasteControlLook, Placing, Role,
    ScrollViewOptions, Style, TextFieldEvents, TextFieldLook, TextFieldShape, Theme, View,
    animated, animation, column, row, scroll_view, text, text_field,
};
use reactive_values::Reactive;

use crate::animation_page::offset_across;
use crate::controls_app::ControlsAction;
use crate::dialog_page::opening_rename_dialog;
use crate::menu_page::{
    FILLS_ITS_PARENT, LABEL, MenuPlace, menu_opened_by_key, opening_fruit_menu, page_button,
    style_around_words,
};
use crate::overlay_page::{
    MenuAndDialogValues, OVERLAY_LINE_HEIGHT, OVERLAY_LINES, OVERLAY_MENU_BUTTON, OVERLAY_PANEL,
    OVERLAY_RENAME_BUTTON, OverlayAction, OverlayButton, OverlayPanelContents,
};

const OVERLAY_LINE_NAMES: [&str; OVERLAY_LINES as usize] = [
    "overlay line 1",
    "overlay line 2",
    "overlay line 3",
    "overlay line 4",
    "overlay line 5",
    "overlay line 6",
    "overlay line 7",
    "overlay line 8",
    "overlay line 9",
    "overlay line 10",
];
const SCROLL_VIEW_HEIGHT: f32 = 100.0;
const PANEL_PADDING: f32 = 10.0;
const PANEL_CONTENT_WIDTH: f32 = OVERLAY_PANEL.size.width - PANEL_PADDING - PANEL_PADDING;
const OVERLAY_BUTTON_SIZE: Size = Size::new(80.0, 28.0);
const OVERLAY_FIELD_WIDTH: f32 = 92.0;
const HANDLE_SIZE: Size = Size::new(40.0, 28.0);
const PASTE_PLACE_IN_ITS_ROW: Rect = Rect::new(Point::new(100.0, 0.0), Size::new(60.0, 28.0));
const HANDLE_RESTS_WITHIN: f64 = 0.1;
const MENU_IN_PANEL: MenuPlace = MenuPlace::InOverlay(OVERLAY_MENU_BUTTON);

fn fill_overlay_button(context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
        colour: if context.held() {
            theme.held_fill
        } else {
            theme.on_fill
        },
    });
}

fn fill_panel(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Theme::LIGHT.row_fill,
    });
}

fn overlay_button(
    name: &'static str,
    label: &'static str,
    action: OverlayAction,
) -> View<ControlsAction> {
    column((text(LABEL, label),))
        .named(name)
        .style(style_around_words(OVERLAY_BUTTON_SIZE))
        .draw(fill_overlay_button)
        .hit_kind(HitKind::Control)
        .describe(Role::Button, label)
        .on_press(ControlsAction::Overlay(action))
}

const fn over_first(pointer: PointerEvent, _: HostTime) -> ControlsAction {
    ControlsAction::Overlay(OverlayAction::Pointer(OverlayButton::First, pointer.phase))
}

const fn over_second(pointer: PointerEvent, _: HostTime) -> ControlsAction {
    ControlsAction::Overlay(OverlayAction::Pointer(OverlayButton::Second, pointer.phase))
}

fn followed_while_hovered(
    view: View<ControlsAction>,
    on_pointer: fn(PointerEvent, HostTime) -> ControlsAction,
) -> View<ControlsAction> {
    column((view,)).on_pointer(on_pointer)
}

fn scrolled_lines(scrolled: Reactive<f64>) -> View<ControlsAction> {
    let lines: Vec<View<ControlsAction>> = (1..=OVERLAY_LINES)
        .zip(OVERLAY_LINE_NAMES)
        .map(|(line, name)| {
            let words = format!("Line {line}");
            column((text(LABEL, words.clone()),))
                .named(name)
                .describe(Role::Text, words)
                .style(Style {
                    height: Length::Fixed(OVERLAY_LINE_HEIGHT),
                    ..Style::COLUMN
                })
        })
        .collect();
    let options = ScrollViewOptions {
        scroller: ScrollerName("overlay lines"),
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length: OVERLAY_LINE_HEIGHT,
    };
    scroll_view(options, column(lines))
        .named("overlay lines")
        .style(Style {
            width: Length::Fixed(PANEL_CONTENT_WIDTH),
            height: Length::Fixed(SCROLL_VIEW_HEIGHT),
            ..Style::COLUMN
        })
        .clips()
        .offset_kept_in(scrolled)
}

fn dragged_handle(goal: Reactive<Goal>) -> View<ControlsAction> {
    let place = animated("overlay handle place", goal, HANDLE_RESTS_WITHIN);
    let handle = column(())
        .named("overlay handle")
        .style(Style {
            width: Length::Fixed(HANDLE_SIZE.width),
            height: Length::Fixed(HANDLE_SIZE.height),
            ..Style::COLUMN
        })
        .draw(fill_overlay_button);
    animation(place, |place| offset_across(*place), handle)
        .named("overlay handle animation")
        .style(Style {
            width: Length::Fixed(HANDLE_SIZE.width),
            ..Style::COLUMN
        })
        .drag(place, DragAxis::X, |release| {
            ControlsAction::Overlay(OverlayAction::HandleReleased(release))
        })
}

fn overlay_field() -> View<ControlsAction> {
    text_field(
        "overlay field",
        "Word",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |text| ControlsAction::Overlay(OverlayAction::FieldEdited(text)),
            finished: |end| ControlsAction::Overlay(OverlayAction::FieldFinished(end)),
        },
    )
    .style(Style {
        width: Length::Fixed(OVERLAY_FIELD_WIDTH),
        ..Style::COLUMN
    })
}

fn close_button_and_field(contents: OverlayPanelContents) -> View<ControlsAction> {
    let close = overlay_button("close button", "Close", OverlayAction::Close);
    match contents {
        OverlayPanelContents::WithoutField => close,
        OverlayPanelContents::WithField | OverlayPanelContents::WithFieldMenuAndDialog => {
            row((close, overlay_field())).style(Style {
                gap: 8.0,
                align_children: Alignment::Start,
                ..Style::ROW
            })
        }
    }
}

fn overlay_opener(name: &'static str, label: &'static str, place: Rect) -> View<ControlsAction> {
    page_button(name, label, place).style(style_around_words(place.size))
}

fn menu_and_dialog_buttons(menu_and_dialog: MenuAndDialogValues) -> View<ControlsAction> {
    row((
        opening_fruit_menu(
            overlay_opener("overlay menu button", "Fruit", OVERLAY_MENU_BUTTON),
            menu_and_dialog.menu,
            MENU_IN_PANEL,
            "Fruit",
        )
        .on_key(|key| menu_opened_by_key(MENU_IN_PANEL, key)),
        opening_rename_dialog(
            overlay_opener("overlay rename button", "Rename…", OVERLAY_RENAME_BUTTON),
            menu_and_dialog.dialog,
        ),
    ))
    .style(Style {
        gap: 8.0,
        ..Style::ROW
    })
}

fn paste_place() -> View<ControlsAction> {
    let look = PasteControlLook {
        colours: PasteControlColours {
            ink: Colour::WHITE,
            fill: Colour::opaque(0, 90, 200),
        },
        takes_presses: true,
    };
    column(())
        .named("overlay paste place")
        .style(Style {
            placing: Placing::At(PASTE_PLACE_IN_ITS_ROW.origin),
            width: Length::Fixed(PASTE_PLACE_IN_ITS_ROW.size.width),
            height: Length::Fixed(PASTE_PLACE_IN_ITS_ROW.size.height),
            ..Style::COLUMN
        })
        .platform_paste_control_over(Reactive::new("overlay paste look", Some(look)))
}

fn handle_over_paste_place(handle_goal: Reactive<Goal>) -> View<ControlsAction> {
    column((paste_place(), dragged_handle(handle_goal)))
}

/// What the panel holds, how far its scroll view has scrolled, the goal of its handle's place, and what its menu and
/// its dialog show and change.
#[derive(Clone, Copy)]
pub struct OverlayViewsValues {
    pub contents: OverlayPanelContents,
    pub scrolled: Reactive<f64>,
    pub handle_goal: Reactive<Goal>,
    pub menu_and_dialog: MenuAndDialogValues,
}

/// The overlay page's overlay: its panel of views.
pub fn views_overlay(values: OverlayViewsValues) -> View<ControlsAction> {
    let OverlayViewsValues {
        contents,
        scrolled,
        handle_goal,
        menu_and_dialog,
    } = values;
    let last_row = match contents {
        OverlayPanelContents::WithoutField => dragged_handle(handle_goal),
        OverlayPanelContents::WithField => handle_over_paste_place(handle_goal),
        OverlayPanelContents::WithFieldMenuAndDialog => menu_and_dialog_buttons(menu_and_dialog),
    };
    let panel = column((
        row((
            followed_while_hovered(
                overlay_button(
                    "first button",
                    "First",
                    OverlayAction::Pressed(OverlayButton::First),
                ),
                over_first,
            ),
            followed_while_hovered(
                overlay_button(
                    "second button",
                    "Second",
                    OverlayAction::Pressed(OverlayButton::Second),
                ),
                over_second,
            ),
        ))
        .style(Style {
            gap: 8.0,
            ..Style::ROW
        }),
        scrolled_lines(scrolled),
        close_button_and_field(contents),
        last_row,
    ))
    .named("overlay panel")
    .style(Style {
        placing: Placing::At(OVERLAY_PANEL.origin),
        width: Length::Fixed(OVERLAY_PANEL.size.width),
        height: Length::Fixed(OVERLAY_PANEL.size.height),
        padding: Insets::new(PANEL_PADDING, PANEL_PADDING, PANEL_PADDING, PANEL_PADDING),
        gap: 8.0,
        ..Style::COLUMN
    })
    .draw(fill_panel);
    column((panel,))
        .named("views overlay")
        .style(FILLS_ITS_PARENT)
}

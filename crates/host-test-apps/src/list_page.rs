use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{HitKind, ScrollerName};
use interface_kit::{
    Alignment, ControlState, DrawContext, Length, ListLook, ListRows, Picture, PictureStep, Role,
    RowReveal, RowSwipe, Style, TextLook, Theme, View, column, list, row, text,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls_app::ControlsAction;

/// Every how many rows of the list page a row has an action that always shows, beside the one that shows under the
/// mouse.
const LIST_PAGE_ROWS_PINNED_EVERY: usize = 5;

/// How many rows the list page's list has.
pub const LIST_PAGE_ROWS: usize = 40;

/// How wide the list page's list is, from the app area's left edge.
pub const LIST_PAGE_WIDTH: f32 = 260.0;

/// The room the list page's list keeps clear above its first row and below its last.
pub const LIST_PAGE_ROOM: f32 = 8.0;

/// One row of the list page, as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPageRow {
    /// The row's key, its number from 1.
    pub key: u64,
    /// The row's first line, its label.
    pub first_line: String,
    /// The row's second line, its value.
    pub second_line: String,
    /// Whether the row has an action that always shows.
    pub pinned: bool,
}

/// One of a row's actions on the list page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPageRowAction {
    /// The action that always shows on every fifth row.
    Pin,
    /// The action that shows under the mouse.
    Remove,
    /// The action a finger's swipe to the right sends.
    Swipe,
}

pub const PAPER: Colour = Colour::opaque(255, 254, 252);

const CROSS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(6.0, 6.0),
        PictureStep::LineTo(18.0, 18.0),
        PictureStep::MoveTo(18.0, 6.0),
        PictureStep::LineTo(6.0, 18.0),
    ],
};

const PIN: Picture = Picture {
    steps: &[
        PictureStep::Dot(12.0, 8.0, 4.0),
        PictureStep::MoveTo(12.0, 12.0),
        PictureStep::LineTo(12.0, 21.0),
    ],
};

/// The list page's rows, with the second lines its actions wrote.
pub fn list_page_rows(second_lines: &std::collections::BTreeMap<u64, String>) -> Vec<ListPageRow> {
    (1..=u64::try_from(LIST_PAGE_ROWS).unwrap_or(u64::MAX))
        .map(|key| ListPageRow {
            key,
            first_line: format!("Row {key}"),
            second_line: second_lines
                .get(&key)
                .cloned()
                .unwrap_or_else(|| format!("Second line {key}")),
            pinned: key % u64::try_from(LIST_PAGE_ROWS_PINNED_EVERY).unwrap_or(u64::MAX) == 0,
        })
        .collect()
}

/// What the list page's rows are given besides their key and data: the marked row.
#[derive(Clone, Copy, Debug)]
pub struct ListPageProps {
    marked: Reactive<Option<u64>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum RowMark {
    Marked,
    Unmarked,
}

fn draw_row(mark: &RowMark, context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    let rect = Rect::new(Point::new(0.0, 0.0), context.size());
    let corner_radius = f32::from(theme.sizes.list_marked_corner_radius);
    if *mark == RowMark::Marked {
        let edge = f32::from(theme.sizes.row_edge_width);
        display_list.push(DisplayItem::StrokePath {
            path: interface_kit::rounded_path(
                Rect::new(
                    Point::new(edge / 2.0, edge / 2.0),
                    Size::new(rect.size.width - edge, rect.size.height - edge),
                ),
                corner_radius,
            ),
            width: edge,
            colour: theme.row_edge,
        });
    }
}

struct ActionLook {
    picture: Picture,
    picture_side: u16,
    colour: Colour,
}

fn draw_action(look: &ActionLook, context: &DrawContext, display_list: &mut DisplayList) {
    let size = context.size();
    if context.held() {
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            corner_radius: size.width / 2.0,
            colour: Theme::LIGHT.held_fill,
        });
    }
    let picture_length = f32::from(look.picture_side);
    let inset = (size.width - picture_length) / 2.0;
    look.picture.draw(
        Rect::new(
            Point::new(inset, inset),
            Size::new(picture_length, picture_length),
        ),
        look.colour,
        display_list,
    );
}

fn draw_pin(context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    draw_action(
        &ActionLook {
            picture: PIN,
            picture_side: theme.sizes.list_action_picture_size,
            colour: theme.ink,
        },
        context,
        display_list,
    );
}

fn draw_remove(context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    draw_action(
        &ActionLook {
            picture: CROSS,
            picture_side: theme.sizes.list_hover_action_picture_size,
            colour: theme.destructive,
        },
        context,
        display_list,
    );
}

fn square(side: u16) -> Style {
    Style {
        width: Length::Fixed(f32::from(side)),
        height: Length::Fixed(f32::from(side)),
        shrink: 0.0,
        ..Style::COLUMN
    }
}

fn pin_action(key: u64) -> View<ControlsAction> {
    column(())
        .named("row pin")
        .style(square(Theme::LIGHT.sizes.list_action_size))
        .describe(Role::Button, "Pin")
        .draw(draw_pin)
        .hit_kind(HitKind::Control)
        .on_press(ControlsAction::RowActionPressed(
            key,
            ListPageRowAction::Pin,
        ))
}

fn remove_action(key: u64) -> View<ControlsAction> {
    column(())
        .named("row remove")
        .style(square(Theme::LIGHT.sizes.list_hover_action_size))
        .describe(Role::Button, "Remove")
        .describe_state(ControlState::Destructive)
        .draw(draw_remove)
        .hit_kind(HitKind::Control)
        .on_press(ControlsAction::RowActionPressed(
            key,
            ListPageRowAction::Remove,
        ))
        .shown_while_row_hovered()
}

fn row_lines(data: Reactive<ListPageRow>) -> View<ControlsAction> {
    let sizes = Theme::LIGHT.sizes;
    column((
        text(
            TextLook {
                paragraph: sizes.list_first_line,
                ink: Theme::LIGHT.ink,
            },
            data.map(|row| row.first_line.clone()),
        )
        .named("first line"),
        text(
            TextLook {
                paragraph: sizes.list_second_line,
                ink: Theme::LIGHT.secondary_ink,
            },
            data.map(|row| row.second_line.clone()),
        )
        .named("second line"),
    ))
    .named("row lines")
    .style(Style {
        height: Length::Fill,
        grow: 1.0,
        padding: Insets::new(f32::from(sizes.list_line_top), 0.0, 0.0, 0.0),
        gap: f32::from(sizes.list_line_gap),
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

fn list_page_row(
    key: u64,
    data: Reactive<ListPageRow>,
    props: ListPageProps,
) -> View<ControlsAction> {
    let sizes = Theme::LIGHT.sizes;
    let mark = derived("row mark", move || {
        if props.marked.get() == Some(key) {
            RowMark::Marked
        } else {
            RowMark::Unmarked
        }
    });
    let pinned = data.with(|row| row.pinned);
    let mut parts = vec![row_lines(data)];
    if pinned {
        parts.push(pin_action(key));
    }
    parts.push(remove_action(key));
    row(parts)
        .style(Style {
            padding: Insets::new(
                0.0,
                f32::from(sizes.list_line_inset),
                0.0,
                f32::from(sizes.list_line_inset),
            ),
            gap: f32::from(sizes.list_action_gap),
            align_children: Alignment::Centre,
            ..Style::ROW
        })
        .draw_from(mark, draw_row)
        .describe(Role::ListRow, data.map(|row| row.first_line.clone()))
        .describe_value(data.map(|row| row.second_line.clone()))
        .hit_kind(HitKind::Control)
}

fn draw_page(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: PAPER,
    });
}

/// A list labelled "Rows" of `rows`, the row `marked` names marked, whose press on a row sends
/// [`ControlsAction::RowPressed`] and secondary press [`ControlsAction::RowMenuWanted`], and whose rows show a Remove
/// action while hovered.
pub fn rows_list(
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
) -> View<ControlsAction> {
    list(
        "rows",
        rows,
        ListRows {
            key_of: |row: &ListPageRow| row.key,
            props: ListPageProps { marked },
            set_up: list_page_row,
            on_press: Some(ControlsAction::RowPressed),
            on_menu: Some(ControlsAction::RowMenuWanted),
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: LIST_PAGE_ROOM,
            room_below: LIST_PAGE_ROOM,
            sizes: interface_kit::ControlSizes::MOUSE,
        },
    )
    .describe(Role::List, "Rows")
    .marked_row(marked)
}

/// The list page: a list labelled "Rows" down the app area's left side, with the keyboard's focus, whose press or
/// Return on a row marks and reveals it, and whose rows' actions, swipe and menu write into the row's second line.
pub fn list_page(
    rows: Derived<Vec<ListPageRow>>,
    marked: Reactive<Option<u64>>,
    revealed: Reactive<Option<RowReveal>>,
) -> View<ControlsAction> {
    column((rows_list(rows, marked)
        .style(Style {
            width: Length::Fixed(LIST_PAGE_WIDTH),
            height: Length::Fill,
            ..Style::COLUMN
        })
        .row_swipe(
            RowSwipe {
                label: "Swipe",
                picture: CROSS,
                action: |key| ControlsAction::RowActionPressed(key, ListPageRowAction::Swipe),
            },
            true,
        )
        .focused_at_start()
        .revealed_row(revealed),))
    .named("list page")
    .draw(draw_page)
}

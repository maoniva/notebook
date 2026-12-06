use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Vector};
use crate::list_page::ListPageRowAction;
use interface_kit::{
    Alignment, DrawContext, GroupNumbers, LayerKind, Length, Placing, Role, Style, TextLook, Theme,
    View, button, column, row, text,
};
use reactive_values::{Reactive, Readable, derived};

/// A button of the page of views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewsButton {
    /// The button "First".
    First,
    /// The button "Second".
    Second,
}

/// What the pages of views do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewsAction {
    /// A button was pressed.
    Pressed(ViewsButton),
    /// The pane of the layer page moves right by [`PANE_MOVE`].
    MovePane,
    /// A row of the list page, by its key, was pressed, or Return or Space pressed on it.
    RowPressed(u64),
    /// One of the actions of a row of the list page was pressed.
    RowActionPressed(u64, ListPageRowAction),
    /// A secondary press on a row of the list page asks for its menu at a point of the app area.
    RowMenuWanted(u64, Point),
}

/// How far right a press of the layer page's button moves its pane.
pub const PANE_MOVE: f32 = 40.0;

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

fn pressed_words(pressed: Option<ViewsButton>) -> String {
    match pressed {
        None => "Nothing Pressed".to_owned(),
        Some(ViewsButton::First) => "Pressed First".to_owned(),
        Some(ViewsButton::Second) => "Pressed Second".to_owned(),
    }
}

/// The page of views: two buttons in a row, described as buttons, and the words that say which was pressed last.
pub fn views_page(pressed: Reactive<Option<ViewsButton>>) -> View<ViewsAction> {
    let shown_words = derived("pressed words", move || pressed_words(pressed.get()));
    column((
        row((
            button("First")
                .named("first button")
                .describe(Role::Button, "First")
                .style(BUTTON_STYLE)
                .on_press(ViewsAction::Pressed(ViewsButton::First)),
            button("Second")
                .named("second button")
                .describe(Role::Button, "Second")
                .style(BUTTON_STYLE)
                .on_press(ViewsAction::Pressed(ViewsButton::Second)),
        ))
        .style(Style {
            gap: 8.0,
            ..Style::ROW
        }),
        text(TextLook::WORDS, shown_words).named("pressed words"),
    ))
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        gap: 12.0,
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

fn fill_pane(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Theme::LIGHT.row_fill,
    });
}

/// The layer page: a button that moves a pane, which declares a layer, by its group's offset alone.
pub fn layer_page(pane_offset: Reactive<f32>) -> View<ViewsAction> {
    column((
        button("Move")
            .named("move button")
            .style(Style {
                placing: Placing::At(Point::new(20.0, 20.0)),
                ..BUTTON_STYLE
            })
            .on_press(ViewsAction::MovePane),
        column((text(TextLook::WORDS, "Pane").named("pane words"),))
            .named("pane")
            .style(Style {
                placing: Placing::At(Point::new(20.0, 60.0)),
                width: Length::Fixed(160.0),
                height: Length::Fixed(80.0),
                padding: Insets::new(12.0, 12.0, 12.0, 12.0),
                ..Style::COLUMN
            })
            .draw(fill_pane)
            .layer(LayerKind::Pane)
            .group_numbers_from(pane_offset, |offset| GroupNumbers {
                offset: Vector::new(*offset, 0.0),
                ..GroupNumbers::NONE
            }),
    ))
}

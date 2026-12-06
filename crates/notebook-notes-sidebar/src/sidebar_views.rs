use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlId, DrawContext, DrawnHeaderButton, GroupNumbers, HeaderButtonLook, Length, Placing,
    Property, Role, ShownHeaderButton, Style, View, column, shown_when,
};
use reactive_values::Reactive;

use crate::SwitcherLook;
use crate::header::draw_round_control;
use crate::note_list::{NoteListProps, note_list};

/// The group the notes sidebar's views are described in.
pub const NOTES_SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// How the notes sidebar shows, as its views draw it: its header's buttons, and how much of it shows while the chrome
/// fades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarLook {
    /// The note order button, while it is placed.
    pub note_order: Option<ShownHeaderButton>,
    /// The New Note button, while it is placed.
    pub new_note: Option<ShownHeaderButton>,
    /// The circle New Note sits in on a phone's strip.
    pub new_note_circle: Option<Rect>,
    /// How much of the sidebar shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
}

impl NotesSidebarLook {
    /// A sidebar that shows nothing.
    pub const HIDDEN: Self = Self {
        note_order: None,
        new_note: None,
        new_note_circle: None,
        opacity: u8::MAX,
    };
}

/// What the notes sidebar's views are given: how it shows, and the actions its buttons send.
#[derive(Debug)]
pub struct NotesSidebarProps<A> {
    /// How it shows.
    pub look: Reactive<NotesSidebarLook>,
    /// The action of a press on New Note.
    pub new_note: fn() -> A,
    /// The action of a press on the note order button, which opens its menu.
    pub note_order: fn() -> A,
    /// How the notebook switcher shows.
    pub switcher: Reactive<SwitcherLook>,
    /// The action of a press on the notebook switcher, which opens its menu.
    pub switcher_pressed: fn() -> A,
    /// What the note list's views are given.
    pub note_list: NoteListProps<A>,
}

impl<A> Clone for NotesSidebarProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NotesSidebarProps<A> {}

/// The notes sidebar as views over the whole app area: its header's note order and New Note buttons, faded with the
/// chrome.
#[must_use]
pub fn notes_sidebar<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let switcher = props.switcher;
    column((
        note_list(props.note_list),
        column(())
            .named("notebook switcher drawing")
            .style(WHOLE_AREA)
            .draw_from(switcher, |switcher, _, display_list| {
                switcher.draw(display_list);
            }),
        shown_when(
            switcher.map(SwitcherLook::is_shown),
            "notebook switcher shown",
            props,
            notebook_switcher,
        )
        .style(WHOLE_AREA),
        header_button(look.map(|look| PlacedButton(look.note_order)))
            .named("notes sidebar note order view")
            .on_press((props.note_order)()),
        column(())
            .named("notes sidebar new note circle")
            .style_from(look, |look| placed_at(look.new_note_circle))
            .draw_from(look, draw_new_note_circle),
        header_button(look.map(|look| PlacedButton(look.new_note)))
            .named("notes sidebar new note view")
            .on_press((props.new_note)()),
    ))
    .named("notes sidebar views")
    .style(WHOLE_AREA)
    .group_numbers_from(look, |look| GroupNumbers {
        opacity: look.opacity,
        ..GroupNumbers::NONE
    })
}

fn notebook_switcher<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let switcher = props.switcher;
    column(())
        .named("notebook switcher")
        .style_from(switcher, |switcher| placed_at(switcher.described_at()))
        .hit_kind(HitKind::Control)
        .on_press((props.switcher_pressed)())
        .describe(Role::MenuButton, switcher.map(SwitcherLook::name))
        .describe_value(switcher.map(SwitcherLook::counted))
        .describe_states_from(switcher, SwitcherLook::states)
        .describe_in(NOTES_SIDEBAR)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacedButton(Option<ShownHeaderButton>);

fn header_button<A: 'static>(shown: impl Property<PlacedButton> + Copy) -> View<A> {
    column(())
        .style_from(shown, |shown| {
            placed_at(shown.0.as_ref().and_then(shown_part))
        })
        .draw_from(shown, draw_header_button)
        .hit_kind(HitKind::Control)
}

fn shown_part(button: &ShownHeaderButton) -> Option<Rect> {
    button.place.overlap(button.shown)
}

fn placed_at(rect: Option<Rect>) -> Style {
    let rect = rect.unwrap_or(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)));
    Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }
}

fn draw_header_button(shown: &PlacedButton, context: &DrawContext, display_list: &mut DisplayList) {
    let PlacedButton(Some(button)) = *shown else {
        return;
    };
    let Some(part) = shown_part(&button) else {
        return;
    };
    let look = if context.hovered() {
        HeaderButtonLook::Hovered
    } else {
        HeaderButtonLook::Plain
    };
    let mut items = DisplayList::new();
    DrawnHeaderButton {
        place: Rect::new(
            Point::new(
                button.place.origin.x - part.origin.x,
                button.place.origin.y - part.origin.y,
            ),
            button.place.size,
        ),
        picture: button.picture,
        look,
    }
    .draw(&button.theme, &mut items);
    display_list.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), part.size),
        corner_radius: 0.0,
        items,
    });
}

fn draw_new_note_circle(look: &NotesSidebarLook, _: &DrawContext, display_list: &mut DisplayList) {
    let (Some(circle), Some(button)) = (look.new_note_circle, look.new_note) else {
        return;
    };
    if shown_part(&button).is_none() {
        return;
    }
    draw_round_control(
        Rect::new(Point::new(0.0, 0.0), circle.size),
        &button.theme,
        display_list,
    );
}

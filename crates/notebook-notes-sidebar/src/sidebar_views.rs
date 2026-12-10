use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlId, ControlState, ControlStates, DrawContext, FieldEnd, GroupNumbers,
    HeaderButtonDrawing, HeaderButtonLook, Length, Placing, Property, Role, ShownHeaderButton,
    Style, TextFieldEvents, View, column, opens_menu, presses_button, shown_when,
    text_field_following,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::SwitcherLook;
use crate::header::{
    NEW_NOTE_BUTTON, NEW_NOTE_LABEL, NOTE_ORDER_BUTTON, NOTE_ORDER_LABEL, draw_round_control,
    shown_rect,
};
use crate::note_list::{NoteListProps, note_list};
use crate::search_field::{SEARCH_FIELD, SEARCH_LABEL, SearchFieldPlace, search_field_look};
use crate::sidebar_dialogs::{
    NotesSidebarDialogOpener, NotesSidebarDialogProps, notes_sidebar_dialog,
};
use crate::sidebar_menus::{NotesSidebarMenuOpener, NotesSidebarMenuProps, notes_sidebar_menu};
use crate::theme::{
    STRIP_HAIRLINE_FADE_STEP_HEIGHT, STRIP_HAIRLINE_FADES_IN_OVER,
    STRIP_HAIRLINE_HIDDEN_BELOW_THE_TOP, STRIP_HAIRLINE_IN_FROM_THE_RIGHT, STRIP_HAIRLINE_WIDTH,
};

/// The group the notes sidebar's views are described in.
pub const NOTES_SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// What backs the notes sidebar on a phone's strip, where it is a pane of its own.
///
/// It is the paper it is filled with, and the hairline drawn under its list, 9 in from its trailing edge, which fades
/// in downwards from 40 below the covered top over 48.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripBacking {
    /// The paper it is filled with.
    pub paper: Colour,
    /// The hairline's colour at its whole strength.
    pub hairline: Colour,
    /// How far down the platform covers the app area at the top.
    pub covered_top: f32,
}

/// How the notes sidebar shows, as its views draw it, in its own coordinates: its header's buttons, its search field,
/// how much of it shows while the chrome fades, and what backs it on a phone's strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarLook {
    /// The note order button, while it is placed.
    pub note_order: Option<ShownHeaderButton>,
    /// The New Note button, while it is placed.
    pub new_note: Option<ShownHeaderButton>,
    /// The circle New Note sits in on a phone's strip.
    pub new_note_circle: Option<Rect>,
    /// Whether the note order menu is open.
    pub note_order_menu_open: bool,
    /// Where the search field lies, while it is placed.
    pub search_field: Option<SearchFieldPlace>,
    /// How much of the sidebar shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// What backs it on a phone's strip, and nothing where it lies beside the notebook view.
    pub strip_backing: Option<StripBacking>,
}

impl NotesSidebarLook {
    /// A sidebar that shows nothing.
    pub const HIDDEN: Self = Self {
        note_order: None,
        new_note: None,
        new_note_circle: None,
        note_order_menu_open: false,
        search_field: None,
        opacity: u8::MAX,
        strip_backing: None,
    };
}

/// A button of the notes sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarButton {
    /// New Note, in its header.
    NewNote,
    /// The note order button, in its header.
    NoteOrder,
    /// The notebook switcher, at its foot.
    NotebookSwitcher,
}

/// What the notes sidebar's views are given: how it shows, the search text, and the actions its buttons and search
/// field send.
#[derive(Debug)]
pub struct NotesSidebarProps<A> {
    /// How it shows.
    pub look: Derived<NotesSidebarLook>,
    /// The action of a press on one of its buttons: New Note, the note order button or the notebook switcher, the
    /// last two of which open their menus.
    pub pressed: fn(NotesSidebarButton) -> A,
    /// The action of a key that uses one of its buttons while it has the keyboard's focus: Return or Space on New
    /// Note, and Return, Space, Down or Up on the two that open menus.
    pub used_by_key: fn(NotesSidebarButton) -> A,
    /// The search text, which the search field shows and edits.
    pub search_text: Reactive<String>,
    /// The action of the search field's text after an edit.
    pub search_edited: fn(String) -> A,
    /// The action of Return or Escape in the search field.
    pub search_finished: fn(FieldEnd) -> A,
    /// How the notebook switcher shows.
    pub switcher: Derived<SwitcherLook>,
    /// What the note list's views are given.
    pub note_list: NoteListProps<A>,
}

impl<A> Clone for NotesSidebarProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NotesSidebarProps<A> {}

/// The notes sidebar as views over the whole of the pane or panel it lies in, in its own coordinates, faded with the
/// chrome.
///
/// It holds what backs it on a phone's strip, the note list, the notebook switcher, its header's note order and New Note
/// buttons and the search field. The header and the search field are described before the note list, though they draw
/// over it.
#[must_use]
pub fn notes_sidebar<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let switcher = props.switcher;
    column(vec![
        strip_backing(look),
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
        shown_when(
            look.map(|look| look.note_order.as_ref().and_then(shown_rect).is_some()),
            "notes sidebar note order shown",
            props,
            note_order_button,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
        new_note_circle(look),
        shown_when(
            look.map(|look| look.new_note.as_ref().and_then(shown_rect).is_some()),
            "notes sidebar new note shown",
            props,
            new_note_button,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
        shown_when(
            look.map(|look| look.search_field.is_some()),
            "search field shown",
            props,
            search_field,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
    ])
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
        .on_press((props.pressed)(NotesSidebarButton::NotebookSwitcher))
        .on_keys(
            opens_menu,
            (props.used_by_key)(NotesSidebarButton::NotebookSwitcher),
        )
        .describe(Role::MenuButton, switcher.map(SwitcherLook::name))
        .describe_value(switcher.map(SwitcherLook::counted))
        .describe_states_from(switcher, SwitcherLook::states)
        .describe_in(NOTES_SIDEBAR)
        .with_menu(props, NotesSidebarMenuOpener::NotebookSwitcher)
        .with_dialog(props, NotesSidebarDialogOpener::NotebookSwitcher)
}

fn note_order_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    header_button(props.look.map(|look| PlacedButton(look.note_order)))
        .named(NOTE_ORDER_BUTTON.control)
        .on_press((props.pressed)(NotesSidebarButton::NoteOrder))
        .on_keys(
            opens_menu,
            (props.used_by_key)(NotesSidebarButton::NoteOrder),
        )
        .describe(Role::MenuButton, NOTE_ORDER_LABEL)
        .describe_states_from(props.look, |look| {
            ControlStates::NONE.with_if(ControlState::Expanded, look.note_order_menu_open)
        })
        .describe_in(NOTES_SIDEBAR)
        .with_menu(props, NotesSidebarMenuOpener::NoteOrder)
        .with_dialog(props, NotesSidebarDialogOpener::NoteOrder)
}

fn new_note_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    header_button(props.look.map(|look| PlacedButton(look.new_note)))
        .named(NEW_NOTE_BUTTON.control)
        .on_press((props.pressed)(NotesSidebarButton::NewNote))
        .on_keys(
            presses_button,
            (props.used_by_key)(NotesSidebarButton::NewNote),
        )
        .describe(Role::Button, NEW_NOTE_LABEL)
        .describe_in(NOTES_SIDEBAR)
}

fn search_field<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    column((text_field_following(
        SEARCH_FIELD.control,
        SEARCH_LABEL,
        search_field_look(),
        TextFieldEvents {
            edited: props.search_edited,
            finished: props.search_finished,
        },
        props.search_text,
    )
    .style_from(look, |look| {
        placed_at(look.search_field.map(|place| place.field_within_shown()))
    })
    .describe_in(NOTES_SIDEBAR),))
    .named("search field shown part")
    .style_from(look, |look| {
        placed_at(look.search_field.map(|place| place.shown))
    })
    .clips()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacedButton(Option<ShownHeaderButton>);

fn header_button<A: 'static>(shown: impl Property<PlacedButton> + Copy) -> View<A> {
    column(())
        .style_from(shown, |shown| {
            placed_at(shown.0.as_ref().and_then(shown_rect))
        })
        .draw_from(shown, draw_header_button)
        .hit_kind(HitKind::Control)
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
    let Some(part) = shown_rect(&button) else {
        return;
    };
    let look = if context.hovered() {
        HeaderButtonLook::Hovered
    } else {
        HeaderButtonLook::Plain
    };
    let mut items = DisplayList::new();
    HeaderButtonDrawing {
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

fn strip_backing<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    let backing = derived("notes sidebar strip backing", move || {
        look.with(|look| look.strip_backing)
    });
    column(())
        .named("notes sidebar strip backing")
        .style(WHOLE_AREA)
        .draw_from(backing, |backing, context, display_list| {
            draw_strip_backing(backing.as_ref(), context, display_list);
        })
}

fn new_note_circle<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    let circle = derived("notes sidebar new note circle", move || {
        look.with(NewNoteCircle::of)
    });
    column(())
        .named("notes sidebar new note circle")
        .style_from(circle, |circle| {
            placed_at(circle.map(|circle| circle.place))
        })
        .draw_from(circle, |circle, context, display_list| {
            draw_new_note_circle(circle.as_ref(), context, display_list);
        })
}

fn draw_strip_backing(
    backing: Option<&StripBacking>,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    let Some(backing) = backing else {
        return;
    };
    let size = context.size();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), size),
        colour: backing.paper,
    });
    let x = size.width - STRIP_HAIRLINE_IN_FROM_THE_RIGHT - STRIP_HAIRLINE_WIDTH;
    let colour = backing.hairline;
    let top = backing.covered_top + STRIP_HAIRLINE_HIDDEN_BELOW_THE_TOP;
    for step in 0..STRIP_HAIRLINE_FADES_IN_OVER {
        let share = f32::from(step + 1) / f32::from(STRIP_HAIRLINE_FADES_IN_OVER + 1);
        let alpha = geometry::opacity_nearest(f64::from(f32::from(colour.alpha) * share));
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(
                    x,
                    f32::from(step).mul_add(STRIP_HAIRLINE_FADE_STEP_HEIGHT, top),
                ),
                Size::new(STRIP_HAIRLINE_WIDTH, STRIP_HAIRLINE_FADE_STEP_HEIGHT),
            ),
            colour: Colour { alpha, ..colour },
        });
    }
    let solid_top =
        f32::from(STRIP_HAIRLINE_FADES_IN_OVER).mul_add(STRIP_HAIRLINE_FADE_STEP_HEIGHT, top);
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(x, solid_top),
            Size::new(STRIP_HAIRLINE_WIDTH, (size.height - solid_top).max(0.0)),
        ),
        colour,
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct NewNoteCircle {
    place: Rect,
    theme: interface_kit::Theme,
}

impl NewNoteCircle {
    fn of(look: &NotesSidebarLook) -> Option<Self> {
        let (place, button) = (look.new_note_circle?, look.new_note?);
        shown_rect(&button)?;
        Some(Self {
            place,
            theme: button.theme,
        })
    }
}

fn draw_new_note_circle(
    circle: Option<&NewNoteCircle>,
    _: &DrawContext,
    display_list: &mut DisplayList,
) {
    if let Some(circle) = circle {
        draw_round_control(
            Rect::new(Point::new(0.0, 0.0), circle.place.size),
            &circle.theme,
            display_list,
        );
    }
}

trait WithOverlays<A> {
    fn with_menu(self, props: NotesSidebarProps<A>, opener: NotesSidebarMenuOpener) -> Self;

    fn with_dialog(self, props: NotesSidebarProps<A>, opener: NotesSidebarDialogOpener) -> Self;
}

impl<A: Clone + 'static> WithOverlays<A> for View<A> {
    fn with_menu(self, props: NotesSidebarProps<A>, opener: NotesSidebarMenuOpener) -> Self {
        let menu = NotesSidebarMenuProps {
            look: props.note_list.look,
            opener,
            chosen: props.note_list.menu_chosen,
            closed: props.note_list.menu_closed,
        };
        self.overlay(
            menu.is_open(),
            "notes sidebar menu",
            menu,
            notes_sidebar_menu,
        )
    }

    fn with_dialog(self, props: NotesSidebarProps<A>, opener: NotesSidebarDialogOpener) -> Self {
        let dialog = NotesSidebarDialogProps {
            look: props.note_list.look,
            opener,
            answered: props.note_list.dialog_answered,
        };
        self.overlay(
            dialog.is_open(),
            "notes sidebar dialog",
            dialog,
            notes_sidebar_dialog,
        )
    }
}

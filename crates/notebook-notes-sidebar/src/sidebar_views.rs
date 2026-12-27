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
    APPEARANCE_BUTTON, APPEARANCE_LABEL, NEW_NOTE_BUTTON, NEW_NOTE_LABEL, NOTE_LIST_FILTER_BUTTON,
    NOTE_LIST_FILTER_LABEL, draw_round_control, shown_rect,
};
use crate::note_list::{NoteListProps, note_list};
use crate::search_field::{SEARCH_FIELD, SEARCH_LABEL, SearchFieldPlace, search_field_look};
use crate::sidebar_dialogs::{
    NotesSidebarDialogOpener, NotesSidebarDialogProps, notes_sidebar_dialog,
};
use crate::sidebar_menus::{NotesSidebarMenuOpener, NotesSidebarMenuProps, notes_sidebar_menu};

/// The group the notes sidebar's views are described in.
pub const NOTES_SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// How the notes sidebar shows, as its views draw it, in its own coordinates.
///
/// It holds its header's buttons, its search field, how much of it shows while the chrome fades, and the paper it is
/// filled with on a phone's strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarLook {
    /// The Appearance button, while it is placed, which it is only on a phone's strip.
    pub appearance_button: Option<ShownHeaderButton>,
    /// The note list filter button, while it is placed.
    pub note_list_filter: Option<ShownHeaderButton>,
    /// The New Note button, while it is placed.
    pub new_note: Option<ShownHeaderButton>,
    /// The circle New Note sits in on a phone's strip.
    pub new_note_circle: Option<Rect>,
    /// The circle the note list filter button sits in on a phone's strip.
    pub note_list_filter_circle: Option<Rect>,
    /// Whether the note list shows Recently Deleted, which the note list filter button is filled for.
    pub shows_recently_deleted: bool,
    /// Whether the note list filter menu is open.
    pub note_list_filter_menu_open: bool,
    /// Where the search field lies, while it is placed.
    pub search_field: Option<SearchFieldPlace>,
    /// How much of the sidebar shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// The paper it is filled with on a phone's strip, where it is a pane of its own, and nothing where it lies beside
    /// the notebook view.
    pub strip_paper: Option<Colour>,
}

impl NotesSidebarLook {
    /// A sidebar that shows nothing.
    pub const HIDDEN: Self = Self {
        appearance_button: None,
        note_list_filter: None,
        new_note: None,
        new_note_circle: None,
        note_list_filter_circle: None,
        shows_recently_deleted: false,
        note_list_filter_menu_open: false,
        search_field: None,
        opacity: u8::MAX,
        strip_paper: None,
    };
}

/// A button of the notes sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarButton {
    /// New Note, in its header.
    NewNote,
    /// Appearance, in its header, which opens the settings pane.
    Appearance,
    /// The note list filter button, in its header.
    NoteListFilter,
    /// The notebook switcher, at its foot.
    NotebookSwitcher,
}

/// What the notes sidebar's views are given: how it shows, the search text, and the actions its buttons and search
/// field send.
#[derive(Debug)]
pub struct NotesSidebarProps<A> {
    /// How it shows.
    pub look: Derived<NotesSidebarLook>,
    /// The action of a press on one of its buttons: New Note, Appearance, the note list filter button or the notebook
    /// switcher, the last two of which open their menus.
    pub pressed: fn(NotesSidebarButton) -> A,
    /// The action of a key that uses one of its buttons while it has the keyboard's focus: Return or Space on New
    /// Note and Appearance, and Return, Space, Down or Up on the two that open menus.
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
/// It holds what backs it on a phone's strip, the note list, the notebook switcher, its header's Appearance, note order
/// and New Note buttons and the search field. The header and the search field are described before the note list,
/// though they draw over it.
#[must_use]
pub fn notes_sidebar<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let switcher = props.switcher;
    column(vec![
        strip_paper(look),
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
        note_list_filter_circle(look),
        shown_when(
            look.map(|look| is_shown(look.appearance_button.as_ref())),
            "notes sidebar appearance shown",
            props,
            appearance_button,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
        shown_when(
            look.map(|look| is_shown(look.note_list_filter.as_ref())),
            "notes sidebar note list filter shown",
            props,
            note_list_filter_button,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
        new_note_circle(look),
        shown_when(
            look.map(|look| is_shown(look.new_note.as_ref())),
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

fn is_shown(button: Option<&ShownHeaderButton>) -> bool {
    button.and_then(shown_rect).is_some()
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

fn appearance_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    header_button(
        props
            .look
            .map(|look| PlacedButton::plain(look.appearance_button.as_ref())),
    )
    .named(APPEARANCE_BUTTON.control)
    .on_release((props.pressed)(NotesSidebarButton::Appearance))
    .on_keys(
        presses_button,
        (props.used_by_key)(NotesSidebarButton::Appearance),
    )
    .describe(Role::Button, APPEARANCE_LABEL)
    .describe_in(NOTES_SIDEBAR)
}

fn note_list_filter_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    header_button(props.look.map(|look| PlacedButton {
        button: look.note_list_filter,
        on: look.shows_recently_deleted,
    }))
    .named(NOTE_LIST_FILTER_BUTTON.control)
    .on_release((props.pressed)(NotesSidebarButton::NoteListFilter))
    .on_keys(
        opens_menu,
        (props.used_by_key)(NotesSidebarButton::NoteListFilter),
    )
    .describe(Role::MenuButton, NOTE_LIST_FILTER_LABEL)
    .describe_states_from(props.look, |look| {
        ControlStates::NONE
            .with_if(ControlState::On, look.shows_recently_deleted)
            .with_if(ControlState::Expanded, look.note_list_filter_menu_open)
    })
    .describe_in(NOTES_SIDEBAR)
    .with_menu(props, NotesSidebarMenuOpener::NoteListFilter)
    .with_dialog(props, NotesSidebarDialogOpener::NoteListFilter)
}

fn new_note_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    header_button(
        props
            .look
            .map(|look| PlacedButton::plain(look.new_note.as_ref())),
    )
    .named(NEW_NOTE_BUTTON.control)
    .on_release((props.pressed)(NotesSidebarButton::NewNote))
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
struct PlacedButton {
    button: Option<ShownHeaderButton>,
    on: bool,
}

impl PlacedButton {
    const fn plain(button: Option<&ShownHeaderButton>) -> Self {
        Self {
            button: button.copied(),
            on: false,
        }
    }
}

fn header_button<A: 'static>(shown: impl Property<PlacedButton> + Copy) -> View<A> {
    column(())
        .style_from(shown, |shown| {
            placed_at(shown.button.as_ref().and_then(shown_rect))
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
    let PlacedButton {
        button: Some(button),
        on,
    } = *shown
    else {
        return;
    };
    let Some(part) = shown_rect(&button) else {
        return;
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
        look: HeaderButtonLook::of_switched(context, on),
    }
    .draw(&button.theme, &mut items);
    display_list.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), part.size),
        corner_radius: 0.0,
        items,
    });
}

fn strip_paper<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    let paper = derived("notes sidebar strip paper", move || {
        look.with(|look| look.strip_paper)
    });
    column(())
        .named("notes sidebar strip paper")
        .style(WHOLE_AREA)
        .fill_from(paper, |paper, _| *paper)
}

fn note_list_filter_circle<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    button_circle(look, "notes sidebar note list filter circle", |look| {
        ButtonCircle::of(look.note_list_filter_circle, look.note_list_filter.as_ref())
    })
}

fn new_note_circle<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    button_circle(look, "notes sidebar new note circle", |look| {
        ButtonCircle::of(look.new_note_circle, look.new_note.as_ref())
    })
}

fn button_circle<A: 'static>(
    look: Derived<NotesSidebarLook>,
    name: &'static str,
    circle_of: fn(&NotesSidebarLook) -> Option<ButtonCircle>,
) -> View<A> {
    let circle = derived(name, move || look.with(circle_of));
    column(())
        .named(name)
        .style_from(circle, |circle| {
            placed_at(circle.map(|circle| circle.place))
        })
        .draw_from(circle, |circle, _, display_list| {
            if let Some(circle) = circle {
                draw_round_control(
                    Rect::new(Point::new(0.0, 0.0), circle.place.size),
                    &circle.theme,
                    display_list,
                );
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ButtonCircle {
    place: Rect,
    theme: interface_kit::Theme,
}

impl ButtonCircle {
    fn of(place: Option<Rect>, button: Option<&ShownHeaderButton>) -> Option<Self> {
        let (place, button) = (place?, button?);
        shown_rect(button)?;
        Some(Self {
            place,
            theme: button.theme,
        })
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

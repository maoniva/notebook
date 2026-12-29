use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlId, ControlState, ControlStates, DrawContext, FieldEnd, FingerRestForMenu, GroupNumbers,
    HeaderButtonDrawing, HeaderButtonLook, Length, Placing, Role, ShownHeaderButton, Style, View,
    bottom_fade, column, draw_floating_glass, header_band, opens_menu, shown_when,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::SwitcherLook;
use crate::controls::NotesSidebarControls;
use crate::controls_views::notes_sidebar_controls;
use crate::header::{NOTE_LIST_FILTER_BUTTON, NOTE_LIST_FILTER_LABEL, shown_rect};
use crate::note_list::{NoteListProps, note_list};
use crate::sidebar_dialogs::{
    NotesSidebarDialogOpener, NotesSidebarDialogProps, notes_sidebar_dialog,
};
use crate::sidebar_menus::{NotesSidebarMenuOpener, NotesSidebarMenuProps, notes_sidebar_menu};

/// The group the notes sidebar's views are described in.
pub const NOTES_SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);

pub const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// How the notes sidebar shows, as its views draw it, in its own coordinates.
///
/// It holds its header's button, its controls, how much of it shows while the chrome fades, the height of its header
/// band, and the paper it is filled with on a phone's strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarLook {
    /// The note list filter button, while it is placed.
    pub note_list_filter: Option<ShownHeaderButton>,
    /// Whether the note list filter button sits in a floating circle, as on a phone's strip.
    pub note_list_filter_in_circle: bool,
    /// Whether the note list shows Recently Deleted, which the note list filter button is filled for.
    pub shows_recently_deleted: bool,
    /// Whether the note list filter menu is open.
    pub note_list_filter_menu_open: bool,
    /// The controls over its foot, while they are placed.
    pub controls: Option<NotesSidebarControls>,
    /// How much of the sidebar shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// How tall the header band over the note list is: 0 for none, as on a phone's strip.
    pub header_band_height: u16,
    /// The paper it is filled with on a phone's strip, where it is a pane of its own, and nothing where it lies beside
    /// the notebook view.
    pub strip_paper: Option<Colour>,
}

impl NotesSidebarLook {
    /// A sidebar that shows nothing.
    pub const HIDDEN: Self = Self {
        note_list_filter: None,
        note_list_filter_in_circle: false,
        shows_recently_deleted: false,
        note_list_filter_menu_open: false,
        controls: None,
        opacity: u8::MAX,
        header_band_height: 0,
        strip_paper: None,
    };
}

/// A button of the notes sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarButton {
    /// The note list filter button, in its header.
    NoteListFilter,
    /// The search button, over its foot.
    Search,
    /// The notebook switcher, over its foot.
    NotebookSwitcher,
    /// New Note, over its foot.
    NewNote,
    /// The button that leaves search mode, in New Note's place.
    CloseSearch,
}

/// What the notes sidebar's views are given: how it shows, the search text, and the actions its buttons and search
/// field send.
#[derive(Debug)]
pub struct NotesSidebarProps<A> {
    /// How it shows.
    pub look: Derived<NotesSidebarLook>,
    /// The action of a press on one of its buttons, of which the note list filter button and the notebook switcher open
    /// their menus.
    pub pressed: fn(NotesSidebarButton) -> A,
    /// The action of a key that uses one of its buttons while it has the keyboard's focus: Return, Space, Down or Up on
    /// the two that open menus, and Return or Space on the others.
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

/// The notes sidebar beside the notebook view, as views over the whole of the panel it lies in, in its own coordinates,
/// faded with the chrome.
///
/// It holds the note list, the header band over it with its header's note list filter button, and its controls. The
/// header is described before the note list, though it draws over it.
#[must_use]
pub fn notes_sidebar_beside<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let band_height = derived("notes sidebar header band height", move || {
        look.with(|look| look.header_band_height)
    });
    notes_sidebar(
        props,
        vec![note_list(props.note_list), header_band(band_height)],
    )
}

/// The notes sidebar on a phone's strip, as [`notes_sidebar_beside`] is beside the notebook view.
///
/// Paper backs it, the note list fades out at the screen's bottom, and the note list filter button sits in a floating
/// circle.
#[must_use]
pub fn notes_sidebar_on_strip<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let fade = derived("notes sidebar bottom fade", move || {
        look.with(|look| look.controls?.bottom_fade)
    });
    notes_sidebar(
        props,
        vec![
            strip_paper(look),
            note_list(props.note_list),
            bottom_fade(fade),
        ],
    )
}

fn notes_sidebar<A: Clone + 'static>(
    props: NotesSidebarProps<A>,
    mut under_its_controls: Vec<View<A>>,
) -> View<A> {
    let look = props.look;
    under_its_controls.extend([
        notes_sidebar_controls(props),
        shown_when(
            look.map(|look| is_shown(look.note_list_filter.as_ref())),
            "notes sidebar note list filter shown",
            props,
            note_list_filter_button,
        )
        .style(WHOLE_AREA)
        .described_before_siblings(),
    ]);
    column(under_its_controls)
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

fn note_list_filter_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    column(())
        .style_from(look, |look| {
            placed_at(look.note_list_filter.as_ref().and_then(shown_rect))
        })
        .draw_from(look, draw_note_list_filter_button)
        .hit_kind(HitKind::Control)
        .named(NOTE_LIST_FILTER_BUTTON.control)
        .on_release((props.pressed)(NotesSidebarButton::NoteListFilter))
        .opens_menu_under_a_resting_finger(FingerRestForMenu::OnAStillButton)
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

pub fn placed_at(rect: Option<Rect>) -> Style {
    let rect = rect.unwrap_or(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)));
    Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }
}

fn draw_note_list_filter_button(
    look: &NotesSidebarLook,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    let Some(button) = look.note_list_filter else {
        return;
    };
    let Some(part) = shown_rect(&button) else {
        return;
    };
    let place = Rect::new(
        Point::new(
            button.place.origin.x - part.origin.x,
            button.place.origin.y - part.origin.y,
        ),
        button.place.size,
    );
    if look.note_list_filter_in_circle {
        draw_floating_glass(&button.theme, place, display_list);
    }
    let mut items = DisplayList::new();
    HeaderButtonDrawing {
        place,
        picture: button.picture,
        look: HeaderButtonLook::of_switched(context, look.shows_recently_deleted),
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

pub trait WithOverlays<A> {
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

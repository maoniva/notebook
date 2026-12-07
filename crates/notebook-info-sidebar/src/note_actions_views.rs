use interface_kit::{
    CalendarDay, CalendarEvents, CalendarShown, DialogAnswer, DialogContent, DialogEvents,
    MenuEvents, MenuShown, View, calendar, dialog, menu,
};
use notebook_model::NoteId;
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::headers::InfoSidebarLook;
use crate::note_actions::{NoteActionsItem, NoteActionsOverlay, NoteActionsShows};

/// The actions of what opens over a note header's Note Actions button: an item of its menu chosen, the menu or the
/// calendar closing, a day the calendar sets, and a button pressed in its dialog.
#[derive(Debug)]
pub struct NoteActionsEvents<A> {
    /// The action of an item of the menu chosen.
    pub chosen: fn(NoteActionsItem) -> A,
    /// The action of the menu closing, after a choice's.
    pub closed: fn() -> A,
    /// The action of the calendar cancelled.
    pub cancelled: fn() -> A,
    /// The action of the day the calendar sets.
    pub day_set: fn(CalendarDay) -> A,
    /// The action of a button pressed in the dialog.
    pub answered: fn(DialogAnswer) -> A,
}

impl<A> Clone for NoteActionsEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NoteActionsEvents<A> {}

#[derive(Debug)]
struct OverlayProps<A> {
    look: Reactive<InfoSidebarLook>,
    note: NoteId,
    events: NoteActionsEvents<A>,
}

impl<A> Clone for OverlayProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for OverlayProps<A> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShowsKind {
    Menu,
    Calendar,
    Dialog,
}

const fn kind_of(shows: &NoteActionsShows) -> ShowsKind {
    match shows {
        NoteActionsShows::Menu(_) => ShowsKind::Menu,
        NoteActionsShows::Calendar(_) => ShowsKind::Calendar,
        NoteActionsShows::Dialog(_) => ShowsKind::Dialog,
    }
}

fn open_here<A: 'static>(props: OverlayProps<A>) -> Derived<Option<NoteActionsShows>> {
    let (look, note) = (props.look, props.note);
    derived("note actions open here", move || {
        look.with(|look| {
            (look.note_actions.as_ref())
                .filter(|open| open.note == note)
                .map(|open| open.shows.clone())
        })
    })
}

fn shows_kind<A: 'static>(props: OverlayProps<A>, kind: ShowsKind) -> Derived<bool> {
    let (look, note) = (props.look, props.note);
    derived("note actions overlay open", move || {
        look.with(|look| {
            (look.note_actions.as_ref()).is_some_and(|open: &NoteActionsOverlay| {
                open.note == note && kind_of(&open.shows) == kind
            })
        })
    })
}

/// The Note Actions button of `note`'s header with its menu, its calendar and its dialog as overlays of it, each
/// open while `look` holds it open on this note.
pub fn with_note_actions<A: 'static>(
    button: View<A>,
    look: Reactive<InfoSidebarLook>,
    note: NoteId,
    events: NoteActionsEvents<A>,
) -> View<A> {
    let props = OverlayProps { look, note, events };
    button
        .overlay(
            shows_kind(props, ShowsKind::Menu),
            "note actions menu",
            props,
            actions_menu,
        )
        .overlay(
            shows_kind(props, ShowsKind::Calendar),
            "written date calendar",
            props,
            written_date_calendar_view,
        )
        .overlay(
            shows_kind(props, ShowsKind::Dialog),
            "note actions dialog",
            props,
            actions_dialog,
        )
}

fn actions_menu<A: 'static>(props: OverlayProps<A>) -> View<A> {
    let open = open_here(props);
    let shown = derived("note actions menu shown", move || {
        open.with(|open| match open {
            Some(NoteActionsShows::Menu(shown)) => shown.clone(),
            _ => empty_menu(),
        })
    });
    menu(
        shown,
        MenuEvents {
            chosen: props.events.chosen,
            closed: props.events.closed,
        },
    )
}

fn written_date_calendar_view<A: 'static>(props: OverlayProps<A>) -> View<A> {
    let open = open_here(props);
    let fallback = derived("note actions calendar fallback", move || {
        props.look.with(|look| look.now)
    });
    let shown = derived("note actions calendar shown", move || {
        open.with(|open| match open {
            Some(NoteActionsShows::Calendar(shown)) => Some(shown.as_ref().clone()),
            _ => None,
        })
        .unwrap_or_else(|| empty_calendar(fallback.get()))
    });
    calendar(
        shown,
        CalendarEvents {
            set: props.events.day_set,
            cancelled: props.events.cancelled,
        },
    )
}

fn actions_dialog<A: 'static>(props: OverlayProps<A>) -> View<A> {
    let open = open_here(props);
    let content = derived("note actions dialog content", move || {
        open.with(|open| match open {
            Some(NoteActionsShows::Dialog(content)) => content.clone(),
            _ => empty_dialog(),
        })
    });
    dialog(
        content,
        DialogEvents {
            answered: props.events.answered,
        },
    )
}

const fn empty_menu() -> MenuShown<NoteActionsItem> {
    interface_kit::MenuShown {
        content: interface_kit::MenuContent {
            id: interface_kit::ControlId::new("empty menu", 0),
            label: String::new(),
            items: Vec::new(),
        },
        from: interface_kit::MenuFrom::Point(geometry::Point::new(0.0, 0.0)),
        by_key: false,
    }
}

fn empty_calendar(now: notebook_model::Time) -> CalendarShown {
    let dates = crate::note_actions::NoteDates {
        created: now,
        modified: now,
        written: None,
    };
    CalendarShown {
        content: crate::note_actions::written_date_calendar(dates, now),
        from: geometry::Rect::new(
            geometry::Point::new(0.0, 0.0),
            geometry::Size::new(0.0, 0.0),
        ),
        by_key: false,
    }
}

const fn empty_dialog() -> DialogContent {
    DialogContent {
        id: interface_kit::ControlId::new("empty dialog", 0),
        title: String::new(),
        message: None,
        body: interface_kit::DialogBody::Nothing,
        buttons: Vec::new(),
    }
}

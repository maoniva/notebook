use geometry::{Point, Rect, Size};
use interface_kit::{ListLook, ListRows, Property, Role, RowSwipe, Style, View, list, shown_when};
use reactive_values::{Derived, Readable, WorkerState, derived};

use super::heading::note_list_heading;
use super::note_row::found_rows;
use super::views::{NoteListLook, NoteListProps, placed_at};
use super::{DELETE_NOTE, NOTE_LIST_SCROLLER, NoteRow};
use crate::row_pictures::TRASH;
use crate::sidebar_views::NOTES_SIDEBAR;

type ShownWhen = fn(&NoteListLook) -> bool;

type SetUp<A> = fn(NoteListProps<A>) -> View<A>;

pub(super) fn row_lists<A: Clone + 'static>(props: NoteListProps<A>) -> Vec<View<A>> {
    let lists: [(ShownWhen, &'static str, SetUp<A>); 4] = [
        (
            |look| look.shows_rows(Pointer::Finger, Rows::Notes),
            "note list for a finger",
            finger_list,
        ),
        (
            |look| look.shows_rows(Pointer::Mouse, Rows::Notes),
            "note list for a mouse",
            mouse_list,
        ),
        (
            |look| look.shows_rows(Pointer::Finger, Rows::Found),
            "note list found for a finger",
            finger_found_list,
        ),
        (
            |look| look.shows_rows(Pointer::Mouse, Rows::Found),
            "note list found for a mouse",
            mouse_found_list,
        ),
    ];
    lists
        .into_iter()
        .map(|(shown, name, set_up)| {
            shown_when(props.look.map(shown), name, props, set_up).style(Style::WHOLE_AREA)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pointer {
    Finger,
    Mouse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rows {
    Notes,
    Found,
}

impl NoteListLook {
    fn shows_rows(&self, pointer: Pointer, rows: Rows) -> bool {
        self.region.is_some()
            && self.is_finger_sized() == (pointer == Pointer::Finger)
            && self.searched == (rows == Rows::Found)
    }
}

fn finger_list<A: Clone + 'static>(props: NoteListProps<A>) -> View<A> {
    rows_list(props, props.rows, &interface_kit::ControlSizes::FINGER)
        .headed_by(note_list_heading(props.look))
}

fn mouse_list<A: Clone + 'static>(props: NoteListProps<A>) -> View<A> {
    rows_list(props, props.rows, &interface_kit::ControlSizes::MOUSE)
}

fn finger_found_list<A: Clone + 'static>(props: NoteListProps<A>) -> View<A> {
    rows_list(
        props,
        rows_found(props),
        &interface_kit::ControlSizes::FINGER,
    )
    .headed_by(note_list_heading(props.look))
}

fn mouse_found_list<A: Clone + 'static>(props: NoteListProps<A>) -> View<A> {
    rows_list(
        props,
        rows_found(props),
        &interface_kit::ControlSizes::MOUSE,
    )
}

fn rows_found<A>(props: NoteListProps<A>) -> Derived<Vec<NoteRow>> {
    let (look, found) = (props.look, props.found);
    let width_and_theme = derived("note list found width", move || {
        look.with(|look| {
            (
                look.region.map_or(0.0, |region| region.size.width),
                look.theme,
            )
        })
    });
    let gone = derived("note list found gone", move || {
        look.with(|look| look.found_gone.clone())
    });
    derived("note list found rows", move || {
        let (width, theme) = width_and_theme.get();
        gone.with(|gone| {
            found.with(|found| match found {
                WorkerState::Ready(Some(found)) | WorkerState::Pending(Some(Some(found))) => {
                    found_rows(found, gone, width, &theme)
                }
                WorkerState::Ready(None) | WorkerState::Pending(_) => Vec::new(),
            })
        })
    })
}

fn rows_list<A: Clone + 'static>(
    props: NoteListProps<A>,
    rows: impl Property<Vec<NoteRow>>,
    sizes: &interface_kit::ControlSizes,
) -> View<A> {
    let look = props.look;
    list(
        "note list",
        rows,
        ListRows {
            key_of: |row: &NoteRow| row.row.key,
            props,
            set_up: super::views::note_row,
            on_press: Some(props.row_pressed),
            on_menu: Some(props.row_menu_wanted),
        },
        ListLook {
            scroller: NOTE_LIST_SCROLLER,
            room_above: 0.0,
            room_below: 0.0,
            sizes: *sizes,
        },
    )
    .style_from(look, |look| {
        placed_at(
            look.region
                .unwrap_or(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0))),
        )
    })
    .describe(Role::List, "Note List")
    .describe_in(NOTES_SIDEBAR)
    .rooms_from(look.map(|look| look.rooms))
    .offset_kept_in(props.offset)
    .opens_where_left()
    .marked_row(props.marked)
    .revealed_row(props.revealed)
    .glided_row(props.glided)
    .on_drag_begun((props.drag_begun)())
    .row_swipe(
        RowSwipe {
            label: DELETE_NOTE,
            picture: TRASH,
            action: props.row_swiped,
        },
        look.map(|look| look.swipes),
    )
}

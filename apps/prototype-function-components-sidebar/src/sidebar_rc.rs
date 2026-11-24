//! PROTOTYPE. Shape C: the note list and the note row as functions, as in shape A, but on shared `Rc` handles as in
//! the first prototype. The rest of the screen is shape A's.

use crate::graph::{Readable, rc};
use crate::kit::{Piece, Rows, list, text};
use crate::library::{Library, ShownRows};
use crate::sidebar::{Action, BODY, InterfaceModel, ROW, ROW_HEIGHT, RowData, THEME, TITLE, draw_no_notes, row_divider, row_fill};

/// Clones each named handle, then gives the closure that follows, which moves the clones in.
macro_rules! cloned {
    ($($name:ident),+ => $closure:expr) => {{
        $(let $name = $name.clone();)+
        $closure
    }};
}

#[derive(Clone)]
pub struct ModelValues {
    pub search_text: rc::Reactive<String>,
    pub marked_note: rc::Reactive<Option<i64>>,
}

impl ModelValues {
    pub fn new(model: &InterfaceModel) -> Self {
        Self { search_text: rc::Reactive::new(model.search_text.clone()), marked_note: rc::Reactive::new(model.marked_note) }
    }

    pub fn stamp(&self, model: &InterfaceModel) {
        let InterfaceModel { search_text, marked_note } = model;
        self.search_text.set(search_text.clone());
        self.marked_note.set(*marked_note);
    }
}

pub fn shown_rows(model: &ModelValues, library: Library) -> rc::Derived<ShownRows> {
    let notes = rc::Worker::new("all notes", || (), cloned!(library => move |(), request| library.read_notes(request)));
    let search_text = model.search_text.clone();
    let shown = rc::Worker::new(
        "search input",
        move || (search_text.get(), notes.with(|notes| notes.latest().cloned())),
        move |(text, notes), request| match notes {
            None => request.answer(ShownRows::Nothing),
            Some(notes) if text.is_empty() => request.answer(ShownRows::Notes(notes)),
            Some(notes) => library.search(text, notes, request),
        },
    );
    rc::Derived::new("shown rows", move || shown.with(|shown| shown.latest().cloned().unwrap_or(ShownRows::Nothing)))
}

pub fn note_list(model: &ModelValues, library: Library) -> Piece<Action> {
    let rows = shown_rows(model, library);
    let no_rows = rc::Derived::new("no rows", cloned!(rows => move || rows.with(|rows| rows.len() == 0)));
    list(ROW_HEIGHT, rows, model.marked_note.clone(), note_row)
        .named("note list")
        .draw_from(no_rows, draw_no_notes)
}

pub fn note_row(note: i64, data: rc::Reactive<RowData>, marked_note: rc::Reactive<Option<i64>>) -> Piece<Action> {
    let marked = rc::Derived::new("row marked", move || marked_note.get() == Some(note));
    crate::kit::column((
        text(TITLE, THEME.ink, data.map(|row| row.title.clone())),
        text(BODY, THEME.secondary_ink, data.map(|row| row.second_line.clone())),
    ))
    .named("note row")
    .style(ROW)
    .fill_from(marked, row_fill)
    .draw(row_divider)
    .on_press(Action::Mark(note))
}

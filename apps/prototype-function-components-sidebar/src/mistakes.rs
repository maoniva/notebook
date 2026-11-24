//! PROTOTYPE. Mistakes planted on purpose, the way a tired author would make them, to see what stops each.
//!
//! Chosen at run time by `PROTOTYPE_MISTAKE=<name>`. Those that keep a handle inside a value compile only without
//! the `strict` feature, or with `mistake-handle-in-value` to see the compiler refuse them; the rest are behind
//! features of their own.

use drawing::DisplayItem;

use crate::graph::{Reactive, Readable, derived};
#[cfg(not(feature = "strict"))]
use crate::graph::rc;
use crate::kit::{DrawContext, FieldColours, Piece, column, list, search_field, text};
use crate::library::Library;
use crate::sidebar::{self, Action, BODY, ModelValues, ROW, ROW_HEIGHT, RowData, THEME, TITLE, row_divider, row_fill};
#[cfg(not(feature = "strict"))]
use crate::sidebar_rc;

pub fn chosen() -> Option<String> {
    std::env::var("PROTOTYPE_MISTAKE").ok()
}

const FIELD: FieldColours = FieldColours { fill: THEME.field_fill, ink: THEME.ink, placeholder: THEME.secondary_ink };

fn show_caption(caption: &Option<String>, _: &DrawContext, _: &mut Vec<DisplayItem>) {
    eprintln!("the caption reads {caption:?}");
}

/// Shape A, with the mistake named.
pub fn sidebar(mistake: &str, model: ModelValues, library: Library) -> Piece<Action> {
    let field = search_field(model.search_text, "Search", BODY, FIELD, Action::SearchEdited);
    let rows = sidebar::shown_rows(model, library);
    match mistake {
        "miss-a-read" => column((field, list(ROW_HEIGHT, rows, model.marked_note, row_missing_a_read).named("note list"))),
        "value-in-handler" => column((field, list(ROW_HEIGHT, rows, model.marked_note, row_making_a_value).named("note list"))),
        #[cfg(any(not(feature = "strict"), feature = "mistake-handle-in-value"))]
        "row-handle-in-list" => column((field, handle_in_value::list_keeping_first_row(model, rows))),
        #[cfg(any(not(feature = "strict"), feature = "mistake-handle-in-value"))]
        "handle-past-row" => handle_in_value::sidebar_keeping_pressed_row(model, rows, field),
        other => panic!("no mistake called {other} in shape A with these features"),
    }
    .named("sidebar")
    .style(sidebar::SIDEBAR)
    .draw(sidebar::sidebar_back)
}

/// Reads whether the row is marked without tracking it; the check switch must catch it.
fn row_missing_a_read(note: i64, data: Reactive<RowData>, marked_note: Reactive<Option<i64>>) -> Piece<Action> {
    let marked = derived("row marked", move || marked_note.get_untracked() == Some(note));
    column((text(TITLE, THEME.ink, data.map(|row| row.title.clone())), text(BODY, THEME.secondary_ink, data.map(|row| row.second_line.clone()))))
        .named("note row")
        .style(ROW)
        .fill_from(marked, row_fill)
        .draw(row_divider)
        .on_press(Action::Mark(note))
}

/// Makes a value when the row is pressed, not while the row is set up.
fn row_making_a_value(note: i64, data: Reactive<RowData>, marked_note: Reactive<Option<i64>>) -> Piece<Action> {
    sidebar::note_row(note, data, marked_note).on_press_with(move || {
        let pressed_at = Reactive::new("pressed at", 0_u64);
        pressed_at.set(1);
        Action::Mark(note)
    })
}

#[cfg(any(not(feature = "strict"), feature = "mistake-handle-in-value"))]
mod handle_in_value {
    use super::{Action, Derived, ModelValues, Piece, ROW_HEIGHT, Reactive, Readable, RowData, derived, list, show_caption, sidebar};
    use crate::library::ShownRows;

    type KeptRow = Reactive<Option<Reactive<RowData>>>;

    /// The list's own value keeps the first row's handle, and the list's drawing reads it after the row has gone.
    pub fn list_keeping_first_row(model: ModelValues, rows: Derived<ShownRows>) -> Piece<Action> {
        let first_row = Reactive::new("first row's data", None);
        let caption = derived("list caption", move || first_row.get().map(|data: Reactive<RowData>| data.get().title));
        list(ROW_HEIGHT, rows, (model.marked_note, first_row), row_keeping_itself_in_list).named("note list").draw_from(caption, show_caption)
    }

    fn row_keeping_itself_in_list(note: i64, data: Reactive<RowData>, (marked_note, first_row): (Reactive<Option<i64>>, KeptRow)) -> Piece<Action> {
        if first_row.get_untracked().is_none() {
            first_row.set(Some(data));
        }
        sidebar::note_row(note, data, marked_note)
    }

    /// A press keeps the row's handle in a value of the sidebar, which outlives the row.
    pub fn sidebar_keeping_pressed_row(model: ModelValues, rows: Derived<ShownRows>, field: Piece<Action>) -> Piece<Action> {
        let last_pressed: KeptRow = Reactive::new("last pressed row", None);
        let caption = derived("pressed caption", move || last_pressed.get().map(|data| data.get().title));
        let list = list(ROW_HEIGHT, rows, (model.marked_note, last_pressed), row_keeping_itself_when_pressed);
        crate::kit::column((field, list.named("note list"))).draw_from(caption, show_caption)
    }

    fn row_keeping_itself_when_pressed(note: i64, data: Reactive<RowData>, (marked_note, last_pressed): (Reactive<Option<i64>>, KeptRow)) -> Piece<Action> {
        sidebar::note_row(note, data, marked_note).on_press_with(move || {
            last_pressed.set(Some(data));
            Action::Mark(note)
        })
    }
}

#[cfg(any(not(feature = "strict"), feature = "mistake-handle-in-value"))]
use crate::graph::Derived;

#[cfg(not(feature = "strict"))]
type SharedKeptRow = rc::Reactive<Option<rc::Reactive<RowData>>>;

#[cfg(not(feature = "strict"))]
/// Shape C, with the same mistakes: nothing fails, and what is read is stale.
pub fn sidebar_rc(mistake: &str, model: &sidebar_rc::ModelValues, library: Library) -> Piece<Action> {
    let field = search_field(model.search_text.clone(), "Search", BODY, FIELD, Action::SearchEdited);
    let marked_note = model.marked_note.clone();
    let rows = sidebar_rc::shown_rows(model, library);
    match mistake {
        "row-handle-in-list" => {
            let first_row: SharedKeptRow = rc::Reactive::new(None);
            let caption = {
                let first_row = first_row.clone();
                rc::Derived::new("list caption", move || first_row.get().map(|data| data.get().title))
            };
            let list = list(ROW_HEIGHT, rows, (marked_note, first_row), shared_row_keeping_itself_in_list);
            column((field, list.named("note list").draw_from(caption, show_caption)))
        }
        "handle-past-row" => {
            let last_pressed: SharedKeptRow = rc::Reactive::new(None);
            let caption = {
                let last_pressed = last_pressed.clone();
                rc::Derived::new("pressed caption", move || last_pressed.get().map(|data| data.get().title))
            };
            let list = list(ROW_HEIGHT, rows, (marked_note, last_pressed), shared_row_keeping_itself_when_pressed);
            column((field, list.named("note list"))).draw_from(caption, show_caption)
        }
        "cycle" => column((field, list(ROW_HEIGHT, rows, marked_note, row_in_a_cycle).named("note list"))),
        other => panic!("no mistake called {other} in shape C"),
    }
    .named("sidebar")
    .style(sidebar::SIDEBAR)
    .draw(sidebar::sidebar_back)
}

#[cfg(not(feature = "strict"))]
fn shared_row_keeping_itself_in_list(
    note: i64,
    data: rc::Reactive<RowData>,
    (marked_note, first_row): (rc::Reactive<Option<i64>>, SharedKeptRow),
) -> Piece<Action> {
    if first_row.get_untracked().is_none() {
        first_row.set(Some(data.clone()));
    }
    sidebar_rc::note_row(note, data, marked_note)
}

#[cfg(not(feature = "strict"))]
fn shared_row_keeping_itself_when_pressed(
    note: i64,
    data: rc::Reactive<RowData>,
    (marked_note, last_pressed): (rc::Reactive<Option<i64>>, SharedKeptRow),
) -> Piece<Action> {
    let pressed = data.clone();
    sidebar_rc::note_row(note, data, marked_note).on_press_with(move || {
        last_pressed.set(Some(pressed.clone()));
        Action::Mark(note)
    })
}

#[cfg(not(feature = "strict"))]
/// A value holds the row's derived value, whose closure holds the value: neither is ever dropped.
fn row_in_a_cycle(note: i64, data: rc::Reactive<RowData>, marked_note: rc::Reactive<Option<i64>>) -> Piece<Action> {
    let marked_value: rc::Reactive<Option<rc::Derived<bool>>> = rc::Reactive::new(None);
    let marked = {
        let (marked_note, marked_value) = (marked_note.clone(), marked_value.clone());
        rc::Derived::new("row marked", move || {
            let _ = marked_value.with(Option::is_some);
            marked_note.get() == Some(note)
        })
    };
    marked_value.set(Some(marked.clone()));
    sidebar_rc::note_row(note, data, marked_note).fill_from(marked, row_fill)
}

// --- Mistakes the compiler should stop -----------------------------------------------------------------------------

/// A handle moved toward the storage thread.
#[cfg(feature = "mistake-handle-to-thread")]
pub fn handle_to_thread(data: Reactive<RowData>) {
    std::thread::spawn(move || data.get_untracked());
}

/// A shared handle moved toward the storage thread.
#[cfg(feature = "mistake-rc-handle-to-thread")]
pub fn rc_handle_to_thread(data: rc::Reactive<RowData>) {
    std::thread::spawn(move || data.get_untracked());
}

/// A handle kept in an action.
#[cfg(feature = "mistake-handle-in-action")]
pub mod handle_in_action {
    use crate::graph::Reactive;
    use crate::kit::{Tree, column};
    use crate::sidebar::RowData;

    #[derive(Clone, Debug, PartialEq)]
    pub enum Action {
        Open(Reactive<RowData>),
    }

    pub fn tree() -> Tree<Action> {
        Tree::new(|| {
            let data = Reactive::new("row data", RowData { title: String::new(), second_line: String::new() });
            column::<Action>(Vec::new()).on_press(Action::Open(data))
        })
    }
}

/// A row's handle kept in a shared cell handed to every row as props.
#[cfg(feature = "mistake-cell-in-props")]
pub fn cell_in_props(model: ModelValues, rows: crate::graph::Derived<crate::library::ShownRows>) -> Piece<Action> {
    use std::cell::RefCell;
    use std::rc::Rc;
    fn row(note: i64, data: Reactive<RowData>, (marked_note, kept): (Reactive<Option<i64>>, Rc<RefCell<Vec<Reactive<RowData>>>>)) -> Piece<Action> {
        kept.borrow_mut().push(data);
        sidebar::note_row(note, data, marked_note)
    }
    list(ROW_HEIGHT, rows, (model.marked_note, Rc::new(RefCell::new(Vec::new()))), row)
}

/// A row's handle kept in a cell leaked to live for ever, whose reference is `Copy` and so passes as props; its type
/// is left to inference, so the check reads no handle type.
#[cfg(feature = "mistake-leaked-cell")]
pub fn leaked_cell(model: ModelValues, rows: crate::graph::Derived<crate::library::ShownRows>) -> Piece<Action> {
    fn row<C: KeepRows>(note: i64, data: Reactive<RowData>, (marked_note, kept): (Reactive<Option<i64>>, C)) -> Piece<Action> {
        kept.keep(data);
        sidebar::note_row(note, data, marked_note)
    }
    trait KeepRows: Copy + 'static {
        fn keep(self, data: Reactive<RowData>);
    }
    impl KeepRows for &'static std::cell::RefCell<Vec<Reactive<RowData>>> {
        fn keep(self, data: Reactive<RowData>) {
            self.borrow_mut().push(data);
        }
    }
    let kept = Box::leak(Box::new(std::cell::RefCell::new(Vec::new())));
    list(ROW_HEIGHT, rows, (model.marked_note, &*kept), row)
}

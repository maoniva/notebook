//! PROTOTYPE, shape B (issue 309): handles that borrow from their component's scope, as Sycamore 0.8's did, on one
//! slice of the screen: a row with a hover fill, a press that sends an action, and the list that owns rows by key.
//! No tracking graph: a derived value works itself out again on each read. The point is what the compiler allows.
//!
//! `cargo run -p prototype-function-components-sidebar --bin prototype-lifetimes` runs the slice. The features
//! `b-row-handle-up`, `b-handle-in-action`, `b-handle-to-thread` and `b-value-in-handler` each plant a mistake.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::marker::PhantomData;

// --- Scopes and handles: the only `unsafe` is here and in the list -------------------------------------------------

trait Erased {}
impl<T> Erased for T {}

/// The values a component made while it was set up, dropped together with it.
pub struct Scope<'s> {
    name: String,
    values: RefCell<Vec<Box<dyn Erased + 's>>>,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        println!("    scope `{}` dropped with {} values", self.name, self.values.borrow().len());
    }
}

/// What set-up is given: the scope whose values live for `'s`, inside a parent that lives for `'p`. The phantom
/// tells the compiler that `'p` outlives `'s`, so a row may use its parent's handles but not the other way round.
/// Set-up is given it by reference, for a lifetime shorter than `'s`, so no closure kept in a piece can hold it.
pub struct SetUp<'s, 'p> {
    scope: &'s Scope<'s>,
    _parent: PhantomData<&'s &'p ()>,
}

impl<'s> SetUp<'s, '_> {
    pub fn reactive<T: 's>(&self, value: T) -> &'s Reactive<T> {
        self.keep(Reactive { value: RefCell::new(value), _not_send: PhantomData })
    }

    pub fn derived<T: 's>(&self, compute: impl Fn() -> T + 's) -> &'s Derived<'s, T> {
        self.keep(Derived { compute: Box::new(compute) })
    }

    fn keep<V: 's>(&self, value: V) -> &'s V {
        let boxed = Box::new(value);
        let place: *const V = &raw const *boxed;
        self.scope.values.borrow_mut().push(boxed);
        // SAFETY: the box's heap address does not move when the box moves into the scope's list, and the scope
        // drops its values only when it is itself dropped, at the end of `'s`.
        unsafe { &*place }
    }
}

/// A value written by its one writer. A `&'s Reactive<T>` is the handle: `Copy`, and not `Send` (it is `Cell`-like).
pub struct Reactive<T> {
    value: RefCell<T>,
    _not_send: PhantomData<*const ()>,
}

impl<T: Clone> Reactive<T> {
    pub fn get(&self) -> T {
        self.value.borrow().clone()
    }
    pub fn set(&self, value: T) {
        *self.value.borrow_mut() = value;
    }
}

pub struct Derived<'s, T> {
    compute: Box<dyn Fn() -> T + 's>,
}

impl<T> Derived<'_, T> {
    pub fn get(&self) -> T {
        (self.compute)()
    }
}

// --- Pieces ----------------------------------------------------------------------------------------------------

pub struct DrawContext<'a> {
    pub hovered: bool,
    pub items: &'a mut Vec<String>,
}

pub struct Piece<'s, A> {
    name: &'static str,
    looks: Vec<Box<dyn Fn(&mut DrawContext<'_>) + 's>>,
    press: Option<Box<dyn Fn() -> A + 's>>,
    children: Vec<Self>,
    hovered: Cell<bool>,
}

pub fn column<'s, A>(children: Vec<Piece<'s, A>>) -> Piece<'s, A> {
    Piece { name: "column", looks: Vec::new(), press: None, children, hovered: Cell::new(false) }
}

pub fn text<'s, A>(shown: impl Fn() -> String + 's) -> Piece<'s, A> {
    let mut piece = column(Vec::new());
    piece.name = "text";
    piece.looks.push(Box::new(move |cx| cx.items.push(shown())));
    piece
}

impl<'s, A: Clone + 's> Piece<'s, A> {
    #[must_use]
    pub fn fill_from<T: 's>(mut self, source: &'s Derived<'s, T>, fill: fn(&T, bool) -> Option<&'static str>) -> Self {
        self.looks.push(Box::new(move |cx| {
            if let Some(colour) = fill(&source.get(), cx.hovered) {
                cx.items.push(format!("fill {colour}"));
            }
        }));
        self
    }

    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(Box::new(move || action.clone()));
        self
    }

    #[must_use]
    pub fn on_press_with(mut self, action: impl Fn() -> A + 's) -> Self {
        self.press = Some(Box::new(action));
        self
    }

    fn draw(&self, items: &mut Vec<String>) {
        let mut cx = DrawContext { hovered: self.hovered.get(), items };
        for look in &self.looks {
            look(&mut cx);
        }
        for child in &self.children {
            child.draw(items);
        }
    }
}

// --- The list that owns rows by key ----------------------------------------------------------------------------

/// How a row is set up: for every lifetime `'r` of the row's scope inside the list's `'s`.
pub type RowSetUp<'s, K, R, P, A> = for<'r, 'c> fn(&'c SetUp<'r, 's>, K, &'r Reactive<R>, P) -> Piece<'r, A>;

struct Row<'s, A, R> {
    piece: Piece<'s, A>,
    data: &'s Reactive<R>,
    scope: *mut Scope<'s>,
}

impl<A, R> Drop for Row<'_, A, R> {
    fn drop(&mut self) {
        self.piece.looks.clear();
        self.piece.press = None;
        self.piece.children.clear();
        // SAFETY: the scope was made by `Box::into_raw` for this row alone, and the row's piece, the only thing that
        // may hold the scope's handles, was emptied above.
        drop(unsafe { Box::from_raw(self.scope) });
    }
}

pub struct List<'s, K, R, P, A> {
    rows: RefCell<BTreeMap<K, Row<'s, A, R>>>,
    props: P,
    set_up_row: RowSetUp<'s, K, R, P, A>,
}

impl<'s, K: Ord + Copy + std::fmt::Debug, R: Clone + 's, P: Copy + 's, A: Clone + 's> List<'s, K, R, P, A> {
    pub const fn new(props: P, set_up_row: RowSetUp<'s, K, R, P, A>) -> Self {
        Self { rows: RefCell::new(BTreeMap::new()), props, set_up_row }
    }

    /// Shows exactly these rows: keeps those still shown, writes their data, makes the new ones, drops the rest.
    pub fn show(&self, shown: &[(K, R)]) {
        let mut rows = self.rows.borrow_mut();
        let mut kept = BTreeMap::new();
        for (key, data) in shown {
            let row = rows.remove(key).unwrap_or_else(|| {
                let scope = Box::into_raw(Box::new(Scope { name: format!("row {key:?}"), values: RefCell::new(Vec::new()) }));
                // SAFETY: the scope lives until the row is dropped, which empties the piece before freeing it.
                let set_up = SetUp { scope: unsafe { &*scope }, _parent: PhantomData };
                let data = set_up.reactive(data.clone());
                let piece = (self.set_up_row)(&set_up, *key, data, self.props);
                Row { piece, data, scope }
            });
            row.data.set(data.clone());
            kept.insert(*key, row);
        }
        *rows = kept;
    }

    pub fn draw(&self) -> Vec<String> {
        let mut items = Vec::new();
        for row in self.rows.borrow().values() {
            row.piece.draw(&mut items);
        }
        items
    }

    pub fn hover(&self, key: K) {
        for (row_key, row) in self.rows.borrow().iter() {
            row.piece.hovered.set(*row_key == key);
        }
    }

    pub fn press(&self, key: K) -> Option<A> {
        self.rows.borrow().get(&key).and_then(|row| row.piece.press.as_ref().map(|press| press()))
    }
}

// --- The screen ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Mark(i64),
}

#[derive(Clone, Debug)]
pub struct RowData {
    title: String,
}

fn note_row<'r, 's>(set_up: &SetUp<'r, 's>, note: i64, data: &'r Reactive<RowData>, marked_note: &'s Reactive<Option<i64>>) -> Piece<'r, Action> {
    let marked = set_up.derived(move || marked_note.get() == Some(note));
    column(vec![text(move || data.get().title)]).fill_from(marked, row_fill).on_press(Action::Mark(note))
}

fn row_fill(marked: &bool, hovered: bool) -> Option<&'static str> {
    if *marked {
        Some("marked")
    } else if hovered {
        Some("hovered")
    } else {
        None
    }
}

fn note_list<'s>(set_up: &SetUp<'s, 's>) -> (&'s Reactive<Option<i64>>, List<'s, i64, RowData, &'s Reactive<Option<i64>>, Action>) {
    let marked_note = set_up.reactive(None);
    (marked_note, List::new(marked_note, note_row))
}

fn rows(range: std::ops::Range<i64>) -> Vec<(i64, RowData)> {
    range.map(|note| (note, RowData { title: format!("note {note}") })).collect()
}

fn main() {
    let root: &'static Scope<'static> = Box::leak(Box::new(Scope { name: "root".into(), values: RefCell::new(Vec::new()) }));
    let set_up = SetUp { scope: root, _parent: PhantomData };
    let (marked_note, list) = note_list(&set_up);
    list.show(&rows(0..4));
    list.hover(1);
    println!("drawn: {:?}", list.draw());
    let action = list.press(2);
    println!("pressed row 2: {action:?}");
    if let Some(Action::Mark(note)) = action {
        marked_note.set(Some(note));
    }
    println!("drawn: {:?}", list.draw());
    println!("scrolled: rows 0 and 1 leave the view");
    list.show(&rows(2..6));
    println!("drawn: {:?}", list.draw());
    mistakes::plant(&set_up);
}

mod mistakes {
    #[allow(unused_imports, reason = "each mistake uses some of these")]
    use super::{Action, List, Piece, Reactive, RowData, SetUp, column, note_row, text};

    #[allow(unused_variables, reason = "with no mistake planted nothing is done")]
    pub fn plant(set_up: &SetUp<'static, 'static>) {
        #[cfg(feature = "b-row-handle-up")]
        {
            let first_row: &Reactive<Option<&Reactive<RowData>>> = set_up.reactive(None);
            fn keeping<'r, 's>(set_up: &SetUp<'r, 's>, note: i64, data: &'r Reactive<RowData>, first_row: &'s Reactive<Option<&'s Reactive<RowData>>>) -> Piece<'r, Action> {
                first_row.set(Some(data));
                column(vec![text(move || data.get().title)])
            }
            let list = List::new(first_row, keeping);
            list.show(&[]);
        }
        #[cfg(feature = "b-handle-to-thread")]
        {
            let value: &Reactive<i64> = set_up.reactive(1);
            std::thread::spawn(move || value.get());
        }
        #[cfg(feature = "b-handle-in-action")]
        {
            fn needs_send_static<A: Send + 'static>(_: A) {}
            let data: &Reactive<RowData> = set_up.reactive(RowData { title: String::new() });
            #[derive(Clone)]
            enum Holding<'r> {
                Open(&'r Reactive<RowData>),
            }
            needs_send_static(Holding::Open(data));
        }
        #[cfg(feature = "b-value-in-handler")]
        {
            fn making<'r, 's>(set_up: &SetUp<'r, 's>, note: i64, data: &'r Reactive<RowData>, _: ()) -> Piece<'r, Action> {
                column(vec![text(move || data.get().title)]).on_press_with(move || {
                    let _made_on_press = set_up.reactive(0);
                    Action::Mark(note)
                })
            }
            let list = List::new((), making);
            list.show(&[]);
        }
    }
}

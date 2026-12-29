use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use geometry::Point;
use host_contract::{HostTime, ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::{
    Derived, GatheredReads, Reactive, Readable, ValueData, derived_for_kit, scope,
};

use crate::eased::{Ease, Eased};
use crate::easing::Easing;
use crate::theme::{ControlSizes, Theme};
use crate::view_tree::property::Property;
use crate::view_tree::row_swipe::{RowSwipe, RowSwiping, draw_swipe_picture};
use crate::view_tree::scrolled::{ScrollViewOptions, scroll_view};
use crate::view_tree::sent::Sent;
use crate::view_tree::style::Style;
use crate::view_tree::view::View;

/// How each row of a list is set up and what a press on it sends.
///
/// Each row is set up by the plain function `set_up`, given its key, a reactive value of its data that the list writes,
/// and the list's `props`, in a scope of its own named after the list and the key, dropped when the row leaves the
/// view.
#[derive(Clone, Copy, Debug)]
pub struct ListRows<A, D, P> {
    /// The key of a row's data, the same for as long as the row means the same thing, never 0, which is the list's
    /// own part, and no other row's. A list whose rows in view break either panics naming the list and the key.
    pub key_of: fn(&D) -> u64,
    /// What every row is given besides its key and its data.
    pub props: P,
    /// Sets up one row.
    pub set_up: fn(u64, Reactive<D>, P) -> View<A>,
    /// The action a press on a row sends, or Return or Space while the keys are on it, unless a view inside the row
    /// takes the press.
    pub on_press: Option<fn(u64) -> A>,
    /// The action a secondary press on a row sends, given where it was in the app area, as a row's menu asks.
    pub on_menu: Option<fn(u64, Point) -> A>,
}

/// Where the scroller of a list is named, the room it keeps clear above its first row and below its last, and the
/// sizes its rows are laid out at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListLook {
    /// The name of the host's scroller the list scrolls on.
    pub scroller: ScrollerName,
    /// The room kept clear above the first row.
    pub room_above: f32,
    /// The room kept clear below the last row.
    pub room_below: f32,
    /// The sizes of the app's theme, whose row height, row gap and side inset the rows are laid out at.
    pub sizes: ControlSizes,
}

/// A row the app asks a list to reveal: a change of the value scrolls the row whole into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowReveal {
    /// The key of the row.
    pub key: u64,
    /// How many times the app has asked, so that asking for the same row again is a change.
    pub asked: u32,
    /// How the list goes there.
    pub pace: RevealPace,
}

/// How a list scrolls to a row it reveals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealPace {
    /// Over a short ease.
    Eased,
    /// In the next frame.
    AtOnce,
}

/// A row the app glides into its place, as a row just added: from one row's pitch below its place it rises into it
/// over the theme's reveal time, easing out as a cubic, from `started`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowGlide {
    /// The key of the row.
    pub key: u64,
    /// When it started.
    pub started: HostTime,
}

impl RowGlide {
    const fn share_of_pitch_below(self) -> Eased {
        let ease = Ease {
            millis: Theme::LIGHT.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        Eased::start(1.0, 0.0, self.started, ease)
    }
}

/// The sizes of a list's rows, from the theme, and the room the list keeps clear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListSizes {
    pub row_height: f32,
    pub row_gap: f32,
    pub side_inset: f32,
    pub room_above: f32,
    pub room_below: f32,
}

impl ListSizes {
    fn of(look: &ListLook) -> Self {
        Self {
            row_height: f32::from(look.sizes.list_row_height),
            row_gap: f32::from(look.sizes.list_row_gap),
            side_inset: f32::from(look.sizes.list_side_inset),
            room_above: look.room_above,
            room_below: look.room_below,
        }
    }

    pub fn row_pitch(self) -> f32 {
        self.row_height + self.row_gap
    }

    pub fn row_top(self, index: usize) -> f64 {
        rows_as_f64(index).mul_add(f64::from(self.row_pitch()), f64::from(self.room_above))
    }

    pub fn content_length(self, count: usize) -> f64 {
        let gaps = rows_as_f64(count.saturating_sub(1));
        gaps.mul_add(
            f64::from(self.row_gap),
            rows_as_f64(count).mul_add(f64::from(self.row_height), f64::from(self.room_above)),
        ) + f64::from(self.room_below)
    }
}

/// The room a list keeps clear above its first row and below its last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListRooms {
    /// The room above the first row.
    pub above: f32,
    /// The room below the last row.
    pub below: f32,
}

/// A list's sizes as its look gave them, the property its rooms follow, if any, and the property that gives the row
/// it glides, if any.
pub struct ListSizing {
    look: ListSizes,
    rooms: RefCell<Option<Box<dyn Fn() -> ListRooms>>>,
    glided: Cell<Option<Derived<Option<RowGlide>>>>,
}

impl ListSizing {
    fn glide(&self) -> Option<RowGlide> {
        self.glided.get().and_then(|glided| glided.get())
    }

    pub fn gather_reads(&self, reads: &mut GatheredReads) {
        if let Some(glided) = self.glided.get() {
            reads.gather(glided);
        }
    }

    /// How far below its place the row of `key` lies at `time`, as it glides in.
    pub fn glide_below(&self, key: u64, time: HostTime) -> f64 {
        self.glide()
            .filter(|glide| glide.key == key)
            .map_or(0.0, |glide| {
                glide.share_of_pitch_below().value(time) * f64::from(self.sizes().row_pitch())
            })
    }

    /// Whether a row still glides at `time`.
    pub fn glides_at(&self, time: HostTime) -> bool {
        self.glide()
            .is_some_and(|glide| !glide.share_of_pitch_below().is_still(time))
    }

    pub fn sizes(&self) -> ListSizes {
        self.rooms.borrow().as_ref().map_or(self.look, |rooms| {
            let rooms = rooms();
            ListSizes {
                room_above: rooms.above,
                room_below: rooms.below,
                ..self.look
            }
        })
    }
}

fn rows_as_f64(rows: usize) -> f64 {
    f64::from(u32::try_from(rows).unwrap_or(u32::MAX))
}

/// A list's rows as the kit reads them, whatever the type of their data and props.
pub trait RowSource<A> {
    /// The list's name, which its rows' views and scopes are named after.
    fn list_name(&self) -> &'static str;
    /// How many rows it has, a tracked read.
    fn count(&self) -> usize;
    /// The key of the row at `index`.
    fn key_at(&self, index: usize) -> u64;
    /// Where the row of `key` is among the rows.
    fn index_of(&self, key: u64) -> Option<usize>;
    /// Sets up the row at `index` in a scope of its own, which the view returned owns.
    fn set_up_row(&self, index: usize) -> View<A>;
    /// Writes the data of the row at `index`, whose key is `key`, into its reactive value.
    fn write_row_data(&self, index: usize, key: u64);
    /// Lets go of the reactive value of the row of `key`, which left the view.
    fn forget_row(&self, key: u64);
    /// The action a press on the row of `key` sends.
    fn press(&self, key: u64) -> Option<Sent<A>>;
    /// The action a secondary press on the row of `key` at `at` sends.
    fn menu(&self, key: u64, at: Point) -> Option<Sent<A>>;
}

pub(super) struct KeyedRows<A, D, P, S> {
    pub(super) name: &'static str,
    pub(super) rows: S,
    pub(super) row: ListRows<A, D, P>,
    pub(super) data: RefCell<HashMap<u64, Reactive<D>>>,
}

impl<A, D, P, S> RowSource<A> for KeyedRows<A, D, P, S>
where
    A: 'static,
    D: Clone + PartialEq + ValueData + 'static,
    P: Copy + 'static,
    S: Property<Vec<D>>,
{
    fn list_name(&self) -> &'static str {
        self.name
    }

    fn count(&self) -> usize {
        self.rows.read_with(Vec::len)
    }

    fn key_at(&self, index: usize) -> u64 {
        self.rows.read_with(|rows| (self.row.key_of)(&rows[index]))
    }

    fn index_of(&self, key: u64) -> Option<usize> {
        self.rows
            .read_with(|rows| rows.iter().position(|row| (self.row.key_of)(row) == key))
    }

    fn set_up_row(&self, index: usize) -> View<A> {
        let row_data = self.rows.read_with(|rows| rows[index].clone());
        let key = (self.row.key_of)(&row_data);
        let (mut view, owner) = scope(format!("{} row {key}", self.name), || {
            let data = Reactive::new("row data", row_data);
            self.data.borrow_mut().insert(key, data);
            (self.row.set_up)(key, data, self.row.props)
        });
        view.scope_owners.push(owner);
        view
    }

    fn write_row_data(&self, index: usize, key: u64) {
        let data = self.data.borrow().get(&key).copied();
        if let Some(data) = data {
            data.set(self.rows.read_with(|rows| rows[index].clone()));
        }
    }

    fn forget_row(&self, key: u64) {
        self.data.borrow_mut().remove(&key);
    }

    fn press(&self, key: u64) -> Option<Sent<A>> {
        self.row.on_press.map(|press| Sent::Action(press(key)))
    }

    fn menu(&self, key: u64, at: Point) -> Option<Sent<A>> {
        self.row.on_menu.map(|menu| Sent::Action(menu(key, at)))
    }
}

/// What the kit keeps of a list for the view that places its rows.
pub struct RowsParts<A> {
    pub source: Rc<dyn RowSource<A>>,
    pub sizes: Rc<ListSizing>,
    pub swiping: Rc<RowSwiping>,
}

/// A list's swipe of a row, and whether its rows can be swiped now.
pub struct RowSwipeParts<A> {
    pub action: Rc<dyn Fn(u64) -> Sent<A>>,
    pub swipes: Box<dyn Fn() -> bool>,
}

/// What the kit keeps of a list for its scroll view: its rows, their sizes, and the app's marked and revealed rows.
pub struct ListParts<A> {
    pub source: Rc<dyn RowSource<A>>,
    pub sizes: Rc<ListSizing>,
    pub marked: Option<Box<dyn Fn() -> Option<u64>>>,
    pub revealed: Option<Box<dyn Fn() -> Option<RowReveal>>>,
    pub swiping: Rc<RowSwiping>,
    pub swipe: Option<RowSwipeParts<A>>,
    pub drag_begun: Option<Box<dyn Fn() -> Sent<A>>>,
}

/// A list of rows of one height, by key, in a scroll view, of which only the rows in view are set up.
///
/// It keeps a row while any part of it shows, lays each row out by its style at the list's width less its sides and at
/// the theme's row height, and moves rows by its content layer's offset without drawing them again. A row's view is
/// named after the list and its key, and is described, through [`View::describe`] in its set-up, as a part of the list
/// with its place among all the rows. While the list has the keyboard's focus, the arrow keys, Home, End, Page Up and
/// Page Down move a row of its own, scrolled whole into view at once and ringed, and Return or Space presses it.
#[must_use]
pub fn list<A, D, P>(
    name: &'static str,
    rows: impl Property<Vec<D>>,
    row: ListRows<A, D, P>,
    look: ListLook,
) -> View<A>
where
    A: 'static,
    D: Clone + PartialEq + ValueData + 'static,
    P: Copy + 'static,
{
    let source: Rc<dyn RowSource<A>> = Rc::new(KeyedRows {
        name,
        rows,
        row,
        data: RefCell::new(HashMap::new()),
    });
    let sizes = ListSizes::of(&look);
    let sizing = Rc::new(ListSizing {
        look: sizes,
        rooms: RefCell::new(None),
        glided: Cell::new(None),
    });
    let swiping = Rc::new(RowSwiping::new());
    let mut content = View::new("placed rows", Style::COLUMN, Vec::new())
        .draw_from(swiping.shown(), draw_swipe_picture);
    content.rows = Some(RowsParts {
        source: Rc::clone(&source),
        sizes: Rc::clone(&sizing),
        swiping: Rc::clone(&swiping),
    });
    let options = ScrollViewOptions {
        scroller: look.scroller,
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length: sizes.row_pitch(),
    };
    let mut view = scroll_view(options, content).named(name);
    view.list = Some(ListParts {
        source,
        sizes: sizing,
        marked: None,
        revealed: None,
        swiping,
        swipe: None,
        drag_begun: None,
    });
    view
}

impl<A: 'static> View<A> {
    /// The list's row of the key a property gives marked, or none: described as marked, and where its keys start.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn marked_row(mut self, marked: impl Property<Option<u64>>) -> Self {
        self.list.as_mut().expect("only a list marks a row").marked =
            Some(Box::new(move || marked.read_with(|marked| *marked)));
        self
    }

    /// The list keeps the room a property gives clear above its first row and below its last, in place of its look's,
    /// as the room under a phone's on-screen keyboard changes.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn rooms_from(self, rooms: impl Property<ListRooms>) -> Self {
        *self
            .list
            .as_ref()
            .expect("only a list keeps rooms")
            .sizes
            .rooms
            .borrow_mut() = Some(Box::new(move || rooms.read_with(|rooms| *rooms)));
        self
    }

    /// The list with `heading`, which scrolls with the rows and is described before them, such as a title.
    ///
    /// Its own style places it in the content that scrolls, where it takes no room: in the room above the first row.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn headed_by(mut self, heading: Self) -> Self {
        self.children
            .first_mut()
            .filter(|_| self.list.is_some())
            .expect("only a list has a heading")
            .children
            .push(heading.described_before_siblings());
        self
    }

    /// The person beginning to drag the list's content, with a finger or on a trackpad, sends `action`, once for each
    /// drag and after the content has moved, whoever does the scrolling, the host or the kit. Momentum, a wheel that
    /// clicks and the app's own moves send nothing.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn on_drag_begun(mut self, action: A) -> Self
    where
        A: Clone,
    {
        self.list
            .as_mut()
            .expect("only a list tells of a drag of its content")
            .drag_begun = Some(Box::new(move || Sent::Action(action.clone())));
        self
    }

    /// The list glides the row a property gives into its place, as [`RowGlide`] says.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn glided_row(self, glided: impl Property<Option<RowGlide>>) -> Self {
        self.list
            .as_ref()
            .expect("only a list glides a row")
            .sizes
            .glided
            .set(Some(derived_for_kit("glided row", move || {
                glided.read_with(|glided| *glided)
            })));
        self
    }

    /// The list scrolls the row a property asks for whole into view, as little as it must, over a short ease, each
    /// time the value changes. A scroll by the person ends a reveal where it is.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn revealed_row(mut self, revealed: impl Property<Option<RowReveal>>) -> Self {
        self.list
            .as_mut()
            .expect("only a list reveals a row")
            .revealed = Some(Box::new(move || revealed.read_with(|revealed| *revealed)));
        self
    }

    /// The list opens at the offset in the value of [`View::offset_kept_in`], so that a list that is set up anew each
    /// time it shows goes on where it was left. When that leaves its marked row not wholly in view, it opens with
    /// that row in the middle instead, in its first frame and with no scroll.
    ///
    /// # Panics
    ///
    /// On a view that is not a list, or whose offset is not kept in a value.
    #[must_use]
    pub fn opens_where_left(mut self) -> Self {
        let scroller = self
            .scroller
            .as_mut()
            .filter(|scroller| self.list.is_some() && scroller.kept_in.is_some())
            .expect("only a list whose offset is kept in a value opens where it was left");
        scroller.opens_where_left = true;
        self
    }

    /// A finger's swipe to the right on a row, while a property says the rows can be swiped, uncovers `swipe`'s
    /// picture, and letting go past its threshold sends its action. The row follows the finger once it has gone 12 to
    /// the right, further sideways than up or down; once it has moved 36 the picture shows in the middle of the room it
    /// uncovers, and past 92 the picture turns destructive, a haptic says that letting go now acts, and the row follows
    /// only 0.35 of the finger's further distance. Either way the row springs back on the theme's row return spring.
    ///
    /// # Panics
    ///
    /// On a view that is not a list.
    #[must_use]
    pub fn row_swipe(mut self, swipe: RowSwipe<A>, swipes: impl Property<bool>) -> Self {
        let RowSwipe {
            label,
            picture,
            action,
        } = swipe;
        let list = self.list.as_mut().expect("only a list's rows are swiped");
        list.swiping.set_look(label, picture);
        list.swipe = Some(RowSwipeParts {
            action: Rc::new(move |key| Sent::Action(action(key))),
            swipes: Box::new(move || swipes.read_with(|swipes| *swipes)),
        });
        self
    }

    /// The view shown, described and pressed only while the pointer is over the list's row it is in, as a row's
    /// action that shows on hover. It keeps its room either way.
    #[must_use]
    pub const fn shown_while_row_hovered(mut self) -> Self {
        self.shown_while_row_hovered = true;
        self
    }
}

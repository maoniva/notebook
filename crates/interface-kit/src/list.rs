use std::collections::BTreeMap;
use std::ops::Range;

use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerKind,
    PointerPhase, ScrollAxis, ScrollBar, ScrollerMove, ScrollerName,
};
use text_layout::{Fonts, ParagraphLayout};

use crate::{ControlId, Ease, Eased, Easing, ScrollPlace, ScrollView, Theme};

mod describing;
pub mod drawing;
mod gliding;
mod keys;
mod row_actions;
mod row_lines;

pub use row_actions::{RowAction, RowActionShows};
pub use row_lines::{cut_to_width, width_of};

/// Where a list lies, how many rows it has, and the room it keeps clear above its first row and below its last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListPlace {
    /// Where it is laid out in the app area, at its whole width.
    pub region: Rect,
    /// The part of the app area where it shows now, such as the part of a sidebar that is open.
    pub shown: Rect,
    /// How many rows it has, built or not.
    pub row_count: usize,
    /// The room kept clear above its first row.
    pub room_above: f32,
    /// The room kept clear below its last row.
    pub room_below: f32,
}

/// One row its user gives a list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    /// The part of the row's [`ControlId`], the same for as long as the row means the same thing, and never 0, which
    /// is the list's own.
    pub key: u64,
    /// Its first line, which is its label.
    pub first_line: String,
    /// Its second line, drawn below the first in the secondary ink.
    pub second_line: Option<String>,
    /// The buttons at its trailing end, in order from its leading side. Its lines give up their room to them.
    pub actions: Vec<RowAction>,
}

/// What an event a list took did, beside scrolling it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListActivation {
    /// The row was pressed and released, or Return or Space was pressed on it.
    Row(usize),
    /// One of the row's actions, by its place among the row's actions, was pressed and released.
    Action {
        /// The row.
        row: usize,
        /// Which of its actions.
        action: usize,
    },
    /// A secondary press on the row asks for its menu at a point of the app area. The list opens none itself.
    MenuWanted {
        /// The row.
        row: usize,
        /// Where the press was.
        at: Point,
    },
}

/// What a list did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListResponse {
    /// The event was the list's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// What the event activated.
    pub activated: Option<ListActivation>,
}

#[derive(Clone, Debug, PartialEq)]
struct BuiltRow {
    row: ListRow,
    line_width: u16,
    first_line: ParagraphLayout,
    first_line_marked: ParagraphLayout,
    second_line: Option<ParagraphLayout>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeldRow {
    row: usize,
    action: Option<usize>,
    pointer_over: bool,
}

/// Rows of one height in a column that scrolls, of which only the rows on screen are built.
///
/// Its user places it with how many rows it has, gives it the rows it asks for, marks one, and turns what a press or
/// a key activates into an action. It scrolls on the kit's [`ScrollView`], reveals a row over a short ease, and,
/// while its user says it has the keyboard's focus, moves a row of its own with the arrow keys, Home, End, Page Up and
/// Page Down.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    id: ControlId,
    label: String,
    theme: Theme,
    scroll: ScrollView,
    place: Option<ListPlace>,
    built: BTreeMap<usize, BuiltRow>,
    marked: Option<usize>,
    focused: bool,
    keys_on: Option<usize>,
    hovered: Option<usize>,
    hovered_action: Option<(usize, usize)>,
    held: Option<HeldRow>,
    reveal: Option<Eased>,
    glide: Option<gliding::Glide>,
}

impl List {
    /// A list labelled `label`, scrolling on the scroller named `scroller`, with no rows until it is placed.
    #[must_use]
    pub fn new(id: ControlId, label: &str, scroller: ScrollerName, theme: Theme) -> Self {
        Self {
            id,
            label: label.to_owned(),
            theme,
            scroll: ScrollView::new(scroller, ScrollAxis::Vertical, ScrollBar::Shown),
            place: None,
            built: BTreeMap::new(),
            marked: None,
            focused: false,
            keys_on: None,
            hovered: None,
            hovered_action: None,
            held: None,
            reveal: None,
            glide: None,
        }
    }

    /// Puts it where `place` says with the rows it has. Built rows that no longer show, or whose width changed, are
    /// let go of, to be given again.
    pub fn place(&mut self, place: ListPlace) {
        let width_changed = self.place.is_some_and(|before| {
            before
                .region
                .size
                .width
                .total_cmp(&place.region.size.width)
                .is_ne()
        });
        self.place = Some(place);
        if width_changed {
            self.built.clear();
        }
        let content_length = self.content_length();
        let line_length = f32::from(self.row_pitch());
        match place.shown.overlap(place.region) {
            Some(region) => self.scroll.place(ScrollPlace {
                region,
                content_length,
                line_length,
            }),
            None => self.scroll.hide(),
        }
        self.keep_rows_wanted();
        self.marked = self.marked.filter(|&row| row < place.row_count);
        self.keys_on = self.keys_on.filter(|&row| row < place.row_count);
    }

    /// It stops showing and taking input, and its scroller is removed, until it is placed again.
    pub fn hide(&mut self) {
        self.place = None;
        self.scroll.hide();
        self.built.clear();
        self.reveal = None;
        self.held = None;
        self.hovered = None;
        self.hovered_action = None;
    }

    /// How many rows it has, built or not.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.place.map_or(0, |place| place.row_count)
    }

    /// The rows that show now, any part of each: the ones its user gives with [`Self::set_rows`] before drawing.
    #[must_use]
    pub fn rows_wanted(&self) -> Range<usize> {
        let Some(place) = self.place else {
            return 0..0;
        };
        let pitch = f64::from(self.row_pitch());
        let height = f64::from(self.theme.sizes.list_row_height);
        let top = self.scroll.offset() - f64::from(place.room_above);
        let bottom = top + f64::from(place.region.size.height);
        let first = ((top - height) / pitch).floor() + 1.0;
        let end = (bottom / pitch).ceil();
        let count = place.row_count;
        rows_from(first).min(count)..rows_from(end).min(count)
    }

    /// Takes the rows from `first` on, laying out the lines of each that is new or changed, cut to the room it has.
    pub fn set_rows(&mut self, first: usize, rows: Vec<ListRow>, fonts: &mut Fonts) {
        let wanted = self.rows_wanted();
        let line_width = self.line_width();
        for (index, row) in (first..).zip(rows) {
            if !wanted.contains(&index) {
                continue;
            }
            let same = self
                .built
                .get(&index)
                .is_some_and(|built| built.row == row && built.line_width == line_width);
            if !same {
                let room_for_lines = line_width.saturating_sub(self.actions_room(&row)).max(1);
                let mut built = row_lines::build_row(row, room_for_lines, fonts, &self.theme);
                built.line_width = line_width;
                self.built.insert(index, built);
            }
        }
    }

    /// Marks `row`, or none. A press marks nothing by itself: marking is its user's.
    pub fn mark(&mut self, row: Option<usize>) -> bool {
        let row = row.filter(|&row| row < self.row_count());
        std::mem::replace(&mut self.marked, row) != row
    }

    /// The row marked, if any.
    #[must_use]
    pub const fn marked(&self) -> Option<usize> {
        self.marked
    }

    /// Says whether it has the keyboard's focus, which its user decides: only then does it take keys.
    pub const fn set_focused(&mut self, focused: bool) -> bool {
        if !focused {
            self.keys_on = None;
        }
        std::mem::replace(&mut self.focused, focused) != focused
    }

    /// Scrolls so that `row` shows whole between the room kept clear, as little as it must, over
    /// [`Theme::list_reveal_millis`]. A row that already shows whole moves nothing.
    pub fn reveal(&mut self, row: usize, time: HostTime) {
        let Some(target) = self.offset_revealing(row) else {
            return;
        };
        let from = self
            .reveal
            .map_or_else(|| self.scroll.offset(), |reveal| reveal.value(time));
        let ease = Ease {
            millis: self.theme.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        self.reveal = Some(Eased::start(from, target, time, ease));
    }

    /// Scrolls so that `row` shows whole between the room kept clear, as little as it must, at once.
    pub fn reveal_at_once(&mut self, row: usize) {
        self.reveal = None;
        if let Some(offset) = self.offset_revealing(row) {
            self.scroll.move_to(offset, ScrollerMove::Jump);
            self.keep_rows_wanted();
        }
    }

    /// Whether a reveal is under way.
    #[must_use]
    pub const fn is_revealing(&self) -> bool {
        self.reveal.is_some()
    }

    /// How far its content is scrolled from its start.
    #[must_use]
    pub const fn offset(&self) -> f64 {
        self.scroll.offset()
    }

    /// Takes the events that are its own: the host's state and its scroller's moves, scrolling input over it on a
    /// host that makes its own momentum, a press and release on a row, the mouse over a row, and, while it has the
    /// keyboard's focus, the keys that move among its rows.
    pub fn handle_event(&mut self, event: &HostEvent) -> ListResponse {
        let looks = self.looks();
        let scrolled = self.scroll.handle_event(event);
        let mut response = ListResponse {
            taken: scrolled.taken,
            ..ListResponse::default()
        };
        let by_the_person = matches!(
            event.kind,
            HostEventKind::ScrollerMoved { .. } | HostEventKind::Scroll(_)
        );
        if scrolled.moved || (scrolled.taken && by_the_person) {
            self.reveal = None;
            response.redraw = true;
        }
        match &event.kind {
            HostEventKind::Pointer(pointer) if !scrolled.moved => {
                if let Some(activated) = self.take_pointer(pointer, &mut response.taken) {
                    response.activated = Some(activated);
                }
            }
            HostEventKind::Pointer(_) => self.held = None,
            HostEventKind::Key(key) if self.focused => {
                let (taken, activated) = self.take_key(key);
                response.taken |= taken;
                response.activated = activated;
            }
            _ => {}
        }
        if scrolled.moved {
            self.keep_rows_wanted();
        }
        response.redraw |= self.looks() != looks;
        response
    }

    /// Moves what moves with time on to `time`, the time of the frame about to be drawn: a reveal, and the scroll
    /// view's own momentum.
    pub fn advance(&mut self, time: HostTime) {
        self.scroll.advance(time);
        if let Some(reveal) = self.reveal {
            self.scroll.move_to(reveal.value(time), ScrollerMove::Jump);
            if reveal.is_still(time) {
                self.reveal = None;
            }
        }
        self.advance_glide(time);
        self.keep_rows_wanted();
    }

    /// Whether nothing of its own moves at `time`.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        self.reveal.is_none_or(|reveal| reveal.is_still(time)) && self.glide_is_still(time)
    }

    /// When its scroll view's own momentum next wants a wake.
    #[must_use]
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.scroll.wake_at()
    }

    /// What it asks of the host: its scroller, and a frame while it reveals a row.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if self.reveal.is_some() || self.glide.is_some() {
            requests.push(HostRequest::Frame);
        }
        self.scroll.drain_requests(requests);
    }

    /// Whether `point` lies where it shows.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.visible()
            .is_some_and(|visible| visible.contains(point))
    }

    fn take_pointer(&mut self, pointer: &PointerEvent, taken: &mut bool) -> Option<ListActivation> {
        let over = self.row_at(pointer.position);
        let mouse = pointer.kind == PointerKind::Mouse;
        let primary = pointer.button == Some(PointerButton::Primary) || !mouse;
        if mouse
            && matches!(
                pointer.phase,
                PointerPhase::Enter | PointerPhase::Move | PointerPhase::Down
            )
        {
            self.hovered = over;
        }
        let action_over = over.and_then(|row| Some((row, self.action_at(row, pointer.position)?)));
        self.hovered_action = action_over.filter(|_| mouse);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if let Some(held) = self.held.as_mut() {
                    held.pointer_over = over == Some(held.row)
                        && action_over.map(|(_, action)| action) == held.action;
                    *taken = true;
                }
                None
            }
            PointerPhase::Down if primary => {
                self.held = over.map(|row| HeldRow {
                    row,
                    action: action_over.map(|(_, action)| action),
                    pointer_over: true,
                });
                *taken |= over.is_some();
                None
            }
            PointerPhase::Down if pointer.button == Some(PointerButton::Secondary) => {
                self.held = None;
                *taken |= over.is_some();
                over.map(|row| ListActivation::MenuWanted {
                    row,
                    at: pointer.position,
                })
            }
            PointerPhase::Up if primary => self.release(taken),
            PointerPhase::Cancel => {
                *taken |= self.held.take().is_some();
                None
            }
            PointerPhase::Leave => {
                self.hovered = None;
                self.hovered_action = None;
                None
            }
            _ => None,
        }
    }

    fn release(&mut self, taken: &mut bool) -> Option<ListActivation> {
        let held = self.held.take()?;
        *taken = true;
        held.pointer_over.then(|| {
            held.action.map_or(ListActivation::Row(held.row), |action| {
                ListActivation::Action {
                    row: held.row,
                    action,
                }
            })
        })
    }

    const fn looks(&self) -> ListLooks {
        (
            self.hovered,
            self.hovered_action,
            self.held,
            self.keys_on,
            self.marked,
        )
    }

    fn keep_rows_wanted(&mut self) {
        let wanted = self.rows_wanted();
        self.built.retain(|row, _| wanted.contains(row));
    }

    const fn row_pitch(&self) -> u16 {
        self.theme.sizes.list_row_height + self.theme.sizes.list_row_gap
    }

    fn content_length(&self) -> f64 {
        let Some(place) = self.place else {
            return 0.0;
        };
        let rows = rows_as_f64(place.row_count);
        let gaps = rows_as_f64(place.row_count.saturating_sub(1));
        gaps.mul_add(
            f64::from(self.theme.sizes.list_row_gap),
            rows.mul_add(
                f64::from(self.theme.sizes.list_row_height),
                f64::from(place.room_above),
            ),
        ) + f64::from(place.room_below)
    }

    fn line_width(&self) -> u16 {
        let sizes = self.theme.sizes;
        let width = self.place.map_or(0.0, |place| place.region.size.width);
        let room = f32::mul_add(
            f32::from(sizes.list_side_inset + sizes.list_line_inset),
            -2.0,
            width,
        );
        u16::try_from(geometry::whole_pixels_at_most(room).max(1)).unwrap_or(u16::MAX)
    }

    fn visible(&self) -> Option<Rect> {
        self.place
            .and_then(|place| place.shown.overlap(place.region))
    }

    fn row_rect(&self, row: usize) -> Option<Rect> {
        let place = self.place?;
        let sizes = self.theme.sizes;
        let inset = f32::from(sizes.list_side_inset);
        let below = self.glide_below(row);
        let top = (rows_as_f64(row) + below)
            .mul_add(f64::from(self.row_pitch()), f64::from(place.room_above))
            - self.scroll.offset();
        Some(Rect::new(
            Point::new(
                place.region.origin.x + inset,
                place.region.origin.y + pixels_from_f64(top),
            ),
            Size::new(
                f32::mul_add(inset, -2.0, place.region.size.width),
                f32::from(sizes.list_row_height),
            ),
        ))
    }

    fn row_at(&self, point: Point) -> Option<usize> {
        if !self.contains(point) {
            return None;
        }
        self.rows_wanted()
            .find(|&row| self.row_rect(row).is_some_and(|rect| rect.contains(point)))
    }

    fn offset_revealing(&self, row: usize) -> Option<f64> {
        let place = self.place?;
        if row >= place.row_count {
            return None;
        }
        let top =
            rows_as_f64(row).mul_add(f64::from(self.row_pitch()), f64::from(place.room_above));
        let bottom = top + f64::from(self.theme.sizes.list_row_height);
        let offset = self
            .reveal
            .map_or_else(|| self.scroll.offset(), |reveal| reveal.goal());
        let height = f64::from(place.region.size.height);
        let band_top = offset + f64::from(place.room_above);
        let band_bottom = offset + height - f64::from(place.room_below);
        let target = if top < band_top {
            top - f64::from(place.room_above)
        } else if bottom > band_bottom {
            bottom - height + f64::from(place.room_below)
        } else {
            return None;
        };
        let farthest = (self.content_length() - height).max(0.0);
        Some(target.clamp(0.0, farthest))
    }
}

type ListLooks = (
    Option<usize>,
    Option<(usize, usize)>,
    Option<HeldRow>,
    Option<usize>,
    Option<usize>,
);

fn rows_as_f64(rows: usize) -> f64 {
    f64::from(u32::try_from(rows).unwrap_or(u32::MAX))
}

fn rows_from(number: f64) -> usize {
    if number <= 0.0 || number.is_nan() {
        return 0;
    }
    let whole = geometry::whole_pixels_nearest(number);
    usize::try_from(whole).unwrap_or(0)
}

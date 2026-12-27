use std::fmt;
use std::time::Duration;

use host_contract::{HostRequest, HostTime};
use notebook_library::ViewToSave;
use notebook_model::Time;
use notebook_store::{NoteHeight, NoteSummary, ViewportAnchorToSave};
use notebook_view::{NotebookView, ViewportAnchor};

use super::NotebookShell;

const CLOSE_SAVE_RETRY_INTERVAL: Duration = Duration::from_millis(500);
const CLOSE_SAVE_RETRY_LIMIT: Duration = Duration::from_secs(5);

impl NotebookShell {
    /// The notes of the open notebook, in notebook order as edits leave them, or none until the read at launch is
    /// taken in.
    ///
    /// A host sees no note's summary, so this is how a script sees which notes an edit removed and when a note was
    /// last modified.
    #[must_use]
    pub fn notes(&self) -> &[NoteSummary] {
        self.library
            .notebook()
            .map_or(&[], |notebook| notebook.notes.as_slice())
    }

    /// The viewport anchor, or `None` until the notebook view is open with a block laid out.
    ///
    /// A host sees the frames but not which block the viewport keeps still, so this is how a script sees the
    /// viewport anchor a save carries.
    #[must_use]
    pub fn viewport_anchor(&self) -> Option<ViewportAnchor> {
        self.view.as_ref().and_then(NotebookView::viewport_anchor)
    }

    /// Stands the clock still at the launch time: every time it reads, as when a note was made or
    /// edited, is the launch time. A run that compares what it shows from the clock, such as a note list row's time,
    /// with stored frames then shows the same however long it takes. New ids are numbered in the order they are
    /// made, so that notes edited at the one time keep the order they were made in under the edited order.
    pub const fn with_clock_standing_still(&mut self) {
        self.wall_clock.stands_still = true;
        self.new_ids = crate::new_ids::NewIds::numbered_in_order();
    }

    /// Whether the clock stands still ([`Self::with_clock_standing_still`]).
    #[must_use]
    pub const fn clock_stands_still(&self) -> bool {
        self.wall_clock.stands_still
    }

    /// Reads the wall clock's time at a time of the host's clock with `read` as the app starts and at each lifecycle
    /// event, since the host's clock stands still while the device sleeps. Without it the wall clock runs on from
    /// the launch time with the host's.
    pub fn with_wall_clock(&mut self, read: impl Fn(HostTime) -> Time + 'static) {
        self.wall_clock.read = Some(ReadWallClock(Box::new(read)));
    }

    pub(super) fn wall_time(&self, time: HostTime) -> Time {
        self.wall_clock.time_at(time)
    }

    pub(super) fn read_wall_clock(&mut self, time: HostTime) {
        let before = self.wall_time(time);
        self.wall_clock.read_at(time);
        let now = self.wall_time(time);
        if now < before && self.library.save_due().is_some() {
            self.save(time);
        } else if now != before {
            self.ask_for_the_save_wake();
        }
    }

    pub(super) fn ask_for_the_save_wake(&mut self) {
        let now = self.last_event_time;
        let wall_now = self.wall_time(now).unix_millis();
        self.wakes.save = self.library.save_due().map(|due| {
            let from_now = u64::try_from(due.unix_millis().saturating_sub(wall_now)).unwrap_or(0);
            HostTime(now.0 + Duration::from_millis(from_now))
        });
    }

    pub(super) fn save_if_due(&mut self, time: HostTime) {
        if self.wakes.save_is_due(time) {
            self.save(time);
        }
    }

    pub(super) fn save(&mut self, time: HostTime) {
        let view = self.view_to_save();
        self.library.save(view, self.wall_time(time));
        self.follow_save_sent();
    }

    fn follow_save_sent(&mut self) {
        self.follow_written_save();
        self.ask_for_the_save_wake();
        self.follow_moved_notes();
    }

    pub(super) fn follow_written_save(&mut self) {
        if self.library.take_save_written() {
            self.tell_engine(notebook_sync_contract::ToEngine::Saved);
            self.search_again();
        }
    }

    pub(super) fn save_on_leaving(&mut self, time: HostTime) {
        self.end_composition_for_own_change();
        let view = self.view_to_save();
        self.library.save_on_leaving(view, self.wall_time(time));
        self.follow_save_sent();
    }

    pub(super) fn save_and_close(&mut self, time: HostTime) {
        self.save_on_leaving(time);
        let deadline = *self
            .time_away
            .close_deadline
            .get_or_insert(HostTime(time.0 + CLOSE_SAVE_RETRY_LIMIT));
        self.close_once_saved(time, deadline);
    }

    pub(super) fn retry_closing_if_due(&mut self, time: HostTime) {
        let Some(deadline) = self.time_away.close_deadline else {
            return;
        };
        if self.wakes.close_retry_is_due(time) {
            self.save(time);
            self.close_once_saved(time, deadline);
        }
    }

    fn close_once_saved(&mut self, time: HostTime, deadline: HostTime) {
        if self.library.save_due().is_none() || time >= deadline {
            self.time_away.close_deadline = None;
            self.wakes.close_retry = None;
            self.requests.push(HostRequest::Close);
            self.tell_engine(notebook_sync_contract::ToEngine::Close);
        } else {
            self.wakes.close_retry =
                Some(HostTime(time.0 + CLOSE_SAVE_RETRY_INTERVAL).min(deadline));
        }
    }

    pub(super) fn view_to_save(&self) -> Option<ViewToSave> {
        let state = self.host_state.as_ref()?;
        let view = self.view.as_ref()?;
        let environment = self.storage_environment(self.text_layout_environment(state));
        let note_heights = view
            .notes()
            .iter()
            .filter_map(|note| {
                Some(NoteHeight {
                    note: note.id,
                    height: note.exact_height?,
                })
            })
            .collect();
        let viewport_anchor = self.viewport_anchor_to_save(view);
        Some(ViewToSave {
            environment,
            note_heights,
            viewport_anchor,
        })
    }

    fn viewport_anchor_to_save(&self, view: &NotebookView) -> Option<ViewportAnchorToSave> {
        let viewport_anchor = view.viewport_anchor()?;
        let notebook = self.library.notebook()?.id;
        let distance = viewport_anchor
            .distance_below_viewport_top
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Some(ViewportAnchorToSave {
            notebook,
            block: viewport_anchor.block,
            distance_below_viewport_top: i32::try_from(distance).unwrap_or_default(),
            height_above_in_note: self.height_above_in_note(view, viewport_anchor),
        })
    }

    fn height_above_in_note(
        &self,
        view: &NotebookView,
        viewport_anchor: ViewportAnchor,
    ) -> Option<u32> {
        let loaded = self.library.loaded_blocks();
        let place = self.library.place_of(viewport_anchor.block)?;
        let note = loaded[place].note;
        let first_in_note = loaded[..place]
            .iter()
            .rposition(|note_block| note_block.note != note)
            .map_or(0, |before| before + 1);
        if first_in_note == 0 && !self.library.reaches_start() {
            return None;
        }
        let top_of = |block| view.placed(block).map(|placed| placed.block_top);
        let note_top = top_of(loaded[first_in_note].block.id())?;
        let viewport_anchor_top = top_of(viewport_anchor.block)?;
        u32::try_from(viewport_anchor_top.checked_sub(note_top)?).ok()
    }
}

struct ReadWallClock(Box<dyn Fn(HostTime) -> Time>);

impl fmt::Debug for ReadWallClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReadWallClock")
    }
}

#[derive(Debug)]
pub(super) struct WallClock {
    launch_time: Time,
    at_host_time_zero: Time,
    stands_still: bool,
    read: Option<ReadWallClock>,
}

impl WallClock {
    pub(super) const fn running_from(launch_time: Time) -> Self {
        Self {
            launch_time,
            at_host_time_zero: launch_time,
            stands_still: false,
            read: None,
        }
    }

    fn time_at(&self, time: HostTime) -> Time {
        if self.stands_still {
            self.launch_time
        } else {
            self.at_host_time_zero.after(time.0)
        }
    }

    fn read_at(&mut self, time: HostTime) {
        if let Some(ReadWallClock(read)) = &self.read {
            let since_zero = i64::try_from(time.0.as_millis()).unwrap_or(i64::MAX);
            let zero = read(time).unix_millis().saturating_sub(since_zero);
            self.at_host_time_zero = Time::from_unix_millis(zero);
        }
    }
}

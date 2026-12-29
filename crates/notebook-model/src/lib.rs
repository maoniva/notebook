//! The values that make up what a person writes: ids and the next ones to make, order keys, blocks, spans, text offsets, text positions,
//! selections and fragments, the list numbering and where a block stands in its list, the note preview that stands for
//! a note, the note order, and what a notebook may be named; the summaries the sidebars show of a note, a notebook, a
//! note in Recently Deleted and a search hit; the time zone a person is in, with the words a date is written in there;
//! the plain values of a setting that storage, the merge and a record share, with the rows of the settings' tables
//! that storage reads and a save writes; and the words the person ignored.
//!
//! Every value here is pure: nothing reads the clock, makes random numbers or does input or output. Ids and times
//! are made from values passed in from outside, such as the seed new ids follow from, so a test with a fixed clock and fixed random bytes gets fixed
//! values.

mod block;
mod civil_day;
mod date_pattern;
mod date_words;
mod fragment;
mod id;
mod ignored_words;
mod list_numbering;
mod list_places;
mod new_ids;
mod note_order;
mod note_preview;
mod notebook_name;
mod order_key;
mod selection;
mod setting_rows;
mod summaries;
mod synced_settings;
mod text;
mod time_zone;

pub use block::{Block, BlockError, BlockParts, Kind, NoteBlock};
pub use date_pattern::{DatePattern, DatePatternProblem};
pub use date_words::{
    date_and_time_words, date_with_year_words, how_long_ago_words, time_or_day_words,
    written_day_with_year_words, written_day_words,
};
pub use fragment::{Fragment, FragmentBlock, FragmentError};
pub use id::{BlockId, Id, IdTextError, NoteId, NotebookId, Time};
pub use ignored_words::IgnoredWords;
pub use list_numbering::{ListNumbering, ListNumberingAbove};
pub use list_places::{ListPlace, list_places};
pub use new_ids::NewIds;
pub use note_order::{NoteDates, NoteOrder};
pub use note_preview::{NOTE_PREVIEW_CHARACTERS, note_preview};
pub use notebook_name::{
    FIRST_NOTEBOOK_NAME, NotebookNameProblem, notebook_name, notebook_name_key, same_notebook_name,
};
pub use order_key::{OrderKey, OrderKeyError};
pub use selection::{Affinity, Selection, SelectionEnd, TextPosition, TextSelection};
pub use setting_rows::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, SettingWrites, SettingsHolder,
    StoredSettings, SyncedSettingRow,
};
pub use summaries::{DeletedNote, NoteSummary, NotebookSummary, SearchHit};
pub use synced_settings::{
    LONGEST_SETTINGS_PLATFORM, SettingValue, SyncedEntry, SyncedSettings,
    is_readable_settings_platform,
};
pub use text::{Formats, Indent, IndentError, Span, TextOffset, TextOffsetError};
pub use time_zone::{LocalTime, TimeZone, TimeZoneChange};

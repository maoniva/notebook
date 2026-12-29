//! What input means and what it changes: the interface model and applying an action, the table of actions, typing,
//! selection gestures, caret movement and blink, scrolling, list drag and the new note pull.
//!
//! [`ACTIONS`] is the table of actions: every action's name and the keys that name it under each key convention,
//! which [`action_for_key`] looks up, and which the platform's text commands name through
//! [`action_for_text_command`]. [`SelectionWithCaretGoal::moved`] moves the caret or the selection head over the
//! loaded blocks.
//!
//! [`InterfaceModel`] is the interface model: the selection with its caret goal, the typing format, whether the
//! toolbar shows, window focus and an input method's [`Composition`]. [`InterfaceModel::apply`] is the one way to
//! change it: it applies an [`Action`] over a [`LoadedNotebook`], planning the edits the action makes, and gives back
//! the changes to the content, the changes to the settings, such as the text size the keys for it step, and what to
//! ask of the host, or the blocks to read first.
//!
//! Typing has its meaning here too: [`InputText`] is the input text the platform's text input queries, the blocks
//! joined by `"\n"`, and maps its offsets to text positions and back; [`typed_pieces`] turns replaced text into text
//! and line breaks, [`typing_formats`] gives the formats typed text takes, and [`deletion`] the edit that deleting
//! by a character or a word makes, joining blocks at their ends. [`format_toggled`] is the edit a format action
//! makes over a selection, [`formats_throughout`] the formats a selection has throughout, [`kind_edit`] the edit a
//! kind action makes on the blocks the selection touches, [`indent_edit`] the edit indent and outdent make on them,
//! and [`move_edit`] the edit moving them up or down makes.
//!
//! [`CaretBlink`] says when the caret is shown as it blinks, and [`ClickCounting`] counts presses into the double and
//! triple clicks that select by word and by block. [`DragScrolling`] scrolls while a selection is dragged past the
//! viewport, [`NoteDateHold`] selects a note date a finger holds, and [`ListDragging`] drags a list item with its child
//! blocks to another place in its list. [`NewNotePull`] follows a finger's pull of the notebook view past its end, from
//! the moves of the scroller a host owns, which arms the new note action and runs it when the finger lets go. [`EasingText`]
//! eases the text into place as an on-screen keyboard goes down.
//!
//! [`TypedText`] follows the text just typed, for the platform to replace, and [`MisspelledWords`] the misspelled words
//! of a block as its text changes; [`carried_over`] says which of them still stand.

mod action_table;
mod actions;
mod capitals_taken_out;
mod caret_blink;
mod caret_movement;
mod click_counting;
mod drag_scrolling;
mod easing_text;
mod formatting;
mod input_text;
mod interface_model;
mod key_chords;
mod kinds;
mod list_drag_lift;
mod list_drag_outcomes;
mod list_drag_place;
mod list_drag_scene;
mod list_drag_slides;
mod list_dragging;
mod list_marker_reach;
mod misspelled_words;
mod new_note_pull;
mod note_date_hold;
mod notebook_and_note_ends;
mod offset_kept_over;
mod pointer_selecting;
mod sidebar;
mod text_commands;
mod text_size;
mod typed_text;
mod typing;
mod unit_boundaries;

pub use actions::{
    ACTIONS, ActionRow, CaretMovement, NamedAction, NoteEnd, NotebookEnd, Sidebar, TextSizeChange,
    action_for_key, action_named,
};
pub use caret_blink::CaretBlink;
pub use caret_movement::{CaretBlock, SelectionWithCaretGoal};
pub use click_counting::{CLICK_DISTANCE, ClickCounting, SelectingBy};
pub use drag_scrolling::{
    DragScrollSpeed, DragScrolling, LIST_DRAG_SCROLL_SPEED, SELECTION_DRAG_SCROLL_SPEED,
};
pub use easing_text::EasingText;
pub use formatting::{format_toggled, formats_throughout};
pub use input_text::InputText;
pub use interface_model::{
    Action, Applied, Ask, BlockInNote, CaretAfterReplacements, ChromeLevel, ChromeRegion,
    ChromeRegionSight, ChromeShowing, Composition, ContentChange, DatesRead, GoesToNote,
    InterfaceFields, InterfaceModel, LoadedNotebook, NamedActionReads, NoteBlockCount,
    NoteListShows, OpenSidebars, PasteStyle, Pasted, PlatformSelectionDrag, ReadFirst, Replacement,
    SearchHitPlace, SearchMode, SelectionShowing, SettingsPaneShowing, SidebarArrangement,
    StepPatch, TextInputChange, TextRange, ToolbarShowing, TypingFormat, WindowFocus,
    offset_kept_in_text,
};
pub use key_chords::{ChordKey, KeyChord};
pub use kinds::{indent_edit, kind_edit, move_edit};
pub use list_drag_lift::{LIST_DRAG_HOLD, LIST_DRAG_HOLD_SLOP, ListDragLift, ListDragPress};
pub use list_drag_outcomes::{ListDragFrame, ListDragMove, ListDragRelease, MovedBlock};
pub use list_drag_place::{BlockExtent, DragPointer, ListDragPlace, list_drag_place};
pub use list_drag_scene::ListDragScene;
pub use list_dragging::{
    LIST_DRAG_SCROLL_EDGE, LIST_DRAG_SLIDE, LIST_DRAG_THRESHOLD, LIST_MARKER_REACH, ListDragging,
};
pub use list_marker_reach::{LIST_MARKER_REACH_FOR_FINGER, list_marker_hit_area};
pub use misspelled_words::{MisspelledWords, carried_over};
pub use new_note_pull::{NewNotePull, PullChange};
pub use note_date_hold::{NOTE_DATE_HOLD, NOTE_DATE_HOLD_SLOP, NoteDateHold};
pub use pointer_selecting::{PointerSelecting, RightClicked, SelectingPress, TextUnitsAt};
pub use text_commands::action_for_text_command;
pub use typed_text::{ReplaceablePlace, StretchOfBlock, TypedChange, TypedText};
pub use typing::{TypedPiece, deletion, typed_pieces, typing_formats};
pub use unit_boundaries::UnitBoundaries;

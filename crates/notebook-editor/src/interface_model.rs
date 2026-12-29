use host_contract::{ComposingClause, InputRange, PointerButton};
use notebook_editing::LoadedRun;
use notebook_model::{
    Block, BlockId, Formats, Indent, NoteBlock, NoteId, NoteOrder, NotebookId, Selection,
    SettingValue, TextOffset, TextPosition, TextSelection,
};
use notebook_settings::Setting;

use crate::actions::{NamedAction, Sidebar};
use crate::caret_movement::SelectionWithCaretGoal;
use crate::typing::typing_formats;

mod applied;
mod applying;
mod ask;
mod caret_placing;
mod chrome;
mod composing;
mod copying;
mod fields;
mod following;
mod gestures;
mod loaded_notebook;
mod named;
mod new_note;
mod note_date_selecting;
mod note_ends;
mod notebooks;
mod platform_selection_drag;
mod read_first;
mod replacements;
mod search;
mod selection_ending;
mod setting_changes;
mod settings_pane;
mod sidebars;
mod toolbar;
mod typed_list_markers;
mod typing;
mod undo_step_ends;
mod untouched_notes;
mod window_focus;
mod written_day;

pub use applied::{Applied, ContentChange};
use applying::Applying;
pub use ask::{Ask, PasteStyle, Pasted, TextInputChange};
pub use chrome::{ChromeLevel, ChromeRegion, ChromeRegionSight, ChromeShowing};
pub use composing::Composition;
pub use fields::InterfaceFields;
pub use loaded_notebook::{LoadedNotebook, NoteBlockCount, StepPatch};
pub use platform_selection_drag::PlatformSelectionDrag;
pub use read_first::{BlockInNote, ReadFirst};
pub use replacements::{CaretAfterReplacements, Replacement, offset_kept_in_text};
pub use search::{SearchHitPlace, SearchMode};
pub use selection_ending::SelectionShowing;
pub use settings_pane::SettingsPaneShowing;
pub use sidebars::{DatesRead, NoteListShows, OpenSidebars, SidebarArrangement};
pub use toolbar::ToolbarShowing;
pub use window_focus::WindowFocus;

/// The interface model: what the app holds about what the person is doing that is not content.
///
/// The entry **Interface model** of `GLOSSARY.md` lists what it holds, from the selection to the search text. The
/// settings, the text size among them, are the open library's. It changes only when an action is applied, through
/// [`InterfaceModel::apply`].
#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceModel {
    selection: Option<SelectionWithCaretGoal>,
    selection_showing: SelectionShowing,
    typing_format: Option<TypingFormat>,
    composition: Option<Composition>,
    toolbar: ToolbarShowing,
    dragged_list_item: Option<BlockId>,
    platform_selection_drag: Option<PlatformSelectionDrag>,
    keyboard_caret_float: bool,
    window_focused: bool,
    open_sidebars: OpenSidebars,
    current_notebook: Option<NotebookId>,
    notebook_view_focused: bool,
    sidebar_arrangement: SidebarArrangement,
    dates_read: DatesRead,
    note_order: NoteOrder,
    note_list_shows: NoteListShows,
    chrome: ChromeShowing,
    search_mode: SearchMode,
    search_text: String,
    settings_pane: SettingsPaneShowing,
    custom_note_date_format: Option<String>,
}

/// The formats the next typed character takes, set by a format action at `caret`, which typing moves along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingFormat {
    /// The caret the formats were set at, or typing has moved them to.
    pub caret: TextSelection,
    /// The formats.
    pub formats: Formats,
}

/// Something the interface asks the app to do: a named action, or one that carries what input made.
///
/// A text position that an action from the platform's text input names in the composing block is in the block as it
/// is shown, with the composing text in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// An action from the action table, named by a control, the new note control or the pull. Cut, copy and paste
    /// hide the toolbar first, as a press on the toolbar's control for one does its action and then hides it.
    Named(NamedAction),
    /// An action from the action table, named by a key, a text command or the menu bar. It is applied as
    /// [`Action::Named`] is, and one that moves the caret hides the toolbar first, whether or not the caret can move.
    NamedByKey(NamedAction),
    /// Puts the caret at the text position once the notebook view opens with no selection, or at the start of that
    /// position's note when the note is blank, revealing it when it moved there. At a blank note that no sidebar
    /// covers on the strip it also asks to give the notebook view the keyboard's focus, and to raise the keyboard.
    PlaceCaretAtLaunch(TextPosition),
    /// Notes whether the window has the keyboard's focus.
    FocusWindow(WindowFocus),
    /// Shows the toolbar.
    ShowToolbar,
    /// Hides the toolbar.
    HideToolbar,
    /// A press of the pointer on text, with the selection it makes: a caret, or a word or a block for a double or a
    /// triple click, or the selection extended from its anchor with Shift. A press of the primary button that leaves a caret hides the
    /// toolbar, and one that selects characters leaves it as it was; a press of the secondary button, a right-click,
    /// hides it whatever it selects, since the context menu opens over it.
    Press {
        /// The selection the press makes.
        selection: Selection,
        /// The button pressed.
        button: PointerButton,
    },
    /// A right-click on an underlined misspelled word, over which the app opens the context menu, or a finger's tap on a
    /// misspelled word, over which it opens the spelling menu: selects the word and hides the toolbar. Also a remote change that
    /// carries the word along under its menu, with the selection as it lay, which can run backward.
    SelectMisspelledWord(TextSelection),
    /// The press that began selecting is released. It shows the toolbar when the selection holds characters, and is
    /// taken only then.
    ReleasePress,
    /// Moves the selection head as a drag after a press moves the pointer, or scrolls the text under it.
    DragSelection(Selection),
    /// Moves the selection's ends at note dates after a remote change put other blocks first in their notes.
    MoveNoteDateEnds(Selection),
    /// Checks or unchecks the checkbox list item, as a click or a tap on its list marker does.
    ToggleCheckedAt(BlockId),
    /// Notes the list item a list drag lifted.
    LiftListItem(BlockId),
    /// Drops the list item a list drag lifted into the gap among the other blocks of its list, at the indent. It is
    /// taken when the item lands somewhere new.
    DropListItem {
        /// How many of the other blocks of its list come before it.
        gap: usize,
        /// The indent it lands at.
        indent: Indent,
    },
    /// Lets go of the list item a list drag lifted, which goes back where it was.
    PutBackListItem,
    /// The platform's text input sets the selection, as a tap on the iPhone does, ending the undo step if it moves.
    SelectFromPlatform(TextSelection),
    /// The platform's text input replaces `over` with `text`, ending any composition, and puts the caret after it.
    Type {
        /// The text replaced.
        over: TextRange,
        /// The text put in its place, which may hold line breaks.
        text: String,
    },
    /// Puts new text in place of stretches of one block, as a suggestion chosen for a misspelled word and what the
    /// platform makes of typed text do. Each takes the formats of the first character it replaces, and all of them are
    /// one undo step of their own.
    MakeReplacements {
        /// What to replace, in order and not overlapping.
        replacements: Vec<Replacement>,
        /// Where the caret is left.
        caret: CaretAfterReplacements,
        /// Whether the platform made the change itself through its text input, so that it is not told of it.
        known_to_text_input: bool,
    },
    /// The platform's text input opens or changes the composition: `text` is composed over `over`.
    Compose {
        /// The text the composing text replaces: the open composition, or text beside it.
        over: TextRange,
        /// The composing text.
        text: String,
        /// The selection within the composing text, relative to its start.
        selection_in_text: InputRange,
        /// The clauses of the composing text, relative to its start.
        clauses: Vec<ComposingClause>,
    },
    /// The platform's text input ends the composition, keeping its text.
    EndComposing,
    /// The app ends the composition, keeping its text, before a change of its own, and tells the platform.
    FinishComposing,
    /// The clipboard's reply to a paste holds this, to put in place of the selection.
    PasteArrived(Pasted),
    /// The clipboard says the content of a cut of this text is written, so the selection can be deleted.
    CutWritten(TextSelection),
    /// The platform would show its own edit menu, as when the person selects text or taps the caret where it
    /// already is. It shows the toolbar, but hides it when `after_tap_in_place` and the selection is a caret with the
    /// toolbar shown: tapping the caret in place again hides the toolbar.
    EditMenuWanted {
        /// It follows a short tap that left the selection as it was.
        after_tap_in_place: bool,
    },
    /// A finger begins dragging the selection by a gesture of the platform's, which hides the toolbar until it ends.
    StartPlatformSelectionDrag,
    /// The finger that dragged the selection lifted or was taken away. The toolbar shows again when it showed as the
    /// drag started and the selection holds characters, or when the platform wanted its edit menu during the drag.
    EndPlatformSelectionDrag,
    /// Goes to the note, as a press on its note list row does, with the caret at its start and the toolbar hidden. On
    /// the strip it closes the notes sidebar, and raises the keyboard for a blank note.
    GoToNote(NoteId),
    /// Goes to the note from one just taken out of the notebook, as [`Self::GoToNote`] does, but on the strip with the
    /// notes sidebar open leaves it open and the keyboard down.
    GoFromNoteTakenOut(NoteId),
    /// Opens another notebook in the notebook view and the note list, reading it first: lets go of the selection,
    /// the typing format and a dragged list item and hides the toolbar, so that a caret is placed as at launch.
    SwitchNotebook(NotebookId),
    /// The keyboard's focus moved onto the notebook view, or off it to another control.
    FocusNotebookView(bool),
    /// Leaves open the sidebars a finger's pan or a swipe settled on.
    SettleSidebars(OpenSidebars),
    /// The keyboard begins floating the caret, as the person holds its space bar and drags: until it ends, the platform
    /// moving the selection leaves the toolbar as it was, as iOS leaves its edit menu.
    StartKeyboardCaretFloat,
    /// The finger on the keyboard lifted, and the caret no longer floats.
    EndKeyboardCaretFloat,
    /// The text input ended, as [`SelectionShowing::Ended`] says: the selection becomes a caret at its selection head
    /// that is not drawn, keeping any composing text, and the toolbar hides.
    EndSelection,
    /// Brings back the chrome that typing hid or a scroll rested, as a pointer move does: at 0.3, and in full under
    /// the pointer.
    ShowChrome,
    /// Rests the chrome at 0.3, as a scroll of the notebook view by the person does, apart from the sidebars shown in
    /// full.
    RestChrome,
    /// Keeps the sidebar in full until the next typing, as the pointer entering it does.
    KeepSidebarInFull(Sidebar),
    /// Sets what the note list is searched for, as the search field's text changes; empty when it is not searched.
    Search(String),
    /// Leaves search mode, emptying the search text, as the button beside the search field does.
    LeaveSearch,
    /// Opens a search hit, as a press on its row does: selects its match and asks for its block a third down.
    OpenSearchHit(SearchHitPlace),
    /// Sets the day a person says the note was written, or clears it with no day, as the calendar's Set and Clear
    /// Written Date do: an edit with no undo step that changes no block and keeps the note's modified time.
    SetWrittenDay {
        /// The note.
        note: NoteId,
        /// The written day, as days since the Unix epoch, or `None` to clear it.
        day: Option<i32>,
    },
    /// Closes the settings pane, as Escape, Done, a press outside it and a drag that lets it go do. It is taken only
    /// while the pane is open.
    CloseSettingsPane,
    /// Puts the text in the settings pane's field for a custom format of the note date, whether or not it reads as a
    /// pattern, or ends it with `None` ([`InterfaceModel::custom_note_date_format`]). It is taken only while the pane
    /// is open.
    EditCustomNoteDateFormat(Option<String>),
    /// Sets the library's value of a setting, as a row of the settings pane does. A change not settled, such as each
    /// move of a slider's drag, is read at once and saved only by the settled one that ends it. No change is an undo
    /// step.
    SetSetting {
        /// The setting.
        setting: &'static Setting,
        /// The value.
        value: SettingValue,
        /// Whether the change is saved.
        settled: bool,
    },
    /// Clears the library's value of every setting of the settings pane's Appearance page, as Reset Appearance does
    /// once it is confirmed.
    ResetAppearance,
}

impl Action {
    /// The action from the action table it applies, whether a control or a key named it.
    #[must_use]
    pub const fn named(&self) -> Option<NamedAction> {
        match self {
            Self::Named(named) | Self::NamedByKey(named) => Some(*named),
            _ => None,
        }
    }
}

/// A stretch of text between two text positions, from `start` to `end` in notebook order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRange {
    /// Where it starts.
    pub start: TextPosition,
    /// Where it ends.
    pub end: TextPosition,
}

/// The reads applying a named action starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedActionReads {
    /// The selection's blocks are read back first, as [`ReadFirst::Selection`], since they were let go of.
    pub selection_back: bool,
    /// A screen of blocks past the loaded ones is read beside this selection, as [`ReadFirst::BlocksBeside`] of its
    /// head and then its anchor, where either is in the first or the last loaded block.
    pub beside_selection: Option<TextSelection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadMove {
    MakesCaret,
    KeepsAnchor,
}

impl Default for InterfaceModel {
    fn default() -> Self {
        Self::new()
    }
}

impl InterfaceModel {
    /// A model with no selection, no typing format, no composition, the toolbar hidden, the window without the
    /// keyboard's focus, the sidebars open at a first launch and dates read in full.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            selection: None,
            selection_showing: SelectionShowing::Drawn,
            typing_format: None,
            composition: None,
            toolbar: ToolbarShowing::Hidden,
            dragged_list_item: None,
            platform_selection_drag: None,
            keyboard_caret_float: false,
            window_focused: false,
            open_sidebars: OpenSidebars::AT_FIRST_LAUNCH,
            current_notebook: None,
            notebook_view_focused: true,
            sidebar_arrangement: SidebarArrangement::Beside,
            dates_read: DatesRead::Full,
            note_order: NoteOrder::Written,
            note_list_shows: NoteListShows::Notes,
            chrome: ChromeShowing::with_open(OpenSidebars::AT_FIRST_LAUNCH),
            search_mode: SearchMode::Off,
            search_text: String::new(),
            settings_pane: SettingsPaneShowing::Closed,
            custom_note_date_format: None,
        }
    }

    /// The selection, or `None` until the caret is placed at launch.
    #[must_use]
    pub fn selection(&self) -> Option<Selection> {
        self.selection.map(|selection| selection.selection())
    }

    /// The text of the selection, which is what edits, the undo history and the platform's text input see of it.
    #[must_use]
    pub fn text_selection(&self) -> Option<TextSelection> {
        self.selection().map(|selection| selection.text())
    }

    /// The formats text typed over `selection` at `start` of `block` takes: the typing format when it was set at
    /// `selection`, and otherwise the formats of the text before `start`.
    #[must_use]
    pub fn typing_formats_at(
        &self,
        selection: TextSelection,
        block: &Block,
        start: TextOffset,
    ) -> Formats {
        match self.typing_format {
            Some(held) if held.caret == selection => held.formats,
            _ => typing_formats(block, start),
        }
    }

    /// The list item a list drag lifted, until it drops or goes back.
    #[must_use]
    pub const fn dragged_list_item(&self) -> Option<BlockId> {
        self.dragged_list_item
    }

    /// The blocks of the composition and the selection to keep loaded when the person scrolls far from them: the
    /// composing block, whose text is not in the library until the composition ends, and the ends of a selection that
    /// holds characters. A caret's block is let go of like any other, so that the loaded blocks do not stretch from a
    /// caret to wherever the viewport goes; the app reads its note back when it next acts on the caret. While a
    /// composition is open, the app keeps the ends of its input text loaded too.
    #[must_use]
    pub fn composing_and_selected_blocks(&self) -> Vec<BlockId> {
        let selection_ends = self
            .selection()
            .filter(|selection| !selection.is_caret())
            .map(|selection| selection.text())
            .map(|selection| [selection.anchor.block, selection.head.block]);
        self.composition
            .as_ref()
            .map(Composition::block)
            .into_iter()
            .chain(selection_ends.into_iter().flatten())
            .collect()
    }

    /// Whether every block the selection is in is loaded, as it is until the person scrolls far from it.
    #[must_use]
    pub fn selection_is_loaded(&self, run: LoadedRun<'_>) -> bool {
        self.text_selection().is_none_or(|selection| {
            [selection.anchor.block, selection.head.block]
                .into_iter()
                .all(|block| NoteBlock::place_in(run.blocks, block).is_some())
        })
    }

    /// Applies `action` over `notebook`: changes the model, plans the edits it makes, and gives back the changes to
    /// the content and what to ask of the host, in order. When the action needs blocks that are not loaded, it
    /// changes nothing and says which to read; it never names a read that `notebook` says was made.
    ///
    /// # Errors
    ///
    /// Returns the blocks to read first when the action needs blocks that are not loaded.
    pub fn apply(
        &mut self,
        action: Action,
        notebook: &mut impl LoadedNotebook,
    ) -> Result<Applied, ReadFirst> {
        let mut changed = self.clone();
        let mut applying = Applying::new(notebook);
        changed.let_go_of_note_dates_not_shown(&applying);
        if changed.refuses_an_edit_of_a_note_date_alone(&action, &mut applying) {
            return Ok(applying.finish(true));
        }
        let composes = matches!(action, Action::Compose { .. });
        changed.hide_chrome_for_typing(&action);
        changed.end_custom_note_date_format_as_settings_change(&action);
        let taken = changed.take(action, &mut applying)?;
        if !composes {
            changed.end_undo_step_as_the_caret_moves(self.text_selection(), &mut applying);
        }
        changed.remove_untouched_note_left(self.text_selection(), &mut applying);
        *self = changed;
        Ok(applying.finish(taken))
    }

    fn take(
        &mut self,
        action: Action,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        Ok(match action {
            Action::Named(named) => self.apply_named_by_control(named, applying)?,
            Action::NamedByKey(named) => self.apply_named_by_key(named, applying)?,
            Action::PlaceCaretAtLaunch(at) => self.place_caret_at_launch(at, applying),
            Action::FocusWindow(focused) => self.focus_window(focused),
            Action::ShowToolbar => self.set_toolbar(ToolbarShowing::Shown),
            Action::HideToolbar => self.set_toolbar(ToolbarShowing::Hidden),
            Action::Press { selection, button } => self.press(selection, button, applying),
            Action::SelectMisspelledWord(word) => self.select_misspelled_word(word, applying),
            Action::ReleasePress => self.release_press(),
            Action::DragSelection(selection) => self.drag_selection(selection),
            Action::MoveNoteDateEnds(moved) => self.move_note_date_ends(moved, applying),
            Action::ToggleCheckedAt(item) => self.toggle_checked_at(item, applying)?,
            Action::LiftListItem(item) => self.lift_list_item(item),
            Action::DropListItem { gap, indent } => self.drop_list_item(gap, indent, applying)?,
            Action::PutBackListItem => self.dragged_list_item.take().is_some(),
            Action::SelectFromPlatform(selection) => self.select_from_platform(selection),
            Action::Type { over, text } => self.type_text(over, &text, applying)?,
            Action::MakeReplacements {
                replacements,
                caret,
                known_to_text_input,
            } => self.make_replacements(&replacements, caret, known_to_text_input, applying)?,
            compose @ Action::Compose { .. } => self.compose_from_platform(compose, applying)?,
            Action::EndComposing => self.end_composition(applying)?,
            Action::FinishComposing => self.finish_composition(applying)?,
            Action::PasteArrived(pasted) => self.put_pasted(pasted, applying)?,
            Action::CutWritten(cut) => self.delete_cut(cut, applying)?,
            Action::EditMenuWanted { .. }
            | Action::StartPlatformSelectionDrag
            | Action::EndPlatformSelectionDrag
            | Action::StartKeyboardCaretFloat
            | Action::EndKeyboardCaretFloat => self.apply_platform_gesture(&action),
            Action::EndSelection => self.end_selection(applying)?,
            Action::GoToNote(note) => self.go_to_note(note, applying)?,
            Action::GoFromNoteTakenOut(note) => self.go_from_note_taken_out(note, applying)?,
            Action::SwitchNotebook(notebook) => self.switch_notebook(notebook, applying)?,
            Action::FocusNotebookView(focused) => self.focus_notebook_view(focused),
            Action::Search(text) => self.search(text),
            Action::LeaveSearch => self.leave_search(),
            Action::OpenSearchHit(found) => self.open_search_hit(found, applying)?,
            Action::SetWrittenDay { note, day } => written_day::set(note, day, applying),
            Action::CloseSettingsPane => self.close_settings_pane(),
            Action::EditCustomNoteDateFormat(text) => self.edit_custom_note_date_format(text),
            setting @ (Action::SetSetting { .. } | Action::ResetAppearance) => {
                setting_changes::give_setting_change(setting, applying)
            }
            Action::ShowChrome
            | Action::RestChrome
            | Action::KeepSidebarInFull(_)
            | Action::SettleSidebars(_) => self.apply_chrome_action(&action),
        })
    }
}

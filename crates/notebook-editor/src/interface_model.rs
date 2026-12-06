use host_contract::{ComposingClause, InputRange, PointerButton};
use notebook_editing::{LoadedRun, PlannedEdit, StepJoining};
use notebook_model::{
    Block, BlockId, Formats, Fragment, Indent, NoteBlock, NoteId, NoteOrder, NotebookId, Selection,
    TextOffset, TextPosition,
};

use crate::actions::{NamedAction, Sidebar};
use crate::caret_movement::SelectionWithCaretGoal;
use crate::text_size::TextSizeSteps;
use crate::typing::typing_formats;

mod applying;
mod ask;
mod blank_notes;
mod caret_placing;
mod chrome;
mod composing;
mod following;
mod gestures;
mod loaded_notebook;
mod named;
mod new_note;
mod note_ends;
mod notebooks;
mod platform_selection_drag;
mod read_first;
mod search;
mod sidebars;
mod typing;
mod window_focus;
mod written_day;

use applying::Applying;
pub use ask::{Ask, TextInputChange};
pub use chrome::{ChromeLevel, ChromeRegion, ChromeShowing};
pub use composing::Composition;
pub use loaded_notebook::{LoadedNotebook, NoteBlockCount, StepPatch};
pub use read_first::{BlockInNote, ReadFirst};
pub use search::SearchHitPlace;
pub use sidebars::{DatesRead, NoteListShows, OpenSidebars, SidebarArrangement};
pub use platform_selection_drag::PlatformSelectionDrag;
pub use window_focus::WindowFocus;

/// The interface model: what the app holds about what the person is doing that is not content.
///
/// It holds the selection with its caret goal, the typing format, an input method's composing text, whether the
/// toolbar shows, the list item a list drag lifted, the text size, whether the window has the keyboard's focus,
/// which sidebars are open, how the info sidebar's dates read, how the chrome shows and what the note list is
/// searched for.
/// It changes only when an action is applied, through [`InterfaceModel::apply`].
#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceModel {
    selection: Option<SelectionWithCaretGoal>,
    typing_format: Option<TypingFormat>,
    composition: Option<Composition>,
    toolbar: ToolbarShowing,
    dragged_list_item: Option<BlockId>,
    platform_selection_drag: Option<PlatformSelectionDrag>,
    keyboard_caret_float: bool,
    text_size: u16,
    text_size_steps: TextSizeSteps,
    window_focused: bool,
    open_sidebars: OpenSidebars,
    current_notebook: Option<NotebookId>,
    notebook_view_focused: bool,
    sidebar_arrangement: SidebarArrangement,
    dates_read: DatesRead,
    note_order: NoteOrder,
    note_list_shows: NoteListShows,
    chrome: ChromeShowing,
    search_text: String,
}

impl InterfaceModel {
    /// Every field of the model, read at once.
    #[must_use]
    pub const fn fields(&self) -> InterfaceFields<'_> {
        let Self {
            selection, typing_format, composition, toolbar, dragged_list_item, platform_selection_drag, keyboard_caret_float, text_size, text_size_steps, window_focused, open_sidebars, current_notebook, notebook_view_focused, sidebar_arrangement, dates_read, note_order, note_list_shows, chrome, search_text,
        } = self;
        InterfaceFields {
            selection, typing_format, composition, toolbar, dragged_list_item, platform_selection_drag, keyboard_caret_float, text_size, text_size_steps, window_focused, open_sidebars, current_notebook, notebook_view_focused, sidebar_arrangement, dates_read, note_order, note_list_shows, chrome, search_text,
        }
    }
}

/// Every field of the interface model, read at once, so that code that copies each field elsewhere, such as the
/// stamping of the model's reactive values, names every one, and fails to build when the model gains a field.
#[derive(Clone, Copy, Debug)]
pub struct InterfaceFields<'a> {
    /// The selection, with its caret goal.
    pub selection: &'a Option<SelectionWithCaretGoal>,
    /// The formats a format action at a caret set for the next typed character.
    pub typing_format: &'a Option<TypingFormat>,
    /// An input method's composing text.
    pub composition: &'a Option<Composition>,
    /// Whether the toolbar shows.
    pub toolbar: &'a ToolbarShowing,
    /// The list item a list drag lifted.
    pub dragged_list_item: &'a Option<BlockId>,
    /// The platform's drag of the selection, while it lasts.
    pub platform_selection_drag: &'a Option<PlatformSelectionDrag>,
    /// Whether the keyboard floats the caret.
    pub keyboard_caret_float: &'a bool,
    /// The text size, in whole pixels.
    pub text_size: &'a u16,
    /// The text sizes the keys step through.
    pub text_size_steps: &'a TextSizeSteps,
    /// Whether the window has the keyboard's focus.
    pub window_focused: &'a bool,
    /// Which sidebars are open.
    pub open_sidebars: &'a OpenSidebars,
    /// The notebook shown.
    pub current_notebook: &'a Option<NotebookId>,
    /// Whether the notebook view has the keyboard's focus.
    pub notebook_view_focused: &'a bool,
    /// How the sidebars are arranged.
    pub sidebar_arrangement: &'a SidebarArrangement,
    /// How the info sidebar's dates read.
    pub dates_read: &'a DatesRead,
    /// The order of the note list.
    pub note_order: &'a NoteOrder,
    /// What the note list shows.
    pub note_list_shows: &'a NoteListShows,
    /// How the chrome shows.
    pub chrome: &'a ChromeShowing,
    /// What the note list is searched for.
    pub search_text: &'a String,
}

/// The formats the next typed character takes, set by a format action at `caret`, which typing moves along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingFormat {
    /// The caret the formats were set at, or typing has moved them to.
    pub caret: Selection,
    /// The formats.
    pub formats: Formats,
}

/// Whether the toolbar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToolbarShowing {
    /// It does not show.
    #[default]
    Hidden,
    /// It floats beside the selection.
    Shown,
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
    /// An action from the action table, named by a key or a text command. It is applied as [`Action::Named`] is,
    /// and one that moves the caret hides the toolbar first, whether or not the caret can move.
    NamedByKey(NamedAction),
    /// Puts the caret at the text position, once the notebook view opens with no selection.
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
    /// puts a caret there and shows the toolbar.
    Press {
        /// The selection the press makes.
        selection: Selection,
        /// The button pressed.
        button: PointerButton,
    },
    /// The press that began selecting is released. It shows the toolbar when the selection holds characters, and is
    /// taken only then.
    ReleasePress,
    /// Moves the selection head as a drag after a press moves the pointer, or scrolls the text under it.
    DragSelection(Selection),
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
    /// The platform's text input sets the selection.
    SelectFromPlatform(Selection),
    /// The platform's text input replaces `over` with `text`, ending any composition, and puts the caret after it.
    Type {
        /// The text replaced.
        over: TextRange,
        /// The text put in its place, which may hold line breaks.
        text: String,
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
    /// The clipboard's reply to a paste holds a fragment, to put in place of the selection.
    PasteArrived(Fragment),
    /// The clipboard says the content of a cut of `Selection` is written, so the selection can be deleted.
    CutWritten(Selection),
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
    pub beside_selection: Option<Selection>,
}

/// What applying an action gives back.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Applied {
    /// Whether the action applies here at all, so that a key that named it is not passed on.
    pub taken: bool,
    /// The changes to the content, in order.
    pub changes: Vec<ContentChange>,
    /// What to ask of the host and of the notebook view, in order.
    pub asks: Vec<Ask>,
}

/// A change to the content an applied action makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentChange {
    /// Apply the planned edit and record it as an undo step, joined to the open one as `joining` allows.
    Edit {
        /// The edit.
        planned: PlannedEdit,
        /// How it joins the open undo step.
        joining: StepJoining,
    },
    /// Apply the planned edit without recording an undo step, as adding a note does.
    EditWithoutUndo(PlannedEdit),
    /// Apply the planned edit, which removes a blank note for good, without recording an undo step, and let go of
    /// the undo steps that change the note.
    RemoveBlankNote(PlannedEdit),
    /// End the open undo step.
    EndUndoStep,
    /// Join the latest undo step to the one before it.
    JoinLatestUndoSteps,
    /// Apply the patch that [`LoadedNotebook::step_to_undo`] gave.
    Undo,
    /// Apply the patch that [`LoadedNotebook::step_to_redo`] gave.
    Redo,
    /// Set or clear the note's written day, with no undo step, changing no block and keeping its modified time.
    SetWrittenDay {
        /// The note.
        note: NoteId,
        /// The written day, as days since the Unix epoch, or `None` to clear it.
        day: Option<i32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadMove {
    MakesCaret,
    KeepsAnchor,
}

impl InterfaceModel {
    /// A model at `text_size`, with no selection, no typing format, no composition, the toolbar hidden, the window without the
    /// keyboard's focus, the sidebars open at a first launch and dates read in full.
    #[must_use]
    pub const fn new(text_size: u16, text_size_steps: TextSizeSteps) -> Self {
        Self {
            selection: None,
            typing_format: None,
            composition: None,
            toolbar: ToolbarShowing::Hidden,
            dragged_list_item: None,
            platform_selection_drag: None,
            keyboard_caret_float: false,
            text_size,
            text_size_steps,
            window_focused: false,
            open_sidebars: OpenSidebars::AT_FIRST_LAUNCH,
            current_notebook: None,
            notebook_view_focused: true,
            sidebar_arrangement: SidebarArrangement::Beside,
            dates_read: DatesRead::Full,
            note_order: NoteOrder::Written,
            note_list_shows: NoteListShows::Notes,
            chrome: ChromeShowing::with_open(OpenSidebars::AT_FIRST_LAUNCH),
            search_text: String::new(),
        }
    }

    /// The selection, or `None` until the caret is placed at launch.
    #[must_use]
    pub fn selection(&self) -> Option<Selection> {
        self.selection.map(|selection| selection.selection())
    }

    /// The formats text typed over `selection` at `start` of `block` takes: the typing format when it was set at
    /// `selection`, and otherwise the formats of the text before `start`.
    #[must_use]
    pub fn typing_formats_at(
        &self,
        selection: Selection,
        block: &Block,
        start: TextOffset,
    ) -> Formats {
        match self.typing_format {
            Some(held) if held.caret == selection => held.formats,
            _ => typing_formats(block, start),
        }
    }

    /// The input method's open composition.
    #[must_use]
    pub const fn composition(&self) -> Option<&Composition> {
        self.composition.as_ref()
    }

    /// Whether the toolbar shows.
    #[must_use]
    pub const fn toolbar(&self) -> ToolbarShowing {
        self.toolbar
    }

    /// The list item a list drag lifted, until it drops or goes back.
    #[must_use]
    pub const fn dragged_list_item(&self) -> Option<BlockId> {
        self.dragged_list_item
    }

    /// The text size, in whole pixels.
    #[must_use]
    pub const fn text_size(&self) -> u16 {
        self.text_size
    }

    /// Whether the window has the keyboard's focus.
    #[must_use]
    pub const fn window_focused(&self) -> bool {
        self.window_focused
    }

    /// The blocks to keep loaded when the person scrolls far from them: the composing block, whose text is not in the
    /// library until the composition ends, and the ends of a selection that holds characters. A caret's block is let
    /// go of like any other, so that the loaded blocks do not stretch from a caret to wherever the viewport goes; the
    /// app reads its note back when it next acts on the caret.
    #[must_use]
    pub fn blocks_kept_loaded(&self) -> Vec<BlockId> {
        let selection_ends = self
            .selection()
            .filter(|selection| !selection.is_caret())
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
        self.selection().is_none_or(|selection| {
            [selection.anchor.block, selection.head.block]
                .into_iter()
                .all(|block| NoteBlock::place_in(run.blocks, block).is_some())
        })
    }

    /// The reads applying `action` over `run` starts with, before it changes anything. The app makes the first
    /// before it ends a composition, which needs the selection's block, and waits for storage before the second.
    #[must_use]
    pub fn reads_before_named(&self, action: NamedAction, run: LoadedRun<'_>) -> NamedActionReads {
        NamedActionReads {
            selection_back: action.acts_on_selection() && !self.selection_is_loaded(run),
            beside_selection: self
                .selection()
                .filter(|_| named::reads_beside_selection(action)),
        }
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
        changed.hide_chrome_for_typing(&action);
        let taken = match action {
            Action::Named(named) => changed.apply_named_by_control(named, &mut applying)?,
            Action::NamedByKey(named) => changed.apply_named_by_key(named, &mut applying)?,
            Action::PlaceCaretAtLaunch(caret) => changed.place_caret_at_launch(caret),
            Action::FocusWindow(focused) => changed.focus_window(focused),
            Action::ShowToolbar => changed.set_toolbar(ToolbarShowing::Shown),
            Action::HideToolbar => changed.set_toolbar(ToolbarShowing::Hidden),
            Action::Press { selection, button } => changed.press(selection, button, &mut applying),
            Action::ReleasePress => changed.release_press(),
            Action::DragSelection(selection) => changed.drag_selection(selection),
            Action::ToggleCheckedAt(item) => changed.toggle_checked_at(item, &mut applying)?,
            Action::LiftListItem(item) => changed.lift_list_item(item),
            Action::DropListItem { gap, indent } => {
                changed.drop_list_item(gap, indent, &mut applying)?
            }
            Action::PutBackListItem => changed.dragged_list_item.take().is_some(),
            Action::SelectFromPlatform(selection) => changed.select_from_platform(selection),
            Action::Type { over, text } => changed.type_text(over, &text, &mut applying)?,
            compose @ Action::Compose { .. } => {
                changed.compose_from_platform(compose, &mut applying)?
            }
            Action::EndComposing => changed.end_composition(&mut applying)?,
            Action::FinishComposing => changed.finish_composition(&mut applying)?,
            Action::PasteArrived(fragment) => changed.put_fragment(fragment, &mut applying)?,
            Action::CutWritten(cut) => changed.delete_cut(cut, &mut applying)?,
            Action::EditMenuWanted { after_tap_in_place } => {
                changed.edit_menu_wanted(after_tap_in_place)
            }
            Action::StartPlatformSelectionDrag
            | Action::EndPlatformSelectionDrag
            | Action::StartKeyboardCaretFloat
            | Action::EndKeyboardCaretFloat => changed.apply_platform_gesture(&action),
            Action::GoToNote(note) => changed.go_to_note(note, &mut applying)?,
            Action::SwitchNotebook(notebook) => changed.switch_notebook(notebook, &applying)?,
            Action::FocusNotebookView(focused) => changed.focus_notebook_view(focused),
            Action::Search(text) => changed.search(text),
            Action::OpenSearchHit(found) => changed.open_search_hit(found, &mut applying)?,
            Action::SetWrittenDay { note, day } => written_day::set(note, day, &mut applying),
            Action::ShowChrome
            | Action::RestChrome
            | Action::KeepSidebarInFull(_)
            | Action::SettleSidebars(_) => changed.apply_chrome_action(&action),
        };
        changed.remove_blank_note_left(self.selection(), &mut applying);
        *self = changed;
        Ok(applying.finish(taken))
    }

    const fn set_toolbar(&mut self, toolbar: ToolbarShowing) -> bool {
        self.toolbar = toolbar;
        true
    }

    const fn set_selection(&mut self, selection: Selection) {
        self.selection = Some(SelectionWithCaretGoal::new(selection));
    }
}

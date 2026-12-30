# The interface model and applying an action

What the interface model holds, the interface of applying an action, every action and the input that turns into it,
what stays outside the model, and the stages of the move. ADR 0014 holds the five rules and why. Tickets #94 to #97
build it, and the toolbar's rules (#98, #99), the keys for a note's ends (#100) and the hidden caret in an unfocused
window (#101) are written on top of it.

The shell, in this note, is `notebook-app` as it becomes: it routes input to the gestures and controls that turn it
into actions, applies the actions, and carries out what they give back. The facts about today's code were read on
20 November 2026 at `2aa8c96`.

## The model

`InterfaceModel`, in `notebook-editor`, holds what the app holds about what the person is doing that is not
content. Its fields are private to the module that applies actions; it has readers for each, and
`InterfaceModel::apply` is its only method that takes it mutably. It is made with `new` when the app is made; making
it is not a change. The text size is not in it: it is a setting the open library holds (`docs/design/settings.md`,
"How a change flows"), which `apply` reads through `LoadedNotebook::settings`.

| Field | Type | What it holds | Today |
|---|---|---|---|
| The selection | `Option<SelectionWithCaretGoal>` | The selection, with the caret goal private to it. `None` until the caret is placed at launch. | `selection`, `caret_goal` |
| Whether the selection is drawn | `SelectionShowing` | `Drawn`, or `Ended` once it ended with the text input, which the platform ended, or the app stopped on a host whose platform runs the selection gestures, and left a caret that is not drawn, until the selection is set again. | new (#948) |
| The typing format | `Option<Formats>` | The formats the next typed character takes, when a format action at a caret set them. `None` means the formats of the text before the caret. | `held_typing_format` |
| Composing text | `Option<Composition>` | The input method's open composition (below). | `composition` |
| The toolbar | `ToolbarShowing` | Whether the toolbar shows: `Hidden` or `Shown`. | `toolbar.offered` |
| The dragged list item | `Option<BlockId>` | The list item lifted by a list drag, from its lift to its drop or until it is put back. | part of `list_drag` |
| The platform's selection drag | `Option<PlatformSelectionDrag>` | From the start of a finger's drag of the selection by a gesture of the platform's until it ends: whether the toolbar showed as it started, and whether the platform wanted its edit menu during it. | new (#87) |
| The keyboard's caret float | `bool` | From the keyboard beginning to float the caret, as the person holds its space bar and drags, until the finger lifts. | new (#87) |
| Window focus | `bool` | Whether the window has the keyboard's focus. `false` until the host says so. | part of `caret_blink` |

Phase 2 adds the open sidebars and their arrangement, the current notebook, the note order, the search text, what the
note list shows, how dates read and the chrome, with the actions that change them: `docs/design/sidebars.md`, "What
joins the interface model".

With every field written by one function, two checks that exist only because of back doors go: the held typing
format no longer records the caret it was set at to notice that something else moved the caret, and the toolbar no
longer has to be withdrawn from each handler that might move the selection. Applying an action lets go of the typing
format whenever the action sets the selection by anything but typing, unless the platform sets it to the caret it
already is.

### The selection's own type

```rust
/// The selection, with the caret goal that moving up and down keeps.
pub struct SelectionWithCaretGoal {
    selection: Selection,
    caret_goal: Option<f32>,
}

impl SelectionWithCaretGoal {
    /// The selection, with no caret goal.
    pub const fn new(selection: Selection) -> Self;
    pub const fn selection(&self) -> Selection;
    /// The selection after `movement` over `blocks`, extending it or making it a caret, as `move_selection` does
    /// today: moving up or down keeps the caret goal, and any other movement sets none.
    pub fn moved(&self, blocks: &[CaretBlock<'_>], movement: CaretMovement, extend: bool) -> Option<Self>;
}
```

The caret goal is never read or set from outside: `moved` is the only way to a value with one, and every other way
of setting the selection goes through `new`, so the goal clears itself whenever the selection is set by anything
but a move up or down. A change of the text size makes a new value with `new`, since the goal is in pixels of the
old size. `move_selection` and `SelectionMove` become `moved`.

### Composing text

```rust
/// An input method's composing text: shown in a block as if it were typed there, and not in the block until the
/// composition ends.
pub struct Composition {
    replaced: TextRange,
    text: String,
    clauses: Vec<ComposingClause>,
    selection_before: Option<Selection>,
    formats: Formats,
    finishes_deletion: bool,
}
```

`replaced` is the text the composing text replaces, as text positions in the block the library holds, so it is
checked once, when the composition opens; its block is the composing block. The composition lives in the interface
model. The library holds the block without it until the composition ends,
when applying the action that ends it makes one edit, so a composition is one edit and one undo step however many
times the input method changes it. The block drawn while composing, `shown_block` in today's `OpenComposition`, is
not stored: the composing block is the loaded block with `replaced` taken out and `text` put in, worked out from the
model by `Composition::shown_block(&self, block: &Block) -> Block`, which drawing, laying out and the text input
document's questions all call. The shell lays the shown block out again when the composition changes, as a cache.

Text positions that a text input call names in the composing block are in the shown text, as the input text the
platform reads holds it. Applying an action moves them back to the stored block's text by the composition's growth.

## Applying an action

```rust
impl InterfaceModel {
    /// Applies `action` over `notebook`: changes the model, plans the edits it makes, and gives back the changes to
    /// the content and what to ask of the host, in order. When the action needs blocks that are not loaded, it
    /// changes nothing and says which to read.
    pub fn apply(
        &mut self,
        action: Action,
        notebook: &mut impl LoadedNotebook,
    ) -> Result<Applied, ReadFirst>;
}

/// What applying an action reads, and the ids it is given for what it makes.
pub trait LoadedNotebook {
    /// The loaded blocks, in notebook order, with whether they reach either end of the notebook.
    fn run(&self) -> LoadedRun<'_>;
    /// The list numbering in force before the first block of `run`, counted from the blocks above it.
    fn list_numbering_before_run(&self) -> ListNumbering;
    /// The loaded blocks that are laid out, as moving the caret sees them.
    fn caret_blocks(&self) -> Vec<CaretBlock<'_>>;
    /// The notebook's notes in order, each with its block count.
    fn notes(&self) -> &[NoteBlockCount];
    /// The patch Undo would apply, or why there is none.
    fn step_to_undo(&self) -> StepPatch<'_>;
    /// The patch Redo would apply, or why there is none.
    fn step_to_redo(&self) -> StepPatch<'_>;
    /// The reads already made for the action being applied.
    fn reads_made(&self) -> &[ReadFirst];
    /// An id for a block the action makes.
    fn new_block_id(&mut self) -> BlockId;
    /// An id for a note the action makes.
    fn new_note_id(&mut self) -> NoteId;
}

pub enum StepPatch<'a> {
    NoStep,
    NotLoaded,
    Ready(&'a Patch),
    /// The step is the deletion of a note, which changes no block (#693).
    NoteDeletion(Selection),
}

pub struct Applied {
    /// Whether the action applies here at all, so that a key that named it is not passed on.
    pub taken: bool,
    /// The changes to the content, in order.
    pub changes: Vec<ContentChange>,
    /// What to ask of the host and of the notebook view, in order.
    pub asks: Vec<Ask>,
}

pub enum ContentChange {
    /// Apply the planned edit and record it as an undo step, joined to the open one as `joining` allows.
    Edit { planned: PlannedEdit, joining: StepJoining },
    /// Apply the planned edit, which removes an untouched blank note the selection left, without recording an undo
    /// step, and let go of the undo steps that can no longer be made (#135, #692, `docs/design/sidebars.md`, "Blank
    /// notes").
    RemoveUntouchedNote(PlannedEdit),
    /// End the open undo step.
    EndUndoStep,
    /// Join the latest undo step to the one before it.
    JoinLatestUndoSteps,
    /// Apply the patch that `step_to_undo` gave, or bring back the note whose deletion it named.
    Undo,
    /// Apply the patch that `step_to_redo` gave, or delete the note it named again.
    Redo,
}

pub enum Ask {
    /// Move the viewport as little as it must to show the text position, above an on-screen keyboard.
    Reveal(TextPosition),
    /// Jump the viewport to the start or the end of the notebook.
    JumpToNotebookEnd(NotebookEnd),
    /// Jump the viewport so that as much of the note as fits shows between what the platform covers at its top and at its
    /// foot, with as much of the note's top margin as that leaves room for, and at least one line of it.
    JumpToNoteView(NoteId),
    /// Write the content to the clipboard, and for a cut, delete the selection once it is written.
    WriteClipboard { content: ClipboardContent, cut: Option<TextSelection> },
    /// Read the clipboard, to paste what it holds: as it was copied, or its words in the formats at the caret.
    ReadClipboard(PasteStyle),
    /// Show the platform's edit menu.
    ShowEditMenu,
    /// Tell the platform the composition ended, when the app ended it.
    EndPlatformComposing,
    /// Tell the platform's text input that the selection changed, or the text and the selection.
    TellTextInput(TextInputChange),
    /// Tell the platform's text input, once it has finished the typing it is making, that the text and the
    /// selection are not what the typing left: the app changed them further, as when a typed list marker starts a list,
    /// or refused the typing, as over a note date selected alone.
    TellTextInputAfterTyping,
    /// Raise the platform's on-screen keyboard, so that the person can type at the caret at once.
    RaiseKeyboard,
    /// Give the keyboard's focus to the notebook view.
    FocusNotebookView,
}

pub enum ReadFirst {
    /// The blocks the selection is in, which were let go of while the person scrolled away.
    Selection,
    /// A screen of blocks past the loaded ones, when the text position is in the first or last loaded block.
    BlocksBeside(TextPosition),
    /// The first screen of the notebook, in place of the loaded blocks.
    NotebookStart,
    /// The last screen of the notebook, in place of the loaded blocks.
    NotebookEnd,
    /// The whole of a note, in place of the loaded blocks.
    WholeNote(NoteId),
    /// The rest of the notes the selection is in, added to the loaded blocks.
    RestOfNotes(Selection),
    /// The notes of the step to undo, as `OpenLibrary::read_to_undo` and `read_on_to_undo` read them.
    UndoStep,
    /// The notes of the step to redo.
    RedoStep,
}
```

What a caller must know beyond the types:

- **It is pure.** The same action on the same model over the same loaded blocks, ids and reads gives the same model,
  changes and asks. It never reads a clock: an action that needs a time carries it.
- **A refusal changes nothing.** When it gives `ReadFirst`, the model is as it was. It never gives a read that is in
  `reads_made`, so the shell's loop of reading and applying again ends after at most one read of each kind.
- **Edits are planned inside it**, by `notebook-editing`'s `plan_edit`, which is pure. The selection afterwards is
  the last patch's selection, so it reaches the model in the same call that makes the edit, with no second action.
  An action that makes more than one edit, such as typed text holding line breaks, plans each on the loaded blocks
  as the edits before it leave them: at its second edit it copies the loaded blocks and applies each patch to the
  copy with `apply_patch`, the one applier. One edit, as for every key, copies nothing. (#94's text has
  `notebook-app` plan the edit; planning it here is what brings the selection afterwards into the model in the same
  call.)
- **The changes are in order** and are made in that order: an undo step that ends before an edit is before it.
- **It ends the open composition first** for every named action, `Press`, `PasteArrived` and `CutWritten`, as one
  `Alone` edit with `Ask::EndPlatformComposing`, where today's handlers call `end_composition_for_own_change`. The
  other actions leave it open.
- **It asks for no frame.** The shell asks for one whenever an action changed the model, made a change or asked
  anything.

The shell compares a few fields before and after, and follows them, so that no ask repeats what the model shows: the
toolbar
shown on a finger's host has the clipboard checked for Paste; the toolbar hidden has its control forget its place;
a changed selection or an edit restarts the caret's blink, and the first selection starts text input; a changed
composition lays its block out again as shown.

### How the shell uses it

```rust
fn apply_action_after(&mut self, action: Action, mut reads_made: Vec<ReadFirst>, time: HostTime) -> EventOutcome {
    let before = Watched { action, model: self.model.clone(), place_to_keep };
    loop {
        match self.apply_over_loaded_notebook(before.action.clone(), &reads_made) {
            Err(read) => {
                self.read_first(read);
                reads_made.push(read);
            }
            Ok(applied) => return self.carry_out(applied, &before, time),
        }
    }
}
```

`Watched` keeps the action and the model from before it, which the shell compares with the model afterwards, and,
for an action that may change the settings, the viewport anchor to keep should the text size change. `apply_over_loaded_notebook` makes the app's adapter of
`LoadedNotebook` and applies the action over it. `read_first` asks the library and waits for storage, as the handlers do today. `carry_out` makes each change through the
open library (`apply_edit`, `remove_untouched_note`, `end_undo_step`, `join_latest_undo_steps`, `undo`, `redo`,
`set_written_day`), lays the changed
blocks out and updates the notebook view as `apply_with_layout` does today without its write to the selection,
carries out each ask, follows the watched fields and asks for a frame. The app's adapter of `LoadedNotebook`,
`AppNotebook`, borrows the open library, the layouts and the ids; the tests' fixed notebook, with literal blocks and
layouts, is the other.

### Why this shape

One method and one trait stand in front of every rule about the interface: what a key does at a caret and over a
selection, what ends an undo step, when the toolbar shows, what composing does to the selection. Deleting it would
put that behaviour back into the handlers it came from, 14 writes to the selection and 7 ends of an undo step. The
trait has two adapters, the app's and the tests', so it is a real seam: tests in `notebook-editor`'s test program give
an action, a model and literal blocks, and compare the model afterwards, the changes and the asks with literals,
with no host and no window.

What it is given is what it decides from and nothing more. It is given no notebook view: an action that needs a
place on screen, such as a press, arrives with the text positions the input side worked out, and an ask that moves
the viewport names a text position or a note, not an offset.

## Every action

`Action` is widened. Today's `Action`, the one with names, becomes `NamedAction`, unchanged and still `Copy`: the action
table, keys, text commands, toolbar controls, the menu bar, the new note control and scripts name a `NamedAction`.
`Action` is `Named(NamedAction)`, `NamedByKey(NamedAction)` or one of the actions without a name, which carry data that
input made. A key, a text command or a choice from the menu bar gives `NamedByKey`, which applies the named action as
`Named` does and, when the action moves the caret (`NamedAction::moves_caret`), hides the toolbar first, whether or not
the caret can move. A control, the new note control and the pull give `Named`, which leaves the toolbar as the action
does, so the toolbar's own Select All keeps it shown.

### Actions with a name

| Action | Name | What applying it does |
|---|---|---|
| `Move(movement)`, `Extend(movement)` | "move left", "extend selection up" and so on | Reads `BlocksBeside` the head and the anchor. Sets the selection to `moved`; asks `Reveal` of the head and `TellTextInput`. From a key, hides the toolbar. |
| `MoveToNotebookEnd(end)` | "move to notebook start", "move to notebook end" | Named by Cmd+Home and Cmd+End, Ctrl+Home and Ctrl+End on Linux. Reads `NotebookStart` or `NotebookEnd`. A caret at the first block's start or the last block's end; asks `JumpToNotebookEnd`, `TellTextInput`. From a key, hides the toolbar. |
| `MoveToNoteEnd(end)`, `ExtendToNoteEnd(end)` | "move to note start", "move to note end", "extend selection to note start", "extend selection to note end" | Reads `RestOfNotes` of a caret at the head when that end of the head's note is not loaded, and so keeps the selection's blocks loaded as it grows. Sets the head to the start of the note's first block or the end of its last, or, when the head is already there, of the note before or after, reading `RestOfNotes` of a caret in that note's loaded block when its end is not loaded; at the first note's start and the last note's end it stays. `MoveToNoteEnd` makes the selection a caret there, `ExtendToNoteEnd` keeps the selection anchor. Asks `Reveal` of the head and `TellTextInput`. From a key, hides the toolbar. Its keys are Cmd+Up and Cmd+Down, Ctrl+Up and Ctrl+Down on Linux, with Shift to extend; the platform's moves to the document's ends name it too. |
| `SelectAll` | "select all" | Reads `WholeNote` of the head's note. Selects all of it, with its note date when that shows; in a note with no text it leaves a caret. Asks `TellTextInput`. From a key, hides the toolbar. |
| `SplitBlock` | "split block" | `EndUndoStep`, then types a line break over the selection, as `Type` does, so that Return starts an undo step that the typing after it joins. |
| `Delete(movement)` | "delete backward" and so on, and "delete to line start" | Reads `BlocksBeside`. A `Deleting` edit of `deletion`, or of the selection's text across blocks; asks `Reveal`, `TellTextInput(TextAndSelection)`. From a key, hides the toolbar. Deleting to the line start (`LineStart`) deletes from the caret back to the start of the line as laid out that the caret is drawn on, as `NSTextView`'s `deleteToBeginningOfLine:` does, and is an `Alone` edit, an undo step of its own; at a line's start it deletes nothing, joins nothing and keeps a list item's kind, and still answers handled, so that no platform deletes by a rule of its own. Its keys are Cmd+Backspace, which is also an iPhone's with a hardware keyboard, and Shift+Ctrl+Backspace on Linux, the key GTK's text views give deleting to a paragraph's start; `deleteToBeginningOfLine:` names it too. |
| `Cut`, `Copy` | "cut", "copy" | Lifts the selection's fragment, with its plain text beside it, whose numbered items count on from `list_numbering_before_run`, and, when the selection holds a note date, the plain text without the note dates as a third representation, `com.maoniva.notebook.text-without-note-dates`, and asks `WriteClipboard`, with `cut` holding the selection for Cut. Changes nothing until the clipboard answers. Carrying the ask out tells the toolbar's control that the clipboard holds a paste. |
| `CopyAsMarkdown` | "copy as markdown" | Asks `WriteClipboard` of the selection as Markdown, in plain text alone, numbered as Copy's plain text is. Does nothing when that Markdown is empty, as of spaces or of blank body blocks alone. Its keys are Option+Cmd+C, and Ctrl+Alt+C on Linux. What it writes is in `docs/design/toolbar.md`, "Copy as Markdown". |
| `Paste` | "paste" | Asks `ReadClipboard(Copied)`. |
| `PasteAndMatchStyle` | "paste and match style" | Asks `ReadClipboard(AtTheCaret)`, which reads a copy's text without its note dates (`com.maoniva.notebook.text-without-note-dates`) where the clipboard holds that and plain text otherwise, never a fragment, and comes back as `PasteArrived(Text)`: each line is a body block in the formats typing at the selection would take, put in as a paste and so starting no list, also where the text is a whole list marker. The typing format is kept until then. Its keys are Option+Shift+Cmd+V, and Ctrl+Shift+V on Linux. |
| `Undo`, `Redo` | "undo", "redo" | Reads `UndoStep` or `RedoStep` while the step is `NotLoaded`. `ContentChange::Undo` or `Redo`; the selection becomes the patch's, or the nearest place left when its block is gone ("Where Undo leaves the caret"); asks `Reveal`, `TellTextInput(TextAndSelection)`. |
| `ToggleFormat(format)` | "bold" and so on | At a caret, sets the typing format. Over characters, an `Alone` edit of `format_toggled`; asks `Reveal`, `TellTextInput(TextAndSelection)`. The toolbar stays. |
| `SetKind`, `ToggleListKind`, `ToggleChecked`, `Indent`, `Outdent`, `MoveBlocks` | "large heading", "bullet", "check or uncheck", "indent", "move blocks up" and so on | Reads `BlocksBeside`. An `Alone` edit of `kind_edit`, `indent_edit` or `move_edit`; asks `Reveal`, `TellTextInput(TextAndSelection)`. Taken even when it makes no edit. |
| `NewNote` | "new note" | Reads `NotebookEnd`, then `WholeNote` of the newest note when it is untouched and not wholly loaded. Goes to the newest note when it is untouched, a blank note that never held text, or makes an `Alone` edit of `AddNote`, an undo step of its own (#692); a caret in its first block, and hides the toolbar; asks `JumpToNoteView`, `Reveal` of the caret, `TellTextInput` and `RaiseKeyboard`, so that typing goes into the note at once. The notes sidebar's New Note button names it too. |
| `Cancel` | "cancel" | Puts the dragged list item back. With no list item dragged, hides the toolbar and keeps the selection, and is taken only when the toolbar showed (#99). |
| `ChangeTextSize(change)` | "larger text size" and so on | Gives a `SettingChange` of `text_size`: of the current notebook's value when it holds one and of the library's otherwise, one pixel larger or smaller within 10 to 32, or cleared for the default; makes the selection's caret goal none. |
| `ToggleCheckSpelling`, `ToggleCorrectSpelling` | "check spelling", "correct spelling" | Gives a `SettingChange` of the library's `check_spelling` or `correct_spelling` to the other of on and off (`docs/design/spelling.md`, "The two switches"). No key names them: the menu bar's Spelling submenu does, wherever the keyboard's focus is. |
| `ToggleCapitalizeSentences` | "capitalize sentences" | The same of `capitalize_sentences` (`docs/design/spelling.md`, "The capitals switch"). No key and no menu names it: the info sidebar's Auto-Caps button does. |
| `ShowEditMenu` | "show edit menu" | Hides the toolbar and asks `ShowEditMenu`. It is the toolbar's more menu item, named so that the toolbar names it like any control; today the menu's button sends `AppNews::EditMenuAsked`. |

After every action, named or not, that moved the selection from one note into another with no edit but making a note, or
by a Redo that brings a note back, `apply` removes the note it left when that note is untouched, no edit changed it
together with another note and it is wholly loaded, with a `ContentChange::RemoveUntouchedNote` after the action's own
changes (#135, `docs/design/sidebars.md`, "Blank notes").

An edit that leaves every block as it is, as replacing a word with itself does, is no `ContentChange`: it records no
undo step and keeps Redo, and the selection still goes where the edit puts it. The undo steps drop a step whose edits
cancel out, and the two steps of a single character put in, typed, composed or pasted, and then deleted, and bring back
the Redo there was before (`UndoSteps::record`). A character is a grapheme cluster, such as a letter with its accents or
an emoji of several code points. `notebook-editing` finds it in the text itself, since it knows no layout; Backspace
deletes what the layout draws as one cluster (`character_before` in `text-layout`), which is the same unless fonts split
one, and then both steps stay. They also stay when the edit that put the character in left the caret anywhere but after
it, and when cancelling a later step, Undo or Redo made the character's step the latest again, so that of letters typed
as steps of their own and then deleted, Undo brings back all but the last (#732). Longer text typed in one step and then
deleted stays two steps, so that Undo can bring it back, and so do a Return taken back with Backspace and a character
deleted and then typed again, where each Undo changes something (#691).

After every action but `Compose` that moved the selection and made no change to the content, `apply` makes an
`EndUndoStep`, since a caret moved by anything but the typing ends the undo step (#690). A platform that only repeats
the caret's place moves nothing, so it ends nothing.

**A note's deletion is an undo step** of its own (#693; `docs/design/sidebars.md`, "Deleting and Recently Deleted").
It changes no block, so the library keeps it without a patch: `StepPatch::NoteDeletion` gives the selection from before
the deletion for Undo, and from after it for Redo. An untouched note that Undo of a deletion leaves vanishes as one left
by a press does, since it is the one a notebook got in place of its only note. The app carries it out on `OpenLibrary`
(`undo_note_deletion`, `redo_note_deletion`) and saves at once, as deleting and restoring do.

**Undo and Redo off the notebook view.** Their keys and the menu bar's items act wherever the keyboard's focus is but in
a text field or a dialog (`NamedAction::applies_while_another_control_has_the_focus`), so a note deleted from the note
list comes back from there. The focus stays where it was.

**Where Undo leaves the caret.** Undo and Redo put back the step's selection, whose note the app reads when it is not
loaded: an undo step keeps the note its selection was in before it (`UndoStep::note_before`), and the one it was in
after it (`UndoStep::note_after`), so that Redo puts the caret in that note even when its block went since (#744). The
step of a note's deletion keeps the notes of both ends of its selections (`SelectionsOfDeletion`), and the app reads
the blocks between them, so that a selection across notes comes back whole when its anchor was loaded at the deletion
(`docs/not-yet.md`). When the block is gone, as with an untouched note that was left or a note another device removed,
the app (`shell/undoing.rs`) puts the caret at the start of the block's note, or at the start of the note that Undo of a
deletion brings back, or leaves the selection where it was before the Undo, or puts the caret beside the note the step
removed, or at the start of the first note when it removed none, in that order, so that the caret is always in a note
that is there (#692). The note brought back comes before the selection from before the Undo because that selection can
be in the blank note the notebook got meanwhile, which vanishes with the Undo while untouched (#693).

**Where Undo puts a note back.** A note that Undo or Redo of an edit puts back goes where the note order places it
among the notes held now (`places_in_note_order` in `notebook-library`), and not beside the note it stood beside, since
another note may belong between the two by then: one from another device, or one whose written day changed. Only in the
modified order does it stay beside a note the step changes too, since the Undo modifies both and the next save moves
both to the notebook's end (#744). Which of the two comes first there is not kept (`docs/not-yet.md`). The selection
Undo puts back then runs over a note that came between its ends, which is shown selected ([open question
0021](../open-questions/0021-a-note-that-came-inside-the-selection-undo-puts-back.md)).

Every named action but the moves of the notebook's ends, new note, undo, redo, text size and cancel first reads
`Selection` when the selection's blocks were let go of, as `acts_on_selection` says today.

**Before every action** `apply` takes two steps for the note dates a selection holds (`docs/design/settings.md`, "The
note date in a selection"). A selection end at the start of a note date that no longer shows becomes its note's first
text position. Then, when a note date alone is selected, an action that edits the selected text, such as `Type`, `Cut`
or `ToggleFormat`, changes nothing and counts as taken; one from the platform's text input asks
`TellTextInputAfterTyping`, so that the platform reads the unchanged text again. After an edit that keeps the selection,
such as a format, a kind or a checkbox, an end at the start of a note date stays there while it is still beside its
note's first text position.

### Actions without a name

| Action | Sent by | What applying it does |
|---|---|---|
| `PlaceCaretAtLaunch(TextPosition)` | The shell, once the notebook view opens with no selection | A caret there, or at the start of its note when the note is blank, with `Reveal` asked when the caret moved to that start. At a blank note that no sidebar covers on the strip it asks `FocusNotebookView`, when the notebook view lacks the keyboard's focus, and `RaiseKeyboard`. |
| `Press { selection, button }` | A press, by the pointer selecting gesture, with the selection it makes: a caret, a word or a block, or extended from the anchor with Shift | Sets the selection, `EndUndoStep`, lets go of the typing format; asks `TellTextInput`. A primary press that leaves a caret or a note date alone hides the toolbar and one that selects characters leaves it as it was; a secondary press selects the word or note date under it, or puts a caret there, and hides it (#1094). Where the host's spell checker also replaces, one on an underlined misspelled word is `SelectMisspelledWord` instead. |
| `SelectMisspelledWord(selection)` | A right-click on an underlined misspelled word, or a finger's tap on a misspelled one, with the word (`docs/design/spelling.md`, "The menu on the Mac" and "The iPhone"); also a remote change that carries the word along under its menu or bar, with the selection in the direction it had | Sets the selection to the word, `EndUndoStep`, lets go of the typing format and hides the toolbar; asks `TellTextInput` |
| `MakeReplacements { replacements, caret, known_to_text_input }` | A suggestion chosen in the context menu or the spelling bar, with `caret: AfterNewText`; what the platform puts in place of text just typed, with `caret: KeptInText`; and `replace_range_as_own_step`, with `caret: AfterNewText` and `known_to_text_input` true, as it is for no other | Puts each text over its range with the formats of the first character it replaces, all as one undo step of its own; asks `TellTextInput` unless `known_to_text_input`. `AfterNewText` puts the caret after the new text, hides the toolbar and asks `Reveal`, and keeps the typing format when the caret was at the end of the text replaced; `KeptInText` leaves the caret where it was in the text around the replacements, or at the end of the new text when it lay in what was replaced (`docs/design/spelling.md`, "Platform replacements") |
| `DragSelection(Selection)` | The pointer selecting gesture, as the pointer moves, and as the step before drawing scrolls at an edge | Sets the selection; asks `TellTextInput` when it changed. Hides the toolbar when a note date alone is selected. |
| `MoveNoteDateEnds(Selection)` | The shell, after a remote change put another block first in the note of a selection end at a note date | Sets the selection, whose ends at note dates are named by their notes' new first blocks, and lets go of the typing format; asks `TellTextInput`. The toolbar stays as it was. |
| `SelectFromPlatform(TextSelection)` | The text input document's `set_selection`, and the platform's own selection gestures | Sets the selection, keeping the typing format only at the caret it was set at. An end at the start of a note date stays there when the platform sets it at that note's first text position, but for a caret set over a selection, which is a caret in the text. Hides the toolbar when the selection changed (#98), unless the keyboard floats the caret. |
| `Type { over, text }` | `replace_range`, with the range as text positions; `SplitBlock` too | Below. |
| `Compose { over, text, selection_in_text, clauses }` | `set_composing` | Below. |
| `EndComposing` | `end_composing` | Puts the composition in as one `Alone` edit, joined to the step before with `JoinLatestUndoSteps` when it finishes a deletion and changed something, and keeps the selection the input method left. |
| `FinishComposing` | The shell, before a press on a list marker, leaving the screen and closing | As `EndComposing`, and asks `EndPlatformComposing`, since the app ended it. |
| `ToggleCheckedAt(BlockId)` | A click or tap on a checkbox list item's list marker | An `Alone` edit of `SetChecked` on that item; asks `TellTextInput(TextAndSelection)`. The selection stays. The key's `ToggleChecked` and this make the same edit. |
| `LiftListItem(BlockId)` | The list drag gesture, when the item lifts | Sets the dragged list item. The toolbar stays as it was, so that Escape, which puts the item back first, leaves it shown (#99). |
| `DropListItem { gap, indent }` | The list drag gesture, on release | Lets go of the dragged list item, and makes an `Alone` edit of its landing at `gap` and `indent`, from `lift_list_item` over the run, when it lands somewhere new; asks `TellTextInput(TextAndSelection)`. |
| `PutBackListItem` | The list drag gesture, when the platform cancels the touch or a second finger lands; `Cancel` too | Lets go of the dragged list item. |
| `PasteArrived(Pasted)` | The shell, when the clipboard's reply holds a fragment or plain text, read as the paste's `PasteStyle` asks | Reads `BlocksBeside`. An `Alone` edit of `PutFragment` over the selection, with ids from `new_block_id`; asks `Reveal`, `TellTextInput(TextAndSelection)`. Lets go of the typing format. |
| `CutWritten(TextSelection)` | The shell, when the clipboard says a cut's content is written | When the selection is still the one cut, an `Alone` edit that deletes it; asks `Reveal`, `TellTextInput(TextAndSelection)`. |
| `FocusWindow(WindowFocus)` | The shell, on the host's `WindowFocus` | Sets window focus, `Gained` or `Lost`. Drawing leaves out the caret while it is lost (#101). |
| `ShowToolbar` | The shell, for #99's mouse move while the selection holds characters | Shows the toolbar. |
| `HideToolbar` | The shell, for a scroll by the person, a scroller dragged or decelerating, and a finger touching down outside the toolbar and, where the platform runs the selection gestures, outside the text | Hides the toolbar. |
| `EditMenuWanted { after_tap_in_place }` | The host's `EditMenuWanted`, at each moment the platform would show its own edit menu | Shows the toolbar, but hides it when `after_tap_in_place`, the selection is a caret and the toolbar shows (#98, `docs/design/toolbar.md`). During the platform's selection drag it shows nothing, and notes that it came. |
| `StartPlatformSelectionDrag` | The host's `PlatformSelectionDragStarted`, on a host whose platform runs the selection gestures | Starts the platform's selection drag, noting whether the toolbar showed, and hides the toolbar. |
| `EndPlatformSelectionDrag` | The host's `PlatformSelectionDragEnded`, when the finger lifts or the platform takes it | Ends the platform's selection drag, and shows the toolbar when it showed as the drag started and the selection holds characters, or when the platform wanted its edit menu during the drag; taken only during a drag (`docs/design/toolbar.md`). |
| `StartKeyboardCaretFloat`, `EndKeyboardCaretFloat` | The host's `KeyboardCaretFloatStarted` and `KeyboardCaretFloatEnded`, on a host whose platform runs the selection gestures | Starts or ends the keyboard's caret float. While it lasts, `SelectFromPlatform` leaves the toolbar as it is, and the toolbar keeps its place (`docs/design/toolbar.md`). |
| `EndSelection` | The host's `TextInputEnded`, and the shell as it stops text input on a host whose platform runs the selection gestures, as for a pan to a sidebar | Finishes the composition, hides the toolbar, and makes the selection a caret at its selection head that is not drawn. Until the selection is set again `EditMenuWanted` shows nothing. With no selection it places none, and is not taken. |

**`Type { over, text }`** replaces `over` with `text`. With no composition open, it selects `over` first, the way
`select_from_to` does today; a range that is exactly one line break between two blocks is an edit of
`JoinBlock`, and otherwise each piece of `typed_pieces` is an edit, a line break splitting the block in a `Typing` one.
The others are `Deleting` when `text` is empty, `TypingNewWord` when it holds the first letter of a word, and otherwise
`Typing`. A word starts at any character that is not white space, a quotation mark too, after white space or at the
block's start, so text with no spaces never reaches the end a step has after ten seconds, and text that comes in one
piece with the space before its word goes whole into the new step. Text with a line break makes `EndUndoStep` first, as
Return does. A range that is neither the selection nor, for a deletion, beside the caret is a replacement the platform
makes in text already typed, such as a corrected word: an undo step of its own, with `EndUndoStep` before and after it.
iOS's replacements come by `replace_range_as_own_step` and turn into `MakeReplacements` instead
(`docs/design/spelling.md`).
An edit that is refused ends no step. Undoing the edit, or a composition over text already typed, puts back the
selection from before the platform asked, not `over`. With a composition open: when `over` covers it, the composition is
let go of and the text goes in with `EndUndoStep` before and after it, and `JoinLatestUndoSteps` after when the
composition finishes a deletion and the text changed something; when `over` lies beside it in its block, the text goes
in and the composition opens again over the same text; otherwise the composition ends first. It asks `Reveal` of the
head and hides the toolbar. The platform made the change, so it asks no `TellTextInput`.

With no composition open, a space, or a whole list marker with its space, that leaves exactly the marker and the space
between a body block's start and the caret starts a list: `SetKind`, to the kind `kind_of_typed_list_marker` gives, and
a `ReplaceText` that takes the marker out follow as `Alone` edits joined with `JoinLatestUndoSteps`, so one Undo gives
the marker and its space back as body text. Any other text starts none, such as the `. ` a platform puts in for two
spaces. It asks `Reveal` of the caret again. The app made this change and not the platform, so it asks
`TellTextInputAfterTyping`, which the shell carries out with the next frame that finds no composition open, once the
platform's call has returned.

**`Compose { over, text, selection_in_text, clauses }`** opens or changes the composition. Line breaks are taken out
of the text. Empty text over a range deletes the range; empty text with a composition open puts the caret at the
range's start. Over a range across blocks, it first makes `EndUndoStep` and a `Deleting` edit that deletes the range,
and the composition opens at the caret it leaves, finishing that deletion. The selection becomes `selection_in_text`
within the composing text, and the toolbar hides. It asks `Reveal` of the head.

### What each input turns into

The input side, the gestures in `notebook-editor` and the routing in `notebook-app`, reads the model, the notebook
view and the layouts, and changes nothing but its own gestures' state. It hands each action to `apply`.

| Input | Turns into |
|---|---|
| A key | `NamedByKey` of the named action `action_for_key` finds under the host's key conventions, or nothing, and the key goes on to the platform |
| A text command | `NamedByKey` of the named action `action_for_text_command` finds, or nothing |
| A choice of a menu bar item | `NamedByKey` of the named action the item names, or nothing where that action's key is ignored; while a dialog is open or a text field has the focus, an item of the menu bar's Edit menu outside its Spelling submenu is taken as its key instead |
| `replace_range(range, text)` | `Type { over, text }`, with the range turned into text positions through `InputText` |
| `replace_range_as_own_step(range, text)` | `MakeReplacements`, its range turned the same way, or `Type` where `docs/design/spelling.md`, "The iPhone", says so |
| `set_composing(composition)` | `Compose`, its range turned the same way |
| `end_composing()` | `EndComposing` |
| `set_selection(selection)` | `SelectFromPlatform`, turned the same way |
| The text input document's questions (`text_in_range`, `selection`, `composing_range`, the rectangles, `offset_at_point`, `unit_boundary`) | Nothing: they read the model, the loaded blocks and the layouts |
| A primary press of the mouse on text | `Press` with a caret, after `PointerSelecting` counts it as the first click |
| A double click, a triple click | `Press` with the word or the block under the pointer |
| A press with Shift | `Press` with the selection extended from its anchor |
| A drag after a press | `DragSelection` at each move that changes it; at an edge, the step before drawing scrolls and sends the same |
| A release, a cancelled press | Nothing to the model: the gesture ends |
| A secondary press (#1094) | `HideToolbar` on the selection, and otherwise `Press` with `button` secondary, or `SelectMisspelledWord`; then the shell opens the context menu |
| An item of the context menu | The named action the menu bar's item of the same words sends, `MakeReplacements` for a suggestion, or for Look Up `HostRequest::LookUp` and no action |
| A tap or press on a toolbar control | The control's named action, on release; the press is the control's own |
| The toolbar's more menu item | `ShowEditMenu` |
| A press on the new note control, a pull past the end let go of while armed | `NewNote` |
| A click or tap on a checkbox list item's marker | `ToggleCheckedAt` |
| A click on another list item's marker | `Press` with a caret there, as today |
| A press on a marker and a move past the threshold, a hold of 400 ms with a finger | `LiftListItem` |
| A release while a list item is lifted | `DropListItem` at the place the gesture shows |
| A press on a list marker | `FinishComposing`, then the gesture waits for a move, a hold or a release |
| Escape, the platform cancelling the touch, a second finger | `Cancel` for Escape, `PutBackListItem` otherwise |
| The clipboard's reply to a paste | `PasteArrived`, or nothing when it holds nothing to paste |
| The clipboard's reply to a cut's write | `CutWritten` with the selection the cut held |
| The clipboard's reply to a check for Paste | Nothing to the model: the toolbar's control learns whether Paste shows |
| A scroll event, a scroller dragged or decelerating | `HideToolbar`, and the scroll itself to the notebook view |
| The host's `EditMenuWanted` | `EditMenuWanted` |
| The host's `PlatformSelectionDragStarted` and `PlatformSelectionDragEnded`, where the platform runs the selection gestures | `StartPlatformSelectionDrag`, `EndPlatformSelectionDrag` |
| The host's `KeyboardCaretFloatStarted` and `KeyboardCaretFloatEnded`, where the platform runs the selection gestures | `StartKeyboardCaretFloat`, `EndKeyboardCaretFloat` |
| The host's `TextInputEnded` | `EndSelection` |
| A finger touching down anywhere but the toolbar and, where the platform runs the selection gestures, the text | `HideToolbar`, and the touch goes on to whatever takes it |
| Window focus gained or lost | `FocusWindow` |
| The notebook view opening with no selection | `PlaceCaretAtLaunch`, at the caret `caret_at_launch` finds, by the rule below |
| An empty notebook after the read at launch | `NewNote`, as `give_empty_library_its_first_note` adds a note today |
| Leaving the screen, a request to close | `FinishComposing`, then the save |

`caret_at_launch` finds the caret the notebook view opens to, at launch and after a switch of notebooks alike, from
the notebook's viewport anchor and the blocks the view laid out in the viewport. A notebook that holds no block has no
anchor, and gets no caret. Otherwise the first of these that holds names the caret:

1. The notebook's last note is blank, every one of its blocks holding nothing but whitespace, the loaded blocks reach
   the notebook's end and hold the note's start, and the whole of the note's first block, top and bottom, is in the
   viewport: the start of that note. Rule 1 looks at the last note only; a caret the later rules put in another blank
   note is moved to its start, as below.
2. The anchor has no distance below the viewport top, as when the notebook opens at its end: the end of the anchor's
   block.
3. The start of the first block whose top is in the viewport, or of the anchor's block when no block's top is.

Applying `PlaceCaretAtLaunch` then puts a caret that lands in any blank note at that note's start, and asks `Reveal`
when that moved it, since rule 3 can land in a blank note's later block with its first block above the viewport. At a
blank note it also gives the notebook view the keyboard's focus, from wherever it was, and raises the keyboard, so the
person can type at once, unless a sidebar covers the notes on the strip, as after a switch of notebooks on the iPhone.

## Where today's writes go

Every direct write of the selection, with the action that writes it once the move is done. Line numbers are at
`2aa8c96`, under `crates/notebook-app/src/notebook_app/`.

| Write | What it does today | Goes to |
|---|---|---|
| `keys.rs:106` | A move or an extension of the selection | `Move`, `Extend` |
| `selecting.rs:34` | A press starts selecting | `Press` |
| `selecting.rs:102` | The selection head follows the pointer, from a drag and from each frame during an edge scroll | `DragSelection`, sent by the gesture and by the step before drawing |
| `text_input.rs:323` | Puts the selection back when a join of blocks is refused | Gone: a refused action changes nothing |
| `text_input.rs:359` | The platform sets the selection | `SelectFromPlatform` |
| `editing.rs:78` | `select_from_to`, which selects the range a replacement covers | Inside applying `Type` and `EndComposing` |
| `editing.rs:216` | `apply_with_layout` takes the patch's selection after every edit, undo and redo | Inside applying each action that makes an edit: the planned patch's selection, or the undo step's |
| `far_places.rs:49` | The caret at the notebook's start or end | `MoveToNotebookEnd` |
| `far_places.rs:77` | Select All | `SelectAll` |
| `new_note.rs:141` | The caret in the new or the blank newest note | `NewNote` |
| `view_up_to_date.rs:57` | The caret at launch | `PlaceCaretAtLaunch` |
| `text_input/composing.rs:182` | The selection inside the composing text | `Compose` |
| `text_input/composing.rs:253` | Keeps the input method's selection after the composition goes in | `EndComposing`, and each action that ends the composition first |
| `text_input/composing.rs:275` | Puts back the selection from before the composition when it is let go of | Inside applying `Type`, `Compose` and `EndComposing` |

Every call of `library.end_undo_step()`, with the `ContentChange` that replaces it. After #96 the shell calls
`end_undo_step` only when it carries out `ContentChange::EndUndoStep`.

| Call | When | Goes to |
|---|---|---|
| `kinds.rs:30` | Before a checkbox click's edit | `ToggleCheckedAt`'s `Alone` edit, which ends the open step itself |
| `selecting.rs:36` | A press | `Press`: `EndUndoStep` |
| `list_dragging.rs:234` | Before a list drop's edit | `DropListItem`'s `Alone` edit |
| `new_note.rs:119` | Before adding a note, which recorded no step then | `NewNote`: an `Alone` edit, which ends the open step (#692) |
| `text_input.rs:278` | Before text replaces the whole composition | `Type` over the composition: `EndUndoStep` first |
| `text_input.rs:282` | After it | `Type` over the composition: `EndUndoStep` last |
| `text_input/composing.rs:140` | Before composing over a range across blocks deletes it | `Compose` across blocks: `EndUndoStep` first |

## What stays outside

| State | Owner | Why it is not in the model |
|---|---|---|
| A pressed control and the row's scroll offset | The kit's views of the toolbar's bar | Private to a control |
| The more menu, where the toolbar was placed, whether the clipboard holds a paste | `Toolbar` in `notebook-toolbar`, held by the shell's `ShownToolbar` | Private to a control: no rule outside the toolbar reads it |
| The new note control's fade | `NewNoteControl` | Private to a control |
| A press being dragged, its first unit, the click count | `PointerSelecting`, which holds a `ClickCounting` | Raw gestures; what they mean reaches the model as `Press` and `DragSelection` |
| A list marker pressed or held, the pointer, the slides and the settling | `ListDragging` | A gesture and its animation; the model holds only which item is lifted |
| A pull past the end | `NewNotePull` | A gesture; letting go armed sends `NewNote` |
| The viewport offset, the viewport anchor, held margins, the room below the last note | `NotebookView` | The scrolled place, which the notebook view and its kit scroller own (`docs/design/scroll-view.md`) |
| Momentum, bounce, the host's scroller, why the viewport last moved, how fast it scrolls | The notebook's `KitScroller`, the shell's `NotebookViewScrolling` around it, `ScrollSpeed` | Animation state and what the scroller reported |
| When the caret was last shown from | `CaretBlink` | Its phase is worked out when drawing from the time; the shell restarts it as the model's selection or focus changes |
| Layouts, the kept frame, what the last frame drew, the far read, the frame's layout amount | The shell | Caches |
| The input stretch, where the viewport was when the platform last heard, whether text input started | The shell's text input document | What the platform has been told, which the document keeps in step with the model |
| The misspelled words of the blocks near the viewport, with the text each was found in, the requests about them, when each text last changed, the choices for one of them, in the open context menu or spelling bar, or the suggestions it waits for, and the text just typed with the requests to replace in it | The shell's `Spelling` | Derived from the text by the platform's checker, as a layout is, and set by no action (`docs/design/spelling.md`) |
| The context menu open or awaited: where it was right-clicked, what the clipboard check it waits for said, and whether the toolbar comes back when it closes | The shell's `ContextMenu` | It lasts from a right-click until its menu closes, and no rule of the model reads it (`docs/design/toolbar.md`, "The context menu") |
| The note the selection head was in | The shell | A cache, for reading the selection back after its blocks are let go of |
| Wakes, a paste or cut waiting on the clipboard, service ids, requests for the host | The shell | Pending work |
| The host state, fonts, the launch time, the ids' seed, the platform's body text size a script chose | The shell | What the app is given |

Saving is a separate matter from the model: a setting is saved when the open library's settings change, the viewport
anchor from the notebook view, and the window's place from what the host reports.

## The model's reactive values

Since #331 `NotebookApp` is the kit's app (`docs/design/components.md`, "The kit's app"), and the interface model
reaches the views as reactive values: one `Reactive` per field, made in the root's scope and named after its field,
and written again after every event and before every frame. That writing is the stamping. `notebook-app`'s
`interface_values.rs` holds both the making and the stamping, written by hand:

- `InterfaceModel::fields` gives an `InterfaceFields`, a struct of a shared reference to every field, which both
  functions destructure without `..`. A field added to the model is added to `InterfaceFields`, and the compiler then
  refuses both functions until they name it.
- The file builds on its own, against `notebook-editor`, `notebook-model` and `reactive-values`, so a test builds it
  with a field left out of the pattern, and with a field read but not stamped, which unused variables refused make an
  error, and sees each build fail.
- Every field and `AppNews` are `Send`, as a value's data and an action must be.
- A value only changes when its field does, since a `Reactive` compares before it takes a new value; the composition
  and the search text, which are not `Copy`, are compared in place through `Reactive::set_when_changed` and cloned only
  when they differ (#596). A value nothing in the tree reads asks for no frame. The app's views read them, as the
  sidebars' do; the notebook view's leaf reads the shell (`docs/not-yet.md`, "The interface kit").

The settings in effect in the current notebook are not in the model, and are values in the root's scope beside its
fields' since #784 (`docs/design/settings.md`, "How the settings reach the views"). `notebook-app`'s
`notebook_app/settings_values.rs` makes and stamps them, called by the same two functions as the model's fields:

- `settings in effect` is the `SettingsInEffect` the shell last took, `None` until the library's settings are held.
  The shell takes it at start, when the notebook at launch is known, at a switch of notebooks and after a change of
  the settings or a remote change (`NotebookShell::follow_changed_settings`), so an event that does none of these
  reads no setting. The value compares before it takes a new one.
- `text size` is derived from it. The notebook view's leaf reads it as it draws, which
  only marks the leaf to be drawn again: the shell lays the blocks out at the settings it holds itself, which every
  stamp copies here, so the two agree in each frame. So a change of another setting, or
  a switch to a notebook with the same text size, does not mark the leaf dirty for the text size.

A derive of our own could write the stamping; `docs/open-questions/0017-a-derive-for-the-stamping.md` weighs it.

## The step before drawing

`NotebookApp::draw_frame` becomes two steps. `advance_to(time)` advances what moves with time, in this order, and is
the only step that writes but for the record of the frame drawn:

1. Momentum moves the viewport, on a host that leaves momentum to the app.
2. While a press is dragged past the viewport's edge, the viewport scrolls toward the pointer, and the gesture sends
   `DragSelection` for the text now under it, through `apply` like any action.
3. A list drag scrolls near the viewport's edges and its slides advance.
4. Blocks are read around the viewport, and a frame's amount of those that came is laid out.
5. The host's scroller is told the notebook height and where the viewport is.
6. Whether to keep the last frame while a far place is brought in is decided (ADR 0013).
7. The new note control fades and the pull is followed.
8. The toolbar is placed beside the selection, from the model and the viewport.
9. The input stretch follows the blocks the viewport shows, and the platform hears of a move on screen.
10. The next wake for the caret's blink is asked for.

Then a drawing function that takes the models, the view, the layouts and the controls by shared reference gives back
the frame and a record of what it drew: the blocks with their tops, the caret's rectangle, the bounce and the paper.
The shell keeps the record as a cache, for hit testing and for scripts. #97 builds this.

Since #331 the kit's app runs these steps: the notebook view's screen advances the shell before each frame, views draw
every part, and the notebook view draws through `NotebookShell::draw_notebook_view_when_due`, which takes the shell
mutably, since the notebook view keeps the record and decides whether to keep the frame (ADR 0013). Drawing writes
nothing else, which a test holds (`notebook-app`'s `tests/drawing.rs`) where the shared reference held it before
(`docs/design/components.md`, "The kit's app").

## The stages

Each stage keeps every script passing unchanged, on the test host and through `livetree task drive`, and the speed
budgets for a keystroke and a key press to its frame.

1. **#94: the model, with keys, the toolbar and new note on it.** `InterfaceModel` in `notebook-editor` with the
   selection and its caret goal, the typing format, the toolbar, the text size and window focus; `apply`, with every
   named action, `PlaceCaretAtLaunch`, `FocusWindow`, `ShowToolbar` and `HideToolbar`; the actions from keys, text
   commands, toolbar controls, the new note control and the pull go through it. The paths not moved yet reach the
   model through one narrow door, `Action::Unmoved(UnmovedChange)`, whose variants each do what one of today's
   helpers does: set the selection as `apply_with_layout` and the input paths do, move the typing format with the
   caret as `keep_typing_format_at` does, let go of it as `let_go_of_typing_format_unless` does, and show or hide
   the toolbar as `offer_toolbar` and `withdraw_toolbar` do. The door has a row in `docs/not-yet.md`, and each
   variant goes with the stage that moves its last sender. Where today's code plans an edit in `notebook-app`, it
   still does in this stage, and sends the selection afterwards through the door.
2. **#95: typing, the text input calls and composing.** `Type`, `Compose`, `EndComposing`, `FinishComposing`,
   `SelectFromPlatform`, `PasteArrived` and `CutWritten`; composing text moves into the model, and the shown block
   is worked out from it. The ends of undo steps in `text_input.rs` and `composing.rs` become `ContentChange`s. The
   text input document only turns calls into actions and answers questions.
3. **#96: pointer gestures, checkbox clicks and list drag.** `Press`, `DragSelection`, `ToggleCheckedAt`,
   `LiftListItem`, `DropListItem` and `PutBackListItem`; the dragged list item moves into the model. The door is
   deleted, `apply` is the only writer of the selection in the workspace, and the shell calls `end_undo_step` only
   to carry out `ContentChange::EndUndoStep`. Window focus already moved in #94.
4. **#97: drawing a frame only reads.** `advance_to` and the drawing function above, with the edge scroll's
   `DragSelection` sent from the step before drawing.

### Where the first stage departs from this note

#94 built the first stage with these differences, each kept so that no behaviour changes until a later stage moves
what it depends on:

- **The toolbar and keys.** A key or a text command whose named action moves the caret turns into `HideToolbar`
  and then the action, and the actions themselves leave the toolbar as it is: a toolbar control's Select All keeps
  the toolbar shown, as before. #98 and #99 write the toolbar's rules into `apply`, and since the review of spec
  #87 a key's `NamedByKey` hides the toolbar inside `apply` (above).
- **The door has four variants**: `SetSelection`, `KeepTypingFormatAt`, `LetGoOfTypingFormatUnless` and
  `LetGoOfTypingFormat`. The toolbar is shown and hidden by `ShowToolbar` and `HideToolbar`, which need no door.
- **The typing format** is `Option<TypingFormat>`, which keeps the caret it was set at, while typing and the
  platform's selection still move the caret through the door.
- **Composing text and the dragged list item** stay in the shell. The shell ends a composition before applying a
  named action, and reads the selection back before that when its blocks were let go of, since ending the
  composition needs its block; that read is passed to `apply` as made. `Cancel` changes nothing in the model and is
  not taken; the shell puts the dragged list item back. `ShowEditMenu` ends no composition, reads nothing and keeps
  the typing format, as the toolbar's more control did. `ContentChange::JoinLatestUndoSteps` and
  `Ask::EndPlatformComposing` come with composing.
- **The text size.** `ChangeTextSize` asks nothing; the shell follows a new size, laying out anew and telling text
  input then. Since Phase 4.1 (#783) the size is a setting, not a field of the model ("Settings" below).
- **The toolbar with a mouse (#99).** `Press` holds the rules for a press: a primary press that leaves a caret hides
  the toolbar and one that selects characters leaves it as it was, and a secondary press selects the word under it or
  puts a caret there and hides it. `PointerSelecting` says whether a secondary press lay on the selection, which then
  stays, with `HideToolbar` alone applied. The context menu it opens is the shell's (`docs/design/toolbar.md`, "The
  context menu"). `ReleasePress`, which `PointerSelecting` gives when a press is released, shows the toolbar when the
  selection holds characters, and says whether the press dragged the selection (#1083). A mouse move with no button
  held is not an action yet, so the shell applies `ShowToolbar` for it while a selection holds characters and is not
  one the toolbar is held back over, but for a move after a remote change ended a drag (`docs/design/toolbar.md`,
  "When it shows with a mouse"). The shell keeps the selection it is held back over, the one Escape last hid the
  toolbar over or a right-click selected, until the selection changes; a toolbar hidden any other way shows again on
  the next mouse move. Escape puts a dragged list item back when there is one, and otherwise applies `Cancel`, which
  hides the toolbar.
- **The shell's follow-ups.** The caret's blink restarts and a frame is asked for whenever an action asks
  `TellTextInput`, and only then, so that a move that leaves the caret where it was restarts the blink as before. The
  shell waits for storage before a named action that reads beside the selection, as `load_blocks_beside` did. Since
  the review of spec #87 the model says what a named action reads first, through
  `InterfaceModel::reads_before_named`, which applying the action uses too, so the shell keeps no list of its own.

### Where the second stage departs from this note

#95 built the second stage with these differences:

- **Ending the composition first.** The shell applies `FinishComposing` as an action of its own before a named
  action, a press, a list marker press, `PasteArrived` and `CutWritten`, and before leaving the screen and closing,
  rather than `apply` ending it inside those actions. The composing block's layout is of the shown block until the
  edit that ends the composition is carried out, so a move or a deletion in the same call would read the wrong text
  beside that layout. It has a row in `docs/not-yet.md`.
- **Their data.** `Type` and `Compose` name the text they replace as a `TextRange`, a start and an end in notebook
  order; `Compose` carries the selection in the composing text and the clauses as the host contract gives them.
- **The shown block** is `Composition::shown_block`, which is `notebook-editing`'s `block_with_text_replaced`, the
  block that `ReplaceText` leaves. The shell lays it out again whenever the composition changes, and lays a
  composition's block out as the library holds it when the composition goes and no edit put that block.
- **The shell's follow-ups.** After an action from the text input document or the clipboard
  (`Action::comes_from_text_input`), the caret's blink
  restarts when the selection moved, the platform set it or the action asks `Reveal`, and a frame is asked for when
  the model changed or the action made or asked anything. The input stretch takes in the blocks `Type` and `Compose`
  made. The shell waits for storage before `Type` and `PasteArrived`, and before `Compose` when it deletes, as
  reading beside the text positions did.
- **The toolbar.** `SelectFromPlatform` hides the toolbar when it changes the selection, which #98 did from the text
  input document's `set_selection`.
- **Reading the rest of the notes.** Every edit that typing, `SplitBlock`, `Delete`, `PasteArrived`, `CutWritten` and
  ending a composition plan asks `ReadFirst::RestOfNotes` when it needs a block of the notes it is in that is not
  loaded, as the app's own planning did before #94.
- **The door** has two variants left, `SetSelection` and `LetGoOfTypingFormat`, for presses and drags, until #96
  deletes it.

#98 wrote the toolbar's rules with a finger: `EditMenuWanted` holds the toggle of a tap on the caret in place, and a
text input document's `set_selection` that changes the selection hides the toolbar through `HideToolbar` until #95
moves it into `SelectFromPlatform`.

### Where the third stage departs from this note

#96 built the third stage with these differences:

- **The gestures.** `PointerSelecting` holds the click counting and the press being dragged. It reads the text under
  the pointer through a `TextUnitsAt` trait, which the app's `PlacingCaret` implements, and gives back `Press` and
  `DragSelection`. `ListDragging` gives back `LiftListItem` when an item lifts, `PutBackListItem` when a press is
  cancelled, and on release `ToggleCheckedAt` for a checkbox list item's marker or `DropListItem`; a click on
  another list item's marker is `ListDragRelease::ClickedMarker`, which the app turns into a press there. When a
  lifted drag stops because its blocks are no longer laid out, the app sends `PutBackListItem`.
- **The list drag's haptics** are the shell's, as the new note pull's are, since they are host requests and change
  nothing in the model. As an item lifts, the shell asks the host for `Haptic::Lifted`, and each time the place the
  lifted item would land at changes, its gap among the other blocks of its list or its indent, it asks for one
  `Haptic::PlaceChanged`. `ListDragging` counts those changes wherever the place is worked out again, under a move of
  the pointer and under the frame that scrolls the viewport near its edge, and the shell takes the count after each.
  A change of both gap and indent in one step, or a jump of several gaps in one move, is one tap, since taps closer
  together than a frame cannot be told apart. A move that keeps the place, a drop, and putting the item back ask for
  none. Lifting taps because iOS lifts a long-pressed row or icon with a tap, which Apple does not document and the
  owner can reverse by dropping the request; dropping does not, as no system list taps when a row lands. Only a host
  whose `haptics` is `Played` gets any of them.
- **`Press`** has a `button` and no `pointer`, which no rule reads; `by` went too, in the review of spec #87, for the same reason. The shell follows a shown toolbar after
  `ReleasePress` as after `ShowToolbar`, which `Action::shows_toolbar` says, and a cancelled press gives no action.
- **`DragSelection` asks nothing.** A drag tells text input of the change and asks for a frame from the shell, and
  the edge scroll's `DragSelection` while drawing tells it nothing, as before, so that the caret's blink does not
  restart as the selection is dragged.
- **`ToggleCheckedAt`** plans the edit `kind_edit` makes for the key's `ToggleChecked` over that one item, and is not
  taken for a block that is not a loaded checkbox list item. It and `DropListItem` ask `EndUndoStep` before their
  `Alone` edit, as the handlers ended the step even when no edit was made; both read the rest of the notes when a
  neighbouring block is not loaded. `DropListItem` is taken only when the item lands somewhere new, which tells the
  shell to keep the viewport anchor the drag held.
- **The door is gone.** #96 merged after #95 and deleted `Action::Unmoved`. Its last senders were presses, drags and
  giving an empty library its first note, whose caret is now `PlaceCaretAtLaunch`, applied after the shell puts the
  note in. Every write of the selection is an action's.

The rules that come after are written into `apply`: when the toolbar shows and hides on the iPhone (#98) and with a
mouse (#99), the keys for a note's ends (#100) and the hidden caret in an unfocused window (#101), which reads window
focus when drawing.

### Where the fourth stage departs from this note

#97 built the fourth stage with these differences:

- **The order of the step before drawing** is the order the frame took before, so that no script changes: momentum,
  the edge scroll, reading and laying out around the viewport, the edge scroll's `DragSelection`, telling the host's
  scroller, keeping the last frame, the list drag's scroll and slides, the input stretch, the new note control's
  fade, the pull, the toolbar's place, and the caret's next wake. While the last frame is kept for a far place
  (ADR 0013), the step stops after deciding to keep it, and drawing gives the kept frame back.
- **The drawing function** was `NotebookApp::draw`, which took the whole app by shared reference, so the models,
  the view, the layouts and the controls with it; since #331 it is the notebook view's
  `NotebookShell::draw_notebook_view_when_due`. It gives back the frame and `LastFrame`: the blocks drawn with their
  tops, where each was drawn and where the lifted item was, the caret's rectangle, the bounce, the paper drawn
  in place of blocks and the scrolled distance. `App::draw_frame` advanced, drew and kept that record; since #331
  the kit's app does, through the shell and the notebook view's leaf.
- **Where the controls were placed** stays with each control: the toolbar's place and whether it shows, and the
  rectangles of the new note control and the pull, are set in the step before drawing, which drawing then reads.
- **The bounce.** `bounced_picture` gives the picture of the viewport with its bounce to drawing, to the rectangles
  the platform asks for and to the step before drawing, which places the toolbar, the new note control and the
  input stretch for the frame about to be drawn. Hit testing between frames reads the last frame's bounce.
- **The edge scroll's `DragSelection`** still tells text input nothing, as #96 left it; the input stretch the step
  follows tells the platform when the text on screen changed.

## What the shell still decides about the toolbar

Every rule for the toolbar that follows an action is in `apply`. Three inputs that are not actions keep theirs in the
shell, each applying `ShowToolbar` or `HideToolbar` (`docs/not-yet.md`, "The interface model"):

- **Scrolling.** A scroll by the person, and a move of the notebook's scroller while it is dragged or decelerating,
  hide the toolbar. Raw scrolls and the scrolled place stay outside the model, so no action carries them.
- **A finger touching down** anywhere but the toolbar hides it, before whatever takes the touch, except on the text
  where the platform runs the selection gestures, as on iOS. There a finger's press is the platform's gesture, not a
  `Press`, and leaves the toolbar as it is: its outcome reaches the model later, as `SelectFromPlatform` or
  `EditMenuWanted`, so that a second tap on the caret in place hides the toolbar it showed.
- **A mouse move** that drags no selection shows the toolbar while the selection holds characters, except over the
  selection Escape last hid it over, and while the button of a drag a remote change ended is still held, both of which
  the shell keeps (`docs/design/toolbar.md`, "When it shows with a mouse").

Typing through the text input document whose range cannot be turned into text positions applies `HideToolbar` too,
as `Type` would have, since there is nothing to type over.

## Settings

Built in Phase 4.1 (#783), after `docs/design/settings.md`, "How a change flows".

- **A setting changes only by an action.** `Action::SetSetting` and `ResetAppearance` give the `SettingChange` they
  name, both of the library's values, and `ChangeTextSize` gives one of `text_size` (the table of named actions
  above). `apply` gives them back in `Applied::setting_changes`, beside the content changes, and none is an undo step.
- **The app makes them.** `notebook-app` makes each on the open library at the action's time, which saves a settled
  one as an edit is saved, and takes the settings in effect in the current notebook (`Settings::in_effect_in`) again.
  When the text size differs, the notebook view is laid out anew, keeping the caret's block or the viewport anchor in place, as
  a change of the text size did before.
- **The text size the app lays out at** is the shell's, the one in effect in the current notebook: taken when the
  settings are held at start, again before the first layout once the read at launch names the notebook, and for the
  notebook switched to before its read. A remote change takes the same path.
- **The host default.** The settings read the platform's size of body text, `SettingsDeviceFacts::body_text_size`,
  from the host's preferences, or from the script's `default text size` line in its place.

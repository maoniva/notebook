# The TypeScript editor's test cases, and what covers each here

Phase 1's tickets #25 to #49 port "the cases where the behaviour should match" of the test files of the TypeScript
editor (`~/code/notebook2`, read only; `docs/research/ts-editor.md` says where it is). This table names, for each
file a ticket names, each case and the script (in `crates/notebook-test-support/scripts/`) or crate test that
covers it here, or "not ported" with the reason. It was made in about an hour after Phase 1 was built, from the
cases' names and the scripts' and tests' own words, so a row says what covers the behaviour, not that the two were
compared line by line.

The editing engine's files are listed case by case. The files of the TypeScript app's layout and toolbar test
structures this rewrite does not have (a height map, page windows, a DOM pager, a placement module with its own
geometry); for those a row per file says what covers the behaviour instead.

## History.test.ts (ticket #34)

| Case | Covered by |
|---|---|
| contiguous typing within a second is one undo step that restores the caret, and redo replays it | `undo-typing-burst`, `redo-after-undo` |
| a pause of a second, a jump of the caret or a change of direction starts a new undo step | Not ported: here typing joins the open step while it stays in one note, whatever the pause or the moves between (`UndoSteps`, owner's decision in spec #23, question 6); `undo-across-arrow-keys` checks that |
| typing after the undo run is ended starts a new undo step even at the caret and within a second | `notebook-editing` test `undo_steps::typing_joins_the_open_step_until_it_is_ended` |
| a run of backspaces is one undo step that restores the deleted text and the caret | `undo-typing-burst` (Backspace is typing, `StepJoining::Typing`) |
| a new command after an undo clears redo | `edit-drops-redo` |
| history keeps the latest 500 steps | `notebook-editing` test `undo_steps::the_latest_500_undo_steps_are_kept` |
| Enter, Backspace, Enter, a save, then two quick undos and a flush leave the database equal to memory | `undo-and-redo-are-saved` |
| block revisions in the database rise across edit, save, undo and save | Not ported: the library file keeps no block revisions (`docs/design/storage.md`) |
| a 10,000-block replace applies and saves in one note save, and its undo removes it in saved slices | `paste-ten-thousand-lines` (one save, one undo); not sliced: a paste is applied at once here |
| undo of a step whose note was evicted loads it, then applies and saves the inverse | `undo-off-screen`, `undo-delete-across-notes-off-screen` |
| an undo that loads its note and finds a large paste running is refused as busy and leaves the note as it was | Not ported: a paste is never running in the background here |
| a notebook reopened with the previous notebook | Not ported: Phase 1 opens one notebook |

## Commands.test.ts (tickets #32, #33, #37, #38)

| Case | Covered by |
|---|---|
| typing inherits the style before the caret and moves the caret past the insert | `typing-format-at-caret`, `typing-after-bold` |
| an edit shifts annotations after it and drops an uncertain mark whose word it changes | Not ported: there are no annotations or uncertain marks (`docs/not-yet.md`) |
| a text edit that leaves its block or holds a line break is invalid | `notebook-editing` tests `planning` (refusals `OffTheText`, `TextNotAllowed`) |
| split puts the tail in a new block after the caret | `return-splits-block` |
| split at the end of a heading starts a paragraph, inside a heading keeps it, and a split task starts unchecked | `return-in-heading`, `return-in-checked-checkbox` |
| Return on an empty list item turns it into a paragraph without adding a block | `return-in-empty-list-item` |
| merge joins a block into the previous one with its styles, or drops an empty previous block | `backspace-joins-blocks`, `delete-joins-blocks` |
| merge refuses a note | `backspace-at-note-start` |
| a merge at the start of the loaded run reveals the previous block and then applies | `notebook-app` reads the block before first (`load_blocks_beside`); no script names it |
| a fragment (round trip) | `notebook-editing` test `fragment_bytes` |
| a replace across blocks keeps the first block and, for several items, the last block | `type-over-selection-across-blocks`, `delete-across-blocks`, `replace-range-keeps-both-sides` |
| a delete across notes deletes text inside each note, keeps every note and keeps one block in each | `delete-across-notes`, `delete-whole-notes` |
| a delete across notes asks for every note it reaches beyond the loaded runs | Not ported: a selection's blocks are always loaded here (`OpenLibrary::unload`) |
| style toggles a run over each block of the selection and refuses a collapsed selection | `bold-a-selection`, `formats-across-blocks` |
| kind, indent and toggleTask change each block and clamp indent between 0 and 8 | `set-kind`, `indent-body-block`, `checkbox-checked-by-key`, `notebook-editing` test `indents` |
| an offset between the halves of a surrogate pair is invalid for text, split and selections | Not ported as such: text offsets are UTF-8 bytes on character boundaries (`TextOffset::new`, ADR 0004) |
| text or a fragment that holds a lone surrogate is invalid | Not ported: Rust strings hold no lone surrogates |
| text or a fragment that holds U+0000 is invalid, because SQLite length() stops counting at it | `notebook-model` tests of `Block::new`, and `Refusal::TextNotAllowed` in `notebook-editing` test `planning` |
| a command on a block outside the run, or in an unloaded note, asks for its note | `typing-after-scrolling-away-from-the-caret` (the selection's note is read back first) |

## Inline.test.ts (tickets #32, #36)

| Case | Covered by |
|---|---|
| text with a typing style gives the inserted text exactly that style, and typed letters stay one undo step | `typing-after-bold`, `undo-typing-burst` |
| annotate adds one highlight per block over the selection, and undo removes them | `formats-across-blocks`, `format-is-one-undo-step` (highlight is a format here) |
| annotate off clips a highlight to the parts outside the selection, which keep its id | `clear-a-format`; a highlight has no id here |
| a highlight grows with an edit inside it, shifts with an edit before it, and typing at either end does not extend it | `typing-after-highlight` (the owner's rule) |

## Runs.test.ts (tickets #25, #36)

Each case is covered by the property and example tests of spans in `notebook-editing` (`tests/planning.rs`,
`tests/formatting.rs`, `tests/patches.rs`) and by `notebook-model`'s span tests: keeping, moving, splitting, cutting
and dropping a span around an edit; joining touching spans of one format; turning a format on and off over a range,
and on then off restoring the spans; slicing (`lift_fragment`) and joining (`put` of a fragment); and the format
before an offset (`typing_formats` in `notebook-editor` test `typing`). Formats are a bit set per span here, so
"ORs overlaps" is "spans never overlap; a span carries every format it has".

## Keys.test.ts (tickets #29, #37, #38)

| Case | Covered by |
|---|---|
| Mod is Command on macOS and Control elsewhere, and the other one cancels the chord | `notebook-editor` test `actions` |
| Tab and Shift+Tab indent and outdent, as do the bracket and Alt+arrow chords | `notebook-editor` test `actions`, `indent-list-item-with-children` |
| redo is Mod+Shift+Z everywhere and also Mod+Y away from macOS | `notebook-editor` test `actions` |
| the shifted digit chords pick headings, body and lists, and Mod+N and Mod+Alt+N add a note | `notebook-editor` test `actions`, `set-kind`, `new-note` |
| AltGr text away from macOS, reported as Control+Alt, is typed and runs no chord | `notebook-editor` test `actions` |
| a letter or bracket chord follows the character the layout types, and a digit chord the key | `notebook-editor` test `actions`; layouts with a shifted digit elsewhere are a `docs/not-yet.md` row |
| a key that types a character outside Latin, as on a Russian layout, follows the key | Not ported: a `docs/not-yet.md` row ("Shortcuts on keyboard layouts without Latin letters") |

## Clipboard.test.ts and Paste.test.ts (ticket #39)

| Case | Covered by |
|---|---|
| plain text becomes one item per line, with tabs as indents and list heads as kinds | `paste-plain-text-makes-blocks`, `notebook-editing` test `plain_text` |
| a fragment (round trips) | `notebook-editing` test `fragment_bytes` |
| a copy holds the selected part of each block with its kind, indent and styles | `copy-writes-plain-text-with-heads`, `cut-across-blocks`, `notebook-editing` test `fragments` |
| pasted HTML gives back the fragment from its attribute in either quoting, and null for anything else | Not ported: the app's own clipboard format carries the fragment; HTML is not read (`docs/not-yet.md`) |
| pasted HTML whose fragment holds content no command makes is refused | Not ported: as above; a fragment the app's format cannot read is refused (`fragment_from_bytes`) |
| a clip (plain text out) | `copy-writes-plain-text-with-heads` |
| a large paste in slices of 2 lands as one replace, refuses commands meanwhile, and one undo restores the original | `paste-ten-thousand-lines`; not sliced here |
| a large paste across notes fills the first, keeps only the tail of the next, and one undo restores both | `paste-across-notes-lands-in-one-note` |
| a 400-line paste over three blocks keeps the last block for the tail, stores every line in order | `paste-over-selection`, `paste-ten-thousand-lines` |
| every save of a large paste, its undo and its redo holds the text before and after the caret | `undo-and-redo-are-saved` |
| the undo of a large paste restores the blocks it replaced at the positions the pasted blocks held | `paste-over-selection` |
| a flush or a close during a large paste; a flush starts another note's save; a jump during a paste; an undo of a paste over a paste; a locked plain-text paste | Not ported: a paste is applied at once on the interface thread here, so nothing runs during one |

## NewNote.test.ts (ticket #41)

| Case | Covered by |
|---|---|
| a new note goes after the newest one, sorts last when the clock is behind, and its first save inserts its row | `new-note`, `new-note-when-the-clock-is-behind`, `new-note-is-saved` |
| a blank newest note is reused, loaded first if it is not, and two calls at once answer one note | `new-note-reuses-blank-newest`, `new-note-reads-blank-newest` |
| a new note that is not saved yet is reused as the blank newest note | `new-note-reuses-blank-newest` |
| adding a note after close is refused | Not ported: the app takes no event after closing |

## ListDrag.test.ts (ticket #45)

| Case | Covered by |
|---|---|
| lifting the tour; dropping the tour | `drag-list-item`, `drag-list-item-with-children`, `notebook-editor` test `list_dragging` |
| a sideways drop indents the lifted items together, clamped to the slot, and a drop where it started is no command | `drag-changes-indent`, `notebook-editor` test `list_drag_place` |
| levels stop where the deepest child would pass eight | `notebook-editor` test `list_drag_place` |
| a drag stays inside the loaded blocks: a lift whose children reach the end of a partly loaded note is refused | `notebook-editing` test `list_items` (refusal at the end of the loaded blocks) |
| a block moved into the place another moved block left saves, whatever order the two were changed in | `undo-list-drag`, `notebook-editing` test `moving` |
| a drag continues when paging grows or trims its run around the head | `drag-past-the-viewport` |

## Saves.test.ts (ticket #35)

| Case | Covered by |
|---|---|
| a note saves 800 ms after its last change and takes its revisions from the database | `save-after-delay` (no revisions here) |
| a change made while a save is in flight is saved in the next round | `close-waits-for-save`, `save-after-delay` |
| a failing save retries three times 5 s apart, then reports saveFailed and keeps the note pinned | `failed-save-tries-again` (tries again after `SAVE_RETRY_DELAY`; nothing is reported yet, `docs/not-yet.md`) |
| a flush saves a note waiting out its retry backoff at once; a flush tries a failing note once | `save-on-background`, `failed-save-tries-again` |
| closing with a failing port tries each dirty note once and ends with no timer left | `failed-save-tries-again` (the owner decides what closing does while saves are refused, review C2) |
| flush saves every dirty note at once | `save-on-background` |
| the title cases (four) | Not ported: notes have no stored title here |
| a save carries the lines measured in its note; flushLayout; a failed layout write is retried; layout of evicted or reopened blocks; one layout row per keystroke | Not ported: the library file keeps note heights per text layout environment, not lines per block (`docs/design/storage.md`); `save-and-reopen` and `estimates-too-*` cover the heights |
| flush reports a save that throws while it is built instead of hanging | Not ported: a save is built from data and cannot throw |
| a block of astral text saves the height its reloaded skeleton gives | Not ported: heights are counted in UTF-8 bytes and laid out lines here |

## The layout and toolbar files

| File (ticket) | Cases | Covered by |
|---|---|---|
| `ListLayout.test.ts`, `Typography.test.ts` (#25) | 6, 9 | `notebook-drawing` tests `typography` and `drawing`, `numbered-list-numbers`, `small-library-every-kind` |
| `Spine.test.ts`, `Window.test.ts`, `Pager.test.ts` (#26) | 9, 14, 2 | Not ported case by case: the height map, page windows and pager are TypeScript structures; `notebook-view` and its tests (`far_places`, `note_view_margins`, `paper_above_first_note`) and the scrolling scripts cover the notebook view's geometry |
| `Scroller.test.ts` (#27) | 6 | `notebook-editor` test `scrolling`, `trackpad-momentum-linux`, `wheel-stops-momentum`, `fingers-down-stop-momentum`, the `host-scroller-*` scripts |
| `Classify.test.ts` (#29, #37) | 12 | `notebook-editor` test `actions` and `hit-kind-text-and-controls` |
| `NotePage.test.ts`, `Spacing.test.ts` (#42) | 5, 5 | `note-views-and-separators`, `short-note-margins-follow-size`, `click-in-note-margins`, `notebook-drawing` test `typography` |
| `Items.test.ts` (#43) | 8 | `toolbar-every-control`, `toolbar-every-control-with-a-finger`, `toolbar-shows-state`, `notebook-toolbar` test `controls` |
| `Placement.test.ts` (#44) | 42 | `notebook-toolbar` test `placement` and the `toolbar-*` scripts; not mapped case by case |
| `Reconcile.test.ts` (#48) | 5 | `compose-and-commit`, `compose-with-clauses`, `click-ends-composition`, `undo-composition`, `compose-over-blocks-undoes-in-one-step`, `delete-surrounding` |
| `TextSize.test.ts` (#49) | 4 | `text-size-larger-and-smaller`, `text-size-smallest`, `text-size-reopens`, `text-size-keeps-anchor`, `text-size-keeps-caret-line` |

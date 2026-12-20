# What ends an undo step in `UITextView`

Read on 19 November 2026 for ticket #34, from the Phase 0 iOS experiment (`ios-host-in-rust.md`). The scenario
scripts are on the branch `experiments/ios-host-in-rust` (`scripts/s4-undo.sh`, `scripts/s7-hardware.sh`). The
`UITextView` reference dumps are the `ref-*.json` files under `/var/tmp/notebook-rust/ticket-10/results/` on Linux.
Each dump holds the text, the selection, `canUndo`, `canRedo` and the undo action's name.

## What the dumps show

**s7, hardware keys.** At offset 1012 it types "Hello there", then presses ←, ←, ←, ⇧←, ⇧←, →, ⌥←, ⌥→, ⌘→,
⌘←, ↓, ↑, ⇧↓ and →, with pauses of 0.3 to 0.5 s between them. It sets the selection to offset 1023 from code
(`select:`, which calls `setSelectedRange`), presses Backspace twice and
Return, then ⌘Z after 0.8 s. The reference after ⌘Z holds the text from before "Hello there", with the caret at
1012 and `canUndo` false. One step held the typing, every arrow key, the selection set from code, both Backspaces
and Return, over several seconds. ⇧⌘Z made all of it again, with the caret after the Return (1022).

**s4, the software keyboard.** It types "one two three" at 983, waits 1 s and undoes: the text is back and the
caret is at 983, where the typing started, with nothing left to undo. Redo makes it again with the caret at 997.
It then types "teh ", which autocorrects to "the ". Undo takes that away alone (caret 997), and a second Undo the
earlier typing (caret 983). So Redo ended the step, and typing after it was a step of its own.

## What they do not show

No scenario presses (taps) in the text between two edits, pauses longer than a few seconds, or edits in another
text view. The prototype's own core ended a step on every change of a collapsed selection; that is the one dump
where it differed from `UITextView` (`cmd-undo` in s7).

## The rule Phase 1 took, since replaced

The owner replaced this rule on 19 December 2026 (spec #684, ticket #690). What ends an undo step now is under "Undo
step" in `GLOSSARY.md`: among others a moved caret, a pause of half a second, Return, and a change between typing and
deleting. The evidence above stands, and the app no longer follows `UITextView` here. The rule was:

- Typing, Return, Backspace and Delete join the open undo step, whatever moves the caret between them (the arrow
  keys and the other keys that move it, or a selection the platform sets) and however long they pause. (s7, s4.)
- Undo and Redo end it. (s4.)
- Undo restores the selection from before the step's first edit; Redo the selection after its last. (s7, s4.)
- A press with the pointer ends it. No dump shows a press, so this is chosen: a press is how a person says they
  have gone somewhere else to write. On a host whose platform runs the selection gestures (iOS), a tap reaches the
  app only as a selection the platform sets, which, like `select:`, does not end it.
- Typing in another note ends it, as each note is undone apart: a step stays within one note, so Undo has one note
  to read when its blocks are not loaded.
- Every other edit, such as a format, a kind, a paste or a move, is an undo step of its own.

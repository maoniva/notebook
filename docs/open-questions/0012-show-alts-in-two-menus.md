# 0012 Show Alts in two menus

Raised by the design note for Phase 4.6 (`docs/design/info-sidebar-and-viewers.md`, "The menu"), on 23 November
2026.

## The question

Phase 4.5 put Show Alts in a note's Note Actions menu, where it reads Hide Alts while alts mode is on, and left it
to 4.6 to say whether the item stays once the transcription row's menu holds Show Alts too (#193). Should it?

## What was weighed

- **Remove it from Note Actions.** One place for every transcription action, as #193's third user story asks. But
  the row's item only turns the mode on and goes to the note's first stop. Hide Alts would then be the floating
  button and the key alone, and the item 4.5 built and tested would be taken out a sub-phase later.
- **Make the row's item toggle too**, reading Hide Alts while the mode is on. Then an item named for hiding sits
  among the actions of one transcription and ends a mode of the whole notebook view.
- **Keep both as they are.** Two ways to turn the mode on beside a note. Nothing is removed and nothing changes
  its meaning.

## What was decided for now

Both stay. The Swift app had the item in its note actions menu, so that is where the owner will look first.

## Comes up again when

The owner finds the two items confusing on the Mac or the iPhone, or the Note Actions menu gains enough items
that one has to go.

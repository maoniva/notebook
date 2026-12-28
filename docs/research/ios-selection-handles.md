# Where a finger takes hold of a selection handle

Issue #947. The iPhone app has to leave a finger that goes down on a selection handle, or near one, to UIKit: no pane
and no scroll of the notebook may start there. This is how far around each end of a selection `UITextView` lets a
finger take hold of the handle, measured on 26 December 2026.

## How it was measured

The scenarios' `UITextView` (`tools/ios-scenarios/`), at a text size of 13, held `long-note.txt` with a word of its
line 10 selected by a double tap. For each place a finger went down there, moved 60 points sideways in 0.35 s and
lifted. Where the end of the selection by the finger moved and the other stayed, the finger had the handle; where the
selection stayed or became a caret, it had not. The caret's rectangle at each end was 22 points tall.

| Handle | Direction from the middle of the line at that end | Has the handle at | Has not at |
|---|---|---|---|
| End | down | 0, 14, 24, 32, 42 | 52, 62 |
| End | up | | 20 |
| End | sideways, away from the word | 16, 24, 28 | 31, 34, 44 |
| End | 24 sideways and 30 down | yes | |
| Start | up | 14, 24 | 28, 31, 34 |
| Start | down | | 24 |
| Start | sideways, away from the word | 18, 28 | 31, 38 |

## What the app takes from it

The app answers `HitKind::SelectionHandle` (`crates/interface-kit/src/selection_handles.rs`) at each end over the
end's line and 28 points to each side of it, and

- for the start, whose knob stands above its line, 13 points above the line (24 from its middle);
- for the end, whose knob hangs below it, 31 points below the line (42 from its middle).

These are the farthest places tried at which `UITextView` gave the finger the handle. A finger a little farther out
that still gets it is covered by the platform's word that it drags the selection, at which the panes let go of the
finger.

Sideways only the side away from the word was measured, and the app takes the reach over the word to be the same. So on
a short word the two reaches cover all of it, and a scroll does not begin there.

Whether the reach grows with the size of the text was not measured: the app keeps the same distances from the line at
every size.

`tools/ios-scenarios/s31-selection-drags.sh` drags each handle in the app, taken by its knob and beside its line, the
caret and the loupe, and checks that no pane moves, nothing scrolls and the keyboard stays. `UITextView` and the app
both leave the selection as it was while the start's handle is dragged down less than about 60 points from its knob.

A text field of the kit answers it the same way, but only inside its own rectangle: of a line of 22 points in a field
36 tall, 7 points above the line and 7 below it are left of the distances above. A finger that goes down on the part of
a knob outside the field gets what lies there (`docs/not-yet.md`).

## Versions

A simulator of the iPhone 17 Pro that `livetree simulator` leases, with Xcode's own keyboard on the screen.

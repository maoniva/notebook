# The caret under a space bar drag on iOS

Issue #87, 22 November 2026. The owner, about the iPhone: "When moving the cursor via the press-and-hold on the
spacebar method, the caret jumps between positions discretely and instantaneously. On the native notes app the caret
moves smoothly, the same way it when pressing-and-holding then dragging on the actual text." This note measures what
the keyboard asks of a text input during that gesture, what `UITextView` draws in reply, and what the app does today.

## Method

A throwaway prototype on the branch `smooth-caret-prototype` (not merged) logged, with `CACurrentMediaTime`:

- in a subclass of `UITextView` shown by the scenario program in place of the app (`NOTEBOOK_TEXT_VIEW_REFERENCE`),
  each call of `beginFloatingCursorAtPoint:`, `updateFloatingCursorAtPoint:`, `endFloatingCursor` and
  `setSelectedTextRange:`, each passed on to `UITextView`, and after each the selection, the caret rectangle and every
  view in the window whose class name holds "Cursor", with its frame in the window and its alpha;
- in the app's text input view, the same three calls as methods that did nothing, `respondsToSelector:` for them,
  `closestPositionToPoint:` and `setSelectedTextRange:`. A second run answered `respondsToSelector:` with `NO` for the
  three, as the host does today by not having them.

The gesture was played with `idb` as real touches, by the scenario step `spacedrag` of `tools/ios-scenarios/hid.sh`:
the space key (its accessibility label is a space, not "space") pressed and held for a second, then dragged right by
120 points, up by 60 and back left, over three seconds, held 0.6 s and lifted. The simulator turns this into the
keyboard's trackpad mode as a phone does. Simulator: the iPhone 17 Pro, iOS 26.5, at a text size of 13 in the app and
17 in `UITextView`, on `tools/ios-scenarios/note.txt` with the caret at its start.

`ios-space-bar-caret/text-view-carets.txt` holds `UITextView`'s log, reduced to the point of each call and the
caret views after it. `ios-space-bar-caret/text-view-past-the-line-end.png` is `UITextView` with the finger dragged
past the end of the first line.

## What the keyboard calls

The keyboard asks `respondsToSelector:` before every call. With or without the three methods, it moves the
selection itself: about 60 times a second it calls `closestPositionToPoint:` with the floating point and, when the
answer differs from the selection, `setSelectedTextRange:` with a caret there. The selection therefore steps from
character to character in both cases; that part already works in the app and needs nothing.

When the text input answers the three methods, the keyboard also sends `beginFloatingCursorAtPoint:` when trackpad
mode starts, `updateFloatingCursorAtPoint:` with every movement, and
`endFloatingCursor` when the finger lifts. The point is in the text input view's coordinates and starts at the
middle of the caret: `UITextView` got (5, 18) for a caret 22 high whose top was 7. It moves by fractions of a point
(1.4 points a refresh here), and it is clamped to the text: dragged up from the first line, its y stopped at 11, the
top of that line's caret, and it went past the line's end freely in x.

Apple's header (`UITextInput.h`) says what the three are for: "for clients that wish to display a floating cursor
to guide user manipulation of the selected text range via the system-provided keyboard. If a client does not
implement these methods, user feedback will be limited to the outcome after setting the selected text range using
positions resulting from hit testing." That second sentence is the app today, and what the owner saw.

## What `UITextView` draws

- **A floating caret** under the finger: a second `UIStandardTextCursorView`, the platform's caret view (public since
  iOS 17.4), 2 points wide and as tall as the caret, centred on the point it was given: its frame's x is the point's
  minus 1 and its y the point's minus half its height, at every update, fractions included. It is the tint colour,
  opaque, and does not blink.
- **The caret in the text** stays where the selection is and moves only when the selection does. While the floating
  caret is within about 15 points of it (14.1 points hid it, 15.5 showed it, in both directions), its alpha is 0.01,
  so only the floating caret shows. Further away it shows at alpha 1 in grey, as a ghost of where the text will take
  the caret (the picture).
- **At the end** the floating caret moves onto the caret in the text, and the caret in the text is the one left. The
  log reads the model layer, so it shows the floating caret already at the caret's place in the turn of
  `endFloatingCursor`; how long the move takes on screen was not measured.
- The text did not scroll in this run: the caret started at the top line of a text view that showed it whole. Edge
  scrolling while the floating caret is held against an edge, and a drag across notes, were not measured.

## What the app does today

The host leaves the three methods out, so UIKit shows nothing but the selection the keyboard sets: the platform's
caret, drawn by `UITextInteraction`, jumps from one character to the next, as the owner saw. With the methods
present and doing nothing, the calls arrive as in `UITextView`, and the caret still jumps.

## What follows for a design

Matching `UITextView` needs the host to draw the floating caret itself, since UIKit offers custom text inputs no
part that does it: a `UIStandardTextCursorView` of its own moved to each point, the
`UITextSelectionDisplayInteraction`'s `cursorView` made nearly transparent near it and grey further away, and the
floating caret brought onto the caret in the text at the end. The keyboard keeps moving the selection as it does now.

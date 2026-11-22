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
  caret is on its line and within about 15 points of it to either side (14.1 points hid it, 15.5 showed it), its
  alpha is 0.01, so only the floating caret shows. Further to the side, on that line, it shows at alpha 1 in grey, as
  a ghost of where the text will take the caret (the picture). With the floating caret on another line it stays at
  0.01 however far away: 36 points away, a line below and past the line's end, in the runs of "Measured again" below.
- **The ghost is grey by its fill, not its tint.** Read from the views (the recording's colours, "Measured again"
  below), the caret in the text keeps the tint colour, 0.26/0.42/0.95 here, and fills itself with black at 30%
  opacity from the moment the float begins; the floating caret fills itself with the tint.
- **The ghost fades in.** Recorded at each refresh from the views' presentation layers (s19 below), the caret in the
  text went from an opacity of 0.01 to 1 over about 0.13 s once the floating caret passed 15 points from it, rather
  than at once.
- **At the end** the floating caret moves towards the caret in the text and goes. Recorded at each refresh, it moved
  0.4 of the 0.8 points between them, and grew from 22 points tall towards the caret's 23, over three refreshes,
  about 0.06 s; at the next refresh it was gone and the caret in the text showed at full opacity.
- The text did not scroll in this run: the caret started at the top line of a text view that showed it whole. The
  edges are the next section.

## At the edges

A second run used `tools/ios-scenarios/long-note.txt`, a `UITextView` that ends at the keyboard's top
(`SCENARIO_REFERENCE_ABOVE_KEYBOARD`), and the caret at offset 3240, the start of line 41: shown 480 points from the
top of the screen and dragged 90 points down, and shown 150 points from the top and dragged 250 points up, each
over 0.6 s and then held still for 4 s. The keyboard's top was about 540 points from the top of the screen.
`ios-space-bar-caret/text-view-bottom-edge.txt` and `text-view-top-edge.txt` hold the calls, the selection, the
caret's place in the window and the offset.

- **The keyboard lets the point go past the text shown.** Its y carried the caret 60 points below the keyboard's top,
  and 300 points above the top of the screen, over the status bar.
- **`UITextView` scrolls while the caret is held past an edge, and the selection follows.** At the bottom, the
  selection reached the line under the keyboard's top and the view began to move about 0.7 s later: 22 points in the
  first 0.7 s, 74 by 1.3 s, then 6,000 points a second by 1.9 s and 13,000 by 3.3 s, when the run ended 14,800
  points on. At the top it moved at 300 to 450 points a second for the first 1.5 s and then faster, until it reached
  the text's start. Meanwhile the selection was set about every 0.15 s to the line at the edge, keeping the caret in
  the text there, faded.
- **The keyboard sends no point while the finger rests**, and its point is in the text input view's coordinates as
  they were before the scroll. The floating caret, a subview of the scrolled content, scrolled away with the text:
  nothing that showed stayed under the finger. When the finger lifted, the keyboard sent its last point once more,
  and the selection went back to the line that point now lay on, near where the hold began (3483 after the bottom
  edge, 2319 after the top), off screen. A real finger is never quite still and keeps the keyboard sending points;
  whether those take the scroll into account was not measured on a phone.

## The edit menu

`s19` taps the caret before the drag, which shows `UITextView`'s edit menu (Paste, Select, Select All, AutoFill).
The menu stayed shown, at the place it had, while the caret moved under the drag, and was still there a second after
the finger lifted, though the caret had moved four characters and a line from where it was tapped.

## What the app did

The host leaves the three methods out, so UIKit shows nothing but the selection the keyboard sets: the platform's
caret, drawn by `UITextInteraction`, jumps from one character to the next, as the owner saw. With the methods
present and doing nothing, the calls arrive as in `UITextView`, and the caret still jumps.

The drag also changed the text. Passing "Proto 2" on the first line, the app's text became "Protocol 2", with or
without the three methods, and `UITextView`'s never did. Logged, the keyboard called `replaceRange:withText:` over
"Proto" with "Protocol" in the turn after it set the caret after "Proto ": the host tells the keyboard's input
delegate `selectionWillChange:` and `selectionDidChange:` around every selection UIKit sets, which a triple tap
needs (`docs/research/ios-text-input.md`), and the keyboard took a caret after a word and a space, newly told, as
that word typed, and replaced it with its correction. Not telling it during the float stopped it.

UIKit also puts back the alpha of its own cursor view whenever its selection display lays it out, the refresh after
the host fades it: recorded at each refresh, the caret in the text was faded for one and opaque for the next, and
then opaque throughout once the host laid the display out first. The host therefore switches the display off while
the caret floats and draws the caret in the text itself.

## Proving it

`tools/ios-scenarios/s19-space-bar-drag.sh` plays the drag of the first run on `note.txt` and records every caret
view's place and opacity at each refresh, through the scenario hook `record`. It prints how many places the caret
that shows took while the finger moved and its largest step between two refreshes.
`tools/ios-scenarios/s20-space-bar-edges.sh` holds the floating caret past each edge of `long-note.txt` and prints how
far the text scrolled and where the caret was left after the lift.

With the host's floating caret built, on 22 November 2026 on `phase-1-fixes` merged in:

| Run | `UITextView` | The app |
|---|---|---|
| s19: places the caret that shows took while the finger moved, and its largest step | 65, 2.3 points | 62, 4.6 points |
| s19: the caret in the text near the floating caret | opacity 0.01, and opaque past 15 points | the same |
| s19: the lift | the floating caret moves towards the caret over 0.06 s and goes | the same, over 0.06 s |
| s19: the text after the drag | "Rust Proto 2" | "Rust Proto 2" (before: "Rust Protocol 2") |
| s19: the edit menu or the toolbar shown before the drag | stays shown, in its place, through the drag and after | the same |
| s20 bottom: scrolled; the caret after the lift | 6,468 points; 5,892 points above the screen | 1,258 points; 529 points from the top, above the keyboard |
| s20 top: scrolled; the caret after the lift | did not scroll in this run (it did in the first, above) | 1,517 points; 58 points from the top, below the status bar |

Both floating carets moved 2.3 points a refresh while the finger moved, 60 times in `UITextView` and 58 in the
app; the app's one step of 4.6 is a refresh that passed without a move. Why that refresh was missed was not looked
into.

## What follows for a design

Matching `UITextView` needs the host to draw the floating caret itself, since UIKit offers custom text inputs no
part that does it: a `UIStandardTextCursorView` of its own moved to each point, the caret in the text nearly
transparent near it and grey further away, drawn by the host too while the platform's selection display is off, and
the floating caret brought onto the caret in the text at the end. The keyboard keeps moving the selection as it does
now, and is not told of each step. The toolbar, like the edit menu, stays as it was.

At the edges, the app takes from `UITextView` that holding the floating caret past the top or the bottom of the text
shown scrolls, and that the caret in the text follows. It departs from it in three ways. The speed is the host's
for a selection handle held at an edge (`host_ios::HANDLE_EDGE_SCROLL_SPEEDS`), which the owner chose over
`UITextView`'s race for handles (`docs/research/edge-scrolling.md`). The floating caret keeps its place on screen
while the text scrolls under it, rather than scrolling away. And the keyboard's points after the scroll are moved
by as much as the text scrolled and kept within the text shown, so that the selection stays where the scroll left it,
on screen, when the finger lifts.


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

## Measured again, after the owner tried it on the phone

On 22 November 2026 the owner tried the floating caret on an iPhone: "The greyed out caret that shows the position
while spacebar gesture on ours is blue when it should be grey", and "Native edge scroll in the spacebar gesture is a
little different. I feel like the cursor moves up and down quicker on native. On ours I can't even get it to scroll
down, but I can on native." A screenshot from the phone showed two carets in light appearance, the keyboard up: one
right after the text's last character in a lighter blue, and one about 14 points to its right and 9 lower in a darker
blue. The owner judged where both sat right, and only the first's colour wrong.

The scenario recording now also reads each caret view's tint and the colour it fills itself with, from the first
layer under it that has a background colour (`host-ios-scenarios`, `caret_views.rs`), and the step `spaceglide` of
`tools/ios-scenarios/hid.sh` presses the space bar, moves the finger by an offset and holds it, still or moving a
point down and back every 0.1 s as a resting finger does. The runs were in the simulator, the iPhone 17 Pro on iOS
26.5 at 60 Hz, on `long-note.txt` and on a two-line note ending in "I suppose." with no line break after it. The
keyboard's top was 540 points from the top of the screen and the status bar's bottom 62.

### The colour

| Caret | `UITextView`: tint; fill | The app before: tint; fill |
|---|---|---|
| The floating caret | 0.26/0.42/0.95; the same | 0.26/0.42/0.95; the same |
| The caret in the text, from the float's start | 0.26/0.42/0.95; black at 30% | 0.56/0.56/0.58, `systemGray`; 0.00/0.53/1.00 |

The ghost is grey because `UITextView` fills it with black at 30% opacity; its tint stays blue. The host gave its own
`UIStandardTextCursorView` for the caret in the text a grey tint, which that view does not draw with: it filled itself
with the system blue it was made with, the lighter blue of the screenshot, beside the floating caret's tint. The
simulator showed the same blue; the scenarios read only places and opacities then. A plain view filled with the label
colour at 30% opacity is black at 30% in light appearance.

### Travel

The keyboard, not the text view, turns the finger's movement into the floating caret's: the same drag moved both
apps' floating carets alike, about 1.13 points for each point the finger moved up or down (90 points down took both
from 474 to 576). A finger that moves a point down and back moved the floating caret by 0.3. From the space bar, about
773 points from the top of the screen on this phone, the finger can move only about 100 points down before the
screen ends, so the floating caret can go about 110 points below where the caret was.

### At the edges

| Run, finger held still | Floating caret's middle at its deepest | Scrolled |
|---|---|---|
| Bottom, `UITextView` | 507, 525: 33 and 15 above the keyboard | no |
| Bottom, `UITextView` | 527, 13 above the keyboard | yes: 9, 25, 66, 600 and 8,700 points 0.5, 1, 1.5, 2 and 3 s after it started |
| Bottom, `UITextView` | 545, 548, 567 | yes, alike |
| Top, `UITextView` | 100, 99, 80: 38, 37 and 18 below the status bar | no |
| Top, `UITextView` | 77, 15 below the status bar | yes: 91, 476, 1,024 and 1,480 points (the text's start) after 0.5, 1, 1.5 and 2 s |
| Top, `UITextView` | 57, 36 | yes: 121 and 183 points in 0.5 s, 392 and 423 in 1 s |
| Bottom, the app before | 566 | yes, at the handle's speeds: 23 points past the keyboard's top were needed |

- **Where it starts.** `UITextView` scrolls down with the floating caret's middle 12.6 points above the keyboard's top
  and not at 14.8, and up with it 15.3 points below the status bar and not at 17.7: before the floating caret reaches
  either edge. The host takes 14 and 16. The app needed it 23
  points past the keyboard's top, the reach of a selection handle, which hangs below its text, and 3 points below the
  status bar.
- **How fast.** At the bottom `UITextView` creeps, 25 to 60 points a second for the first second and a half, then
  races, 6,000 to 10,000 points a second, as the selection jumps many lines at each step it takes every 0.15 s. At the
  top it scrolls at 250 to 700 points a second for the first second and a half, and faster after; these runs reached
  the text's start after about two seconds, so the speed beyond that was not measured.
- **A finger that is never still.** The floating caret is a view in the scrolled text, and the keyboard's points are
  in the text view, so the floating caret scrolls away with the text. With the finger held still the keyboard sends
  no point and the scroll goes on, as in the first run. With a finger that moves a point down and back every 0.1 s,
  each point the keyboard sends is judged again where the text has carried it: at the bottom the scroll stopped
  after 112 points, once the floating caret had come back 76 points above the keyboard, and the selection was then on
  its line, on screen. To scroll further the person moves the finger further down.

The app could not start scrolling down on the phone with a real finger, by the measurements: it needed the floating
caret's middle 23 points past the keyboard's top, 36 points deeper than `UITextView`, and the finger's reach from the
space bar takes the floating caret only about 110 points down, so the caret had to start within about 70 points of
the keyboard's top, where `UITextView` starts scrolling from about 110. The owner's sense that `UITextView`'s caret
moves up and down quicker fits its scroll: it starts sooner and races where the app's kept to a handle's 600 points a
second.

### The ghost on another line, and below the last line

`UITextView` shows the ghost only while the floating caret is on the caret's line: with the floating caret a line
below and 36 points away, past a line's end, the caret in the text stayed at 0.01. And it keeps the floating caret
on the text: dragged down from the end of the text's last line, its middle stayed within about 2 points of the
caret's. The keyboard does not keep its point so: in the app the floating caret went 8 points below the last line
and, 16.6 points from the caret, the ghost showed, as in the owner's screenshot. The owner judged those places right,
so the app keeps them: the ghost shows by its distance alone, 15 points, and the floating caret goes where the
keyboard's point is.

## Proving it

`tools/ios-scenarios/s19-space-bar-drag.sh` plays the drag of the first run on `note.txt` and records every caret
view's place and opacity at each refresh, through the scenario hook `record`. It prints how many places the caret
that shows took while the finger moved and its largest step between two refreshes.
`tools/ios-scenarios/s20-space-bar-edges.sh` holds the floating caret at each edge of `long-note.txt` and prints how
far the text scrolled and where the caret was left after the lift. Both also read each caret view's colours, and s19
prints the ghost's fill and how long it took to fade in.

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

After the owner tried it on the phone, with the caret in the text drawn in `UITextView`'s grey and the edges taken
from `UITextView` ("Measured again" above), on 22 November 2026; s20 now holds each edge with a finger that moves a
point down and back every 0.1 s, and starts both from the middle of `long-note.txt`:

| Run | `UITextView` | The app |
|---|---|---|
| s19: the ghost's fill, light appearance | black at 30% | black at 30% (before: the system blue, 0.00/0.53/1.00) |
| s19: the ghost's fill, dark appearance | white at 30% | white at 30% |
| s19: the ghost's fade from faded to opaque, counted in refreshes | 0.15 s | 0.13 s (before: at once) |
| s20 bottom: scrolled; the caret after the lift | 70 points, then stopped once the floating caret was back inside; 472 points from the top | 57 points, the same; 508 points from the top |
| s20 top: scrolled; the caret after the lift | 74 points, the same; 88 points from the top | 71 points, the same; 64 points from the top |

The app's s20 figures were measured with `UITextView`'s speeds, before the app took a selection handle's (below).

Both floating carets moved 2.3 points a refresh while the finger moved, 60 times in `UITextView` and 58 in the
app; the app's one step of 4.6 is a refresh that passed without a move. Why that refresh was missed was not looked
into.

## What follows for a design

Matching `UITextView` needs the host to draw the floating caret itself, since UIKit offers custom text inputs no
part that does it: a `UIStandardTextCursorView` of its own moved to each point, the caret in the text nearly
transparent near it and grey further away, drawn by the host too while the platform's selection display is off, and
the floating caret brought onto the caret in the text at the end. The keyboard keeps moving the selection as it does
now, and is not told of each step. The toolbar, like the edit menu, stays as it was.

At the edges, the app takes from `UITextView`, after the owner tried both on the phone ("Measured again" above),
where the scroll starts, 13 points above the keyboard's top and 15 below the status bar, which the host takes as 14
and 16 (`host_ios::FLOATING_CARET_EDGE_RULES`), and that the floating caret scrolls with the text, so that a finger that is
never still stops the scroll once the text has carried the floating caret back inside. While the text scrolls, the
caret in the text is put on the line at the edge, inside the text shown. It departs from `UITextView` in one way:
after the text scrolled, a hit test the keyboard asks for outside the text shown leaves the caret in the text where it
is, so that a finger lifted after the text carried the floating caret off screen leaves the caret where the person
took it, on screen, where `UITextView` puts it back near where the hold began.

The speeds measured above stay what UIKit does, but the app no longer follows them: on the iPhone the owner found
them too slow going up and much too fast going down, racing after a second and a half. The floating caret scrolls
the same way at both edges, on the curve a selection handle uses (`host_ios::FLOATING_CARET_EDGE_SCROLL_SPEEDS`),
which starts slow enough to read the lines as they pass and stops at a speed where a paragraph can still be stopped
on.

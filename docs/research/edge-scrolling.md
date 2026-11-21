# Scrolling while a selection is dragged past an edge

How fast the platforms' own text views scroll while a selection is dragged past the top or bottom of what they show,
measured for ticket #105 on 21 November 2026 and again on the iPhone the same day after the owner found the app too
fast there, and how the app's edge scrolling compares. Before it, the app scrolled
at 20 pixels a second for each pixel past the edge, up to 6,000, numbers chosen without a comparison.

## Verdict

- **`NSTextView` moves a step every tenth of a second, 6 points longer than the pointer is past the edge.** With the
  pointer 1, 2, 4 and on to 512 points below the view, each step was 7, 8, 10 and on to 518 points, 100 ms apart
  (93 to 107 ms), from about 100 ms after the pointer went past. That is a speed of 10 points a second for each point
  past the edge and 60 more: 70 points a second just past it, 2,620 at 256 points. Held still 16 points below for six
  seconds, every one of its 60 steps was 22 points: the speed does not grow with time. Nothing capped it up to 512
  points, the furthest measured.
- **Above the top it is the same**, from 4 points past on. At 1 and 2 points above, the steps were 8.5 and 9 points.
- **The app now scrolls at that speed, smoothly**: 10 pixels a second for each pixel past and 60 more, with no top
  speed, on every platform that runs the selection gestures itself, the Mac and Linux
  (`SELECTION_DRAG_SCROLL_SPEED` in `crates/notebook-editor/src/drag_scrolling.rs`). It moves a little each frame
  rather than in steps of a tenth of a second, so at any moment it is within one of `NSTextView`'s steps of where
  `NSTextView` would be. A list drag keeps its own speed, 20 pixels a second for each pixel into the band at the edge,
  up to 6,000 (`LIST_DRAG_SCROLL_SPEED`).
- **On the Mac, the app's trace matches `NSTextView`'s within a tenth of its speed** at every distance past the
  bottom, by 4.5 % at the most, and past the top from 4 to 128 points. The tolerance is a tenth because a hold of a
  second and a half can end one of `NSTextView`'s steps either side of a smooth scroll at the same speed.
- **On the iPhone, the app must scroll, and now does, on `UITextView`'s curve.** UIKit's text interaction drags the
  app's selection handles to the bottom of the screen but leaves the app's scroll view where it is; `UITextView`
  scrolls itself. It scrolls only while the finger is within about 10 points of its edge, at a speed that grows
  with time and not with depth: about 14 points a second at first, 40 after a second, 1,300 after two and 13,000
  and more from 2.2 seconds. The iOS host now does the same while the finger holds a handle within 10 points of the
  top or the bottom of its scroll view, on a curve fitted to those measurements (`HANDLE_EDGE_SCROLL_SPEEDS` in
  `crates/host/src/ios/handle_edge_scrolling.rs`), and moves the dragged end of the selection with the text under
  the finger. From 100 points scrolled to 10,000 it reaches each distance within a twentieth of a second of
  `UITextView`, and the first 100 points within 3 points of it (below).
- **On the iPhone the edges are those of what `UITextView` shows, and a moving finger at the top keeps it slow**
  (below, "Finger depths at both edges"). It scrolls up from 2 points below the status bar, not from the top of the
  screen, and down from 23 points past the top of the home indicator, or of the keyboard when its view ends there.
  Held still, it speeds up sooner at the top than at the bottom. At the top a finger that moves a point every tenth
  of a second makes it stop at about 1,600 points a second and start again from its slowest, so that it scrolls
  about 50 to 200 points a second; at the bottom such a finger changes nothing. The app was alike only at the
  bottom: at the top it scrolled only over the status bar, on the bottom's curve, and with a moving finger it reached
  thousands of points a second where `UITextView` stays under 200. The iOS host now follows each of these.

## How it was measured on the Mac

`tools/compare-scrolling-mac.sh selection-past-the-end selection-past-the-start selection-held-past-the-end`, on the
agent display (the M1's built-in display, 60 Hz, scale 2), leased alone, on the large generated library at the
default text size, in a 1200 × 900 point window that AppKit fitted to 1200 × 870. Each scroll presses the view under
the middle of the scroll view inside the program, then moves the pressed mouse past an end and holds it there for 90
refreshes, a second and a half, before the next distance (`docs/design/driving-a-host.md`, "Scroll traces on
macOS"). `NSTextView`'s own tracking loop takes the drags posted to the program's queue, and its periodic events move
the view; no permission from macOS is needed. The trace records where the scroll view was at each move, and the
comparison works out the speed in each hold, from the drag to the next one, or for the last, to the last move.

| Pointer past the bottom | `NSTextView`'s step | Its speed over the hold | The app's speed |
|---|---|---|---|
| 1 point | 7 points | 69 points a second | 69 |
| 2 | 8 | 80 | 80 |
| 4 | 10 | 99 | 100 |
| 8 | 14 | 137 | 140 |
| 16 | 22 | 218 | 220 |
| 32 | 38 | 398 | 380 |
| 64 | 70 | 697 | 700 |
| 128 | 134 | 1,284 | 1,340 |
| 256 | 262 | 2,699 | 2,620 |
| 512 | 518 | 5,290 | 5,209 |

- A speed over a hold is less exact than a step: the hold starts and ends between steps, and while `NSTextView` lays
  out far text its main thread runs late, so a hold of 90 refreshes lasted 1.51 to 1.76 s.
- Past the top, beyond 128 points, the speeds compare the two views' layout rather than their edge scrolling.
  `NSTextView`'s steps stayed at 262 and 518 points but came further apart, 17 in 1.81 s at 256 points, as it laid
  out the text above; the app's offset took in two corrections of estimated heights, 464 and 254 points, as the
  blocks above were read. Its moves between them were 35 points a frame.
- At 1 and 2 points above the top, `NSTextView`'s steps of 8.5 and 9 points made it 19 % and 11 % faster than the
  app. The half points suggest the window's title bar, which covers the top of the scroll view, plays a part; it was
  not looked into.
- The traces are in `/var/tmp/notebook-rust/edge-scrolling-traces/` on the Mac.

## Who scrolls on the iPhone

Ticket #105's scenario `tools/ios-scenarios/s13-handle-at-the-edge.sh`, run in the simulator (an iPhone 17 Pro,
402 × 874 points, iOS 26.5) on a library of one note of 600 lines, against `UITextView` and then the app. A double
tap selects the first word; its handle is dragged straight down in half a second to a height on the screen and held
there six seconds, and where the view is scrolled to is recorded at each refresh of the screen (`record`, which
`crates/host/src/ios/scenario_recording.rs` keeps for the scenarios).

- **Who scrolls.** In both, the selection followed the handle down, to line 12 at 560 points. `UITextView` scrolled
  itself near its edge. The app never moved at any height, 560 to 873: UIKit's text interaction moves the handle and
  sets the selection through the app's `UITextInput`, and does not scroll the scroll view the app's text input view
  sits in. So on the iPhone, as on the Mac and Linux, edge scrolling is the app's to do.
- **Where.** The scenario's `UITextView` reaches the bottom of the screen, under the keyboard, and the edge it scrolls
  at is its own bottom, at 874 points. Held at 858 or 862 points it did not scroll; at 866, 870 and 873 it did,
  alike. The band is somewhere from 8 to 12 points deep. How a text view inset for the keyboard behaves, and the top
  edge, were not measured.
- **How fast.** The same at every height that scrolled, so the speed depends on the time held and not on how deep
  in the band the finger is. Its speed over each tenth of a second, from the refresh it first moved, at 870 points:

| Time held | 0 s | 0.5 s | 1.0 s | 1.5 s | 1.8 s | 2.0 s | 2.1 s | 2.2 s to 3.1 s |
|---|---|---|---|---|---|---|---|---|
| Speed, points a second | 14 | 20 | 40 | 123 | 380 | 1,320 | 3,933 | 11,900 to 23,700 |

  It moved a fraction of a point on some frames and none on others at first (0.3 to 1.3 points), and reached the end
  of the 23,569 points that scroll 3.5 s after it started. The simulator refreshed every 17.1 ms.

## The app on the iPhone

Before the measurements below, the iOS host scrolled its own scroll view while a finger that drives one of UIKit's
gestures over the text, such as `UITextRangeAdjustmentGestureRecognizer`, the handle's drag, was within 10 points of
the top or the bottom of the scroll view, on one curve. The edges and the top's curve have since changed (below,
"Finger depths at both edges"); the rest holds. At each refresh of the screen it moves on by the distance the curve gives for the
time held since the finger came into the band; a finger that leaves the band and comes back starts slow again.

- **The curve.** A speed against the time held, linear between ten points and kept at the last after three seconds:
  13 points a second at once, 18 at 0.5 s, 36 at 1 s, 87 at 1.5 s, 240 at 1.8 s, 710 at 2 s, 1,400 at 2.1 s, 8,600
  at 2.2 s, 12,200 at 2.3 s and 17,000 from 3 s. It was fitted to the mean of `UITextView`'s three runs at 866, 870
  and 873 points, which differed by under 6 points at every tenth of a second, so that the distance it gives is
  within 6 % of `UITextView`'s at each half second and within 13 % at each tenth.
- **The selection.** UIKit sets the selection only when the finger lifts, and once the scroll view moves under its
  handle drag it sets nothing at all, so the host takes the drag over as it first scrolls: the end of the selection
  whose caret is nearer where the finger touched down is the one dragged, and from then until the finger lifts the
  host moves that end to the text under the finger, offset as the handle was from the finger at touch down. Held at
  870 points, the selection ran from the start to line 588 when the finger lifted, where the app's text ended under
  the finger; `UITextView`'s ran to line 405 although it had scrolled to its end.
- **The match.** Run against `UITextView` at 870 points, the scenario's last line gives how much later than
  `UITextView` the app first scrolled each distance: by 10 and 20 points, 88 and 71 ms earlier, from the first
  refresh at which each moved; from 50 to 10,000 points, between 38 ms earlier and 34 ms later. The tolerance is a
  twentieth of a second from 100 points on, where a refresh is a third of it, and 3 points before that, where
  `UITextView` moves a third of a point at a time and the first refresh at which each moved is uncertain by a frame
  or two. Its distances each half second to 2.5 s were 11, 25, 58, 246 and 4,907 points against `UITextView`'s 8,
  22, 53, 195 and 4,581; at 2 s the curve climbs 700 points a second each tenth of a second, so a shift of
  30 ms makes a quarter's difference there. After 3 s `UITextView` jumped to the end of its text, 7,000 points in
  0.2 s, and the comparison stops.
- **Not measured then.** `UITextView` at the top edge, and a text view inset for the keyboard: both are measured
  below.

## Finger depths at both edges

Measured on 21 November 2026 with `tools/ios-scenarios/s14-edge-scrolling.sh`, in the same simulator on the same
library, after the owner found the app's edge scrolling on a real iPhone clearly too fast. The scenario records each
refresh's offset with the selection and, for `UITextView`, the line of the note shown 120 points down, so that a jump
in its offset can be told from a correction of estimated heights: every jump below moved as many lines as points.
The keyboard is up in every run, since the double tap that selects the word raises it; the status bar's bottom is
at 62 points, the home indicator's top at 840 and the keyboard's top at 540. The top edge drags the start handle of
a word shown 450 points down; the bottom edge drags the end handle of the first word.

Each cell gives how far the view had scrolled 0.5, 1, 1.5 and 2 seconds after it first moved, in points, or "none"
when it did not move in five seconds. "Moving" is a finger that moves 1 point away from the edge and back every
tenth of a second, as a finger at rest is never still, and its cell gives the distance after five seconds. "Before"
is the app as the owner had it, at `a3213c5`; "after" is the app now.

| Finger | `UITextView` | App before | App after |
|---|---|---|---|
| Top, 5 points (over the status bar) | 9, 33, 295, 3,317 | 11, 25, 57, 243 | not run still; the same as 62 by `HANDLE_TOP_BAND` |
| Top, 62 (the status bar's bottom) | 9, 33, 295, 3,317 | none | 11, 37, 482, 3,575 |
| Top, 63 and 64 | 9, 33, 295, 3,317 | none | 11, 38, 497, 3,577 (at 64) |
| Top, 66, 68, 70 and 100 | none | none | none |
| Top, 62, moving | 231 and 270 in two runs | none | 746 |
| Top, 5, moving | 779 and 1,011 in two runs | about 33,000, to the start | 864 |
| Bottom, 800 and 845 | none | none | none |
| Bottom, 862 | none | none | scrolls: the keyboard is up, so 862 is past 563 |
| Bottom, 864 | 8, 22, 53, 195 | none | 11, 25, 59, 242 |
| Bottom, 866 and 870 | 8, 22, 53, 195 | 11, 25, 60, 246 | 11, 26, 64, 310 (at 870) |
| Bottom, 870, moving 1 or 2 points down or up | 8, 22, 53, 195, then as still | as still | as still |
| Above the keyboard, 555 | none | — | none |
| Above the keyboard, 565 to 600 | 9, 25, 61, 237 | — | 11, 25, 59, 211 |
| Above the keyboard, 600, moving | 9, 25, 59, 224, then as still | — | 11, 25, 60, 248 |

"Above the keyboard" is `UITextView` ending at the keyboard's top, as an app's text view does that keeps its text
clear of the keyboard (`SCENARIO_REFERENCE_ABOVE_KEYBOARD`); the app's own runs there are the same as at the bottom
of the screen, with the keyboard up.

- **The edges.** `UITextView` scrolls up while the finger is less than about 3 points below the bottom of the status
  bar, over it included, and down once the finger is more than about 23 points past the bottom of what it shows:
  the top of the home indicator when it reaches under the keyboard (864 scrolled, 862 did not), the keyboard's top
  when it ends there (565 scrolled, 555 did not). The end handle hangs below the text it drags, which may be why the
  bottom reaches further. How deep the finger is past the edge changes nothing. The iOS host now scrolls between
  `HANDLE_TOP_BAND` below the status bar and `HANDLE_BOTTOM_REACH` past the home indicator or the keyboard, whichever
  is higher (`SeenSpan`), so with the keyboard up it scrolls as a text view inset for the keyboard does, where the
  scenario's full-screen `UITextView` waits for the bottom of the screen.
- **s13 again.** Run against the `UITextView` above the keyboard, s13's last line gives the app between 46 ms earlier
  and 15 ms later than it from 50 points to 10,000, inside the twentieth of a second. Against the one under the
  keyboard the app is now 46 to 74 ms earlier, because the finger passes the keyboard's edge on its way to 870
  points and starts the app's scrolling there, as it starts that of a text view inset for the keyboard.
- **The top's curve.** Held still at the top, `UITextView` reached 133 points at 1.4 s and 3,317 at 2 s, where the
  bottom's curve reaches 53 and 195. `HANDLE_TOP_EDGE_SCROLL_SPEEDS` is fitted to it: its distances at 0.5, 1, 1.2,
  1.4, 1.5, 1.6, 1.8, 2, 2.2, 2.5 and 2.6 s are within 5 % of `UITextView`'s. In the simulator the app's moves lag
  the curve by about one refresh at the start, so the run at 1.5 s, where the curve climbs 1,000 points a second
  each tenth of a second, reads 482 against 295.
- **A moving finger at the top.** With the finger moving a point every tenth of a second, `UITextView` followed its
  still curve to about 1.45 s, 1,300 to 1,600 points a second, then stopped for a tenth of a second and started again
  at 13 points a second, every 1.5 to 1.7 s, gaining 70 to 290 points each time. Moves before that did not restart
  it, and at the bottom, under the keyboard or above it, the same moves never did. The host restarts the time held
  when a finger at the top moves while the curve gives `HANDLE_TOP_RESTART_SPEED`, 1,000 points a second, or more.
  Over five seconds the app scrolled 746 and 864 points where `UITextView` scrolled 231 to 1,011: within a few times
  of it, where before the change the app ran to the start of a long note. What sets the restart off was not found;
  a move of any size, at any time after the curve passes that speed, is the host's guess.
- **Where the earlier comparison went wrong.** It held the finger perfectly still at the bottom of the screen with
  the keyboard up, and there the app matched and still matches. It never moved the finger, never measured the top,
  and compared only with a `UITextView` that reaches under the keyboard. The simulator's refresh, 17 ms, and the
  recording at each refresh did not skew it: the app's speed is taken from the clock, not counted in refreshes, and
  a hold of five seconds in each mode gave the same distances run after run within a few points.
- **Why a real iPhone may still feel faster than the Mac.** At the bottom the app and `UITextView` agree, still or
  moving, and both ramp to thousands of points a second after two seconds: that is the platform's own behaviour, and
  the Mac's `NSTextView` instead scrolls at a speed set by how far past the edge the pointer is. The app scrolls from
  one source only: UIKit scrolls none of the app's views (above, "Who scrolls on the iPhone"), and the editor's
  `SELECTION_DRAG_SCROLL_SPEED` drives only the pointer's own selection gestures, which the iOS host leaves to UIKit.
  The device was not measured: its 120 Hz screen changes nothing in the app's speed, which follows the clock, and
  points are the same on the device as in the simulator, so a difference there would be in `UITextView`'s own
  timing or in how a real finger moves. The owner can compare by selecting in Notes, holding a handle at the
  keyboard's top for three seconds, and doing the same in the app.

## Versions

| Part | Version |
|---|---|
| macOS | 26.6.2 (25G83), on an M1 with a 2560 × 1600 built-in display at 60 Hz |
| Rust | 1.99.0, the pinned toolchain |
| objc2, objc2-app-kit, objc2-ui-kit | 0.6.5, 0.3.2 |
| Simulator | `alizarin`, an iPhone 17 Pro, iOS 26.5, 60 Hz |

## Steps to repeat

1. The Mac: `tools/compare-scrolling-mac.sh selection-past-the-end selection-past-the-start
   selection-held-past-the-end`, with the agent display free.
2. The iPhone: on the Mac, build `notebook-ios` for `aarch64-apple-ios-sim` and bundle it with the scenarios'
   identifier as `docs/research/ios-text-input.md` says, make the library with `generate-library --text
   tools/ios-scenarios/long-note.txt --path <library>`, then inside `livetree simulator run --wait`, with
   `SCENARIO_NOTE` set to `tools/ios-scenarios/long-note.txt` and `SCENARIO_LIBRARY` to the library, install the
   bundle with `tools/ios-scenarios/scenario.sh install` and run `S13_RUN=<y> S13_TO_Y=<y>
   tools/ios-scenarios/s13-handle-at-the-edge.sh` for each height. Its last line gives both modes' distances each
   half second and how much later than `UITextView` the app reached each distance.
3. The depths at both edges: with the same bundle and library, run `S14_EDGE=<top|bottom> S14_Y=<y>
   [S14_JITTER=<points>] tools/ios-scenarios/s14-edge-scrolling.sh` for each row of the table, and with
   `SCENARIO_REFERENCE_ABOVE_KEYBOARD=1` for the rows above the keyboard. Its last line gives each mode's distances
   each half second.

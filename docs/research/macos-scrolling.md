# Scrolling on macOS beside a native text view

The first comparison of the current `phase-1` build's scrolling with the platform's own `NSScrollView` and
`NSTextView`, run on the Mac on 19 November 2026 for ticket #74. The owner scrolled ticket #66's build that day and
found it choppy at times, worst when dragging the scroll bar, and with no bounce. This report says what the traces
show for each.

## Verdict

- **Choppy scrolling: every frame reaches the screen one refresh late.** During a trackpad drag, 60 of 60 frames
  that followed input were late for the display's refresh, and 20 of 20 for a wheel, against 1 of 60 and 1 of 20 for
  `NSTextView` under the same input. The app's own work is not the cause: a frame took 3.3 ms at the median and
  9.5 ms at the slowest to make, draw and present. The time goes after the app's layout pass returns: the turn of
  the event loop that runs the layout pass starts 0.2 ms after the display wakes it and ends about 17 ms later, so
  the commit of the new drawing layer contents misses the refresh it was made for. Every frame is late by exactly
  one refresh, so the motion is even but a sixtieth of a second behind the fingers, and a frame that takes longer
  falls a second refresh behind. The likeliest cause, not yet
  proven, is Core Animation taking in a new 2400 × 1740 `CGImage` of 16.7 MB as the layer's contents every frame,
  which `NSTextView` never does: it moves tiles it has already drawn.
- **The scroll bar: the same late frame, and a length that keeps changing.** While the knob was dragged from the
  end to the middle of the track, 59 of 59 frames were late by one refresh, against 5 of 57 for `NSTextView`. Each
  drag shows a place far from the last; since ticket #73 the app draws it in 11.6 ms at the median and 19.5 ms at
  the slowest (before #73: 33.6 ms and 239 ms, with 190 refreshes missed). The length that scrolls changed 22 times
  during the drag, by 81 to 943 points each, as the app's estimate of the notebook height was put right, so the knob
  moves under the pointer; `NSTextView`'s changed 10 times, by up to 1,592 points. The knob stayed within 1.6 % of
  the track of the pointer in both.
- **No bounce: the current build bounces.** The scroll view went 32 points past the end and 15 past the start,
  against 36 and 21 for `NSTextView`, and the app draws the notes moved with it (ticket #46), as the two frames below
  show. The owner's build was ticket #66's, from before ticket #46 drew the bounce, when the app held the notes still
  while the scroll view went past an end.
- **A far place is drawn in 9 ms since ticket #73.** Before it, the first frame after the scroll view was put at
  the start of the large library took 1.7 to 1.8 seconds.

## How it was measured

`tools/compare-scrolling-mac.sh` on the Mac, from this branch after merging `phase-1` with tickets #72 and #73. For
each scroll it runs the release build of the script driver twice: once on a fresh copy of the large generated
library (version 5) with the real program, and once with `NSTextView` showing the same library's text at the body
text size of 13 points, each in a 1200 × 900 point window, which AppKit fitted to 1200 × 870 on the owner's screen,
at a scale of 2. Both use the host's own `NSScrollView` subclass, which only observes, with the owner's setting of
scroll bars shown while scrolling. The scroll is played inside the program, one input at each refresh, and the
trace is written when the window closes (`docs/design/driving-a-host.md`, "Scroll traces on macOS"). The traces and
comparisons are in `/var/tmp/notebook-rust/ticket-74/scroll-traces/` on the Mac.

The display refreshes every 16.67 ms (60 Hz), as `CADisplayLink` reported it in every trace.

| Scroll | What is played | Frames late after input, app | `NSTextView` | Refreshes missed, app | `NSTextView` |
|---|---|---|---|---|---|
| A trackpad drag | 60 events of 12 points from the end towards the start | 60 of 60 (100 %) | 1 of 60 (1.7 %) | 61 | 1 |
| A wheel | 20 clicks of one line towards the start, one every third refresh | 20 of 20 (100 %) | 1 of 20 (5 %) | 21 | 2 |
| A drag past the start | 25 events of 12 points past the start, then let go | 15 of 15 (100 %) | 10 of 16 (62.5 %) | 26 | 11 |
| A drag past the end | 25 events of 12 points past the end, then let go | 15 of 15 (100 %) | 9 of 18 (50 %) | 26 | 9 |
| A drag of the scroll bar | the knob from 98 % of the track to 50 %, over 60 refreshes | 59 of 59 (100 %) | 5 of 57 (8.8 %) | 61 | 6 |

| Scroll | A frame drawn by the app, median and slowest | Past the start, app and `NSTextView` | Past the end | Changes of the length that scrolls |
|---|---|---|---|---|
| A trackpad drag | 3.3 ms, 9.5 ms | | | 0 and 1 |
| A wheel | 4.3 ms, 10.4 ms | | | 0 and 1 |
| A drag past the start | 2.8 ms, 8.8 ms | 15 and 21 points | | 1 and 0 |
| A drag past the end | 3.5 ms, 9.0 ms | | 32 and 36 points | 0 and 1 |
| A drag of the scroll bar | 11.6 ms, 19.5 ms | | | 22 and 10 |

- A frame counts as late when it reached the screen at a later refresh than the first refresh after the earliest
  input it showed. It reaches the screen at the first refresh after the commit that ends the event loop's turn.
- During the drag past the end the scroll view itself moved less in the app than in `NSTextView` under the same
  events: 18 points after the third input against 30, and up to 70 points apart. `NSScrollView` works out how far a
  drag past an end goes; it got the same events in both, so the difference comes from when they reached it, which
  the late frames hold up.
- In the drag of the scroll bar the offsets themselves differ by up to 455,582 points, because the app's notebook is
  1,353,097 points long by its estimate and `NSTextView`'s text 482,717 points; the knob's place is what compares.

### Where a frame's time goes

The trace's `took` on each commit is too coarse for this, so one run of the trackpad drag logged each activity of
the main run loop with `CFRunLoopObserver` and the start of the host's layout pass, and was then taken out. In a
typical turn: the display wakes the run loop, sources are handled from +0.0 ms, the host's layout pass starts at
+0.2 ms and finishes drawing and presenting at +3.7 ms, and the run loop leaves the turn at +17.0 ms with no other
observer firing between. In `NSTextView`'s trace the commit after each input comes 6 to 8 ms after it, before the
next refresh.

### The bounce, drawn

The app's frames at the end of the notebook and 32 points past it, in the drag past the end, cut to the bottom 300
points. They were saved in a run before tickets #72 and #73 were merged, at the text size of 17 px then:

![At the end](macos-scrolling/at-the-end.png)

![32 points past the end](macos-scrolling/32-points-past-the-end.png)

## What an agent can drive, and what needs the owner

- In process, with no permission: trackpad events made as the system makes them and given to the scroll view's
  `scrollWheel:`, wheel clicks the same way, and a drag of the scroll bar's knob with mouse events given to the
  scroller, whose own tracking loop takes the drags posted to the program's queue.
- Not in process: momentum. `NSScrollView` ignores momentum events it did not make (ticket #66), so the scrolls
  above have none. The owner's own scroll with momentum is traced with `tools/compare-scrolling-mac.sh by-hand`,
  which needs nothing the owner has not granted: it was not yet run, and is asked of the owner in ticket #74's report.
- The script driver's macOS window cannot put the scroll view past an end: `NSClipView` holds its bounds inside the
  document outside a live scroll, so `move scroller` past an end lands at the end (`docs/not-yet.md`).

## Versions

| Part | Version |
|---|---|
| macOS | 26.6.2 (25G83), on an M1 with a 2560 × 1600 built-in display at 60 Hz |
| Rust | 1.99.0, the pinned toolchain |
| objc2, objc2-app-kit, objc2-quartz-core, objc2-core-graphics | 0.6.5, 0.3.2 |

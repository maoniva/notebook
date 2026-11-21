# Scrolling while a selection is dragged past an edge

How fast the platforms' own text views scroll while a selection is dragged past the top or bottom of what they show,
measured for ticket #105 on 21 November 2026, and how the app's edge scrolling compares. Before it, the app scrolled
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
- **On the iPhone, the app must scroll, and does not yet.** UIKit's text interaction drags the app's selection
  handles to the bottom of the screen and extends the selection, but leaves the app's scroll view where it is;
  `UITextView` scrolls itself. It scrolls only while the finger is within about 10 points of its edge, at a speed that
  grows with time and not with depth: about 14 points a second at first, 40 after a second, 1,300 after two and
  13,000 and more from 2.2 seconds. The app does not follow it on the iPhone (`docs/not-yet.md`).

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

Ticket #105's scenario `tools/ios-scenarios/s12-handle-at-the-edge.sh`, run in the simulator (an iPhone 17 Pro,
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
- The app on the iPhone keeps scrolling nothing at an edge while a handle is dragged; making it scroll as
  `UITextView` does needs the iOS host to see the finger during UIKit's handle drag, scroll its scroll view and move
  the selection with it, which is left to a ticket of its own (`docs/not-yet.md`).

## Versions

| Part | Version |
|---|---|
| macOS | 26.6.2 (25G83), on an M1 with a 2560 × 1600 built-in display at 60 Hz |
| Rust | 1.99.0, the pinned toolchain |
| objc2, objc2-app-kit, objc2-ui-kit | 0.6.5, 0.3.2 |
| Simulator | `alizarin`, an iPhone 17 Pro, iOS 26.5 |

## Steps to repeat

1. The Mac: `tools/compare-scrolling-mac.sh selection-past-the-end selection-past-the-start
   selection-held-past-the-end`, with the agent display free.
2. The iPhone: on the Mac, build `notebook-ios` for `aarch64-apple-ios-sim` and bundle it with the scenarios'
   identifier as `docs/research/ios-text-input.md` says, make the library with `generate-library --text
   tools/ios-scenarios/long-note.txt --path <library>`, then inside `livetree simulator run --wait`, with
   `SCENARIO_NOTE` set to `tools/ios-scenarios/long-note.txt` and `SCENARIO_LIBRARY` to the library, install the
   bundle with `tools/ios-scenarios/scenario.sh install` and run `S12_RUN=<y> S12_TO_Y=<y>
   tools/ios-scenarios/s12-handle-at-the-edge.sh` for each height.

# Small jumps as the iPhone's scrolling slows down

Why the notebook's scrolling on the iPhone showed little jumps as a flick slowed down, where `UITextView`'s does
not. The owner reported it on 21 November 2026 from a real iPhone running the build of `a3213c5`, and it was
measured the same day in the iOS simulator against `UITextView`, from inside the app and on video. The cause was
found and fixed on this branch; this note keeps the evidence and the before and after.

## Verdict

1. **The cause, and certain: the notes were drawn at whole points.** The app turned `UIScrollView`'s offset into the
   viewport offset by flooring it to a whole pixel, which on iOS is a point, and drew the notes there. On a phone at
   a scale of 3 a point is 3 device pixels. As the momentum slowed below a point a refresh, the text held still for
   up to four refreshes and then jumped 3 device pixels, where `UITextView`'s text moves 1 device pixel a refresh.
   Through the last second of a flick in the simulator, the app's text held still at 27 of 59 refreshes, 4 in a row
   at the longest; `UITextView`'s at 6 of 60, never 2 in a row. Fixed on this branch: the viewport offset stays a
   whole pixel, and the notes are drawn further up by the rest of the scroller's offset, floored to a device pixel.
   After it, the app's text moved exactly as `UITextView`'s, 1 device pixel a refresh, still at 5 of 60, never 2 in a
   row.
2. **Not the cause in the simulator, and unknown on the phone: the frame rate.** The app's `Info.plist` does not set
   `CADisableMinimumFrameDurationOnPhone`. Whether that holds a `CAMetalLayer` drawn in `UIScrollView`'s own layout
   pass to 60 Hz while `UITextView` moves at 120 is not settled by Apple's documentation and cannot be seen in the
   simulator, which refreshes at 60 Hz. Its cost and the check are below. Since then the bundle sets the key, and
   the host asks for 80 to 120 refreshes a second while the scroll view moves (`MOVING_REFRESH_RATES`); whether the
   phone then draws at 120 is the owner's check.
3. **Not the cause: late or missed frames.** Each frame is drawn in the layout pass that `scrollViewDidScroll:` asks
   for, from the offset `UIScrollView` has at that moment, and presented with that commit. In the simulator the
   frame took a median of 3.4 ms to draw while decelerating, 95 in 100 within 3.7 ms. Before the fix 22 of 148
   layout passes drew no frame, each a move within a point; after it, all 138 drew one.
4. **UIKit's offsets themselves are whole device pixels.** Every offset `UIScrollView` handed out while
   decelerating was a whole number of thirds of a point, to a thousandth; it moves its own momentum by device pixels
   and, in the last second, by 0 or 1 of them a refresh. `UITextView` has no interpolation beyond that: its text
   moves by exactly the offset.

The Mac had the same rounding at half the size: `NSScrollView` moves by half points on its display at a scale of 2,
and the app drew them at whole points (`docs/research/macos-scrolling.md`, "The bounce"). There a step is 2 device
pixels, not 3, and at the same speed it holds for half as many refreshes, which may be why the owner did not see
it; the Mac's momentum comes only from the owner's own trackpad (`docs/machines.md`) and was not measured. The fix
draws the Mac's half points too.

## Where the offset was rounded

From `contentOffset` to the drawn glyphs, at `b000908`, the parent of this branch:

| Where | What it does to the offset |
|---|---|
| `crates/host/src/ios/scroll_view.rs:355` | Reads `contentOffset.y` as UIKit has it, a whole number of device pixels, and hands it to the host unchanged (`move_scroller`, line 369). |
| `crates/host/src/apple/scroller_host.rs:268` | Passes the offset on to the app as `ScrollerMoved`, unchanged. |
| `crates/interface-kit/src/scroll_view.rs` | Keeps the host's offset unchanged as `offset()`. |
| `crates/notebook-app/src/notebook_app/notebook_scroll.rs:216` | **Floors it to a whole pixel**, `whole_pixels_at_most(pixels_from_f64(offset))`, and sets the viewport offset there (line 217). A move that changed nothing but the fraction drew no frame (line 201, `WithinAPixel`). |
| `crates/notebook-app/src/notebook_app/notebook_scroll.rs:58` | Floors it the same way for the bounce past either end. |
| `crates/notebook-drawing/src/viewport.rs:292` | Places each block at its whole distance below the viewport offset: whole points on screen. |
| `crates/host/src/apple/layer_drawing.rs:78` | Draws the display list at the frame's scale, 3; nothing more is rounded on the way to the glyphs. |

Since the fix, `notebook_view_scrolling.rs`, as that file is now named, also works out the scroller's fraction past the viewport offset's whole pixel,
floored to a device pixel (`scroller_fraction_at`, line 76), and `screen_y_anywhere` in `viewport.rs` draws every
block that much further up (line 296). The caret and selection rectangles the iOS host is given, hit testing, the
toolbar and the new note control are placed from the same shift (`NotesShift` in
`crates/notebook-drawing/src/notes_shift.rs`), so the platform's caret stays on its text.

**Sharpness.** The fraction is floored to a whole device pixel, never kept finer: every line of text is drawn at a
whole device pixel, while scrolling and at rest, where `UIScrollView` and `NSScrollView` settle, so glyphs are as
sharp as at a whole point. Measured to the hundredth by the scripts below.

## Per-refresh movement, the last second of a flick

The same flick on each, in the simulator: 200 points up in 0.08 s from the start of the note of 600 lines that
`tools/ios-scenarios/long-note.txt` holds. Each number is how far the text moved at one refresh, in device pixels,
from the offsets recorded inside the app at every refresh (`CADisplayLink`, 60 Hz, 16.7 to 17.2 ms apart), with the
drawn place worked out from the offset as each draws it: `UITextView` at the offset, the app before at its whole
point, the app after at its device pixel. The video, below, agrees.

| Run | Moved | Refreshes still | Most still in a row | Largest step | The last second, refresh by refresh |
|---|---|---|---|---|---|
| `UITextView` | 947 points | 6 of 60 | 1 | 4 | 4 3 4 3 3 3 3 3 3 3 2 3 2 3 2 2 2 2 2 2 2 2 1 2 2 1 2 1 2 1 1 2 1 1 1 1 2 1 1 1 1 1 0 1 1 1 1 0 1 1 1 0 1 0 1 1 0 1 0 1 |
| The app before | 1,174 points | 27 of 59 | 4 | 6 | 3 6 3 3 3 3 3 3 3 3 3 3 0 3 3 3 0 3 3 0 3 3 0 3 0 3 0 3 0 3 0 3 0 3 0 0 3 0 3 0 0 3 0 0 3 0 0 0 3 0 0 0 0 3 0 0 0 0 3 |
| The app after | 982 points | 5 of 60 | 1 | 4 | 4 3 4 3 3 3 3 3 3 3 2 3 2 3 2 2 2 2 3 1 2 2 2 2 1 2 1 2 1 2 1 1 2 1 1 1 1 1 1 1 1 1 1 1 1 1 1 0 1 1 1 0 1 0 1 1 0 1 0 1 |

The scroller underneath moved the same in all three: a whole number of device pixels each refresh, 0, 1 or 2 through
the last half second. The flicks travelled different distances because `idb`'s touches are not timed exactly; the
tail of each is what compares.

**On video.** `xcrun simctl io recordVideo` recorded each run at the simulator's 1206 × 2622 device pixels, a frame
every 16.7 to 18.3 ms at the median. The text's movement between consecutive frames was measured by matching each
frame's row profile, over a band of 900 rows, against the one before, to the device pixel. Through the last second:
`UITextView` still in 6 frames, never 2 in a row, at most 4 device pixels; the app before still in 36, 6 in a row at
the longest, every move 3 or 6; the app after the same as `UITextView`, 5 still, never 2 in a row. The video holds
some refreshes twice, so its runs of stillness are longer than the recording's; its steps are the same.

Kept outside the repository, under `/var/tmp/notebook-rust/research/iphone-scroll-smoothness/`:

- `time-slices-last-second.png`: one column per video frame through the last second, from left `UITextView`, the
  app before and the app after, each the text's row profile magnified four times. The app before draws a staircase;
  the other two draw the same smooth curve.
- `per-frame-movement-recording.png`: the table's rows as bars, blue `UITextView`, orange before, green after, a red
  mark under each refresh with no movement.
- `per-frame-movement-video.png`: the same from the video.
- `per-frame-movement.json`, `analyse.py`, `slices.py`: the numbers and the scripts that made them.
- `results/`: each run's recording, video, frame log and last screenshot.

## What the simulator cannot show

- **120 Hz.** The simulator refreshes at 60 Hz, and its video records about as often. On a ProMotion iPhone,
  `UITextView` moves at up to 120 Hz, a device pixel each refresh as the momentum slows; the app before held still
  for twice as many refreshes there. Whether the app now keeps up at 120 Hz is the open hypothesis 2.
- **The phone's graphics card.** Drawing took 3.4 ms on the Mac's M1 through the simulator; at 120 Hz a frame has
  8.3 ms, so the phone's own time decides whether frames are missed.
- **The glass.** The video is the simulator's frame buffer, not what a display shows.

## The fixes, and what each costs

| Cause | How sure | Fix | What it touches |
|---|---|---|---|
| Whole-point drawing | Certain: measured, before and after, and pinned by scripts | Draw the notes at the scroller's device pixel; the viewport offset stays whole. **Done on this branch.** | `notebook-app` (`notebook_view_scrolling.rs`, `caret_placing.rs`, the toolbar and new note control), `notebook-drawing` (`ViewportPicture::scroller_fraction`), the scripts' `app area ... at scale`. A move within a point now draws a frame, at most one a refresh, each about 3.4 ms of drawing in the simulator. |
| A 60 Hz limit on the phone | Unknown; not visible in the simulator | Set `CADisableMinimumFrameDurationOnPhone` to true in `tools/ios-info-plist.py` and check on the phone. If UIKit still runs the layout pass at 60 Hz, ask for 120 with a `CADisplayLink` whose `preferredFrameRateRange` reaches 120 while the scroller moves. | `tools/ios-info-plist.py`, one key; then perhaps `crates/host/src/ios/scroll_view.rs`. Twice the frames while scrolling, each drawn in full, so twice the graphics card's work and battery while moving. |
| Late or missed frames | Ruled out in the simulator | None | Measure on the phone with the frame log if the plist key brings 120 Hz. |

## How the owner can check on the iPhone in a minute

1. Install a build of this branch. Open a long note and the same text in Notes side by side, one after the other.
2. Flick each up gently, so that it slows over a second or two, and watch a line of text as it stops. Before the fix
   the app's text stepped; after it, it should glide to a stop as Notes' does.
3. If the app still looks slightly less smooth than Notes while fast, that is hypothesis 2: the phone may show Notes
   at 120 Hz and the app at 60. With Settings → Accessibility → Motion → Limit Frame Rate turned on, both run at
   60 Hz; if they then look the same, the difference was the frame rate, and the plist key above is the next step.

## Steps to repeat

1. On Linux, the scripts: `livetree task --heavy -- cargo nextest run -p notebook-test-support -E
   'test(/device_pixels|half_pixels/)'` runs `host-scroller-moves-by-device-pixels`,
   `host-caret-rects-follow-device-pixels` and `host-scroller-moves-by-half-pixels-at-scale-2`.
2. On Linux, `generate-library --text tools/ios-scenarios/long-note.txt --path <library>`, copied to the Mac.
3. On the Mac, build `notebook-ios` for `aarch64-apple-ios-sim` in release and bundle it with the scenarios'
   identifier, as `docs/research/ios-text-input.md` says, once at this branch and once at its commit before the fix.
4. Inside `livetree simulator run --light --wait`, with `SCENARIO_NOTE` set to `tools/ios-scenarios/long-note.txt`,
   `SCENARIO_LIBRARY` to the library and `SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1`, install a bundle with
   `tools/ios-scenarios/scenario.sh install` and run `tools/ios-scenarios/s15-momentum-tail.sh`. Its last lines give
   each mode's movement per refresh through the last second.
5. `analyse.py` and `slices.py`, from the folder above, measure the videos and make the pictures.

## Setup

| What | Version |
|---|---|
| macOS | 26.6.2, on an M1 |
| Simulator | `alizarin`, an iPhone 17 Pro, iOS 26.5, 402 × 874 points at a scale of 3 |
| Program | `notebook-ios`, release, built for `aarch64-apple-ios-sim`, bundled as `com.avinoam.notebook-rust.scenarios` |
| Scenario driver | `tools/ios-scenarios/`, with `idb`; video by `xcrun simctl io recordVideo --codec h264` |
| Analysis | `ffmpeg` 8.0.1 on Linux, Python 3 with no other packages |

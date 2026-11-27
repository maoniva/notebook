# GPUI on the iPhone

How fast GPUI, Zed's interface framework, draws note text on the owner's iPhone 13 mini, set beside the vello and
Skia numbers of the measuring build (#283). Measured on 27 November 2026. It is a throwaway measurement and no
decision to switch. The branch `measure/iphone-gpui` holds it and is never merged.

## The answer

**GPUI draws a frame of note text for less than our Skia prototype on this phone: about 2.4 ms against 3.5 ms,
counted the same way.** That is about 1.1 ms less, or a third. Both leave most of a 16.7 ms refresh free, and
neither missed a refresh in the full redraw. vello took 13.7 ms.

**GPUI's iPhone backend, as it is, shows each frame 50 ms after its refresh began**, three refreshes, and holds the
main thread for about 16 ms of every refresh while it waits for the layer's next drawable. Our host with Skia shows
a frame 33 ms after, two refreshes, when it waits for the graphics card before presenting, and the same 50 ms when
it does not. So the best seen is two refreshes, GPUI is one behind it, and it is pacing in both, not the cost of
drawing.

## What was measured

A GPUI app of its own, `measuring-gpui/`, outside Notebook's workspace, installed as
`com.maoniva.notebook.measuring.gpui` and named "GPUI". It depends on `zed-industries/zed` at
`72bad71c4125e0d5ae84f03df91cb05f786501dd` (27 November 2026) with one patch, `gpui-frame-timings.patch`.

It draws the blocks of the large generated library's first twelve notes (448 blocks: paragraphs, headings, bullets,
numbered items, checkboxes, with indents), in Inter at Notebook's sizes (17 on 26 for body text, 26 and 20 for
headings), laid out by GPUI's own text system in GPUI's virtual list. A screen holds about 900 glyphs (899 at the
median), against 921 in each kept frame of the earlier build. It holds 1 to 19 shapes, against 40.

Each section is 300 frames, drawn again in full at every refresh, and runs twice: once as GPUI presents, and once
waiting for the graphics card before presenting, as the earlier build's waiting sections did.

1. **Full redraw**: three screens of note text, 100 frames each.
2. **Scrolling** at 300 and at 1500 points a second, the rates of the earlier build's notebook view scroll.
3. **Typing**: one character at each refresh into a text field of GPUI's input handler, above a screen of note
   text. Each character goes through `replace_text_in_range`, the call the iPhone's keyboard makes.
4. **First frame**: the time from the start of the process to the first frame, and every slow frame after.

What is timed, for each frame:

- **The main thread's work**: the whole call of GPUI's frame request (layout, paint, encoding, commit), without the
  wait for the layer's drawable, which is recorded beside it.
- **The graphics card**, two ways. Metal's own `GPUStartTime` to `GPUEndTime` of the frame's command buffer, which
  the earlier build could not read. And, in the waiting sections, the main thread's wait from commit to completed,
  which is what the earlier build's "graphics card" column is.
- **Refreshes with no frame**: from Metal's presented time of each drawable, the refreshes between two presented
  frames at which none was shown. Also the refreshes at which the display link was not called.

## Results on the iPhone

iPhone 13 mini (`iPhone14,4`), iOS 26.6.2, 375 by 812 points at scale 3, 60 refreshes a second, thermal state
nominal. GPUI could not say whether Low Power Mode was on (it reports "Unknown" on iOS); the owner was asked to
turn it off. The post is `20261127T225525Z-gpui-run-1795820083-itself.json` in
`/var/tmp/notebook-rust/iphone-measuring/` on Linux. Milliseconds are the median (95 in 100, 99 in 100).

**One frame, counted as the earlier build counted it** (main thread's work, then the wait for the graphics card, in
the sections that wait):

| Full redraw of a screen, 300 frames | Main thread | Graphics card (wait) | Together | Refreshes with no frame |
|---|---|---|---|---|
| vello (23 November) | 5.2 (8.0) | 8.5 (14.7) | 13.7 | 32 of 301 |
| Skia Ganesh (23 November) | 1.3 (1.4) | 2.2 (2.7, 2.8) | 3.5 | 0 of 301 |
| Skia Ganesh (27 November, thermal state serious) | 1.1 (1.3, 1.3) | 2.3 (3.2, 3.3) | 3.4 | 0 of 301 |
| **GPUI (27 November)** | **0.54 (0.65, 0.82)** | **1.88 (1.99, 2.08)** | **2.4** | **0 of 300** |

Metal's own time for GPUI's frame on the graphics card is 1.31 (1.37, 1.38); the wait is longer by the time to
schedule the command buffer and call back.

**GPUI's scenes, as GPUI presents** (no wait for the graphics card; graphics card is Metal's own time):

| Scene, 300 frames | Main thread's work | Slowest | Graphics card | Refreshes with no frame |
|---|---|---|---|---|
| Full redraw | 0.55 (0.80, 1.26) | 9.7 | 1.34 (1.38, 1.38) | 0 |
| Scrolling at 300 points a second | 0.60 (1.34, 2.25) | 3.6 | 1.32 (1.37, 1.38) | 2 |
| Scrolling at 1500 points a second | 0.66 (2.04, 4.74) | 6.1 | 1.32 (1.37, 1.38) | 3 |
| Typing a character at each refresh | 1.19 (1.51, 1.64) | 4.5 | 1.31 (1.39, 1.40) | 0 |

- **Scrolling beside vello.** The earlier build scrolled the real notebook view with vello: 4.4 (6.3, 10.1) on the
  main thread at 1500 points a second and 4.35 (5.2, 8.1) at 300, with about 5.8 on the graphics card. It has no
  Skia scroll. GPUI's 0.6 to 0.7 is not the same work: Notebook's own layout and display list are in vello's
  number and not in GPUI's.
- **Typing has no earlier number.** It costs GPUI about 0.6 ms more than a redraw: the changed paragraph is shaped
  again.
- **The refreshes with no frame while scrolling** (2 and 3 of 300) are single stalls of 49 and 65 ms inside the wait
  for the drawable, not slow drawing. The same scenes in the waiting sections lost none.

**The wait for the drawable, and the time to the screen.** In every section the main thread spent 14 to 16 ms of
each refresh inside `nextDrawable`, and Metal's presented time is 50.7 ms after the frame's tick began, at the
median (48.9 in the waiting sections). GPUI draws at every tick of its display link and presents through the
command buffer, so the layer's drawables fill and each new frame waits behind two others. Two things follow. The
main thread has almost no time left in a refresh for anything else, although the work is 0.6 ms. And a touch or a
key shows three refreshes later, where our host with Skia shows it two later at its best (the table below). On the Mac
and in the simulator the same wait is 0.04 ms.

**First frame and first use.**

- From the start of the process to `main`: 322 ms. From `main` to the first frame's tick: 787 ms. So the first
  frame is drawn about 1.1 s after the process starts. The first frame took 5.3 ms on the main thread and 1.0 ms on
  the graphics card.
- This build compiles GPUI's Metal shaders from source as it starts (`runtime_shaders`), because it is built on
  Linux, which has no Metal compiler. A build made on a Mac carries compiled shaders and should start sooner. How
  much of the 787 ms that is was not measured.
- **No stutter at first use.** The first frame of note text (899 new glyphs to rasterise) took 3.4 ms. The slowest
  frame of the whole pass was 9.7 ms of work. Skia's first use took 152 ms, and one composing frame 55 ms.

**Typing by hand** (`20261127T225618Z-gpui-run-1795820083-by-hand.json`). The owner tapped the field and typed 26
characters with the system keyboard, in 32 edits, over 39 frames.

- The keyboard came up, 317 points tall, and GPUI reported it as an inset.
- Return made a new line: it arrives as inserted text.
- Touching and holding a word did nothing: no edit menu, no selection.
- Turning the phone laid the window out again, 812 by 375 points and back to 375 by 812.
- A frame took 1.66 (2.20) of work on the main thread and 0.95 (2.34) on the graphics card, for a screen of 146
  glyphs. Drawn only when something changes, the wait for the drawable is 0.05 ms: the 16 ms wait above comes only
  with a frame at every refresh.

**Skia again on the same day, and its time to the screen.** The measuring build was given Metal's presented time
for each Skia frame and run again 17 minutes after the GPUI run
(`20261127T231235Z-run-1795821043-itself-whole.json`, Low Power Mode off). The phone reported thermal state 2,
serious, where the GPUI run reported nominal; Skia's numbers still match 23 November's, so the heat changed little.
Skia's first use took 151 ms again. The vello rows are the recorded numbers of 23 November.

Time from the start of a frame's refresh (the display link's timestamp) to the frame on the screen, median (95 in
100):

| | As it presents | Waiting for the graphics card first |
|---|---|---|
| Skia, full redraw | 49.9 (50.0), and 4 of 300 frames never shown | 33.3 (33.4) |
| Skia, composing 3 kept images | 33.3 (33.4) | 33.2 (33.3) |
| GPUI, full redraw | 50.0 (50.1) | 50.0 (50.0) |
| GPUI, scrolling | 49.9 (50.0) | 49.9 (50.1) |
| GPUI, typing | 50.0 (50.1) | 33.4 (49.9) |

- Every number is a whole count of refreshes: 33.3 ms is two and 50 ms is three.
- Our host reaches two refreshes with Skia. It falls to three in the one mode where the graphics card finishes a
  frame's commands 19 ms after they are submitted, behind the screen's refresh, and four frames are then dropped.
- GPUI sits at three, and reached two only in the last section, where its wait for the drawable went away for most
  frames.
- Nothing here reached one refresh.

**Skia's first use on a later launch.** The measuring build was deleted, installed again and run three times, the
third after other apps had been opened in between (`20261127T232501Z`, `232703Z` and `232909Z`, each
`-itself-whole.json`). The build has no cache of Skia's own switched on and no warm-up frame, so what a later
launch gains is what Metal keeps on disk by itself.

| | Skia starts and keeps 3 images | Skia's first composing frame | Our plain pass's first frame |
|---|---|---|---|
| First launch after the install | 131.8 | 57.0 | 125.6 |
| Second launch | 37.4 | 4.2 | 9.4 |
| Third launch, other apps opened in between | 50.2 | 5.8 | 13.3 |

- A later launch starts Skia in about a third of the time, and the 55 ms composing frame goes.
- Opening other apps in between did not take the gain away. The third launch is a little slower than the second
  in every column, which one run of each cannot tell from chance.
- The first launch after an install still pays in full. Only a warm-up frame hides that.
- In the second and third launches, two early frames of Skia's waiting full redraw took 20 and 16 ms, which the
  first launch did not show. Not looked into.

## Results on the Mac and in the simulator

Neither says much about the phone; they show the app and the patch work.

| Full redraw, 300 frames | Main thread's work | Graphics card | Refreshes with no frame |
|---|---|---|---|
| Mac (Apple silicon, macOS 26.6.2, built-in display, 60 Hz, scale 2, 375 by 812 points) | 0.63 (1.03, 2.50) | 0.32 (0.33, 0.56) | 0 |
| iOS simulator (iOS 26.5 on the same Mac, 402 by 874 points at scale 3, 1026 glyphs) | 0.60 (0.66, 0.80) | 0.12 (0.14, 0.16) | not known |
| Linux (software driver under Xvfb, only to check the scenes) | 5.8 | not read | not read |

- On the Mac, scrolling took 0.64 and 0.70 and typing 1.25 on the main thread, each with 0.32 on the graphics card.
- In the simulator, scrolling took 0.59 and 0.68 and typing 1.12. Its drawables have no presented handler, so
  refreshes with no frame cannot be counted there. Its graphics card time is the Mac's, and is not a phone's.
- **Skia and vello were not run on the Mac or in the simulator.** The earlier measuring build is the iPhone app
  only and was never run on either, so those cells are empty. The side by side comparison is the phone's.

## What did not work, and what is missing, on GPUI's iPhone backend

The backend (`gpui_ios`, merged 14 October 2026) is small: about 3,500 lines over UIKit, with the Metal renderer
and Core Text text system it shares with the Mac.

- **It does not build on Linux as it is.** `gpui_apple`'s build script runs only when the host is a Mac, and its
  `cbindgen` is a build dependency only there, so a cross build finds no shader source. The patch makes both
  follow the target. With the feature `runtime_shaders` it then needs no Metal compiler.
- **On the Mac, text does not draw unless the feature `font-kit` is on** in `gpui_platform`. Nothing fails; the
  window shows shapes and no glyphs. The iPhone backend always has it.
- **The pacing above**: 14 to 16 ms of every refresh in `nextDrawable`, and three refreshes to the screen.
- **Low Power Mode is not read**: `power_mode` is "Unknown" on iOS, though GPUI throttles frames by it elsewhere.
- **No edit menu and no selection by touch.** Touching and holding a word does nothing on the phone. The source
  agrees: `UITextInteraction` and `UIEditMenuInteraction` are not used, so there are no selection handles, no
  loupe and no Copy and Paste menu. An app would build all of that itself.
- **What does work in text input**, on the phone and in the source: the system keyboard comes up when the app asks
  and its height is given as an inset; Return arrives as inserted text; `UITextInput` is implemented in full (marked
  text, selection rectangles, autocorrection and capitalisation settings, the Return key's label); the window lays
  out again when the phone turns, if the `Info.plist` allows the orientations.
- **From the source only, not tried:** no hardware keyboard keys (`pressesBegan` is not handled), file pickers are
  "not yet implemented for iOS", and one window scene only.
- **The simulator's drawables have no `addPresentedHandler`**; the patch asks before it calls it.

## How much code and patching it took

- The app: 1,180 lines of Rust in seven files (`measuring-gpui/app/src/`), 343 of them the text field and 213 the
  records. The scenes themselves are about 100 lines.
- The patch to GPUI: 248 lines added, 6 changed, in seven files. 157 are a new file, `frame_timing.rs`, that holds
  what was timed. 14 lines in `window.rs` mark the frame request, the draw and the present. 64 lines in
  `metal_renderer.rs` time the drawable, the encoding and the commit, add Metal's completed and presented handlers,
  and wait for the graphics card when asked. 6 lines in `gpui_ios` pass the display link's times. 11 lines in
  `gpui_apple`'s build script and manifest make it build on Linux and turn on the Metal bindings that give times.
- The tools: `tools/gpui-measuring.sh` (88 lines), and a few lines each in `tools/share-iphone.sh`,
  `tools/bundle-ios-linux.sh` and `tools/ios-info-plist.py` for the identifier, GPUI's scene delegate and rotation.
- GPUI needs Rust 1.100, one release past this repository's 1.99, so the app has its own toolchain file.
- Building it: `tools/gpui-measuring.sh setup`, then `build linux|macos|ios|ios-simulator`, then `share`, which
  shares it on the tailnet as the measuring build is shared (`docs/installing.md`, "The measuring build"), on
  Serve port 47445, and posts to the same listener. `python3 -I measuring-gpui/summary.py <post>` prints the
  numbers above from a post.

## What the numbers show, and what they do not

They show:

- GPUI's renderer is cheap on this phone for a screen of text: instanced glyph sprites from an atlas, 0.5 ms to
  build and encode and 1.3 ms on the graphics card. It is cheaper than our Skia prototype by about a third and far
  cheaper than vello.
- Its first use has no stutter worth the name.
- Both GPUI and Skia fit a 60 hertz refresh five times over, so the difference between them would not be seen at
  60 hertz. It would matter more at 120.

They do not show:

- **Notebook drawn by GPUI.** The scene is GPUI's own elements and text layout, with no notebook view, no display
  list of ours, no library, no selection, no sidebars. Skia's 1.3 ms on the main thread drew our kept display
  lists glyph by glyph; GPUI's 0.5 ms includes its own layout and paint of a virtual list, with shaped lines kept
  from the frame before. The two are close in kind but not the same work.
- **The same glyphs.** 899 against 921, 1 to 19 shapes against 40, and Core Text shaping against ours.
- **The same phone state for both.** Skia ran 17 minutes after GPUI, on a phone that had grown hot.
- **A 120 hertz phone**, Low Power Mode on, or a hot phone.
- **What the third refresh costs to remove**, in GPUI or in our own plain Skia mode. It is pacing, not something
  either renderer needs, but that was not tried. Nor was it tried whether one refresh can be reached.
- **Composing kept textures, platform layers or memory**, which the earlier build measured and this one did not.

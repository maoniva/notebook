# Drawing faster on Apple silicon

26 December 2026. Would Graphite, or a renderer in the manner of GPUI's, draw the app's frames faster on the Mac and
the iPhone than Skia's Ganesh does today? Tried with throwaway prototypes, kept in `prototypes/apple-renderers` on the
branch `research/apple-renderers`. The owner stopped the timing before every run was made; "What was not timed" lists
the gaps.

## The answer

**Stay with Ganesh.** Frames already fit. On an iPhone 13 mini a frame is finished 4 to 8 ms after it is begun, of the
16.7 ms between two refreshes, and on the M1 the figures are much the same. A faster renderer would save battery and
leave room for heavier screens. It would not make scrolling or typing look smoother.

| | Expected gain for each frame | Size | Verdict |
|---|---|---|---|
| Staying with Ganesh | none | none | Yes |
| Graphite | none; the main thread takes 0 to 2 ms longer | about 460 lines of changes, 4 C++ functions | No. It can end the stutter of a first use, and only that would bring it back |
| A small renderer of our own | 1 to 2 ms of the main thread on the iPhone; the graphics card works longer in every screen, so a frame ends 1 ms sooner to 1.5 ms later | about 1,300 lines so far, no new crate | Possible, not now |
| GPUI's renderer, as a dependency or ported | as our own, by inference | 221 crates, or about 7,000 lines to port from | No. Borrow its ideas |
| Skia and a small renderer mixed | between the two, less what each switch costs | the small renderer and about 170 lines | It works; no gain shown |

The most any renderer could give back, if it cost nothing, is what is left of a frame without the app's own part: on
the iPhone about 5.5 ms of the 6.5 ms of a scrolled frame, about 3.5 of the 4.5 of a typed one, and about 4 of the 5
to 5.5 while a sidebar slides or the strip pans.

**If this is taken up again**, first time today's `main`: it draws faded groups more cheaply (#923) than the version
timed here, and that fix alone may take most of what the Mac had to win.

## What was measured

The app with skia-safe 0.159.0, at 444f3174, which is before #923. Every figure is in milliseconds.

### On the iPhone 13 mini, in the app's window

Three runs of each renderer. Each cell gives the runs' medians: the main thread's drawing / the card's time / when the
frame was finished, counted from its beginning. The three overlap, as the card begins before the main thread is done.

| | Ganesh | Graphite | Small renderer |
|---|---|---|---|
| Notes scrolling, 1500 points a second | 2.7–2.8 / 4.3–4.4 / 6.6–6.7 | 2.0–3.1 / 4.7–4.8, once 17.2 / 5.8, 6.9, 20.4 | 0.8 / 4.7–4.8 / 5.7–5.9 |
| Notes scrolling, 300 points a second | 2.5–2.7 / 4.3 / 6.2–6.5 | 3.1–3.4 / 4.8, once 17.2 / 7.0, 7.2, 20.5 | 0.7 / 5.1–5.3 / 5.8–5.9 |
| The note list scrolling | 1.8–2.1 / 3.4–4.2 / 6.2–6.6 | 1.8–2.2 / 4.0–4.8 / 6.6–7.1 | 0.5 / 7.4–7.6 / 7.7–8.2 |
| The strip's pan | 2.0–2.3 / 0.9–1.2 / 4.7–5.5 | 1.2–3.4 / 1.1–1.7 / 3.5–6.7 | 0.4–0.6 / 1.6–2.0 / 3.7–6.1 |
| The strip coming to rest, sidebars included | 2.0–2.2 / 4.1–5.7 / 6.7–7.6 | 2.0–2.5 / 4.7–5.9, once 16.1 / 6.9–8.1, once 20.7 | 0.6 / 6.6–8.0 / 7.5–8.6 |
| Typing | 2.0–2.4 / 1.9 / 4.1–4.6 | 2.1–3.5 / 2.4 / 4.5–6.1 | 0.5–0.6 / 3.8 / 4.0–4.2 |
| The first frame | 211, 178, 467 | 560, 736, 577 | 31, 58, 42 |

- The app's own part of a frame, before any drawing, was about 0.5 to 2 ms. With the small renderer it rose to 2.4 to
  2.9 in the note list and the sidebars, perhaps because the processor then runs slower. That takes back up to 1 ms of
  what it saves.
- Why one Graphite run took 17 ms on the card is not known.
- A second version of the small renderer, with shaders of their own for glyphs and plain fills, was no better over
  three runs against two of Ganesh: the note list ended after 8.0 to 8.6 ms against 6.3 to 8.1.

### On the Mac, an M1

In the app's window there is **one run** each, so these only suggest: scrolling, a frame ended after 6.7 ms with
Ganesh and 7.2 with Graphite; typing, 4.2 and 5.9. Ganesh's scrolled frame split into the app 0.4, canvas calls 1.4,
Skia's flush 0.9, the drawable 0.1, waiting to be scheduled 0.3 and the card 3.3.

Off the screen, three runs each, drawing the test host's real frames as fast as each finished (main thread / card):

| | Ganesh | Graphite | Small renderer |
|---|---|---|---|
| Mac window, notes | 1.7–2.1 / 3.4 | 2.4–3.2 / 3.0 | 0.3–0.6 / 1.1 |
| Mac window, scrolling | 2.6–3.3 / 3.4 | 3.1–3.7 / 3.1 | 0.5–0.8 / 1.2 |
| iPhone's screen, scrolling | 0.9–1.1 / 0.3 | 1.5–2.0 / 0.5 | 0.3 / 0.9–1.0 |

**The card's work on the Mac was probably mostly faded groups.** With many frames handed over at once, so that the card ran at
full speed (one run), Ganesh took 1.1 ms for the notes and 2.2 for settings, but 0.13 for typing. Leaving out any one
of the last three items of the notes' frame saved about a third. Read from the code, each faded group took a layer the
size of the whole frame, which #923 has since cut to the size of its ink. That this is the cause, and what the fix
saves, is inferred. In the light scenes at the same full speed Skia was the faster on the card, by about half: 0.09 to
0.20 ms against 0.23 to 0.38 in the iPhone's. The small renderer's lead on the Mac owes much to fading items one by one
(below), so it is not a like for like win.

### In the simulator

No steady difference between Ganesh and Graphite in three runs of the app and three of the comparison. December's lead
for Graphite there was noise between single runs (`docs/open-questions/0013-graphite.md`).

### A first use

The slowest of the first frames, off the screen on the Mac, three launches each:

| | After an install | Later launches |
|---|---|---|
| Ganesh | 511, 252, 245 | 23–24 |
| Graphite | 691, 801, 717 | 21–28 |
| Graphite, its pipelines compiled ahead | 23–28, after about 1 s on another thread | about 20 |
| Small renderer | 38–43, after 170–220 to make it | 35–59 |

## Graphite

It gives no faster frame anywhere it was timed reliably, and it takes more of the main thread.

- **What works.** It draws in the app's window on the Mac and the iPhone. skia-safe 0.159 needed no change in the app
  beyond the version.
- **A trap.** It leaves raster images out silently unless it is given an `ImageProvider`. The app's shadows are such
  images. A small one that keeps its textures is about 30 lines.
- **What skia-safe lacks.** Precompiling, and the `TextureInfo` of Metal and Vulkan. Four small C++ functions, built
  with Skia's headers, were enough to save the keys of the pipelines a launch used and compile them at the next. The
  other ways are sending that upstream or waiting for it.
- **Two engines.** Graphite was slower on Linux in December, so Linux would keep Ganesh. No prebuilt file holds both,
  so each platform's build would choose one. Tests and stored images use Skia's processor renderer and would not
  change, but then no test would draw with either engine as the Mac does, which is already so today.
- **Its settings** (ordered recording, layers, anti-aliasing, one atlas) gave figures too noisy to conclude from.
  Recording on another thread and reusing recordings were only thought through: the app's frames change as a whole
  when they scroll, so little could be reused.
- **To maintain:** the C++ shim at every raise of Skia, and a second engine's faults.
- **First step, if wanted:** precompile in the app and time the first use after an install, against the warm-up the
  app has now.

## GPUI's renderer

Read at `zed-industries/gpui` dae5f999, version 0.3.0. The crates are Apache-2.0, so using or porting them is allowed;
the Zed editor's own crates are GPL and are not.

- **As a dependency:** no. The Metal renderer (4,169 lines) is not published on crates.io and needs the whole `gpui`
  crate: 221 crates, about 109 of them new to this app. #279 already rules out a whole framework.
- **Ported:** also the scene (1,673 lines) and the Apple text system (1,395), with parts of its geometry and colour.
- **What it lacks for this app.** Rounded clips (menus and some view nodes use them), groups that fade as one (every
  measured screen has 1 to 6) and groups that scale (the toolbar growing).
- **Its text would look different.** Core Text draws the glyphs at four positions across a pixel, sits them on whole
  pixels vertically and thickens them by colour.
- **Worth borrowing:** drawing by kind in batches, opaque rectangles first with a depth buffer so that hidden pixels
  are skipped, and a short path for plain rectangles. The prototype has batches and short paths, not the depth buffer.

## A small renderer of our own

It takes the app's display list as it is and puts it in one array of shapes, drawn in one pass. Skia still makes the
glyphs, paths and shadows, on the processor, so text looks the same.

- **It draws every item of every measured screen.** 86 to 155 items on the iPhone and 181 to 274 on the Mac. At most
  0.024 % of a picture's pixels differ from Ganesh's by more than 2 levels of 255, at the edges of shadows and
  strokes.
- **It takes a shortcut with faded groups.** It fades each item by itself, which is right only where a group's items
  do not overlap. That held in the pictures compared. While a sidebar slides or a key is typed, a group of 19 to 44
  items fades as one, and doing that properly takes a texture and passes of its own, which are not in the times
  above.
- **What it gains:** 1 to 2 ms of the main thread, and a first frame of 31 to 58 ms on the iPhone.
- **What it costs:** the iPhone's card works 0.4 to 4 ms longer in every screen. Off the screen most of that was plain
  fills over the whole screen, then glyphs and fades.
- **The hard parts not built:** proper faded groups, a rounded clip inside another, keeping its atlas within a limit
  of memory, scaled and turned groups (no measured screen has one), a display list's native view slots, losing the
  device, and pixel tests on a machine with a Mac's card.
- **To maintain:** shaders, an atlas and every new display item twice, as Linux and the tests would keep Skia.
- **First step, if wanted:** build and time on the iPhone the last change in the prototype, which makes the background
  the pass's clear colour and gives plain fades a shader of their own. If the note list's card time does not fall
  below Ganesh's, stop there.

## Skia and a small renderer in one frame

It works: the two drew in turns into one texture, on one device and one queue, and the picture matched Ganesh's as
closely as the small renderer's own does.

- **The cost of a switch.** For the small renderer alone, a first extra pass cost the card about 0.1 ms at the Mac's
  size and 0.04 at the iPhone's, and each later one 0.01 to 0.03. With Skia the figures are one noisy run: on the
  Mac's notes the card went from about 2.0 to 2.8 ms with no switch to 0.8 to 1.0 with one, and up again beyond that;
  in the iPhone's screen every switch added to it.
- **Where to choose.** By whole frame, or by large runs of items. By view would switch too often, and a faded or
  clipped group has to stay with one renderer.
- **Native views** would sit as they do now, in their own layers beneath or between the app's; nothing was built for
  them.
- **It carries both costs:** all of Skia and all of the small renderer.

## What was not timed

- `main` with #923's cheaper fades, in any renderer.
- The Mac app's window three times over, and the small renderer in it at all.
- The small renderer's last change, which was not built either.
- Graphite's settings, well enough to conclude.
- Battery use, which is the main thing a faster renderer would now improve.

## Method

The app drove itself through the speed report's scenes in a real window, with each frame's time split by
`patches/0002` and the card's time read from Metal. Off the screen, `prototypes/apple-renderers` drew frames of a
generated library. Renderers ran in turn, with the Mac otherwise quiet or its load noted. The prototype's `README.md`
says how to run it and which patch each run needs.

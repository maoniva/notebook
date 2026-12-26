# Graphite in place of Ganesh

**Comes up again when:** the display list gains a new kind of item, or a view becomes much heavier to draw than
today's; or skia-safe is raised to a new version; or a frame budget or a first use budget fails with Ganesh. Each
calls for running the comparison again (`docs/tasks.md`, "The Graphite comparison"), and a faster result there is a
reason to look again, not a switch.

**The idea:** the apps draw with Graphite, Skia's newer engine for the graphics card, in place of Ganesh, which
ADR 0020 chose.

**For it:**

- Graphite is the engine Skia is building for the future, with Metal and Vulkan first. Ganesh is kept, not grown.
- It can compile its pipelines ahead of their first use (precompiling), where Ganesh compiles each when it is first
  used and can only keep the result between launches.

**Against it:**

- skia-safe 0.159 makes Graphite's context for Metal and Vulkan, and takes an `ImageProvider`
  (`RecorderOptions::set_image_provider`), but does not yet wrap Metal's and Vulkan's `TextureInfo` or precompiling.
  Four small C++ functions of our own were enough to precompile on Metal (`docs/research/apple-renderers.md`, on the
  branch `research/apple-renderers`).
- Without an `ImageProvider`, Graphite leaves raster images out of the picture and says nothing. The app's shadows are
  such images, so the comparison as it stands draws none with Graphite.
- On the Linux machine's Intel card Graphite was slower than Ganesh on every count: a whole frame of 1200 by 900 took
  5.6 ms against 3.3 ms, and one of an iPhone's 1179 by 2556 took 3.2 ms against 0.9 ms
  (`docs/research/skia-as-the-renderer.md`, on the branch `research/skia-as-the-renderer`).
- No prebuilt file of Skia holds Ganesh and Graphite together, so the app could not hold both to compare them.

**Decided for now** (#291, 24 November 2026): the app draws with Ganesh. Graphite is compared off the screen, in a
program of its own (#305).

**What brings it up again**, and when to run the comparison (`docs/tasks.md`, "The Graphite comparison"):

- a new kind of display item, or a view much heavier to draw than today's;
- skia-safe raised to a new version;
- a frame budget or a first use budget that fails with Ganesh.

A faster result is a reason to look again, not a switch: a switch would need two small shims, a texture of
Graphite's on Vulkan for Linux's swapchain and precompiling everywhere. On Metal, Graphite can already draw into a
window's own texture.

## Results

`tools/graphite-comparison.sh` (#305) draws the app's real frame of the large generated library into a texture off
the screen, with each engine built from skia-safe 0.157.0's prebuilt files: once as a desktop window of 1200 by 900
at a scale of 1 (280 display items) and once as an iPhone's screen of 393 by 852 points at a scale of 3, 1179 by
2556 pixels (78 display items). For each view it times making the engine's context, a first frame, and 100 frames
after it: the main thread, which makes the canvas calls and records them, and the graphics card, which is handed the
frame and waited for. Three runs of each engine, taken in turn; each cell gives the three runs' medians of the 100
frames, in milliseconds, with the highest 95th of 100 in brackets, unless a table says otherwise.

**Linux, the Intel UHD 630 through Vulkan**, 5 December 2026, load average 3 to 4 on 12 cores, the app launched at a
fixed time. Each run launches each engine twice: first with Mesa's shader cache in a new empty folder, as after an
install, then again on the cache that launch filled. The later frames' cells give the range of the six launches'
medians, with the highest 95th of 100 in brackets. A launch draws the desktop window first, in the same process, so
the iPhone's screen's first frame never meets an empty shader cache: in the launch that emptied it, the desktop
window's frames had already filled it.

| | Ganesh | Graphite |
|---|---|---|
| Desktop window: a whole frame | 3.3 to 4.9 (6.6) | 5.4 to 6.1 (8.3) |
| Desktop window: main thread | 0.9 to 2.6 | 1.7 to 1.9 |
| Desktop window: graphics card | 2.3 to 2.4 | 3.7 |
| Desktop window: first frame, shader cache empty | 92, 81, 80 | 178, 178, 175 |
| Desktop window: first frame, shader cache filled | 27.7, 27.7, 26.6 | 33.6, 34.6, 33.4 |
| iPhone's screen: a whole frame | 0.75 to 0.84 (1.5) | 3.1 to 4.4 (5.1) |
| iPhone's screen: main thread | 0.22 to 0.27 | 0.8 to 1.9 |
| iPhone's screen: graphics card | 0.53 to 0.58 | 2.3 to 2.5 |
| iPhone's screen: first frame, after the desktop window's in the launch with the cache emptied | 11.8, 13.5, 11.4 | 17.4, 15.1, 14.9 |
| iPhone's screen: first frame, shader cache filled | 11.7, 11.4, 11.5 | 15.3, 14.9, 16.4 |

**The Mac, an Apple M1 through Metal**, 5 December 2026, load average falling from 12 to 6 on 8 cores while the
owner's apps ran. The first run of each engine was the first launch of its program, with Metal's shader caches empty
for it; its first frame of the desktop window took 639 ms with Ganesh and 771 ms with Graphite, and the cells give
the later runs' first frames:

| | Ganesh | Graphite |
|---|---|---|
| Desktop window: a whole frame | 1.59, 1.54, 1.54 (1.68) | 1.93, 1.91, 1.90 (2.08) |
| Desktop window: main thread | 0.45, 0.41, 0.40 | 0.67, 0.64, 0.64 |
| Desktop window: graphics card | 1.13, 1.13, 1.13 | 1.27, 1.26, 1.27 |
| Desktop window: first frame | 17.0, 16.7 | 20.9, 20.8 |
| iPhone's screen: a whole frame | 0.59, 0.59, 0.59 (0.63) | 0.75, 0.75, 0.75 (0.82) |
| iPhone's screen: main thread | 0.10, 0.10, 0.09 | 0.22, 0.22, 0.22 |
| iPhone's screen: graphics card | 0.49, 0.49, 0.49 | 0.53, 0.53, 0.53 |
| iPhone's screen: first frame | 5.1, 5.1, 5.1 | 22.4, 5.8, 5.8 |

**What they show.** Ganesh is faster than Graphite on both machines, in both views, on the main thread, on the
graphics card and in the first frame. On the Intel card Graphite takes about half as long again for the desktop
window and about five times as long for the iPhone's screen, and with Mesa's shader cache empty its first frame of
the desktop window takes about twice as long as Ganesh's; on the M1 it takes about a quarter as long again. The
question stays put off: none of the three conditions above holds, and on neither machine itself is Graphite faster.

**The measuring build's section in the simulator** (`tools/graphite-comparison.sh --simulator`), one run of each
engine on the same M1, 5 December 2026, a first launch after an install each:

| | Ganesh | Graphite |
|---|---|---|
| Desktop window: a whole frame | 2.89 (3.18) | 2.43 (2.58) |
| Desktop window: main thread, graphics card | 1.04, 1.84 | 0.68, 1.76 |
| Desktop window: first frame | 1080 | 1015 |
| iPhone's screen: a whole frame | 1.20 (1.74) | 0.91 (1.58) |
| iPhone's screen: main thread, graphics card | 0.38, 0.81 | 0.25, 0.64 |
| iPhone's screen: first frame | 8.9 | 31.3 |

In the simulator Graphite drew the later frames faster, by about a sixth to a quarter, and its first frame of the
iPhone's screen took three times as long. One run each, through the simulator's own Metal layer over the Mac's card,
which is not the phone's: it is a reason to run the comparison on the phone if the owner wants one, not a reason to
switch, since on the Mac itself, with the same card, Ganesh was faster.

**With skia-safe 0.159.0**, 26 December 2026, an Apple M1 and an iPhone 13 mini. `docs/research/apple-renderers.md` has
the whole account; these are the runs that bear on this question. Graphite was given an `ImageProvider`, so that it
draws the shadows. The comparison off the screen on the Mac, three runs of each engine in turn:

| | Ganesh | Graphite |
|---|---|---|
| Desktop window: a whole frame | 1.74, 1.56, 1.75 (2.00) | 1.96, 2.23, 2.20 (2.78) |
| Desktop window: main thread | 0.47, 0.40, 0.44 | 0.75, 0.89, 0.89 |
| Desktop window: graphics card | 1.27, 1.17, 1.29 | 1.20, 1.33, 1.36 |
| iPhone's screen: a whole frame | 0.70, 0.63, 0.74 (0.78) | 0.80, 0.92, 0.93 (0.99) |

- **The simulator's difference was noise.** Three runs each there gave the iPhone's screen 1.13, 1.47 and 1.67 ms with
  Ganesh and 1.43, 1.24 and 1.80 ms with Graphite, and the desktop window 3.48 to 3.54 against 3.55 to 3.99. The
  5 December runs, one of each, had Graphite ahead by chance.
- **On the iPhone itself**, in the app's own window, three runs each, Graphite was no faster: scrolling the notes, a
  frame was finished after 6.6 to 6.7 ms with Ganesh and 5.8, 20.4 and 6.9 ms with Graphite. The first frame took
  178 to 467 ms with Ganesh and 560 to 736 ms with Graphite.
- **Precompiling works**, and is the one thing Graphite does better: after an install the slowest of the first frames
  on the Mac fell from 691 to 801 ms to 23 to 28 ms, against 245 to 511 ms with Ganesh.

The question stays put off. What would bring Graphite back is the first use, not the speed of a frame.

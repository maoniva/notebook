# The iOS host's own warm-up views

**Comes up again when:** the owner tries a first use on the iPhone and minds the notes sidebar's first opening or a
touch that waits just after launch; or the app's warm-up views change for another host.

**What was found** (#508, 6 December 2026, `docs/speed-measurements.md`, "A first use in the simulator with the app's
views warmed up"): the iOS host warms up with the app's 24 views, the same as Linux and the Mac. In the iOS simulator
after an install, the warm-up takes the notes sidebar's first opening from about 255 ms to about 48 ms, still over two
refreshes. Two steps, the new note control and the controls hovered, held and on, took 131 to 146 ms and 454 to
494 ms on the main thread, about 0.8 to 2.1 s after launch, so a touch then waits. The other 22 took 1 to 4 ms each;
20 of them are the sidebars' slides of Linux and the Mac, which may not show what a pan of the strip shows on iOS.

**What #517 settled** (6 December 2026, `docs/speed-measurements.md`, "The warm-up's looks a step each in the
simulator"): where the pointer is a finger, the warm-up draws only the looks a finger shows: the new note row fading
and pulled on, and the toolbar with its controls on and with a control held; nothing hovered, no new note control
held, which a finger never opens, and no toolbar in half its room, which nothing narrows on an iPhone. The two costly
views are a step for each look, the cheap views first. The steps after an install still take about 0.6 s in all,
since the time is Metal compiling programs. Each step still over a refresh is made of draws that each take over a
refresh alone, so no split of the views brings it under one; the floor is the toolbar's shadow, one draw of 284 to
337 ms, in a step of 356 to 483 ms; its edge and a path, about 68 ms, and the row fading's fill, about 30 ms, could
be steps of their own, and were left for the small gain. The notes sidebar's first opening is no slower than #508's: back to back, five runs each took 46.1 to 49.4 ms with
#517's warm-up and 46.9 to 55.0 ms with #508's, the middle runs 47.5 and 47.7 ms. What was left open then was the slides of
the strip that a pan shows on iOS, and whether a shadow drawn another way would compile faster, which #521 settled
below.

**What #521 settled** (7 December 2026, `docs/speed-measurements.md`, "The shadow drawn from an image in the
simulator" and "Each view readied on a thread of its own"): the toolbar's shadow cost so much because Ganesh blurs a
rounded rectangle on the graphics card with seven programs, which Metal compiles on the main thread after an
install; the programs were named on Linux's software driver, through Vulkan, and are taken to be the same on Metal,
which draws the same Skia. All three ways the ticket weighed were looked at, and two are kept:

- **Kept: the program compiled on another thread before the main thread needs it.** The macOS and iOS hosts give each
  warm-up view first to a renderer of its own on a thread of its own (`host-apple`, `LayerDrawing::warm_up_step`),
  and draw it on the main thread only once that thread has drawn it, so that Metal compiles there and the main
  thread's renderer finds the programs in Metal's cache. A probe on the Mac drew a toolbar-like view in 282 to 654 ms
  on a fresh renderer with Metal's caches emptied, and in 6.5 to 7.2 ms after another thread's renderer had drawn it.
  In the simulator after an install the step with the toolbar then took 7.0 to 7.8 ms, and no step over 8.1 ms, in
  three runs; this takes the strokes of the toolbar and the first image in a fade off the main thread too, which no
  way of drawing the shadow did.
- **Kept: an image of the shadow, blurred on the processor and stretched.** `drawing-skia` blurs each shadow once on
  the processor, with Skia's same blur, in device pixels, cut out where its rectangle is, and draws it as quads of
  that image, its middle row and column stretched; the image is kept between frames. The graphics card compiles one
  program for it, which draws textured quads, and no blur, so the other thread has less to compile; the thread
  without the image was not measured, so how much later the toolbar would be readied without it is not known. Its premultiplied
  pixels differ from the blur's by at most 2 levels in a channel in the scripts' and the renderer's stored images, in
  light and dark; a pixel whose alpha is low can differ by more once its colour is taken out of the premultiplied
  form, up to 11 where its alpha is 9. Alone, it took the toolbar's shadow from 284 to 337 ms to about 4 ms.
- Skia's analytic shadow for a rounded rectangle (`SkShadowUtils`) models a light above the shape, not a Gaussian of
  a given deviation, so its edge would look different, and keeping it outside the bar still needs the clip's program.

- The first keyboard opening after a launch, which #507 found jumping the text by 194 points in one step, now moves
  the text by no more than the keyboard's own step in the simulator with the warm-up (`docs/speed-measurements.md`,
  "The first keyboard opening after a launch").

**The idea:** give iOS views of its own, the strip of sidebars at the places a pan passes through.

**For it:**

- Views that show what a pan shows could take the rest of the first opening's stutter away: after an install it
  still took 37.3 to 38.7 ms in the simulator, over two refreshes.

**Against it:**

- The app's warm-up list would branch on the host, where today it branches only on whether the pointer is a finger.
- The simulator is not a phone: on the iPhone the steps and the stutter may be smaller or larger, and nothing is
  measured there yet.

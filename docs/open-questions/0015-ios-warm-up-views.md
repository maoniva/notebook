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
#517's warm-up and 46.9 to 55.0 ms with #508's, the middle runs 47.5 and 47.7 ms. What is left open is the slides of
the strip that a pan shows on iOS, and whether a shadow drawn another way would compile faster.

**What #521 settled** (6 December 2026, `docs/speed-measurements.md`, "The shadow drawn from an image in the
simulator"): the toolbar's shadow cost so much because Ganesh blurs a rounded rectangle on the graphics card with seven
programs, a mask of the rectangle, two passes of a Gaussian, the textures between them and the clip that keeps the
shadow outside the bar, each compiled by Metal on the main thread after an install. Of the three ways weighed:

- **Kept: an image of the shadow, blurred on the processor and stretched.** `drawing-skia` blurs each shadow once on
  the processor, with Skia's same blur, in device pixels, cut out where its rectangle is, and draws it as quads of
  that image, its middle row and column stretched to the shadow's size; the image is kept between frames. The graphics
  card compiles one program for it, which draws textured quads, and no blur. Its pixels differ from the blur's by at
  most 2 levels in a channel, in the scripts' stored images and the renderer's own, so it looks the same on every
  host, in light and dark, which have images of their own. The toolbar's shadow alone took 3.9 to 4.1 ms, against
  284 to 337 ms.
- Skia's analytic shadow for a rounded rectangle (`SkShadowUtils`) models a light above the shape, not a Gaussian of
  a given deviation, so its edge would look different, and keeping it outside the bar still needs the clip's
  program.
- Compiling on another thread before the first frame would ready every program, not only the shadow's, but needs a
  second Skia context drawing the warm-up's views while the main thread draws the app's, and relies on Metal finding
  in its cache what that context compiled. It stays the idea below.

The toolbar with its controls on still takes 118 to 146 ms after an install, not under a refresh: what is left in it
is two strokes, the bar's edge, 60 to 90 ms alone, and a control's picture inside its round clip, 47 to 61 ms alone,
each one program Metal compiles. The new note row fading, which draws the first shadow, still takes about 140 ms: its
shadow alone took 101 to 111 ms, the first image drawn inside a fade, whose programs are new. The steps after an
install took 344 to 555 ms in all, against 597 to 621 ms.

**The idea:** give iOS views of its own, the strip of sidebars at the places a pan passes through, and ready the
programs the warm-up's views compile on another thread with a Skia context of its own, so that the main thread's
steps find them in Metal's cache.

**For it:**

- Views that show what a pan shows could take the rest of the first opening's stutter away.
- The strokes of the toolbar and the first image drawn in a fade still block the main thread for 50 to 110 ms each
  after an install, which no way of drawing one item takes away.

**Against it:**

- The app's warm-up list would branch on the host, where today it branches only on whether the pointer is a finger.
- A second context on another thread doubles what Skia holds in memory while it lives, and whether Metal's cache
  serves one context what another compiled in the same process is not measured.
- The simulator is not a phone: on the iPhone the steps and the stutter may be smaller or larger, and nothing is
  measured there yet.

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

**The idea:** give iOS views of its own, the strip of sidebars at the places a pan passes through, and draw the
shadows of the toolbar and the new note control in a way that compiles faster.

**For it:**

- Views that show what a pan shows could take the rest of the first opening's stutter away.
- The toolbar's shadow alone blocks the main thread for about 0.3 s after an install.

**Against it:**

- The app's warm-up list would branch on the host, where today it branches only on whether the pointer is a finger.
- A shadow drawn another way must still look the same, on every host.
- The simulator is not a phone: on the iPhone the steps and the stutter may be smaller or larger, and nothing is
  measured there yet.

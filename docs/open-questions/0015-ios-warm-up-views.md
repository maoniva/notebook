# The iOS host's own warm-up views

**Comes up again when:** the owner tries a first use on the iPhone and minds the notes sidebar's first opening or a
touch that waits just after launch; or the app's warm-up views change for another host.

**What was found** (#508, 6 December 2026, `docs/speed-measurements.md`, "A first use in the simulator with the app's
views warmed up"): the iOS host warms up with the app's 24 views, the same as Linux and the Mac. In the iOS simulator
after an install, the warm-up takes the notes sidebar's first opening from about 255 ms to about 48 ms, still over two
refreshes. Two steps, the new note control and the controls hovered, held and on, took 131 to 146 ms and 454 to
494 ms on the main thread, about 0.8 to 2.1 s after launch, so a touch then waits. The other 22 took 1 to 4 ms each;
20 of them are the sidebars' slides of Linux and the Mac, which may not show what a pan of the strip shows on iOS.

**The idea:** give iOS views of its own, the strip of sidebars at the places a pan passes through, and order the
cheap views before the costly ones, or leave out the controls hovered, which a finger never shows.

**For it:**

- Views that show what a pan shows could take the rest of the first opening's stutter away.
- Leaving out what iOS never draws would take most of the 0.6 s the main thread is blocked after an install.

**Against it:**

- The app's warm-up list would branch on the host, where today one list serves every host.
- The simulator is not a phone: on the iPhone the steps and the stutter may be smaller or larger, and nothing is
  measured there yet.

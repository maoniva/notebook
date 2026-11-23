# How a macOS context menu appears and fades

Measured for spec #87 on 21 November 2026, on the Mac's agent display (built-in, 60 Hz, scale 2), macOS 26.6.2, so
that the toolbar can appear and fade as the owner asked: "copy what macos uses for their context menus".

**Question.** Does an AppKit context menu fade in as it opens, and how does it fade out when it is dismissed: over
how long, and along what curve?

**Verdict.**

- **It appears whole at once.** One sample after the menu is asked for, its window is not yet on the screen; the next,
  a frame later, it is drawn whole, and its window's alpha is 1.000. No sample shows it part way.
- **It fades out over about 240 ms, easing out.** Cancelled, its window's alpha falls from 1 to 0 in the same 17
  steps each run (0.907, 0.804, 0.678, 0.552, 0.440, 0.345, 0.267, 0.203, 0.152, 0.110, 0.077, 0.051, 0.031,
  0.017, 0.007, 0.002, 0), and the menu is gone 235 to 244 ms after the cancel. The alpha follows a cubic ease-out,
  1 - (1 - t / D)³ of the way down: fitted over the three runs, D is 245 ms starting 17 ms after the cancel (squared
  error 0.030), against 0.033 for a quadratic over 190 ms and 0.106 for a straight line. The pixels sampled over
  the menu move with the alpha.
- **Not measured:** dismissing by a click outside, which an agent cannot send (`docs/machines.md`); the menu's
  `cancelTracking` stands in for it. Choosing an item blinks the item before the fade, which the toolbar does not
  copy.

**What the app takes from it.** The toolbar, a bar of controls floating over the content, shows whole at once and
fades out over 240 ms easing out as a cubic, on every platform (`interface_kit::Theme::bar_fade`,
`docs/design/toolbar.md`).

## Method

`macos-context-menu-fade/menufade.m` opens a blue window on the leased agent display, pops up an `NSMenu` of five
items in it with `popUpMenuPositioningItem:atLocation:inView:`, cancels it with `cancelTracking` 0.8 s later, and,
every 4 ms on a timer that runs in the menu's tracking loop, records the time, one pixel of the screen over the
menu (`CGWindowListCreateImage`, which sees the app's own windows without the Screen Recording permission; Swift and
the macOS 15 SDK mark it obsolete, so it is looked up with `dlsym`), the alpha the window server reports for the
app's windows above level 0, and each visible window's `alphaValue`. The menu's window is an `NSPopupMenuWindow` at
level 101.

```sh
clang -fobjc-arc -Wno-deprecated-declarations -framework Cocoa -framework QuartzCore menufade.m -o menufade
livetree task --requires-display agent -- sh -c 'HOST_WINDOW_REGION=$LIVETREE_DISPLAY_REGION ./menufade'
```

The curve was fitted by least squares to each alpha at the middle of the two samples it changed between, for a
straight line, a quadratic and a cubic ease-out, smoothstep, and a start and length each.

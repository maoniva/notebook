# How iOS's edit menu grows in and shrinks away

Measured for spec #87 on 22 November 2026, in the iOS simulator on the Mac (iOS 26.5, iPhone 17 Pro, 60 Hz), so that
the toolbar can appear and go as the owner asked: "copy the default menu animation in for the toolbar. It grows in,
but make ours 30% faster", and "on iphone it also shrinks out".

**Question.** How does the edit menu over a selection in a `UITextView` (Cut, Copy, Paste and the rest) appear and
go away: from what size, about which point, along what curve, with what opacity, and over how long?

**Verdict.**

- **It grows in on a spring.** The menu's list view (`_UIEditMenuListView`) gets two `CASpringAnimation`s at once:
  its transform, added to its own, from a scale of 0.2 to 1, and its opacity from 0 to 1. Both have mass 1,
  stiffness 522.923, damping 38.875 and no starting speed: one undamped swing takes 2π / √522.923 = 274.8 ms, and
  the damping is 0.85 of what would just stop it overshooting. The animation's duration is 380 ms, after which it
  is removed and the menu is at its whole size. It overshoots to a scale of 1.0050 and an opacity of 1.0063 about
  265 ms in, then settles back; it is past 0.99 of the way by 200 ms.
- **It shrinks away on a softer spring.** Dismissed, the same view gets the same two animations the other way: a scale
  from 1 to 0.2 and an opacity from 1 to 0, on a spring of stiffness 372.889 and damping 32.828, also 0.85 of
  critical, one undamped swing in 325.4 ms, cut off at 450 ms. Its opacity is under 0.01 by 230 ms.
- **It grows from the point of its edge nearest the selection.** The layer's anchor point is on the edge that faces
  the selection, its top edge when the menu is below the selection and its bottom edge when it is above, and across
  from the point the menu was asked for, which UIKit takes as the selection's middle: at 143 of a menu from 16 to
  364 when asked for at 143, and at 25 when asked for at 25, near the menu's left end. The menu does not move: it
  grows and shrinks about that point.
- **The samples follow the springs.** Every frame's presentation layer, three shows and three dismissals each of two
  runs, lies within 0.004 of the logged spring in scale and in opacity, once the spring's start is fitted, leaving
  out the first frame after the ask, whose display link time can be a dropped frame away from the frame drawn.
- **Not measured:** dismissing by a tap outside the menu, which the probe stands in for with `dismissMenu`; whether
  the menu takes a tap while it grows; what UIKit does when the menu is asked for again while it shrinks.

**What the app takes from it.** With a finger, the toolbar grows in and shrinks away on these springs with every time
0.7 as long, as the owner asked for 30% faster: one undamped swing of 192 ms to grow (274.8 × 0.7, so stiffness
1067 and damping 55.5) cut off at 266 ms, and one of 228 ms to shrink (325.4 × 0.7) cut off at 315 ms, both damped
to 0.85, from and to a scale of 0.2, its opacity on the same spring as its size (`interface_kit::Theme::bar_motion`,
`docs/design/toolbar.md`). The mouse's toolbar keeps the macOS context menu's motion
(`macos-context-menu-fade.md`).

## Method

`ios-edit-menu-animation/editmenu.m` is a small UIKit app: a `UITextView` with a sentence in it, "brown" selected,
and a `UIEditMenuInteraction` on it whose menu is the suggested one, the same menu the text view shows. Three times
it presents the menu at the selection and dismisses it 1.5 s later with `dismissMenu`: below the selection's middle,
above it (`preferredArrowDirection` down), and below a point 5 from the text view's left edge. On every display
frame, from a `CADisplayLink`, it records each view the menu added to the window: its presentation layer's transform,
opacity, anchor point, bounds and position, and each animation on its layer the first time it sees it, with its
class, key path, values, duration and spring. After 12 s it writes the log to its documents and exits.
`ios-edit-menu-animation/fit.py` fits the start of each logged spring to the samples and prints the curve beside the
spring's.

```sh
./build.sh .                                                   # on the Mac, into EditMenuProbe.app
livetree simulator run --light --wait -- bash run.sh 1        # installs, runs, copies log-1.txt, uninstalls
python3 -I fit.py log-1.txt
```

The transform animations are additive, so their values are the transform added to the layer's own: the grow goes from
a scale of 0.2 to none added, on a layer whose own scale is 1, and the shrink from a scale of 5 to none added, on a
layer whose own scale is already 0.2, which is 1 to 0.2 on screen.

# How far iOS's edit menu floats from the selection

Measured for spec #87 on 22 November 2026, in the iOS simulator on the Mac (iOS 26.5, iPhone 17 Pro, 402 by 874
points, the keyboard up with its top at 539), so that the toolbar with a finger keeps the distance the owner asked
for: "Can we also bring the toolbar closer to the text on mobile. I want the distance to match the distance of the
built in copy paste toolbar". The sibling note `ios-edit-menu-animation.md` has how the same menu grows and shrinks.

**Question.** How far is the edit menu that `UITextView` shows (Cut, Copy, Paste and the rest) from the selection it
belongs to, above it and below it, over one line, several lines and a caret, and which side does it take?

**Verdict.**

- **15 points from the selection's edge, on either side.** The menu's list view (`_UIEditMenuListView`, 44 tall) ends
  15.0 above the top of the selection's first line rectangle when it is above, and starts 15.0 below the bottom of its
  last line rectangle when it is below. That holds for a word on one line, a selection over three lines and a caret,
  whose rectangle is its line's. Every one of the 20 menus measured is 15.0 to within 0.01.
- **It covers the line above.** The menu over a selection lies across the line above it: it keeps its distance from
  the selection, not from the text around it.
- **The handles' knobs.** The start handle's knob reaches 13.3 above the selection's top, so a menu above clears it by
  1.7; the end handle's knob reaches 13.0 below the selection's bottom, so a menu below clears it by 2.0. The menu
  keeps its 15 from the selection whatever the knobs do; a caret has no knobs and gets the same 15.
- **Which side.** The menu went below a selection that had room for it above, at lines 4 to 8 of the probe, and above
  from line 11 on: it takes the side with more room between the status bar and the keyboard (above at a selection
  top of 299.67 and 323.67; below at 228 and, in a run whose text was scrolled, at 261.67, where the room below was
  larger). With a selection on the first line below the status bar it goes below.
- **Across.** It is centred on the selection and kept 16 from the screen's sides: a selection of three lines from 21
  to 381 has its menu centred at 201; a word centred at 161 has its 339-wide menu pushed to 16.
- **A real phone agrees.** The owner's screenshot of a word selected on an iPhone (3 pixels a point) has the menu's
  glass end 46 pixels, 15.3 points, above the selected word's highlight, and 1.3 points clear of the start knob's top.
- **Not measured:** the menu above a selection pressed against the status bar (the side rule sends it below there),
  landscape, and other text sizes than 20 points (the 15 did not depend on the line's height between lines of 23.67
  and 25.67).

**Our toolbar before.** With a finger the toolbar floated 8 above the line over the selection when that line was on
screen, as the Swift app's did, so its gap to the selection was the line's height and 8 more: 48 for blocks 40 apart
at a text size of 20, 42 at 17. Below it was 8. A mouse's toolbar keeps 8 on either side.

**What the app takes from it.** With a finger the toolbar keeps 15 from the selection, above it or below it, and floats
over the line above as iOS's menu does (`ControlSizes::selection_gap`, `docs/design/toolbar.md`). Its side rule stays
"above when it fits" (`docs/not-yet.md`). The more menu still opens 8 from the bar.
`/var/tmp/notebook-rust/implement-spec/toolbar-distance/side-by-side.png` shows our toolbar before, iOS's menu, and
ours after, over the same word.

## Method

`ios-edit-menu-placement/placement.m` is a small UIKit app: a `UITextView` below the status bar, not scrolling, with
24 lines of "Line NN holds plain words" at 20 points. It takes commands from a file: `select` sets a range and writes
the point to tap, and `dump` writes the selection's rectangles, the caret's, the safe area, the keyboard's frame and
the frame in the window of every view whose class names a menu, a handle or a selection. `run.sh` drives it with idb
(`tools/ios-scenarios/hid.sh`) as a person does: a double tap on a word, a tap on a selection the probe made, or a tap
that places a caret and a second on it in place, then a dump and a screenshot with the menu shown.

```sh
./build.sh .   # on the Mac, into PlacementProbe.app; hid.sh and env.sh from tools/ios-scenarios beside it
livetree simulator run --light --wait -- bash run.sh second word-12 lines-11 caret-12 word-1 word-4 lines-1
```

The frames were checked against the screenshots: the menu's glass spans 906 to 1037 pixels at 3 a point, 302.0 to
345.7 points, where its frame says 302 to 346. The knobs were read from the screenshots, as the blue of the handles.

| Case | Selection | Menu | Gap |
|---|---|---|---|
| Word, line 12, double tap | 323.67 to 349.00 | 264.67 to 308.67, above | 15.00 |
| Three lines, 11 to 13 | 299.67 to 373.00 | 240.67 to 284.67, above | 15.00 |
| Caret, line 12, tap in place | 323.67 to 349.33 | 264.67 to 308.67, above | 15.00 |
| Word, line 1 | 61.00 to 86.67 | 101.67 to 145.67, below | 15.00 |
| Word, lines 2 to 8 | each line | below each | 15.00 |
| Three lines, 1 to 3, 2 to 4, 4 to 6, 6 to 8 | each | below each | 15.00 |
| Caret, line 1 | 61.00 to 86.67 | 101.67 to 145.67, below | 15.00 |

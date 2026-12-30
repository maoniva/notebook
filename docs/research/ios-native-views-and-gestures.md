# Native views among our drawing, and one gesture contest, on iOS

Ticket #1160, for `docs/design/native-views.md` and `docs/design/gestures.md`. Tried on 29 December 2026 in the iPhone
17 Pro simulator with iOS 26.5, at 60 refreshes a second, on a stand-in library. **Every test the two design notes list
passed, one of them with a small override of UIKit's segmented control.**

The prototype is Objective-C put into the real scenarios app as it starts, so the settings sheet, the scrollers, the
text and the panes under test are the app's own. It is on the branch `prototype/native-views`, not merged, with the
scripts that drove it.

## Verdicts

| Test | Holds |
|---|---|
| A drag sideways on the segmented control moves it | Yes |
| A drag up or down that starts on it scrolls the settings | Yes, with the override below. Without it, no |
| The sheet's drag still closes it from the top, also when it starts on the control | Yes |
| Scrolling starts as soon with the contest as without, also over the panes | Yes |
| Over the panes, text gestures begin and a held row lifts while the panes' drag is undecided | Yes, and no if they wait for the contest |
| A surface changes size in an animation with no flicker and no late frame | Yes, when its size is rounded up. One refresh of 720 was missed when it was not |
| A native control fades and scales in step with the drawing around it | Yes |

## The segmented control keeps an upward drag

A drag up or down that starts on a plain `UISegmentedControl` scrolls nothing, with or without the contest. Before a pan
begins, UIKit asks the touched view through `gestureRecognizerShouldBegin:`, and the control answers no.

A subclass that answers yes to **the pan of a scroll view**, when the finger has gone further up or down than across,
was enough. A tap still chose, straight and slanted drags across still moved the choice, a drag that went across and
then up or down stayed the control's, and a drag up or down scrolled without changing the choice.

The answer must be for a scroll view's pan alone. Given to every pan, it let the sheet's own drag begin during a drag
across the control that slanted by 20 points in 120, which cancelled the choice. The sheet needs no yes: with the
content at its top the scroll view's pan pulls the sheet down.

## Scrolling starts as soon

The time from the finger going down to the first scrolled frame over the notebook view, where the contest first has to
rule the panes' drag out. Twelve drags of each kind, each begun once the scroll before it had ended.

| Drag | Without the contest | With it |
|---|---|---|
| 150 points in 0.25 s, mean | 59.5 ms | 58.5 ms |
| 60 points in 0.4 s, mean | 109.5 ms | 110.9 ms |

Both began at the same travel in all 24 pairs, and the times differ by less than a tenth of a refresh.

Faster drags were timed to the start of the scroll view's pan, since the notebook view was often still slowing down from
the drag before. Ten drags of each kind:

| Travel in one refresh | Without the contest, mean | With it |
|---|---|---|
| 5 points | 57.1 ms | 55.5 ms |
| 12 points | 35.0 ms | 36.8 ms |
| 25 points | 38.7 ms | 38.8 ms |

A single drag may begin a refresh later than the next one like it. It does so without the contest as often as with it.

The contest here decides at 8 points. At 10 points a slow drag began as soon as well. At 12 it began one to two points,
or 50 to 80 ms, later.

## Holds must not wait

With the contest on the window and only the pans of scroll views and the sheet waiting for it, a held row lifted and
showed its menu. UIKit took the hold 0.42 seconds after the finger went down, as without the contest. The text's loupe
began under a held finger, and UIKit cancelled the contest as each of them began.

With every recognizer of the platform's waiting, the row did not lift and the loupe began only after the finger had
lifted, because the panes' drag decides nothing while a finger rests.

A double tap in focused text selected the word, and a drag sideways of the selection's end took in more words, with the
same result as without the contest. A hold on text places the caret in this app, with or without the contest, and does
not select.

## Distances and times

Measured on a plain scroll view and plain recognizers, with a finger that moved by less than half a point at a time.

| What | Measured |
|---|---|
| A scroll view's pan, and a plain `UIPanGestureRecognizer` | Begins at 10 points, up and down or across |
| Two taps count as a double tap when they are apart by | 45 points, and not by 50 |
| and when the second goes down after the first lifts by | 0.35 seconds, and not by 0.4 |

## Surfaces

One `CAMetalLayer` over a native view grew from 120 by 60 points to 320 by 360 and back, three times in 240 refreshes.
It was presented in the transaction that moved the native view.

| The surface | Missed refreshes of 240, in three runs | Mean work a frame | Changes of size |
|---|---|---|---|
| As large as its ink in each frame | 1, 0, 0 | 3.3 to 4.0 ms | 240 |
| Rounded up to 64 points | 0, 0, 0 | 2.2 to 2.7 ms | 49 |
| As large as the screen, showing a part | 0, 0, 0 | 1.1 to 1.6 ms | 1 |

In a film of the screen, the native view stood out by the same number of pixels on all four sides of our drawing in
every frame of the three, and no frame lacked either one.

A segmented control that faded from 0.2 to 1 and scaled from 0.6 to 1 kept its size relative to our drawing around it
throughout the film. Its brightness followed that of our drawing: at each brightness of ours, the control's was the same
to within about 10 of 255.

Surfaces of 340 by 44 points, all moving and presented in one transaction:

| Surfaces | Missed refreshes of 240 | Longest wait for a picture | Slowest frame |
|---|---|---|---|
| 1 | 0 | 1.2 ms | 3.2 ms |
| 2 | 0 | 4.0 ms | 5.7 ms |
| 4 | 0 | 6.0 ms | 8.7 ms |
| 6 | 1 | 8.3 ms | 11.5 ms |
| 8 | 0 | 7.2 ms | 9.4 ms |
| 12 | 2 | 15.3 ms | 18.0 ms |

A refresh at 60 a second is 16.7 ms, and at 120 it is 8.3 ms. Up to four surfaces no refresh was missed at 60, and the
slowest frame took about half of one. At 120 the slowest frame with four would have been just too late, so an iPhone
that refreshes that often may allow fewer.

## What this does not say

- **A real iPhone.** The simulator draws with the Mac's graphics processor and refreshes 60 times a second. The limit on
  surfaces is a careful first number.
- **Memory of the surfaces.** The process grew by at most 5 MB in any run, but the simulator does not count a surface's
  pictures there, and Metal reported none. The sizes in `docs/design/native-views.md` are still worked out and not
  measured.
- **The kit's own contest.** The prototype's knew one drag, the panes' or a slider's, and not the kit's rules.
- **iOS 18**, or any version but 26.5.

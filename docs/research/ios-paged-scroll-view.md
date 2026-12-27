# Letting go of a paged scroll view on iOS

Written on 7 December 2026 for issue #513: how a paged `UIScrollView` chooses the page it settles on when the finger
lifts, for the strip of panes on the iPhone. It is read from Apple's documentation and talk and from write-ups that
measured the scroll view. On 26 December 2026 the scroll view was measured in the simulator for #945, beside the
strip: "Measured", below, which corrects some of what was read.

## What the sources say

- **Projection.** Apple's talk *Designing Fluid Interfaces* (WWDC 2018, session 803,
  <https://developer.apple.com/videos/play/wwdc2018/803/>) calls finding where content would come to rest
  "projection", and gives the distance as `(initialVelocity / 1000) * decelerationRate / (1 - decelerationRate)`,
  with the speed in points a second and the rate per millisecond. For a one-dimensional choice such as the home
  screen's pages, it projects where the content would rest and picks the nearest end place. Write-ups of the talk
  give the same formula (<https://medium.com/ios-os-x-development/gestures-in-fluid-interfaces-on-intent-and-projection-36d158db7395>,
  <https://github.com/nathangitter/fluid-interfaces>), and one that measured the scroll view's deceleration derives
  it as the approximation of `-0.001 · v / ln(rate)` for a rate near 1
  (<https://medium.com/@esskeetit/scrolling-mechanics-of-uiscrollview-142adee1142c>).
- **The rate.** `UIScrollView.DecelerationRate.normal` is 0.998 a millisecond and `.fast` 0.99 (Apple's
  documentation of `UIScrollView.DecelerationRate`). A scroll view decelerates at `.normal` unless told otherwise.
- **One page at most.** Apple documents paging only as stopping "on multiples of the scroll view's bounds" and
  gives no rule for how far a flick may go. That a flick moves at most one page from where the drag began is a
  reading of how the home screen's pages behave, not a sourced or measured fact, and the strip takes it as its own
  choice.
- **The finger's speed.** UIKit does not document how `UIPanGestureRecognizer.velocity(in:)` is measured. The issue's
  report, that a gentle swipe springs back, shows a speed measured between the finger's last two samples, with the
  lift one of them, comes out near zero; a speed over a short window does not. The window, 50 ms then
  and 54 since #989, is the strip's own choice.

## The rule the strip takes

- The finger's speed is its sideways travel over its places in the last 54 ms (50 until #989), or over its last
  two places when it had fewer, so a quick flick after the finger held still is measured at its own speed. A lift where its last move
  left the finger adds no place, so it keeps that speed; a finger that rested longer than that before lifting is let
  go at rest.
- On letting go, the strip would come to rest where the kit's own scroll momentum would carry it,
  `momentum_distance`: it keeps 0.998 of its speed each millisecond, so it goes `speed / (-ln 0.998 × 1000)`, about
  0.4995 s times the speed, further. Apple's formula above, 0.4990 s, is within 0.1% of it. The strip heads for the
  resting place nearest there among the panes next to the one the pan began on, and within the pan's reach.
- The projection is in proportion to the speed, so it is the same in pixels as in points: the 250 a second of the old
  threshold, in pixels, has no successor that depends on the screen's scale.
- The kit's scroll view measures a finger's speed differently (`SpeedTrack`, a running average weighting each move
  0.6). It does not serve here: a move with no travel, such as a finger at rest sending one more event, cuts its
  speed only by 0.6, so a fast drag that stopped would still fling the strip.

So on a 400 wide strip, a slow drag changes pane only past halfway, a swipe of 240 a second from 120 changes pane
(120 + 120 > 200), and a flick of any speed stops at the next pane.

## Measured

In the iOS simulator on the Mac (iOS 26.5, iPhone 17 Pro, 402 points wide, 60 refreshes a second), 22 swipes, three
times each, were given to a paged `UIScrollView` of three pages and to the app's strip, between the notebook view and
the notes sidebar, on a generated library. Times are from when the program was told of the lift, good to a refresh,
17 ms.

**Verdict.**

- **A paged scroll view is quicker to rest than the strip at every speed.** After a slow swipe it has gone 90% of what
  was left at the lift after about 190 ms and is at rest after 316, where the strip takes 210 and 449: nearly all of
  the difference is the strip's long tail. Its time to rest is flat, 316 to 332 ms, up to about 1,000 points a second,
  and shortens from somewhere between there and 1,600: 266 ms at 1,600, about 220 at 3,200.
- **One motion fits all 66 swipes**, within 0.6 points at every refresh. It is a spring of frequency 16 a second, damped
  0.88 of critically, that is cut off as it reaches the page. Only faster swipes, measured for #946 ("The settle",
  below), go past the page and creep back. At each refresh it moves 0.624 of its step before and 0.057 of what is left;
  its first step is 0.078 of what is left and 8 ms at the speed UIKit gives the delegate.
- **It does not project.** At 302 points a second or more, by the pan recognizer's velocity, it goes to the next page
  however little it has travelled, 32 points at the least; at 285 or less it goes to the nearer page however far short
  of half way it is, 139 points of 201 at the most. So the rule is a speed of about 300, not
  `DecelerationRate.normal`'s projection. Whether a fast flick can go more than one page was not measured: the probe
  starts each swipe on the middle page of three.
- **Our 50 ms average does not understate a quick flick against UIKit.** Of a flick at 2,400 as it lifted, UIKit's
  recognizer said 1,819 and gave its delegate 1,391. The strip's rule says 2,065 on the times the program was told,
  which the app went by until #989, and 2,390 on the touches' own; of one at 4,310, UIKit said
  3,169 and the rule 3,400 and 3,908. Against the finger's last step alone it does understate one, as UIKit does: in the app's own runs the told
  times gave 2,048 of 3,125 and 3,427 of 5,556, over a third low, and the touches' own times about a quarter low. A 25
  ms window is no better: with a rest of 25 ms counted as still, it often finds no speed at all.
- **What was wrong with our speed was its clock**, put right in #989 ("By the touches' own
  times", below). The strip timed a move by when the host was told of it, which
  falls on the refreshes, not by `UITouch.timestamp`. In the app the same rule gave from 39% less to 51% more on the
  told times than on the touches' own, and once no speed at all. Three swipes at 877 to 952 by the touches' own times
  came out at 597, 599 and 1,201.
- **A short, quick flick over the notes does not change pane at all** (#988). Seven flicks of 40 points, one asked for
  at 450 and all six at 600 and 900, sprang back though the strip's own rule would have gone on, and the scroll view
  turned the page each time. The platform's `UITextMultiTapRecognizer` takes a touch that short for a tap and
  recognises as the finger lifts, which cancels the touch in the view: a log in `touches_up` showed the strip told of a
  cancel, not a lift, which it lets go at rest. Swipes of 90 points or more went on as the rule says. Put right in
  #988 ("Short flicks", below).

### Beside the strip

The median of three, in milliseconds after the lift; 90% is of what was left to go at the lift. The speed is the pan
recognizer's for the scroll view, and the strip's own rule on the touches' own times for the strip, in points a second.

| Swipe | Scroll view: speed | 90% | At rest | Strip: speed | 90% | At rest |
|---|---|---|---|---|---|---|
| steady-300 | 199 | 191 | 316 | 199 | 212 | 449 |
| steady-600 | 490 | 182 | 316 | 539 | 205 | 449 |
| steady-1200 | 797 | 179 | 316 | 891 | 201 | 449 |
| steady-2400 | 1,617 | 156 | 266 | 2,073 | 168 | 416 |
| steady-4800 | 3,233 | 138 | 232 | 3,810 | 115 | 316 |
| flick-to-1800 | 1,001 | 185 | 332 | 1,190 | 207 | 482 |
| flick-to-3600 | 1,819 | 175 | 299 | 2,390 | 189 | 449 |
| flick-to-6000 | 3,169 | 125 | 217 | 4,218 | 117 | 299 |

"At rest" is within half a point of the page. A steady swipe goes 250 points before it lifts, and a flick 74 to 245.
The strip is at 90% sooner than the scroll view only once the finger's speed over the distance left passes its settle's
own frequency of 18.

### Which page

The swipes that lifted short of half way, by the speed each side went by. The strip's is that of its rule, on the times
it was told.

| Speed | Scroll view | Strip |
|---|---|---|
| Up to 240, 24 to 135 points gone | back, all 20 | on from 137 points or more in 5 of 7; back from 22 to 78 |
| 257 to 285, 32 to 139 gone | back, all 5 | none measured |
| 302 to 377, 32 to 144 gone | on, all 5 | 294 to 362: on from 71 points or more; back from 22 and 25, by the rule |
| 396 and over, 39 to 97 gone | on, all 9 | on from 70 points or more; back from 20 to 30, all 7 cancelled and not the rule's choice |

So a gentle swipe that has gone a third of the screen changes our pane and not UIKit's page, and a short one of 300 to
350 a second does the reverse.

### By the touches' own times

Since #989 the strip works out the speed from `UITouch.timestamp`, which the host passes on as
`PointerEvent::told_late_by`. Twelve of the swipes were played three times each into the app on 26 December 2026,
in the Mac's iOS simulator on a generated library (`PANE_SETTLE_RUNS=3`). The
speed the program let go at, logged by a build made for it, was within 1% of the one `settle.py` works out from the
touches' own times, on all 36. Three runs of one swipe, as `idb` then played it, still differed by up to 30%, as its
own delays of 17 ms came out at 17 to 25 ms, so the finger's speed did differ. `s34-pane-settle.sh` and the probe now
time each move themselves (`timeddrag` in `tools/ios-scenarios/hid.sh`).

Played evenly, one swipe in twelve still differed: `flick-to-6000` came out at 4,200, 4,208 and 5,090. A touch screen
read 60 times a second gives a place 50 ms before the last, on the edge of the 50 ms the speed was measured over, so it
was counted in some runs and not in others. The strip now measures over 54 ms, between whole steps of a screen read 60
or 120 times a second, and since the runs below counts a finger as resting after the same 54 ms, not 50. The three runs
then gave, in points a second, by `settle.py`'s copy of the rule on the recorded touches. That copy cannot show the app
going back to the told times: the logged speeds above did, and the strip's scripts do.

| Swipe | Speeds let go at |
|---|---|
| steady-300 | 299 to 300 |
| steady-600 | 599 to 602 |
| steady-1200 | 1,198 to 1,200 |
| steady-2400 | 2,390 to 2,414 |
| steady-4800 | 4,805 to 4,819 |
| flick-to-1800 | 1,522 to 1,532 |
| flick-to-3600 | 2,515 to 2,525 |
| flick-to-6000 | 4,200 to 4,208 |
| 90pt-240 | 239 to 240 |
| 90pt-300 | 300 to 306 |
| 90pt-600 | 596 to 602 |
| 150pt-300 | 300 to 301 |

Each swipe chose the same pane all three times. The tables above were taken with `idb`'s own delays, so the same names
there are slower swipes.

### The settle

For #946 the probe was given nine of the swipes again, twice each and evenly timed, on 26 December 2026. `fit.py` gave
the same motion: 0.077 of what is left and 8.26 ms at the speed given in the first refresh, then a spring of frequency
16, damped 0.88 of critically. A spring that starts as the finger lifts goes that far in its first refresh when it sets
off at 0.63 of the speed given and 3.5 a second more for each point left, which is how the strip now sets off. Evenly
timed, the steady swipes' speed given is the strip's own up to 2,400 points a second; a flick's is less, 962 of 1,527
and 1,926 of 2,520, so after a flick the strip sets off somewhat faster than the scroll view.

In the median of two, the scroll view was at rest 316 ms after steady-300, 307 after steady-600, 299 after steady-1200
and 266 after steady-2400. Faster still, one of the two runs of steady-4800, with 180 points left, and both of
flick-to-6000, with 192 and 146, went 3 to 5 points past the page and crept back, resting 350 to 399 ms after the lift.
The other run of steady-4800, with 257 left, went past nothing and rested after 216. The strip stops at its resting
place instead.

`s34-pane-settle.sh` then gave the app the same swipes, twice each, in the same simulator on a stand-in library. In
milliseconds after the lift, the median of two; the tables above are of the strip as it was before.

| Swipe | Speed let go at | Scroll view: 90% | At rest | Strip: 90% | At rest |
|---|---|---|---|---|---|
| steady-300 | 301 | 185 | 316 | 187 | 315 |
| steady-600 | 600 | 178 | 307 | 181 | 307 |
| steady-1200 | 1,200 | 171 | 299 | 170 | 299 |
| steady-2400 | 2,400 | 149 | 266 | 148 | 249 |
| steady-4800 | 4,819 | 111 | 216 or 399 | 111 | 182 |
| flick-to-1800 | 1,525 | 182 | 316 | 178 | 316 |
| flick-to-3600 | 2,512 | 166 | 299 | 160 | 282 |
| flick-to-6000 | 4,200 | 109 | 350 or 367 | 92 | 132 |
| 90pt-600 | 601 | 185 | 324 | 187 | 316 |

### Short flicks

Since #988 the iOS host ends the platform's gestures over the text for a touch the strip takes, by turning each
recognizer off and on, so that `UITextMultiTapRecognizer` takes no flick for a tap. `s34-pane-settle.sh` then gave the
app the flicks of 40 points at 600 and 900 a second, three times each, on 27 December 2026 in the same simulator on a
stand-in library. All six changed pane, let go at 599 to 608 and at 898 to 909 points a second after the strip had gone
20 to 32, and were at rest after 316 to 332 ms. `s37-short-flicks-change-pane.sh` gives flicks of 40 points at 450, 600
and 900 both ways over the text: each changed pane and left the caret where it was. On the program from before
the change, its flicks from the notebook view sprang back.

### Method

`ios-paged-scroll-view/paging.m` is the scroll view. It writes every touch with both its times, the content offset at
each refresh, and what UIKit says at the lift. `run.sh` plays `swipes.sh`'s swipes into it with `idb`, and
`tools/ios-scenarios/s34-pane-settle.sh` plays them into the app, reading the strip from the note list's right edge.
`settle.py` makes the tables from either, and `fit.py` the motion. On the Mac, from a checkout:

```sh
docs/research/ios-paged-scroll-view/build.sh <folder>
livetree simulator run --light --wait -- bash docs/research/ios-paged-scroll-view/run.sh <folder> 3
python3 docs/research/ios-paged-scroll-view/settle.py probe <folder>
python3 docs/research/ios-paged-scroll-view/fit.py <folder>
```

`idb`, by its own delays, played these swipes somewhat slower than asked and lets the finger rest a refresh
before it lifts, so the speeds are
those worked out from the touches. Not measured: a flick across several pages, and pages of different widths, as the
info sidebar's is. A real finger on an iPhone is left to a person (#990).

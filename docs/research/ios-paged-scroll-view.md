# Letting go of a paged scroll view on iOS

Written on 7 December 2026 for issue #513: how a paged `UIScrollView` chooses the page it settles on when the finger
lifts, for the strip of panes on the iPhone. It is read from Apple's documentation and talk and from write-ups that
measured the scroll view; it was not measured in the simulator, which is left in `docs/not-yet.md`.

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
  lift one of them, comes out near zero; a speed over a short window does not. The 50 ms window is the strip's own
  choice, the same span the kit's scroll view allows a finger to rest before lifting.

## The rule the strip takes

- The finger's speed is its sideways travel over its places in the last 50 ms, or over its last two places when it
  had fewer, so a quick flick after the finger held still is measured at its own speed. A lift where its last move
  left the finger adds no place, so it keeps that speed; a finger that rested over 50 ms before lifting is let go at
  rest, as the kit's scroll view already does (`FINGERS_STILL_BEFORE_LIFT`).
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

## Not checked

Whether a paged `UIScrollView` projects with `.normal` or a rate of its own, and how its speed is windowed, would be
measured in the iOS simulator by dragging a paged scroll view at set speeds and recording the page it settles on.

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
- **One page at most.** A paged scroll view moves at most one page from where the drag began, however fast the
  flick; Apple documents paging as stopping "on multiples of the scroll view's bounds" and says nothing of its rule
  beyond that.
- **The finger's speed.** UIKit does not document how `UIPanGestureRecognizer.velocity(in:)` is measured. The issue's
  report, that a gentle swipe springs back, shows a speed measured between the finger's last two samples, with the
  lift one of them, comes out near zero; a speed over a short window does not.

## The rule the strip takes

- The finger's speed is its sideways travel over at least its last 50 ms, or since the pan began. A lift where its
  last move left the finger adds no sample, so it keeps that speed; a finger that rested over 50 ms before lifting is
  let go at rest, as the kit's scroll view already does (`FINGERS_STILL_BEFORE_LIFT`).
- On letting go, the strip would come to rest `speed × 0.998 / 0.002 / 1000 = 0.499 s × speed` past where it is, and
  it heads for the resting place nearest there among those at most one pane from where the pan began.
- The projection is in proportion to the speed, so it is the same in pixels as in points: the 250 a second of the old
  threshold, in pixels, has no successor that depends on the screen's scale.

So on a 400 wide strip, a slow drag changes pane only past halfway, a swipe of 240 a second from 120 changes pane
(120 + 120 > 200), and a flick of any speed stops at the next pane.

## Not checked

Whether a paged `UIScrollView` projects with `.normal` or a rate of its own, and how its speed is windowed, would be
measured in the iOS simulator by dragging a paged scroll view at set speeds and recording the page it settles on.

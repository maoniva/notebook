# Platform layers for the strip and the scroll views

Every renderer composes a frame's kept images itself, in one drawing surface as large as the app area
(`docs/architecture.md`, "Frame layers"; ADR 0022). With the kit's list as it is, neither the strip's panes nor a
scrolled content is kept: each frame of a pan or a scroll draws them anew.

## The question

Should the strip's panes and each scroll view's content be layers of the platform, such as Core Animation's on the
iPhone and the Mac, which the system's own compositor moves, in place of images the renderer composes?

## What was weighed

- **One surface**, which stays. The renderer is the same on every platform, the test host draws what the apps draw, and
  what lies over the strip, such as a menu or the platform's selection views, needs no order kept between two
  compositors.
- **Platform layers** would move a pane or a scrolled content with no frame of ours at all. Each platform would need its
  own, the display list would be cut among them, clips, fades and rounded corners across them would be the platform's to
  draw, and the host contract would have to name them.
- **The simulator says nothing for it.** A pan or a scroll there draws 95 in 100 frames within 4 ms of the 16.7 a
  refresh has, with none of these kept (`docs/speed-measurements.md`, "The simulator's scenarios"). A phone was not
  measured with frame layers.

## What would bring it up again

A run on a phone with the measuring build (`docs/installing.md`, "The measuring build") shows a pan of the strip or a
scroll missing more than 1 refresh in 100 with frame layers on, and the time is lost in composing.

# A compositor thread

A frame's app part, its layout and its drawing, the composing of kept images among it, all run on the main thread, on
every host (`docs/architecture.md`, "Threads and launch"). So a pan or a scroll waits for whatever else that thread
does.

## The question

Should kept images be composed on a thread of their own, which could move the strip or a scrolled content while the main
thread is still laying out or drawing something else?

## What was weighed

- **The main thread alone**, which stays. The display list, the kept images and the graphics card's surface have one
  owner, and what shows is always one state of the app: no frame shows a pane moved over content from an earlier one.
- **A thread that composes** would need the frame's layers handed over to it, and offsets of a pan or a scroll that it
  reads without the main thread. The blocks that newly show would still be drawn by the main thread, so a fast scroll
  would show blank paper where it is behind, which the app never does today.
- **It helps only where the main thread is late.** In the simulator next to no frame of a pan or a scroll took a whole
  refresh, its app part and drawing together (`docs/speed-measurements.md`, "The simulator's scenarios").

## What would bring it up again

The main thread's part of a pan or scroll frame, with frame layers on, is what makes a frame miss its refresh, on the Mac
or in a run on a phone with the measuring build.

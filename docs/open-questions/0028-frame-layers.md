# Frame layers

ADR 0023 keeps frame layers out of the app: every frame is drawn whole. The branch `phase-3.3-frame-layers`, at
92c3960e9 but for what #319 and #323 still add, holds a renderer that keeps them, with its design in
`docs/design/frame-layers.md` there.

## The question

Should the renderer keep parts of a frame as images and compose later frames from them?

## What was weighed

- **Drawing every frame whole**, which stays. Notebook shows text and flat fills, and Skia seems to draw those about as
  fast as it composes images of them (`docs/speed-measurements.md`, "Frame layers").
- **Layers for animations and overlays alone**, the list that passed on the branch. A fade was 0.8 ms faster on Linux and
  2.0 on the M1 Mac, before #923 made fades cheaper without layers; nothing else gained.
- **Layers for the panes on the Mac alone.** There the panes were faster in four of five scenarios, by 0.5 to 1.3 ms, and
  slower in none. On Linux they were slower in the strip's pan and the note list's scroll. The frames they would speed up
  already hold the Mac's budget for drawing one.
- **A layer for each note view** in place of one for the notebook view's content. Typing was as slow as with one layer,
  12.5 ms against 4.9 with none, in a long note that fills the window.

The simulator's scenarios had not been run when the owner decided (#323), and no kind was timed on the iPhone.

## What would bring it up again

- Content that is expensive to draw: large images, such as pages of photos, or blur.
- An iPhone with a 120 Hz screen missing frames, where a refresh is 8.3 ms and a frame drawn whole takes too much of it.

Start then from the branch and its measurements, and time each kind of layer again: the branch's numbers are from before
#923. `livetree task drawing-scenarios` and `tools/drawing-scenarios-mac.sh` give the times to beat.

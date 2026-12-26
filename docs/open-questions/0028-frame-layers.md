# Frame layers

ADR 0023 keeps frame layers out of the app: every frame is drawn whole. The branch `phase-3.3-frame-layers`, at
f8cda7dbf, holds a renderer that keeps them, with its design in `docs/design/frame-layers.md` there. The simulator's
scenario tool and all its runs are on `t3/build-issue-323-test-first`, at 82a09a66e, which was not reviewed (#323).

## The question

Should the renderer keep parts of a frame as images and compose later frames from them?

## What was weighed

- **Drawing every frame whole**, which stays. Notebook shows text and flat fills, and Skia seems to draw those about as
  fast as it composes images of them (`docs/speed-measurements.md`, "Frame layers").
- **Layers for animations and overlays alone**, the list that passed on the branch. The toolbar's fade was faster by 0.8
  ms on Linux, 2.0 on the M1 Mac and 2.2 in the iPhone simulator, and nothing else was. With #923, which gives a fading
  part a texture of its own size, it was still faster in the simulator, 3.92 ms against 6.36.
- **Layers for the panes on the Mac alone.** There the panes were faster in four of five scenarios, by 0.5 to 1.3 ms, and
  slower in none. On Linux they were slower in the strip's pan and the note list's scroll. The frames they would speed up
  already hold the Mac's budget for drawing one.
- **A layer for each note view** in place of one for the notebook view's content. Typing was as slow as with one layer,
  12.5 ms against 4.9 with none, in a long note that fills the window.

The other kinds' simulator runs are #323's, on its branch, and no kind was timed on an iPhone.

## What would bring it up again

- Content that is expensive to draw: large images, such as pages of photos, or blur.
- An iPhone with a 120 Hz screen missing frames, where a refresh is 8.3 ms and a frame drawn whole takes too much of it.
  The toolbar's fade is the likeliest to: 95 in 100 of its frames took up to 6.36 ms in the simulator, and the app's part
  of the frame comes on top. If it is that fade alone, a smaller fix for it comes before layers for the app.

Start then from the branch and its measurements, and time each kind of layer again: its numbers for the Mac are from
before #923, and so are those for Linux but for the toolbar's fade, where the gain fell to 0.6 ms at most (#307). `livetree task drawing-scenarios` and `tools/drawing-scenarios-mac.sh` give the times to beat.

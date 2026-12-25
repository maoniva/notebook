# The renderer keeps frame layers

The renderer keeps every layer group of the display list as images and composes each frame from them, so a part that only
moves, fades or turns, or stands still beside one that changes, is not drawn again. The interface kit declares which
parts are layers, by giving a group a key and a content number; the renderer keeps what has a key and chooses nothing.
All of it is in `drawing-skia`, behind `drawing::FrameRenderer`. The owner decided this in November 2026 (#265, #284,
#293), and the spec is #307. `docs/design/frame-layers.md` is the design.

- **Why.** With Skia a whole frame of the iPhone costs about what composing three full-screen images does, 3.5 ms (#283),
  and most frames are a pan, a scroll or a fade, in which nothing changed but an offset or an opacity. Drawing every
  glyph again for those leaves little of a refresh at 120 Hz, or with pages of photos.
- **It amends ADR 0020.** The renderer now keeps state that changes what a frame costs, and not only glyphs, typefaces
  and shadows. What a frame looks like stays a function of its display list alone: drawing straight through is always
  right, and the tests draw every frame both ways.
- **Each kind of layer earns its place by a measurement**, in the kit, and is taken off when it does not help.

## What stands

- **ADR 0010's presenting.** A host presents as before; composing happens where drawing did, on the thread that draws.
- **ADR 0005.** Layout and drawing are ours. Kept images are ours too, drawn from our display list.
- **ADR 0006, which gains one event**: the system's memory warning, which a host without one never sends (#315).
- **ADR 0015.** The scroll views and the platform's scrolling do not change; a scroll's frame mostly composes.

## Considered options

- **Platform layers**, such as Core Animation's, one for each layer. They would put the composing in each host, differ on
  every platform and leave the tests nothing to compare. They come up again if our own layers prove too slow.
- **A thread for composing.** The Apple hosts present on the main thread inside the layout pass (ADR 0010), so the main
  thread is kept light instead.
- **A renderer that chooses what to keep**, by counting how often a group comes back unchanged. The kit knows what will
  move before it does, and a rule in one place can be measured and switched off.

## Consequences

- A wrong content number leaves a stale picture on the screen, where before it did nothing. The test host checks for it.
- Kept images cost memory, about 11 MB for each screen of the phone, so they are held to a limit and given back on the
  system's warning.
- A layer composed anywhere but on whole device pixels, or scaled or turned, is sampled from its image, and is a little
  softer than drawing it afresh until it comes to rest.

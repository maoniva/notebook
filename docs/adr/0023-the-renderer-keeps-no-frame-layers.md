# The renderer keeps no frame layers

Every frame is drawn whole, from its display list. The renderer keeps no part of a frame as an image to compose into
later ones, a **frame layer**. That was built and measured as the spec "Frame layers" (#307) on the branch
`phase-3.3-frame-layers`, which ends at f8cda7dbf, and the owner decided on 26 December 2026 that it stays there (#929):
switched off, it would only be code to maintain.

- **What was expected.** Most frames are a pan, a scroll or a fade, in which nothing changes but an offset or an
  opacity, and an image kept from the last frame would save drawing every glyph again.
- **What was built.** The renderer kept the layer groups the kit declares as images, tall ones in bands, composed each
  frame from them, and held them to a limit of memory. Each kind of layer was then run on and off in whole scenarios,
  and stayed only where a scenario was faster with it by more than the spread between runs and none was slower.
- **What came of it.** Of six kinds, animations and overlays stayed on; no scenario judged the overlays. The root, the
  notebook view's content, the content of scroll views and lists and the panes were each slower somewhere on Linux. The
  numbers are in `docs/speed-measurements.md`, "Frame layers".

  | Drawing a frame, 95 in 100 within | With the kind | Without |
  |---|---|---|
  | Typing in a note, the notebook view's content kept, on Linux | 12.92 ms | 4.96 ms |
  | The same, on the M1 Mac | 10.02 ms | 2.97 ms |
  | The notebook view's scroll, the same kind, on Linux | 9.45 ms | 7.31 ms |
  | The strip's pan, the panes kept, on Linux, off the screen | 7.03 ms | 5.35 ms |
  | The toolbar's fade, animations kept, on Linux | 7.64 ms | 8.41 ms |
  | The same, on the M1 Mac | 7.51 ms | 9.54 ms |
  | The same, in the iPhone simulator, with #923 | 3.92 ms | 6.36 ms |

- **Why they stay out.** Notebook shows text and flat fills. The likely reason, read from the times and not from a
  profile, is that Skia draws those about as fast as it composes images of them, so a kept image gains little, and
  costs a great deal in each frame that has to draw it again, as every key does. The one gain that every
  machine showed was the toolbar's fade, by 0.8 ms on Linux, 2.0 on the Mac and 2.2 to 2.4 in the simulator, where the
  frames drawn without it fit a refresh of 60 Hz all the same. #923 has since given a fading part a texture of its own
  size. With it the gain on Linux was 0.6 ms in one round, just past the spread, and within the spread in another; in
  the simulator it stayed, and the Mac was not timed again. Against the gain stand the code, up to 50 MB of kept images
  with other kinds on, and a wrong content number leaving a stale picture on the screen.

## What stands

- **ADR 0020**: a renderer keeps glyphs, typefaces and shadows, and nothing of a frame.
- **The kit goes on declaring layer groups** (`docs/design/components.md`, "The frame"), as `main` had before the spec.
  Every renderer draws them straight through. Their content numbers are what the item check compares by.

## Consequences

- What was built beside the layers and helps without them came to `main` (#929): saves with no merge of the search
  index inside them, whole pixels without a search, fades by a texture of their own size, the strip's pan held to a
  budget, and `livetree task drawing-scenarios`.
- A frame costs what all it shows costs to draw, so content that is expensive to draw is expensive in every frame.
  `docs/open-questions/0028-frame-layers.md` says what would bring layers up again.

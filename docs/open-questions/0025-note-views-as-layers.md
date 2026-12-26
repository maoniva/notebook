# Note views as layers in place of the notebook view's one

The notebook view declares one layer for its content, of the kind `LeafContent`, which the kit has off
(`docs/architecture.md`, "Frame layers"). So a frame draws what shows of the notes anew.

## The question

Should each note view declare a layer of its own, so that a key draws only its own note's kept images again and the notes
below it only move when it grows a line?

## What was weighed

#320 built this look to measure it and ran the two scenarios of the notebook view on Linux
(`docs/speed-measurements.md`, "Note views as layers").

- **No layer at all**, which stays. 95 in 100 frames were drawn within 4.9 ms while typing and 7.2 while scrolling.
- **A layer for each note view** was slower in both: 12.5 ms while typing and 9.5 while scrolling. The scenario types
  into a long note that fills the window, so all the bands in sight are that note's and are drawn again, as with one
  layer. The same is supposed of short notes, though not measured: at the widest note spacing, the default, a note
  shorter than the viewport gets margins that fill it, so the key's note takes up much of what shows.
- **One layer for the content** was as slow, 12.6 ms and 8.9.

The look is kept only as `docs/measuring-patches/note-view-layers-on-63938336.patch`. With the patch, 18 of the 1,204
tests of `notebook-test-support` fail, 14 of them scripts:

- **All but one** expect kept images of the notebook view's one layer, by its name or by when they are drawn again.
- **`frame-over-the-memory-limit-draws-the-rest-straight-through`** expects the root kept whole and finds it in bands.
  This is a fault of the patch, not looked into: probably the leaf still says how far its long content reaches but
  declares no layer, so the root's layer grows by it. The root was off in the runs that were timed.

In the steps that ran, no kept image showed other pixels than drawing straight through. A script stops at its first
failure, so the later steps of those 14 were not compared.

## What would bring it up again

- The owner wants the notebook view's kind for a platform where typing is what holds it back. The simulator is not one:
  it is slower with the kind on in its own scroll too, by 0.3 ms, and by 2.2 while typing (#323). The Mac app is
  faster with it in three scenarios, and slower while typing, 10.0 ms against 3.0, but slower in the toolbar's fade
  too, 11.4 against 7.9 (#322), so typing is not all that holds it back there. A gain on one platform alone does not
  bring the look in: a kind may be slower in no scenario on any platform (`docs/architecture.md`, "Frame layers"), so
  that rule would have to change, or the kit's list to differ by platform.
- With no layer, a key press to its frame takes longer than its budget and drawing the notes is the reason.
- A renderer that draws only the bands a key changed, and not every band of the layer in sight.
- People come to use a low note spacing with many short notes in sight, where a key's note is a small part of what shows.

#320 also named a note so long that drawing a key's bands shows in the typing scenario. That is no trigger: it is so
already with either look, and with no layer no band is drawn.

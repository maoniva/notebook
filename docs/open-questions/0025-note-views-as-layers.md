# Note views as layers in place of the notebook view's one

The notebook view declares one layer for its content, of the kind `LeafContent`, which the kit has off
(`docs/architecture.md`, "Frame layers"). So a frame draws what shows of the notes anew.

## The question

Should each note view declare a layer of its own, so that a key draws only its own note's kept images again and the notes
below it only move when it grows a line?

## What was weighed

#320 built it as a trial and ran the two scenarios of the notebook view on Linux (`docs/speed-measurements.md`, "Note
views as layers").

- **No layer at all**, which stays. 95 in 100 frames were drawn within 4.9 ms while typing and 7.2 while scrolling.
- **A layer for each note view** was slower in both: 12.5 ms while typing and 9.5 while scrolling. At the widest note
  spacing, the default, a note shorter than the viewport gets margins that fill it, so the viewport rarely shows more than
  two notes. The key's own note then fills most of what shows or all of it, and all its bands in sight are drawn again,
  as with one layer.
- **One layer for the content** was as slow, 12.6 ms and 8.9.

The trial is kept as `docs/measuring-patches/note-view-layers-on-63938336.patch`. With it on, the scripts found no kept
image that showed other pixels than drawing straight through, and those that failed name the notebook view's one layer.

## What would bring it up again

- The Mac or the simulator is faster with the notebook view's kind on (#322, #323), and typing is what holds it back.
- With no layer, a key press to its frame takes longer than its budget and drawing the notes is the reason.
- A renderer that draws only the bands a key changed, and not every band of the layer in sight.
- People come to use a low note spacing with many short notes in sight, where a key's note is a small part of what shows.

# Keep the last frame while a far place is read

While the app brings in the blocks of a place far from those loaded, as after a move of the scroll bar's knob, a
frame that would draw paper in place of blocks is the last frame drawn, drawn again as it was. The screen keeps the
text it showed until the blocks of the new place cover the viewport, rather than showing the notes' paper. Bringing
in a far place starts when the app sends the read around it and ends with the first frame drawn as usual. Elsewhere,
as when a fast scroll outruns the reads ahead of it, a frame draws paper where blocks are not in, as before. Ticket
#75 decided this on 19 November 2026, from the scroll traces of a drag of the scroll bar on the Mac.

This changes one sentence of ADR 0012, which said that where blocks are not in yet the frame shows the note's paper.
The rest of ADR 0012 stands: no frame waits for storage while the notebook scrolls.

- **Why.** A drag of the knob lands far from the loaded blocks at every refresh. Before this, 33 of 65 frames of a
  traced drag across the large library drew the whole viewport as paper, so the text flickered with blank paper;
  `NSTextView` under the same drag shows text in every frame. Storage answers a read around a place in about a
  millisecond, so a frame with the new place's text follows the kept one at once on the Mac
  (`docs/design/host-contract.md`, "Wakes from another thread"), and the person sees text all the way: none of
  145 frames of the same drag drew paper alone afterwards.
- **Why not paper.** Paper alone says that something is loading, but for a millisecond it is only a flash of
  blank paper between two pictures of text.
- **Why not wait for the read.** A wait would show the new place's text in the frame that moved there, but it
  is the wait ADR 0012 took out of scrolling, and on a slow disk the whole drag would stop with it.

## Considered options

- **Draw the paper, as before.** Honest about what is loaded, but it flickers through a drag of the knob.
- **Wait for the read around the place, bounded by a time.** Text at the right place when storage is quick, but a
  frame then waits for storage, and how long a wait is allowed is a guess that differs by machine.
- **Draw the blocks of the last read at their own place**, behind the scroll view. The viewport offset and the
  scroll view would then disagree, and the app's moves of the scroll view are worked out from the viewport offset.

## Consequences

- The app keeps a copy of the last frame it drew: since #331 the kit's app keeps it and hands it back while
  `KitParts::keeps_last_frame` says so. A kept frame changes nothing the app reports as drawn: the
  blocks, the caret and the bounce a script sees are the last frame's.
- If the blocks of a far place never came, the screen would keep the old text while the knob moves on; storage
  answers every read, a failed one with an error, and the app draws as usual once nothing is awaited.
- The scroll traces on the Mac count a frame that draws no blocks, and a kept frame does not count as showing an
  input.

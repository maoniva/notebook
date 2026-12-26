# The rule for a layer that helps three scenarios and slows one

**Comes up again when:** the owner decides it, or the runs on the Mac and in the simulator (#322, #323) show the layer of
scrolled content slower in a scenario there.

**The question:** by the rule of `docs/architecture.md`, "Frame layers", a kind of layer is taken off when any scenario is
slower with it by more than the spread between runs. The layer of scrolled content is slower in one, the toolbar's fade,
by 0.5 to 0.7 ms of a frame that takes under 7. It is faster in three. Is it taken off?

**Measured** (#318, Linux, 26 December 2026; `docs/speed-measurements.md`, "Each kind in the other scenarios"). Drawing that 95 in
100 frames are within, in ms, with these kinds on beside animations and overlays:

| Scenario | Scrolled content and panes | Panes | Neither |
|---|---|---|---|
| The strip's pan | 5.66 | 6.33 | 5.20 |
| The note list's scroll | 6.30 | 7.44 | 6.68 |
| A sidebar sliding | 5.82 | 6.42 | not run |
| The toolbar's fade | 6.70 | 6.17 | 7.71 |

**For taking it off:** it is what the rule says, and what was done with the root and the notebook view's content.

**Against it:** without it the panes are slower in the strip's pan, their own scenario, and in the note list's scroll, so by the
rule they go next. The list then keeps animations and overlays alone, though it began because a pan and a scroll redraw what does
not change, and the note list scrolls slower than with both. What is saved is half a millisecond in a frame far within a
refresh.

**What was done:** it stays on, as the one exception to the rule. Taking it off is one line, `LayersOff::TAKEN_OFF`, and the
scripts that name its kept images.
